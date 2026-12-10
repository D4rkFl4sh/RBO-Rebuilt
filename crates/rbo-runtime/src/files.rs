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


pub struct ReadOnlyFiles {
    root: PathBuf,
    packed_only: std::collections::BTreeSet<String>,
    files: BTreeMap<u32, ResourceFile>,
    next: u32,
    // Immutable original asset namespaces only; never cache save-file absence.
    missing_assets:BTreeMap<String,u32>,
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
        Ok(Self {
            root,
            packed_only: Default::default(),
            files: BTreeMap::new(),
            next: base,
            missing_assets:BTreeMap::new(),
        })
    }
    fn relative_key(relative:&str)->Result<String>{
        if relative.starts_with(['\\','/'])||relative.contains([':', '\0']){return Err("Absolute/invalid source path forbidden".into());}
        let mut parts=Vec::new();for part in relative.split(['\\','/']){match part{""|"."=>{},".."=>return Err("Parent traversal forbidden".into()),part=>parts.push(part.to_ascii_lowercase())}}
        Ok(parts.join("/"))
    }
    /// Explicit resource selection: report only this loose file as absent so
    /// the unchanged source resolver searches its registered original archives.
    /// Does not manufacture content, alter archives or relax any file access.
    pub fn prefer_packed_resource(&mut self,relative:&str)->Result<()>{
        self.packed_only.insert(Self::relative_key(relative)?);Ok(())
    }
    fn resolve(&self, relative: &str) -> std::result::Result<PathBuf, ResolveError> {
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
        if !canonical.is_file() {
            return Err(ResolveError::NotFile);
        }
        Ok(canonical)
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
                if let Some(error)=self.missing_assets.get(&key){return Ok(Reply::failure(u32::MAX,*error));}
                if !self.packed_only.is_empty()&&self.packed_only.contains(&Self::relative_key(path)?){
                    eprintln!("RBO_RESOURCE packed preference: {path}");
                    return Ok(Reply::failure(u32::MAX,2));
                }
                let path = match self.resolve(path) {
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
                match options.open(path) {
                    Ok(file) => {
                        let token = self.next;
                        self.next = self
                            .next
                            .checked_add(1)
                            .ok_or("File handle table exhausted")?;
                        self.files.insert(token, ResourceFile::new(file));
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
                let mut bytes = vec![0; *count as usize];
                match file.read(&mut bytes) {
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
            Request::CloseHandle { handle } => Ok(if self.files.remove(handle).is_some() {
                Reply::value(1)
            } else {
                Reply::failure(0, 6)
            }),
            Request::GetLastError { value } => Ok(Reply::value(*value)),
            _ => Err("ReadOnlyFiles received non-file service".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
