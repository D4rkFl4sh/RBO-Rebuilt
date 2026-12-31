//! Group: source file services. Opens only read-only files under an explicit root.
//! Saves/writes, overlapped I/O, arbitrary absolute paths and CP932 conversion are
//! not silently emulated. Guest addresses are returned as data patches, never pointers.
use crate::{
    services::{Reply, Write},
    Host, Request, Result,
};
use std::{
    collections::BTreeMap,
    fs::OpenOptions,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};
mod prefetch;
use prefetch::ResourceFile;
pub fn log_read_ahead(){prefetch::log_stats();}

/// Finite synchronous resource-transfer budget, shared with guest validation.
/// Start Game loads a resource larger than the old8MiB startup-only cut.
pub const MAX_READ_BYTES:u32=32*1024*1024;
// Reviewed base archive members: all nine loose stage scripts contain the Ex2
// common cleanup sequence. Keep selection opt-in to the BASE build profile.
pub const BASE_STAGE_SCRIPT_RESOURCES:[&str;9]=[
    "Data/Script/Stage01.fob","Data/Script/Stage02.fob","Data/Script/Stage03.fob",
    "Data/Script/Stage04.fob","Data/Script/Stage05.fob","Data/Script/Stage06.fob",
    "Data/Script/Stage07.fob","Data/Script/Stage08.fob","Data/Script/Stage09.fob",
];


// Best-effort OS cache warming only. Guest reads always use their own live handle.
struct StageWarm {
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl Drop for StageWarm {
    fn drop(&mut self) { self.stop.store(true, std::sync::atomic::Ordering::Relaxed); }
}

pub struct ReadOnlyFiles {
    warm: Option<StageWarm>,
    root: PathBuf,
    packed_only: std::collections::BTreeSet<String>,
    original_language_assets: bool,
    files: BTreeMap<u32, ResourceFile>,
    next: u32,
    rollback_files: Option<BTreeMap<u32, ResourceIdentity>>,
    #[cfg(feature = "online-experiment")]
    open_paths: BTreeMap<u32,(String,u32,u32)>,
    // Immutable original asset namespaces only; never cache save-file absence.
    missing_assets:BTreeMap<String,u32>,
}
#[derive(Clone, PartialEq, Eq)]
struct ResourceIdentity {
    path: String,
    share: u32,
    flags: u32,
    length: u64,
    modified: Option<std::time::SystemTime>,
}

impl ResourceIdentity {
    fn new(path: String, share: u32, flags: u32, file: &std::fs::File) -> Result<Self> {
        let metadata = file.metadata().map_err(|error| error.to_string())?;
        Ok(Self { path, share, flags, length: metadata.len(), modified: metadata.modified().ok() })
    }
}

#[cfg(feature = "online-experiment")]
#[derive(Clone)]
pub(crate) struct ReadOnlyFilesSnapshot {
    root: PathBuf,
    packed_only: std::collections::BTreeSet<String>,
    original_language_assets: bool,
    files: BTreeMap<u32, (ResourceIdentity, u64)>,
    next: u32,
    missing_assets: BTreeMap<String, u32>,
}

#[cfg(feature = "online-experiment")]
impl ReadOnlyFilesSnapshot {
    pub(crate) fn update_hash(&self, hash: &mut sha2::Sha256) -> Result<()> {
        use sha2::Digest;
        hash.update(self.next.to_le_bytes());
        hash.update([u8::from(self.original_language_assets)]);
        hash.update((self.packed_only.len() as u64).to_le_bytes());
        for path in &self.packed_only {
            hash.update((path.len() as u64).to_le_bytes());
            hash.update(path.as_bytes());
        }
        hash.update((self.files.len() as u64).to_le_bytes());
        for (token, (identity, position)) in &self.files {
            hash.update(token.to_le_bytes());
            let path = ReadOnlyFiles::relative_key(&identity.path)?;
            hash.update((path.len() as u64).to_le_bytes());
            hash.update(path.as_bytes());
            hash.update(identity.share.to_le_bytes());
            hash.update(identity.flags.to_le_bytes());
            hash.update(identity.length.to_le_bytes());
            hash.update(position.to_le_bytes());
        }
        hash.update((self.missing_assets.len() as u64).to_le_bytes());
        for (path, error) in &self.missing_assets {
            hash.update((path.len() as u64).to_le_bytes());
            hash.update(path.as_bytes());
            hash.update(error.to_le_bytes());
        }
        // Absolute paths and local modification timestamps are local restore
        // checks, not network identity. Content verification is separate.
        Ok(())
    }
}

enum ResolveError {
    Policy(String),
    Io(std::io::Error),
    NotFile,
}
impl ReadOnlyFiles {
    pub fn new(root: &Path) -> Result<Self> {
        Self::with_handle_base(root, 0xf1000001)
    }
    pub fn with_handle_base(root: &Path, base: u32) -> Result<Self> {
        if ![0xf1000001, 0xf3000001, 0xf5000001].contains(&base) {
            return Err("Unknown read-only file namespace".into());
        }
        let root = root.canonicalize().map_err(|e| e.to_string())?;
        if !root.is_dir() {
            return Err("Source data root must be a directory".into());
        }
        prefetch::prepare_worker();
        Ok(Self {
            root,
            warm: None,
            packed_only: Default::default(),
            original_language_assets: false,
            files: BTreeMap::new(),
            next: base,
            rollback_files: None,
            #[cfg(feature = "online-experiment")]
            open_paths: BTreeMap::new(),
            missing_assets:BTreeMap::new(),
        })
    }
    pub fn warm_stage_one(&mut self) {
        use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
        if self.rollback_files.is_some() || std::env::var("RBO_STAGE_WARM").as_deref() == Ok("0")
            || self.warm.as_ref().is_some_and(|w| w.thread.as_ref().is_some_and(|t| !t.is_finished())) { return; }
        let Ok(path) = self.resolve("Data/BG01.PAC") else { return };
        let stop = Arc::new(AtomicBool::new(false));
        let cancel = stop.clone();
        let thread = std::thread::Builder::new().name("rbo-stage-warm".into()).spawn(move || {
            if cancel.load(Ordering::Relaxed) { return; }
            let Ok(mut file) = std::fs::File::open(path) else { return };
            let start = std::time::Instant::now();
            let mut scratch = vec![0u8; 256 * 1024];
            let mut total = 0;
            while total < 96 * 1024 * 1024 && !cancel.load(Ordering::Relaxed) {
                match file.read(&mut scratch) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => total += n,
                }
            }
            drop(file);
            rbo_diagnostics::line(format_args!("RBO_STAGE_WARM stage=1 bytes={total} elapsed_us={}",start.elapsed().as_micros()));
        });
        self.warm = thread.ok().map(|thread| StageWarm { stop, thread: Some(thread) });
    }
    fn relative_key(relative:&str)->Result<String>{
        if relative.starts_with(['\\','/'])||relative.contains([':', '\0']){return Err("Absolute/invalid source path forbidden".into());}
        let mut key = String::with_capacity(relative.len());
        for part in relative.split(['\\','/']) {
            match part {
                "" | "." => continue,
                ".." => return Err("Parent traversal forbidden".into()),
                _ => {
                    if !key.is_empty() { key.push('/'); }
                    key.push_str(part);
                }
            }
        }
        key.make_ascii_lowercase();
        Ok(key)
    }
    /// Explicit resource selection: report only this loose file as absent so
    /// the unchanged source resolver searches its registered original archives.
    /// Does not manufacture content, alter archives or relax any file access.
    pub fn prefer_packed_resource(&mut self,relative:&str)->Result<()>{
        self.packed_only.insert(Self::relative_key(relative)?);Ok(())
    }
    /// The English patch supplies loose overrides in these namespaces.
    /// Keep the original archive resolver responsible for resource precedence.
    pub fn prefer_original_language_assets(&mut self, enabled: bool) {
        self.original_language_assets = enabled;
    }
    fn resolve(&self, relative: &str) -> std::result::Result<PathBuf, ResolveError> {
        self.resolve_open(relative, false)
    }
    fn resolve_open(&self, relative: &str, native_file_only: bool) -> std::result::Result<PathBuf, ResolveError> {
        if relative.starts_with(['\\', '/']) || relative.contains([':', '\0']) {
            return Err(ResolveError::Policy(
                "Absolute/invalid source path forbidden".into(),
            ));
        }
        let mut path = self.root.clone();
        for component in relative.split(['\\', '/']) {
            match component {
                "" | "." => {}
                ".." => return Err(ResolveError::Policy("Parent traversal forbidden".into())),
                c => path.push(c),
            }
        }
        let canonical = path.canonicalize().map_err(ResolveError::Io)?;
        if !canonical.starts_with(&self.root) {
            return Err(ResolveError::Policy("Source path escapes root".into()));
        }
        // Windows OPEN_EXISTING without FILE_FLAG_BACKUP_SEMANTICS already
        // rejects directories. Only use this shortcut for normal PAC handles
        // after canonical containment, never during checkpoint restoration.
        if !(cfg!(windows) && native_file_only &&
             canonical.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("pac")))
             && !canonical.is_file() {
            return Err(ResolveError::NotFile);
        }
        Ok(canonical)
    }
    #[cfg(feature = "online-experiment")]
    pub(crate) fn enable_rollback(&mut self) -> Result<()> {
        if self.rollback_files.is_some() { return Ok(()); }
        if !self.files.is_empty() { return Err("Read-only rollback tracking must start before opening resources".into()); }
        self.rollback_files = Some(BTreeMap::new());
        Ok(())
    }

    /// Fork the paused native source registry with its original token and
    /// cursor layout. Opening metadata is sampled only at handoff, avoiding
    /// file-stat calls on the normal native loading path.
    #[cfg(feature = "online-experiment")]
    pub fn fork_for_rollback(&mut self) -> Result<Self> {
        if self.open_paths.len() != self.files.len() { return Err("Native resource open identities are incomplete".into()); }
        let mut files=BTreeMap::new();
        for (&token,(path,share,flags)) in &self.open_paths {
            if !Self::is_rollback_asset(path) { return Err("An open native file is outside the immutable resource namespace".into()); }
            let file=self.files.get_mut(&token).ok_or("Missing native resource handle")?;
            let position=file.logical_position();
            let metadata=file.metadata().map_err(|e|e.to_string())?;
            files.insert(token,(ResourceIdentity{path:path.clone(),share:*share,flags:*flags,length:metadata.len(),modified:metadata.modified().ok()},position));
        }
        let snapshot=ReadOnlyFilesSnapshot{root:self.root.clone(),packed_only:self.packed_only.clone(),original_language_assets:self.original_language_assets,files,next:self.next,missing_assets:self.missing_assets.clone()};
        let mut fork=Self::new(&self.root)?;
        fork.packed_only=self.packed_only.clone(); fork.original_language_assets=self.original_language_assets;
        fork.enable_rollback()?; fork.restore_rollback(&snapshot)?; Ok(fork)
    }

    #[cfg(feature = "online-experiment")]
    pub(crate) fn capture_rollback(&self) -> Result<ReadOnlyFilesSnapshot> {
        let identities = self.rollback_files.as_ref().ok_or("Read-only rollback tracking is inactive")?;
        if identities.len() != self.files.len() { return Err("Resource handles differ from their rollback identities".into()); }
        let mut files = BTreeMap::new();
        for (handle, identity) in identities {
            let file = self.files.get(handle).ok_or("Missing resource handle")?;
            files.insert(*handle, (identity.clone(), file.logical_position()));
        }
        Ok(ReadOnlyFilesSnapshot {
            root: self.root.clone(), packed_only: self.packed_only.clone(),
            original_language_assets: self.original_language_assets,
            files, next: self.next, missing_assets: self.missing_assets.clone(),
        })
    }

    #[cfg(feature = "online-experiment")]
    pub(crate) fn restore_rollback(&mut self, snapshot: &ReadOnlyFilesSnapshot) -> Result<()> {
        if snapshot.root != self.root || snapshot.packed_only != self.packed_only
            || snapshot.original_language_assets != self.original_language_assets {
            return Err("Resource root or language policy changed since the checkpoint".into());
        }
        let identities = self.rollback_files.as_ref().ok_or("Read-only rollback tracking is inactive")?;
        let mut replacements = BTreeMap::new();
        // Prepare new file handles before removing existing ones. The original
        // files are read-only and no speculative reads need replay.
        for (handle, (identity, position)) in &snapshot.files {
            if identities.get(handle) == Some(identity) && self.files.contains_key(handle) {
                continue;
            }
            let path = self.resolve(&identity.path).map_err(|_| "Snapshot asset is no longer available")?;
            let mut options = OpenOptions::new();
            options.read(true);
            #[cfg(windows)]
            {
                use std::os::windows::fs::OpenOptionsExt;
                options.share_mode(identity.share).custom_flags(identity.flags);
            }
            let file = options.open(path).map_err(|error| error.to_string())?;
            if ResourceIdentity::new(identity.path.clone(), identity.share, identity.flags, &file)? != *identity {
                return Err("Read-only resource changed since its snapshot".into());
            }
            let mut resource = ResourceFile::new(file);
            resource.restore_logical_position(*position);
            replacements.insert(*handle, resource);
        }
        self.files.retain(|handle, _| snapshot.files.contains_key(handle) && !replacements.contains_key(handle));
        self.files.append(&mut replacements);
        for (handle, (_, position)) in &snapshot.files {
            self.files.get_mut(handle).expect("Prepared resource handle").restore_logical_position(*position);
        }
        self.rollback_files = Some(snapshot.files.iter().map(|(&handle, (identity, _))| (handle, identity.clone())).collect());
        self.open_paths = snapshot.files.iter().map(|(&handle,(identity,_))|(handle,(identity.path.clone(),identity.share,identity.flags))).collect();
        self.next = snapshot.next;
        self.missing_assets = snapshot.missing_assets.clone();
        Ok(())
    }

    #[cfg(feature = "online-experiment")]
    pub(crate) fn owns_rollback_handle(&self, handle: u32) -> bool {
        self.files.contains_key(&handle)
    }

    #[cfg(feature = "online-experiment")]
    pub(crate) fn is_rollback_asset(path: &str) -> bool {
        Self::relative_key(path).is_ok_and(|key| {
            key.starts_with("data/") && !key.starts_with("data/savedata/")
                && ![".sav", ".cnf", ".ini"].iter().any(|suffix| key.ends_with(suffix))
        })
    }

    pub fn open_count(&self) -> usize {
        self.files.len()
    }
}

impl Host for ReadOnlyFiles {
    fn invoke(&mut self, request: &Request) -> Result<Reply> {
        match request {
            Request::OpenRead { path, share, flags } => {
                if share & !7 != 0 || flags & !0x08000080 != 0 {
                    return Err("Unsupported file flags/share mode".into());
                }
                let key=Self::relative_key(path)?;
                let cacheable=["data/cg/","data/chara/","data/script/"].iter().any(|p|key.starts_with(p));
                if self.original_language_assets && (cacheable || key == "data/_notice.txt") {
                    return Ok(Reply::failure(u32::MAX,2));
                }
                if let Some(error)=self.missing_assets.get(&key){return Ok(Reply::failure(u32::MAX,*error));}
                if !self.packed_only.is_empty()&&self.packed_only.contains(&key){
                    eprintln!("RBO_RESOURCE packed preference: {path}");
                    return Ok(Reply::failure(u32::MAX,2));
                }
                let requested = self.rollback_files.as_ref().map(|_| path.clone());
                #[cfg(feature = "online-experiment")]
                let open_path=path.clone();
                let before = std::time::Instant::now();
                let path = match self.resolve_open(path, self.rollback_files.is_none() && key.ends_with(".pac")) {
                    Ok(p) => p,
                    Err(ResolveError::Policy(error)) => return Err(error),
                    Err(ResolveError::Io(error)) => {
                        let code=error.raw_os_error().unwrap_or(2)as u32;
                        if cacheable&&matches!(code,2|3)&&self.missing_assets.len()<1024{self.missing_assets.insert(key,code);}
                        return Ok(Reply::failure(
                            u32::MAX,
                            code,
                        ))
                    }
                    Err(ResolveError::NotFile) => return Ok(Reply::failure(u32::MAX, 5)),
                };
                let mut options = OpenOptions::new();
                options.read(true);
                #[cfg(windows)]
                {
                    use std::os::windows::fs::OpenOptionsExt;
                    options.share_mode(*share).custom_flags(*flags);
                }
                let packed = path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("pac"));
                let image = path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("img"));
                let resolved = std::time::Instant::now();
                let mut opened = options.open(&path);
                // Cancel speculation on native demand. Only retry a sharing violation
                // after our own reader has closed, preserving the requested share mask.
                if key == "data/bg01.pac" {
                    if let Some(mut warm) = self.warm.take() {
                        warm.stop.store(true, std::sync::atomic::Ordering::Relaxed);
                        if opened.as_ref().err().and_then(|e| e.raw_os_error()) == Some(32) {
                            if let Some(handle) = warm.thread.take() { let _ = handle.join(); }
                            opened = options.open(&path);
                        }
                    }
                }
                let native = std::time::Instant::now();
                match opened {
                    Ok(file) => {
                        let identity = requested.map(|path| ResourceIdentity::new(path, *share, *flags, &file)).transpose()?;
                        let token = self.next;
                        self.next = self
                            .next
                            .checked_add(1)
                            .ok_or("File handle table exhausted")?;
                        let resource = if image && self.rollback_files.is_none()
                            && *share == 7 && *flags & 0x0400_0000 == 0 {
                            ResourceFile::new_image(file)
                        } else if packed && self.rollback_files.is_none() {
                            let mut archive = ResourceFile::new_archive(file);
                            // Skip unbuffered or overlapped handles and mutable shares.
                            if *flags & 0x6000_0000 == 0 && *share & 2 == 0 {
                                archive.warm_header();
                            }
                            archive
                        } else {
                            ResourceFile::new(file)
                        };
                        self.files.insert(token, resource);
                        #[cfg(feature = "online-experiment")]
                        self.open_paths.insert(token,(open_path,*share,*flags));
                        if let (Some(identities), Some(identity)) = (&mut self.rollback_files, identity) {
                            identities.insert(token, identity);
                        }
                        if before.elapsed().as_micros() >= 500 {
                            rbo_diagnostics::line(format_args!("RBO_FILE_OPEN handle={token:08x} bg01={} share={share} flags={flags:x} resolve_us={} open_us={} setup_us={}",
                                key == "data/bg01.pac", resolved.duration_since(before).as_micros(),
                                native.duration_since(resolved).as_micros(),native.elapsed().as_micros()));
                        }
                        Ok(Reply::value(token))
                    }
                    Err(e) => Ok(Reply::failure(
                        u32::MAX,
                        e.raw_os_error().unwrap_or(5) as u32,
                    )),
                }
            }
            Request::ReadFile {
                handle,
                destination,
                count,
                read_count,
            } => {
                if *count > MAX_READ_BYTES {
                    return Err(format!("ReadFile exceeds bounded transfer limit: count={count} limit={MAX_READ_BYTES}"));
                }
                // Win32 clears lpNumberOfBytesRead before checking errors.
                let failure = |error| {
                    let mut reply = Reply::with_bytes(0, *read_count, 0u32.to_le_bytes().to_vec());
                    reply.last_error = Some(error);
                    reply
                };
                let file = match self.files.get_mut(handle) {
                    Some(f) => f,
                    None => return Ok(failure(6)),
                };
                let kind = file.close_kind();
                let started = (*count >= 4096 || kind.starts_with("archive") || kind == "image_pending")
                    .then(std::time::Instant::now);
                let mut bytes = vec![0; *count as usize];
                let allocated = started.map(|t| t.elapsed().as_micros());
                let result = file.read(&mut bytes);
                if let Some(t) = started {
                    let us = t.elapsed().as_micros();
                    if us >= 1500 {
                        rbo_diagnostics::line(format_args!("RBO_FILE_READ handle={handle:08x} kind={kind} requested={count} actual={} total_us={us} alloc_us={}",result.as_ref().copied().unwrap_or(0),allocated.unwrap_or(0)));
                    }
                }
                match result {
                    Ok(n) => {
                        bytes.truncate(n);
                        let mut reply = Reply::value(1);
                        if n != 0 {
                            reply.writes.push(Write {
                                address: *destination,
                                bytes,
                            });
                        }
                        reply.writes.push(Write {
                            address: *read_count,
                            bytes: (n as u32).to_le_bytes().to_vec(),
                        });
                        Ok(reply)
                    }
                    Err(e) => Ok(failure(e.raw_os_error().unwrap_or(5) as u32)),
                }
            }
            Request::FileSize { handle, high } => {
                let file = match self.files.get_mut(handle) {
                    Some(f) => f,
                    None => return Ok(Reply::failure(u32::MAX, 6)),
                };
                let size = file.metadata().map_err(|e| e.to_string())?.len();
                let mut reply = Reply::value(size as u32);
                if *high != 0 {
                    reply.writes.push(Write {
                        address: *high,
                        bytes: ((size >> 32) as u32).to_le_bytes().to_vec(),
                    });
                }
                Ok(reply)
            }
            Request::SeekFile {
                handle,
                distance,
                high,
                method,
            } => {
                let file = match self.files.get_mut(handle) {
                    Some(f) => f,
                    None => return Ok(Reply::failure(u32::MAX, 6)),
                };
                let seek = match method {
                    0 if *distance >= 0 => SeekFrom::Start(*distance as u64),
                    0 => return Ok(Reply::failure(u32::MAX, 131)),
                    1 => SeekFrom::Current(*distance),
                    2 => SeekFrom::End(*distance),
                    _ => return Ok(Reply::failure(u32::MAX, 87)),
                };
                match file.seek(seek) {
                    Ok(position) => {
                        let mut reply = Reply::value(position as u32);
                        if *high != 0 {
                            reply.writes.push(Write {
                                address: *high,
                                bytes: ((position >> 32) as u32).to_le_bytes().to_vec(),
                            });
                        }
                        Ok(reply)
                    }
                    Err(e) => Ok(Reply::failure(
                        u32::MAX,
                        e.raw_os_error().unwrap_or(131) as u32,
                    )),
                }
            }
            Request::CloseHandle { handle } => {
                let start = std::time::Instant::now();
                let file = self.files.remove(handle);
                let kind = file.as_ref().map_or("invalid", ResourceFile::close_kind);
                let closed = file.is_some();
                let close_start = std::time::Instant::now();
                if let Some(file) = file { file.release(); }
                let closed_at = std::time::Instant::now();
                let reply = if closed {
                    if let Some(identities) = &mut self.rollback_files { identities.remove(handle); }
                    #[cfg(feature = "online-experiment")]
                    self.open_paths.remove(handle);
                    Reply::value(1)
                } else {
                    Reply::failure(0, 6)
                };
                let total = start.elapsed();
                if total >= std::time::Duration::from_millis(2) {
                    rbo_diagnostics::line(format_args!(
                        "RBO_FILE_CLOSE handle={handle:08x} kind={kind} lookup_us={} native_us={} cleanup_us={} total_us={}",
                        close_start.duration_since(start).as_micros(),
                        closed_at.duration_since(close_start).as_micros(),
                        total.saturating_sub(closed_at.duration_since(start)).as_micros(),
                        total.as_micros()));
                }
                Ok(reply)
            }
            Request::GetLastError { value } => Ok(Reply::value(*value)),
            _ => Err("ReadOnlyFiles received non-file service".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "online-experiment")]
    #[test]
    fn native_open_stream_forks_with_same_handle_and_cursor() {
        let root=std::env::temp_dir().join(format!("rbo-stream-handoff-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let data=root.join("Data");std::fs::create_dir_all(&data).unwrap();let path=data.join("stream.bin");
        let bytes:Vec<u8>=(0..32768).map(|n|(n%251) as u8).collect();std::fs::write(&path,&bytes).unwrap();
        let mut native=ReadOnlyFiles::new(&root).unwrap();let handle=native.invoke(&Request::OpenRead{path:"Data/stream.bin".into(),share:1,flags:128}).unwrap().value;
        let read=|count|Request::ReadFile{handle,destination:0x3000,count,read_count:0x4000};
        native.invoke(&read(4096)).unwrap();let mut fork=native.fork_for_rollback().unwrap();
        let snapshot=fork.capture_rollback().unwrap();let expected=native.invoke(&read(80)).unwrap().writes[0].bytes.clone();
        assert_eq!(fork.invoke(&read(80)).unwrap().writes[0].bytes,expected);fork.invoke(&Request::CloseHandle{handle}).unwrap();fork.restore_rollback(&snapshot).unwrap();
        assert_eq!(fork.invoke(&read(80)).unwrap().writes[0].bytes,expected);
        drop(fork);drop(native);std::fs::remove_file(path).unwrap();std::fs::remove_dir(data).unwrap();std::fs::remove_dir(root).unwrap();
    }

    #[cfg(feature = "online-experiment")]
    #[test]
    fn read_only_checkpoint_restores_cursor_and_closed_handles() {
        let root = std::env::temp_dir();
        let name = format!("rbo-own-readonly-rollback-{}-{}.bin", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
        let path = root.join(&name);
        let bytes: Vec<u8> = (0..32768).map(|n| (n % 251) as u8).collect();
        std::fs::write(&path, &bytes).unwrap();
        let mut files = ReadOnlyFiles::new(&root).unwrap();
        files.enable_rollback().unwrap();
        let open = Request::OpenRead { path: name, share: 1, flags: 128 };
        let handle = files.invoke(&open).unwrap().value;
        let read = |count| Request::ReadFile { handle, destination: 0x3000, count, read_count: 0x4000 };
        // Large read may start the actual resource prefetch worker.
        assert_eq!(files.invoke(&read(4096)).unwrap().writes[0].bytes, bytes[..4096]);
        let snapshot = files.capture_rollback().unwrap();
        let expected = files.invoke(&read(32)).unwrap().writes[0].bytes.clone();
        assert_eq!(expected, bytes[4096..4128]);
        files.restore_rollback(&snapshot).unwrap();
        assert_eq!(files.invoke(&read(32)).unwrap().writes[0].bytes, expected);
        files.invoke(&Request::CloseHandle { handle }).unwrap();
        let second = files.invoke(&open).unwrap().value;
        assert_ne!(second, handle);
        files.restore_rollback(&snapshot).unwrap();
        assert!(!files.owns_rollback_handle(second));
        assert_eq!(files.invoke(&read(32)).unwrap().writes[0].bytes, expected);
        files.invoke(&Request::CloseHandle { handle }).unwrap();
        drop(files);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn large_resource_read_preserves_bytes_eof_and_bounded_policy() {
        use std::io::Write as _;
        const COUNT:u32=18_914_440;
        let root=std::env::temp_dir();
        let name=format!("rbo-own-large-read-{}-{}.bin",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
        let path=root.join(&name);
        let mut file=OpenOptions::new().write(true).create_new(true).open(&path).unwrap();
        file.set_len(u64::from(COUNT)).unwrap();
        for (offset,value) in [(0,0x31u8),(8*1024*1024,0x52),(COUNT-1,0x73)] {
            file.seek(SeekFrom::Start(u64::from(offset))).unwrap();file.write_all(&[value]).unwrap();
        }
        drop(file);
        let mut files=ReadOnlyFiles::new(&root).unwrap();
        let handle=files.invoke(&Request::OpenRead{path:name,share:1,flags:128}).unwrap().value;
        let reply=files.invoke(&Request::ReadFile{handle,destination:0x30000000,count:MAX_READ_BYTES,read_count:0x500000}).unwrap();
        assert_eq!(reply.value,1);assert_eq!(reply.writes.len(),2);
        assert_eq!(reply.writes[0].address,0x30000000);
        assert_eq!(reply.writes[0].bytes.len(),COUNT as usize);
        for (offset,value) in [(0,0x31u8),(8*1024*1024,0x52),(COUNT-1,0x73)] {assert_eq!(reply.writes[0].bytes[offset as usize],value);}
        assert_eq!(reply.writes[1].bytes,COUNT.to_le_bytes());
        let eof=files.invoke(&Request::ReadFile{handle,destination:0x30000000,count:1,read_count:0x500000}).unwrap();
        assert_eq!(eof.value,1);assert_eq!(eof.writes.len(),1);assert_eq!(eof.writes[0].address,0x500000);assert_eq!(eof.writes[0].bytes,0u32.to_le_bytes());
        assert!(files.invoke(&Request::ReadFile{handle,destination:0,count:MAX_READ_BYTES+1,read_count:0x500000}).is_err());
        files.invoke(&Request::CloseHandle{handle}).unwrap();
        drop(files);
        assert_eq!(std::fs::metadata(&path).unwrap().len(),u64::from(COUNT));
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn path_errors_preserve_os_code_and_directory_open_is_access_denied() {
        let root = std::env::temp_dir();
        let mut files = ReadOnlyFiles::new(&root).unwrap();
        let relative = format!("rbo-missing-parent-{}-unique/file.bin", std::process::id());
        let native_error = root
            .join(&relative)
            .canonicalize()
            .unwrap_err()
            .raw_os_error()
            .unwrap();
        let reply = files
            .invoke(&Request::OpenRead {
                path: relative,
                share: 1,
                flags: 128,
            })
            .unwrap();
        assert_eq!(
            (reply.value, reply.last_error),
            (u32::MAX, Some(native_error as u32))
        );
        let reply = files
            .invoke(&Request::OpenRead {
                path: ".".into(),
                share: 1,
                flags: 128,
            })
            .unwrap();
        assert_eq!((reply.value, reply.last_error), (u32::MAX, Some(5)));
    }
    #[test]
    fn failed_synchronous_read_clears_byte_count_without_writing_destination() {
        let mut files = ReadOnlyFiles::new(&std::env::temp_dir()).unwrap();
        let reply = files
            .invoke(&Request::ReadFile {
                handle: u32::MAX,
                destination: 0x1000,
                count: 16,
                read_count: 0x2000,
            })
            .unwrap();
        assert_eq!((reply.value, reply.last_error), (0, Some(6)));
        assert_eq!(reply.writes.len(), 1);
        assert_eq!(reply.writes[0].address, 0x2000);
        assert_eq!(reply.writes[0].bytes, [0, 0, 0, 0]);
    }
    #[test]
    fn binary_reads_seek_eof_and_close_do_not_modify_source() {
        let root = std::env::temp_dir().join(format!("rbo-readonly-test-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("sample.bin");
        std::fs::write(&path, [1, 2, 3, 4]).unwrap();
        let mut files = ReadOnlyFiles::new(&root).unwrap();
        let h = files
            .invoke(&Request::OpenRead {
                path: ".\\sample.bin".into(),
                share: 1,
                flags: 128,
            })
            .unwrap()
            .value;
        assert_ne!(h, u32::MAX);
        let r = files
            .invoke(&Request::ReadFile {
                handle: h,
                destination: 0x1000,
                count: 2,
                read_count: 0x2000,
            })
            .unwrap();
        assert_eq!(r.writes[0].bytes, [1, 2]);
        let size = files
            .invoke(&Request::FileSize {
                handle: h,
                high: 0x3000,
            })
            .unwrap();
        assert_eq!(size.value, 4);
        assert_eq!(size.writes[0].bytes, [0, 0, 0, 0]);
        // GetFileSize must not change the current read cursor.
        let r = files
            .invoke(&Request::ReadFile {
                handle: h,
                destination: 0x1000,
                count: 1,
                read_count: 0x2000,
            })
            .unwrap();
        assert_eq!(r.writes[0].bytes, [3]);
        files
            .invoke(&Request::SeekFile {
                handle: h,
                distance: -1,
                high: 0,
                method: 2,
            })
            .unwrap();
        let r = files
            .invoke(&Request::ReadFile {
                handle: h,
                destination: 0x1000,
                count: 9,
                read_count: 0x2000,
            })
            .unwrap();
        assert_eq!(r.writes[0].bytes, [4]);
        let r = files
            .invoke(&Request::ReadFile {
                handle: h,
                destination: 0x1000,
                count: 9,
                read_count: 0x2000,
            })
            .unwrap();
        assert_eq!(r.writes.len(), 1);
        assert_eq!(r.writes[0].bytes, 0u32.to_le_bytes());
        assert_eq!(
            files
                .invoke(&Request::CloseHandle { handle: h })
                .unwrap()
                .value,
            1
        );
        assert_eq!(files.open_count(), 0);
        assert_eq!(std::fs::read(&path).unwrap(), [1, 2, 3, 4]);
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
    #[test]
    fn source_escape_is_rejected_instead_of_opened() {
        let root = std::env::temp_dir();
        let mut files = ReadOnlyFiles::new(&root).unwrap();
        assert!(files
            .invoke(&Request::OpenRead {
                path: "..\\secret".into(),
                share: 1,
                flags: 128
            })
            .is_err());
        assert!(files
            .invoke(&Request::OpenRead {
                path: "C:\\secret".into(),
                share: 1,
                flags: 128
            })
            .is_err());
    }
}

#[cfg(test)]mod packed_preference_tests {
 #[test]
 fn original_language_policy_rejects_patch_overrides_but_allows_archives_and_opt_in() {
  let parent=std::env::temp_dir().canonicalize().unwrap();
  let root=parent.join(format!("rbo-language-policy-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
  let loose=root.join("Data/CG/Title/Boot");
  std::fs::create_dir_all(&loose).unwrap();
  std::fs::write(loose.join("CAUTION01.IMG"),b"synthetic override").unwrap();
  std::fs::write(root.join("Data/CG.PAC"),b"synthetic archive").unwrap();
  let mut files=ReadOnlyFiles::new(&root).unwrap();
  let open=|path:&str|Request::OpenRead{path:path.into(),share:1,flags:128};
  files.prefer_original_language_assets(true);
  assert_eq!(files.invoke(&open("Data/CG/Title/Boot/CAUTION01.IMG")).unwrap().value,u32::MAX);
  let archive=files.invoke(&open("Data/CG.PAC")).unwrap().value;
  assert_ne!(archive,u32::MAX);
  files.invoke(&Request::CloseHandle{handle:archive}).unwrap();
  files.prefer_original_language_assets(false);
  let override_handle=files.invoke(&open("Data/CG/Title/Boot/CAUTION01.IMG")).unwrap().value;
  assert_ne!(override_handle,u32::MAX);
  files.invoke(&Request::CloseHandle{handle:override_handle}).unwrap();
  drop(files);
  std::fs::remove_dir_all(root).unwrap();
 }
 use super::*;
 #[test]fn base_atlas_preference_keeps_other_loose_graphics_and_source_files(){
  let parent=std::env::temp_dir().canonicalize().unwrap();let root=parent.join(format!("rbo-base-atlas-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));let dir=root.join("Data/CG/StageSelect");std::fs::create_dir_all(&dir).unwrap();std::fs::write(dir.join("ST_SELECT.IMG"),b"own loose override").unwrap();std::fs::write(dir.join("Other.IMG"),b"own other graphic").unwrap();
  let mut files=ReadOnlyFiles::new(&root).unwrap();files.prefer_packed_resource("Data/CG/StageSelect/ST_SELECT.IMG").unwrap();let open=|path:&str|Request::OpenRead{path:path.into(),share:1,flags:128};
  let reply=files.invoke(&open(".\\DATA\\CG\\STAGESELECT\\st_select.img")).unwrap();assert_eq!((reply.value,reply.last_error),(u32::MAX,Some(2)));assert_eq!(files.open_count(),0);
  let h=files.invoke(&open("Data/CG/StageSelect/Other.IMG")).unwrap().value;assert_ne!(h,u32::MAX);files.invoke(&Request::CloseHandle{handle:h}).unwrap();assert_eq!(std::fs::read(dir.join("ST_SELECT.IMG")).unwrap(),b"own loose override");drop(files);
  let resolved=root.canonicalize().unwrap();assert_eq!(resolved.parent(),Some(parent.as_path()));assert!(resolved.file_name().unwrap().to_string_lossy().starts_with("rbo-base-atlas-"));std::fs::remove_dir_all(resolved).unwrap();
 }
 #[test]fn preference_hides_only_named_loose_resource_and_keeps_original_bytes(){
  let root=std::env::temp_dir().join(format!("rbo-packed-pref-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
  std::fs::create_dir_all(root.join("Data/Script")).unwrap();let stage=root.join("Data/Script/Stage01.fob");std::fs::write(&stage,b"synthetic expansion script").unwrap();std::fs::write(root.join("Data/Script/Other.fob"),b"other").unwrap();
  let mut files=ReadOnlyFiles::new(&root).unwrap();let open=|path:&str|Request::OpenRead{path:path.into(),share:1,flags:128};
  let h=files.invoke(&open("Data/Script/Stage01.fob")).unwrap().value;assert_ne!(h,u32::MAX);files.invoke(&Request::CloseHandle{handle:h}).unwrap();
  files.prefer_packed_resource("Data/Script/Stage01.fob").unwrap();let reply=files.invoke(&open(".\\data\\script\\STAGE01.FOB")).unwrap();assert_eq!(reply.value,u32::MAX);assert_eq!(reply.last_error,Some(2));assert_eq!(files.open_count(),0);
  assert_ne!(files.invoke(&open("Data/Script/Other.fob")).unwrap().value,u32::MAX);
  for name in ["../Data/Script/Stage01.fob","/Data/Script/Stage01.fob","C:/Data/Script/Stage01.fob"]{assert!(files.invoke(&open(name)).is_err());assert!(files.prefer_packed_resource(name).is_err());}
  let stage2=root.join("Data/Script/Stage02.fob");std::fs::write(&stage2,b"own incompatible Ex2 fixture").unwrap();
  files.prefer_packed_resource("Data/Script/Stage02.fob").unwrap();
  let r=files.invoke(&open(".\\\\Data\\\\Script\\\\STAGE02.FOB")).unwrap();assert_eq!((r.value,r.last_error),(u32::MAX,Some(2)));
  assert_eq!(std::fs::read(&stage2).unwrap(),b"own incompatible Ex2 fixture");
  assert_eq!(std::fs::read(stage).unwrap(),b"synthetic expansion script");drop(files);std::fs::remove_dir_all(root).unwrap();
 }
}

#[cfg(test)]mod base_stage_family_tests{
 use super::*;
 #[test]fn base_stage_policy_selects_only_nine_reviewed_scripts_and_preserves_source_bytes(){
  let parent=std::env::temp_dir().canonicalize().unwrap();let root=parent.join(format!("rbo-base-stage-policy-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
  std::fs::create_dir_all(root.join("Data/Script")).unwrap();
  for name in BASE_STAGE_SCRIPT_RESOURCES{std::fs::write(root.join(name),b"own Ex2 fixture").unwrap();}
  for name in ["Stage00.fob","Stage10.fob","Other.fob"]{std::fs::write(root.join("Data/Script").join(name),b"unselected").unwrap();}
  let mut files=ReadOnlyFiles::new(&root).unwrap();let open=|path:&str|Request::OpenRead{path:path.into(),share:1,flags:128};
  let h=files.invoke(&open("Data/Script/Stage03.fob")).unwrap().value;assert_ne!(h,u32::MAX);files.invoke(&Request::CloseHandle{handle:h}).unwrap();
  for name in BASE_STAGE_SCRIPT_RESOURCES{files.prefer_packed_resource(name).unwrap();}
  for (i,name)in BASE_STAGE_SCRIPT_RESOURCES.into_iter().enumerate(){
   assert_eq!(name,format!("Data/Script/Stage{:02}.fob",i+1));
   let r=files.invoke(&open(&name.to_uppercase())).unwrap();assert_eq!((r.value,r.last_error),(u32::MAX,Some(2)));
   assert_eq!(std::fs::read(root.join(name)).unwrap(),b"own Ex2 fixture");
  }
  for name in ["Stage00.fob","Stage10.fob","Other.fob"]{let h=files.invoke(&open(&format!("Data/Script/{name}"))).unwrap().value;assert_ne!(h,u32::MAX);files.invoke(&Request::CloseHandle{handle:h}).unwrap();}
  assert_eq!(files.open_count(),0);drop(files);
  let resolved=root.canonicalize().unwrap();assert_eq!(resolved.parent(),Some(parent.as_path()));assert!(resolved.file_name().unwrap().to_string_lossy().starts_with("rbo-base-stage-policy-"));std::fs::remove_dir_all(resolved).unwrap();
 }
}
