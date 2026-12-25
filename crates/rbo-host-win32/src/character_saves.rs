//! Opaque character saves in the independent manual-test configuration root.
use rbo_runtime::{
    services::{Reply, Write},
    Request, Result,
};
use std::{
    collections::BTreeMap,
    io::Write as _,
    path::{Path, PathBuf},
};
const FIRST: u32 = 0xf6000001;
const END: u32 = 0xf7000000;
const LIMIT: usize = 1024 * 1024;
struct File {
    slot: u8,
    bytes: Vec<u8>,
    position: usize,
    writable: bool,
}
pub(crate) struct Characters {
    root: PathBuf,
    source: PathBuf,
    open: BTreeMap<u32, File>,
    next: u32,
}
impl Characters {
    pub(crate) fn new(root: &Path, source: &Path) -> Result<Self> {
        let root = root.canonicalize().map_err(|e| e.to_string())?;
        let source = source.canonicalize().map_err(|e| e.to_string())?;
        if !root.is_dir() || !source.is_dir() || root.starts_with(&source) {
            return Err("Character saves must be outside original installation".into());
        }
        Ok(Self {
            root,
            source,
            open: BTreeMap::new(),
            next: FIRST,
        })
    }
    fn path(&self, slot: u8) -> Result<PathBuf> {
        if !(1..=99).contains(&slot)
            || self.root.canonicalize().map_err(|e| e.to_string())? != self.root
            || self.root.starts_with(&self.source)
        {
            return Err("Invalid isolated character save root/slot".into());
        }
        let p = self.root.join(format!("chr_data{slot:02}.sav"));
        if let Ok(m) = std::fs::symlink_metadata(&p) {
            if !m.is_file() || m.file_type().is_symlink() {
                return Err("Character save is not a regular local file".into());
            }
        }
        Ok(p)
    }
    fn independent(path:&Path)->Result<()> {
            use std::os::windows::io::AsRawHandle;
            let file=std::fs::File::open(path).map_err(|e|e.to_string())?;
            let mut info:windows_sys::Win32::Storage::FileSystem::BY_HANDLE_FILE_INFORMATION=unsafe{std::mem::zeroed()};
            if unsafe{windows_sys::Win32::Storage::FileSystem::GetFileInformationByHandle(file.as_raw_handle(),&mut info)}==0||info.nNumberOfLinks!=1||info.dwFileAttributes&0x400!=0{return Err("Character file must be independent and unlinked".into());}
        Ok(())
    }
    fn commit(&self, file: &File) -> Result<()> {
        let _lock = self.profile_lock()?;
        self.commit_unlocked(file)
    }
    fn profile_lock(&self) -> Result<std::fs::File> {
        use std::os::windows::fs::OpenOptionsExt;
        if self.root.canonicalize().map_err(|e|e.to_string())? != self.root || self.root.starts_with(&self.source) { return Err("Invalid local character profile root".into()); }
        let path = self.root.join(".character-write.lock");
        if let Ok(metadata) = std::fs::symlink_metadata(&path) {
            if !metadata.is_file() || metadata.file_type().is_symlink() { return Err("Invalid character profile lock".into()); }
        }
        for _ in 0..20 {
            match std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).share_mode(0).open(&path) {
                Ok(lock) => return Ok(lock),
                Err(error) if error.raw_os_error() == Some(32) => std::thread::sleep(std::time::Duration::from_millis(5)),
                Err(error) => return Err(error.to_string()),
            }
        }
        Err("Character profile is busy in another instance".into())
    }
    fn commit_unlocked(&self, file: &File) -> Result<()> {
        let path = self.path(file.slot)?;
        let temporary = self
            .root
            .join(format!(".chr-{}-{}.tmp", std::process::id(), file.slot));
        let mut out = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(|e| e.to_string())?;
        let result = (|| {
            out.write_all(&file.bytes).map_err(|e| e.to_string())?;
            out.sync_all().map_err(|e| e.to_string())?;
            drop(out);
            std::fs::rename(&temporary, &path).map_err(|e| e.to_string())
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(&temporary);
        }
        result
    }
    fn current_record(&self, slot: u8) -> Result<Option<Vec<u8>>> {
        let local = self.path(slot)?;
        let path = if local.exists() { local }
            else if self.root.join(format!(".chr-deleted{slot:02}.flag")).exists() { return Ok(None); }
            else { self.source.join("Data").join("SaveData").join(format!("chr_data{slot:02}.sav")) };
        let metadata = match std::fs::metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.to_string()),
        };
        if !metadata.is_file() || metadata.len() > LIMIT as u64 { return Err("Invalid existing character file".into()); }
        Ok(Some(std::fs::read(path).map_err(|error| error.to_string())?))
    }

    /// Persist a confirmed owner update into the normal Single Player profile.
    /// Concurrent edits and unimported occupied slots are never overwritten.
    /// If the requested slot conflicts, fork into an available local slot.
    pub(crate) fn persist_online(&self, preferred: u8, previous: Option<[u8;32]>, bytes: &[u8]) -> Result<Option<u8>> {
        use rbo_runtime::online::character::record_digest;
        if !(1..=15).contains(&preferred) { return Err("Invalid online local save slot".into()); }
        let updated = record_digest(bytes)?;
        let result = (|| -> Result<Option<u8>> {
            let _lock = self.profile_lock()?;
            let current = self.current_record(preferred)?;
            let digest = current.as_ref().and_then(|record| record_digest(record).ok());
            if digest == Some(updated) { return Ok(Some(preferred)); }
            let slot = if (current.is_none() && previous.is_none()) || (previous.is_some() && digest == previous) {
                Some(preferred)
            } else {
                let mut empty = None;
                for candidate in 1..=15 {
                    if self.current_record(candidate)?.is_none() { empty = Some(candidate); break; }
                }
                empty
            };
            if let Some(slot) = slot {
                self.commit_unlocked(&File {slot, bytes:bytes.to_vec(),position:bytes.len(),writable:true})?;
            }
            Ok(slot)
        })();
        match result {
            Ok(Some(slot)) => return Ok(Some(slot)),
            Err(error) => rbo_diagnostics::line(format_args!("RBO_ONLINE profile_write_conflict slot={preferred} error={error}")),
            Ok(None) => (),
        }
        // Full or unavailable profile: preserve a complete confirmed record
        // in an independent recovery file outside the numbered namespace.
        if self.root.canonicalize().map_err(|e|e.to_string())? != self.root || self.root.starts_with(&self.source) { return Err("Invalid local recovery root".into()); }
        let hex = updated.iter().map(|byte| format!("{byte:02x}")).collect::<String>();
        let recovery = self.root.join(format!("online-recovery-{preferred:02}-{hex}.sav"));
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&recovery) {
            Ok(mut file) => {
                let result = file.write_all(bytes).and_then(|_| file.sync_all());
                drop(file);
                if let Err(error) = result { let _ = std::fs::remove_file(&recovery); return Err(error.to_string()); }
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                if record_digest(&std::fs::read(&recovery).map_err(|e|e.to_string())?)? != updated { return Err("Online recovery file differs".into()); }
            }
            Err(error) => return Err(error.to_string()),
        }
        Ok(None)
    }

    pub(crate) fn invoke(&mut self, r: &Request) -> Result<Option<Reply>> {
        if let Request::SetCharacterAttributes{slot,attributes}=*r {
            if attributes!=0x80{return Err("Unsupported character attributes".into());}
            let path=self.path(slot)?;
            if !path.exists(){return Ok(Some(Reply::failure(0,2)));}
            Self::independent(&path)?;
            use std::os::windows::ffi::OsStrExt;
            let name:Vec<u16>=path.as_os_str().encode_wide().chain(Some(0)).collect();
            let value=unsafe{windows_sys::Win32::Storage::FileSystem::SetFileAttributesW(name.as_ptr(),attributes)};
            let reply=if value==0{Reply::failure(0,unsafe{windows_sys::Win32::Foundation::GetLastError()})}else{Reply::value(1)};
            return Ok(Some(reply));
        }
        if let Request::DeleteCharacter{slot}=*r {
            let _lock = self.profile_lock()?;
            let path=self.path(slot)?;
            if !path.exists(){return Ok(Some(Reply::failure(0,2)));}
            Self::independent(&path)?;
            if self.open.values().any(|f|f.slot==slot){return Ok(Some(Reply::failure(0,32)));}
            // A durable tombstone prevents fallback to the protected original or
            // an old session. No other character, original or profile is removed.
            let marker=self.root.join(format!(".chr-deleted{slot:02}.flag"));
            if marker.exists(){let m=std::fs::symlink_metadata(&marker).map_err(|e|e.to_string())?;if !m.is_file()||m.file_type().is_symlink()||std::fs::read(&marker).map_err(|e|e.to_string())?!=b"1"{return Err("Invalid deletion marker".into());}}
            else {let mut out=std::fs::OpenOptions::new().write(true).create_new(true).open(&marker).map_err(|e|e.to_string())?;out.write_all(b"1").map_err(|e|e.to_string())?;out.sync_all().map_err(|e|e.to_string())?;}
            let reply=match std::fs::remove_file(path){Ok(())=>Reply::value(1),Err(e)=>Reply::failure(0,e.raw_os_error().unwrap_or(5)as u32)};
            return Ok(Some(reply));
        }
        if let Request::OpenCharacterWrite { slot } = *r {
            self.path(slot)?;
            if self.open.len() >= 8 || self.open.values().any(|f| f.slot == slot) {
                return Ok(Some(Reply::failure(u32::MAX, 32)));
            }
            let h = self.next;
            self.next = self
                .next
                .checked_add(1)
                .filter(|h| *h < END)
                .ok_or("Character handle range exhausted")?;
            self.open.insert(
                h,
                File {
                    slot,
                    bytes: vec![],
                    position: 0,
                    writable: true,
                },
            );
            return Ok(Some(Reply::value(h)));
        }
        // Prefer committed local saves; otherwise the normal read-only source resolver runs.
        if let Request::OpenRead { path, share, flags } = r {
            if let Some(slot) = rbo_runtime::character_saves::slot(path) {
                let p = self.path(slot)?;
                if !p.exists() {
                    if self.root.join(format!(".chr-deleted{slot:02}.flag")).exists(){return Ok(Some(Reply::failure(u32::MAX,2)));}
                    return Ok(None);
                }
                if share & !7 != 0 || flags & !0x08000080 != 0 {
                    return Err("Unreviewed character read flags/sharing".into());
                }
                if self.open.len() >= 8 {
                    return Ok(Some(Reply::failure(u32::MAX, 4)));
                }
                let bytes = std::fs::read(p).map_err(|e| e.to_string())?;
                if bytes.len() > LIMIT {
                    return Err("Character save exceeds size cap".into());
                }
                let h = self.next;
                self.next = self
                    .next
                    .checked_add(1)
                    .filter(|h| *h < END)
                    .ok_or("Character handles exhausted")?;
                self.open.insert(
                    h,
                    File {
                        slot,
                        bytes,
                        position: 0,
                        writable: false,
                    },
                );
                return Ok(Some(Reply::value(h)));
            }
        }
        let h = match r {
            Request::WriteFile { handle, .. }
            | Request::ReadFile { handle, .. }
            | Request::CloseHandle { handle }
            | Request::FileSize { handle, .. }
            | Request::SeekFile { handle, .. } => *handle,
            _ => return Ok(None),
        };
        if !(FIRST..END).contains(&h) {
            return Ok(None);
        }
        let Some(file) = self.open.get_mut(&h) else {
            return Ok(Some(Reply::failure(
                if matches!(r, Request::FileSize { .. } | Request::SeekFile { .. }) {
                    u32::MAX
                } else {
                    0
                },
                6,
            )));
        };
        let reply = match r {
            Request::WriteFile { bytes, written, .. } => {
                if !file.writable {
                    return Ok(Some(Reply::failure(0, 5)));
                }
                let end = file
                    .position
                    .checked_add(bytes.len())
                    .filter(|n| *n <= LIMIT)
                    .ok_or("Character save size cap exceeded")?;
                if !bytes.is_empty() {
                    file.bytes.resize(file.bytes.len().max(end), 0);
                    file.bytes[file.position..end].copy_from_slice(bytes);
                    file.position = end;
                }
                Reply::with_bytes(1, *written, (bytes.len() as u32).to_le_bytes().to_vec())
            }
            Request::ReadFile {
                destination,
                count,
                read_count,
                ..
            } => {
                if file.writable {
                    return Ok(Some(Reply::failure(0, 5)));
                }
                let n = (*count as usize).min(file.bytes.len().saturating_sub(file.position));
                let mut reply =
                    Reply::with_bytes(1, *read_count, (n as u32).to_le_bytes().to_vec());
                if n > 0 {
                    reply.writes.push(Write {
                        address: *destination,
                        bytes: file.bytes[file.position..file.position + n].to_vec(),
                    });
                }
                file.position += n;
                reply
            }
            Request::FileSize { high, .. } => {
                let mut reply = Reply::value(file.bytes.len() as u32);
                if *high != 0 {
                    reply.writes.push(Write {
                        address: *high,
                        bytes: 0u32.to_le_bytes().to_vec(),
                    });
                }
                reply
            }
            Request::SeekFile {
                distance,
                method,
                high,
                ..
            } => {
                let base = match method {
                    0 => 0,
                    1 => file.position as i64,
                    2 => file.bytes.len() as i64,
                    _ => return Ok(Some(Reply::failure(u32::MAX, 87))),
                };
                let Some(p) = base
                    .checked_add(*distance)
                    .filter(|p| *p >= 0 && *p <= LIMIT as i64)
                else {
                    return Ok(Some(Reply::failure(u32::MAX, 131)));
                };
                file.position = p as usize;
                let mut reply = Reply::value(p as u32);
                if *high != 0 {
                    reply.writes.push(Write {
                        address: *high,
                        bytes: 0u32.to_le_bytes().to_vec(),
                    });
                }
                reply
            }
            Request::CloseHandle { .. } => {
                let f = self.open.get(&h).unwrap();
                if f.writable {
                    self.commit(f)?;
                }
                self.open.remove(&h);
                Reply::value(1)
            }
            _ => unreachable!(),
        };
        Ok(Some(reply))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    struct Fixture {
        base: PathBuf,
        root: PathBuf,
        source: PathBuf,
    }
    impl Fixture {
        fn new() -> Self {
            let base = std::env::temp_dir().join(format!(
                "rbo-character-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            let root = base.join("local");
            let source = base.join("source");
            std::fs::create_dir_all(&root).unwrap();
            std::fs::create_dir(&source).unwrap();
            Self { base, root, source }
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let p = self.base.canonicalize().unwrap();
            assert_eq!(
                p.parent(),
                Some(std::env::temp_dir().canonicalize().unwrap().as_path())
            );
            assert!(p
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("rbo-character-"));
            std::fs::remove_dir_all(p).unwrap();
        }
    }
    fn call(c: &mut Characters, r: Request) -> Reply {
        c.invoke(&r).unwrap().unwrap()
    }
    fn encoded_character(id: u32) -> Vec<u8> {
        let mut seed=19u32;
        let next=|seed:&mut u32| {let step=|value:u32|0x3fdu32.wrapping_sub(value.wrapping_mul(0x1521e397))&0x7fffffff;
            let first=step(*seed);*seed=step(first);((first>>15)&0xffff)|(*seed&0x7fff0000)};
        let mut sum=0u32;let mut file=0x100001u32.to_le_bytes().to_vec();
        for word in 0..358 {let value=if word==0{id}else{word};sum=sum.wrapping_add(value);file.extend_from_slice(&(value^next(&mut seed)).to_le_bytes());}
        file.extend_from_slice(&19u32.to_le_bytes());file.extend_from_slice(&(sum^next(&mut seed)).to_le_bytes());file
    }

    #[test]
    fn confirmed_online_progress_uses_offline_slots_and_preserves_conflicts() {
        use rbo_runtime::online::character::record_digest;
        let f=Fixture::new();let initial=encoded_character(1);let update=encoded_character(2);let later=encoded_character(3);
        let original_dir=f.source.join("Data/SaveData");std::fs::create_dir_all(&original_dir).unwrap();
        std::fs::write(original_dir.join("chr_data01.sav"),&initial).unwrap();
        let c=Characters::new(&f.root,&f.source).unwrap();
        assert_eq!(c.persist_online(1,Some(record_digest(&initial).unwrap()),&update).unwrap(),Some(1));
        assert_eq!(std::fs::read(f.root.join("chr_data01.sav")).unwrap(),update);
        assert_eq!(std::fs::read(original_dir.join("chr_data01.sav")).unwrap(),initial);
        // A different session still expecting the original forks to slot two.
        assert_eq!(c.persist_online(1,Some(record_digest(&initial).unwrap()),&later).unwrap(),Some(2));
        assert_eq!(std::fs::read(f.root.join("chr_data01.sav")).unwrap(),update);
        assert_eq!(std::fs::read(f.root.join("chr_data02.sav")).unwrap(),later);
        let mut single=Characters::new(&f.root,&f.source).unwrap();
        let h=call(&mut single,Request::OpenRead{path:r".\Data\SaveData\chr_data02.sav".into(),share:1,flags:0x80}).value;
        let read=call(&mut single,Request::ReadFile{handle:h,destination:100,count:1444,read_count:200});
        assert_eq!(read.writes[1].bytes,later);
        for slot in 3..=15 {std::fs::write(f.root.join(format!("chr_data{slot:02}.sav")),&initial).unwrap();}
        let recovery=encoded_character(4);
        assert_eq!(c.persist_online(1,None,&recovery).unwrap(),None);
        let recovery_path=std::fs::read_dir(&f.root).unwrap().filter_map(|entry|entry.ok()).map(|entry|entry.path()).find(|path|path.file_name().unwrap().to_string_lossy().starts_with("online-recovery-")).unwrap();
        assert_eq!(std::fs::read(recovery_path).unwrap(),recovery);
    }

    #[test]
    fn deletion_keeps_original_and_prevents_original_read_fallback() {
        let f=Fixture::new();
        std::fs::write(f.source.join("chr_data01.sav"),b"original").unwrap();
        std::fs::write(f.root.join("chr_data01.sav"),b"local").unwrap();
        let mut c=Characters::new(&f.root,&f.source).unwrap();
        assert_eq!(call(&mut c,Request::SetCharacterAttributes{slot:1,attributes:0x80}).value,1);
        assert_eq!(call(&mut c,Request::DeleteCharacter{slot:1}).value,1);
        assert!(!f.root.join("chr_data01.sav").exists());
        assert_eq!(std::fs::read(f.source.join("chr_data01.sav")).unwrap(),b"original");
        assert_eq!(std::fs::read(f.root.join(".chr-deleted01.flag")).unwrap(),b"1");
        let reply=call(&mut c,Request::OpenRead{path:".\\Data\\SaveData\\chr_data01.sav".into(),share:2,flags:0x80});
        assert_eq!(reply.value,u32::MAX);assert_eq!(reply.last_error,Some(2));
        assert_eq!(call(&mut c,Request::DeleteCharacter{slot:1}).value,0);
    }
    #[test]
    fn attributes_and_deletion_reject_hardlinked_originals() {
        let f=Fixture::new();let original=f.source.join("chr_data03.sav");
        std::fs::write(&original,b"original").unwrap();std::fs::hard_link(&original,f.root.join("chr_data03.sav")).unwrap();
        let mut c=Characters::new(&f.root,&f.source).unwrap();
        assert!(c.invoke(&Request::SetCharacterAttributes{slot:3,attributes:0x80}).is_err());
        assert!(c.invoke(&Request::DeleteCharacter{slot:3}).is_err());
        assert_eq!(std::fs::read(original).unwrap(),b"original");
    }
    #[test]
    fn character_chunks_seek_and_close_roundtrip_preserves_original() {
        let f = Fixture::new();
        std::fs::write(f.source.join("chr_data01.sav"), b"original").unwrap();
        let mut c = Characters::new(&f.root, &f.source).unwrap();
        let h = call(&mut c, Request::OpenCharacterWrite { slot: 1 }).value;
        for b in [b"abc".to_vec(), b"def".to_vec()] {
            call(
                &mut c,
                Request::WriteFile {
                    handle: h,
                    bytes: b,
                    written: 1,
                },
            );
        }
        call(
            &mut c,
            Request::SeekFile {
                handle: h,
                distance: 1,
                method: 0,
                high: 0,
            },
        );
        call(
            &mut c,
            Request::WriteFile {
                handle: h,
                bytes: b"Z".to_vec(),
                written: 1,
            },
        );
        call(&mut c, Request::CloseHandle { handle: h });
        assert_eq!(
            std::fs::read(f.root.join("chr_data01.sav")).unwrap(),
            b"aZcdef"
        );
        assert_eq!(
            std::fs::read(f.source.join("chr_data01.sav")).unwrap(),
            b"original"
        );
    }
    #[test]
    fn character_readonly_eof_and_write_cap_keep_committed_bytes() {
        let f = Fixture::new();
        let mut c = Characters::new(&f.root, &f.source).unwrap();
        let h = call(&mut c, Request::OpenCharacterWrite { slot: 2 }).value;
        call(
            &mut c,
            Request::WriteFile {
                handle: h,
                bytes: b"saved".to_vec(),
                written: 1,
            },
        );
        assert!(c
            .invoke(&Request::WriteFile {
                handle: h,
                bytes: vec![0; LIMIT],
                written: 1
            })
            .is_err());
        call(&mut c, Request::CloseHandle { handle: h });
        let h = call(
            &mut c,
            Request::OpenRead {
                path: ".\\Data\\SaveData\\chr_data02.sav".into(),
                share: 1,
                flags: 0x80,
            },
        )
        .value;
        let r = call(
            &mut c,
            Request::ReadFile {
                handle: h,
                destination: 2,
                count: 100,
                read_count: 3,
            },
        );
        assert_eq!(r.writes[1].bytes, b"saved");
        let r = call(
            &mut c,
            Request::ReadFile {
                handle: h,
                destination: 2,
                count: 100,
                read_count: 3,
            },
        );
        assert_eq!(r.writes[0].bytes, 0u32.to_le_bytes());
        assert_eq!(
            call(
                &mut c,
                Request::WriteFile {
                    handle: h,
                    bytes: vec![1],
                    written: 1
                }
            )
            .last_error,
            Some(5)
        );
        call(&mut c, Request::CloseHandle { handle: h });
        assert_eq!(
            std::fs::read(f.root.join("chr_data02.sav")).unwrap(),
            b"saved"
        );
    }
    #[test]
    fn character_replacement_breaks_links_and_rejects_protected_roots() {
        let f = Fixture::new();
        assert!(Characters::new(&f.source, &f.source).is_err());
        std::fs::write(f.source.join("chr_data01.sav"), b"original").unwrap();
        std::fs::hard_link(
            f.source.join("chr_data01.sav"),
            f.root.join("chr_data01.sav"),
        )
        .unwrap();
        let mut c = Characters::new(&f.root, &f.source).unwrap();
        assert!(c.invoke(&Request::OpenCharacterWrite { slot: 0 }).is_err());
        let h = call(&mut c, Request::OpenCharacterWrite { slot: 1 }).value;
        assert_eq!(
            call(&mut c, Request::OpenCharacterWrite { slot: 1 }).last_error,
            Some(32)
        );
        call(
            &mut c,
            Request::WriteFile {
                handle: h,
                bytes: b"new".to_vec(),
                written: 1,
            },
        );
        call(&mut c, Request::CloseHandle { handle: h });
        assert_eq!(
            std::fs::read(f.source.join("chr_data01.sav")).unwrap(),
            b"original"
        );
        assert_eq!(
            std::fs::read(f.root.join("chr_data01.sav")).unwrap(),
            b"new"
        );
    }
}
