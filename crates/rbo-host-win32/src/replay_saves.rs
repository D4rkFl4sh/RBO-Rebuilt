//! Opaque replay/gallery saves in the independent test configuration root.
use rbo_runtime::{
    services::{Reply, Write},
    Request, Result,
};
use std::os::windows::io::AsRawHandle;
use std::{
    collections::BTreeMap,
    io::Write as _,
    path::{Path, PathBuf},
};
const FIRST: u32 = 0xf7000001;
const END: u32 = 0xf8000000;
const LIMIT: usize = 2 * 1024 * 1024;
use rbo_runtime::replay_saves::{is_area_record_path, AREA_RECORD_NAME};

const AREA_RECORD_SIZE: usize = 0xd9c;

fn valid_area_records(bytes: &[u8]) -> bool {
    bytes.len() == AREA_RECORD_SIZE && bytes.starts_with(&1u32.to_le_bytes())
}

fn local_name(path: &str) -> Option<String> {
    if is_area_record_path(path.as_bytes()) {
        return Some(AREA_RECORD_NAME.into());
    }
    rbo_runtime::replay_saves::name(path).or_else(|| rbo_runtime::gallery_saves::name(path))
}
struct File {
    name: String,
    bytes: Vec<u8>,
    position: usize,
    writable: bool,
}
pub(crate) struct Replays {
    root: PathBuf,
    source: PathBuf,
    open: BTreeMap<u32, File>,
    next: u32,
}
impl Replays {
    pub(crate) fn new(root: &Path, source: &Path) -> Result<Self> {
        let root = root.canonicalize().map_err(|e| e.to_string())?;
        let source = source.canonicalize().map_err(|e| e.to_string())?;
        if !root.is_dir() || !source.is_dir() || root.starts_with(&source) {
            return Err("Replay saves must be outside original installation".into());
        }
        Ok(Self {
            root,
            source,
            open: BTreeMap::new(),
            next: FIRST,
        })
    }
    fn path(&self, name: &str) -> Result<PathBuf> {
        if local_name(&format!(".\\Data\\SaveData\\{name}")).as_deref()!=Some(name)
            || self.root.canonicalize().map_err(|e| e.to_string())? != self.root
            || self.root.starts_with(&self.source)
        {
            return Err("Invalid isolated replay save root/slot".into());
        }
        let p = self.root.join(name);
        if let Ok(m) = std::fs::symlink_metadata(&p) {
            if !m.is_file() || m.file_type().is_symlink() {
                return Err("Replay save is not a regular local file".into());
            }
            let file=std::fs::File::open(&p).map_err(|e|e.to_string())?;
            let mut info:windows_sys::Win32::Storage::FileSystem::BY_HANDLE_FILE_INFORMATION=unsafe{std::mem::zeroed()};
            if unsafe{windows_sys::Win32::Storage::FileSystem::GetFileInformationByHandle(file.as_raw_handle(),&mut info)}==0||info.nNumberOfLinks!=1{return Err("Replay local file must not share hard links".into());}

        }
        Ok(p)
    }
    fn commit(&self, file: &File) -> Result<()> {
        let path = self.path(&file.name)?;
        let temporary = self
            .root
            .join(format!(".replay-{}-{}.tmp", std::process::id(), file.name));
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
    pub(crate) fn invoke(&mut self, r: &Request) -> Result<Option<Reply>> {
        let write_name = match r {
            Request::OpenReplayWrite { name }
                if rbo_runtime::replay_saves::name(&format!(".\\Data\\SaveData\\{name}")).as_ref() == Some(name) => Some(name.as_str()),
            Request::OpenGalleryWrite { name }
                if rbo_runtime::gallery_saves::name(&format!(".\\Data\\SaveData\\{name}")).as_ref() == Some(name) => Some(name.as_str()),
            Request::OpenReplayWrite { .. } | Request::OpenGalleryWrite { .. } =>
                return Err("Invalid local save family/name".into()),
            Request::OpenAreaRecordWrite => Some(AREA_RECORD_NAME),
            _ => None,
        };
        if let Some(name) = write_name {
            if let Err(error) = self.path(name) {
                if name != AREA_RECORD_NAME {
                    return Err(error);
                }
                eprintln!("RBO_BEST_TIMES operation=save status=error reason={error:?}");
                return Ok(Some(Reply::failure(u32::MAX, 5)));
            }
            if self.open.len() >= 8 || self.open.values().any(|f| f.name == *name) {
                return Ok(Some(Reply::failure(u32::MAX, 32)));
            }
            let h = self.next;
            self.next = self
                .next
                .checked_add(1)
                .filter(|h| *h < END)
                .ok_or("Replay handle range exhausted")?;
            self.open.insert(
                h,
                File {
                    name: name.into(),
                    bytes: vec![],
                    position: 0,
                    writable: true,
                },
            );
            return Ok(Some(Reply::value(h)));
        }
        // Prefer committed local saves; otherwise the normal read-only source resolver runs.
        if let Request::OpenRead { path, share, flags } = r {
            if let Some(name) = local_name(path) {
                if name == AREA_RECORD_NAME {
                    if (*share, *flags) != (1, 0x80) {
                        return Ok(Some(Reply::failure(u32::MAX, 87)));
                    }
                    if self.open.len() >= 8 {
                        return Ok(Some(Reply::failure(u32::MAX, 4)));
                    }
                    let data = self.path(&name).and_then(|path| {
                        let mut input = match std::fs::File::open(path) {
                            Ok(file) => file,
                            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                            Err(error) => return Err(error.to_string()),
                        };
                        let mut bytes = Vec::new();
                        use std::io::Read;
                        (&mut input).take((AREA_RECORD_SIZE + 1) as u64)
                            .read_to_end(&mut bytes).map_err(|error| error.to_string())?;
                        if !valid_area_records(&bytes) {
                            return Err("Invalid Best Times format".into());
                        }
                        Ok(Some(bytes))
                    });
                    match data {
                        Ok(Some(bytes)) => {
                            let handle = self.next;
                            self.next = handle.checked_add(1).filter(|h| *h < END)
                                .ok_or("Local save handles exhausted")?;
                            self.open.insert(handle, File {
                                name, bytes, position: 0, writable: false,
                            });
                            eprintln!("RBO_BEST_TIMES operation=load status=ok bytes={AREA_RECORD_SIZE}");
                            return Ok(Some(Reply::value(handle)));
                        }
                        Ok(None) => {
                            eprintln!("RBO_BEST_TIMES operation=load status=missing");
                            return Ok(Some(Reply::failure(u32::MAX, 2)));
                        }
                        Err(error) => {
                            eprintln!("RBO_BEST_TIMES operation=load status=error reason={error:?}");
                            return Ok(Some(Reply::failure(u32::MAX, 13)));
                        }
                    }
                }
                let p = self.path(&name)?;
                if !p.exists() {
                    return Ok(None);
                }
                if share & !7 != 0 || flags & !0x08000080 != 0 {
                    return Err("Unreviewed replay read flags/sharing".into());
                }
                if self.open.len() >= 8 {
                    return Ok(Some(Reply::failure(u32::MAX, 4)));
                }
                if std::fs::metadata(&p).map_err(|e|e.to_string())?.len()>LIMIT as u64{return Err("Replay save exceeds size cap".into());}
                let bytes = std::fs::read(p).map_err(|e| e.to_string())?;
                if bytes.len() > LIMIT {
                    return Err("Replay save exceeds size cap".into());
                }
                let h = self.next;
                self.next = self
                    .next
                    .checked_add(1)
                    .filter(|h| *h < END)
                    .ok_or("Replay handles exhausted")?;
                self.open.insert(
                    h,
                    File {
                        name:name.clone(),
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
                if file.name == AREA_RECORD_NAME
                    && bytes.len() > AREA_RECORD_SIZE.saturating_sub(file.position)
                {
                    return Ok(Some(Reply::failure(0, 87)));
                }
                let end = file
                    .position
                    .checked_add(bytes.len())
                    .filter(|n| *n <= LIMIT)
                    .ok_or("Replay save size cap exceeded")?;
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
                if f.writable && f.name == AREA_RECORD_NAME {
                    let result = if valid_area_records(&f.bytes) {
                        self.commit(f)
                    } else {
                        Err("Incomplete or incompatible Best Times file".into())
                    };
                    self.open.remove(&h);
                    return Ok(Some(match result {
                        Ok(()) => {
                            eprintln!("RBO_BEST_TIMES operation=save status=ok bytes={AREA_RECORD_SIZE}");
                            Reply::value(1)
                        }
                        Err(error) => {
                            eprintln!("RBO_BEST_TIMES operation=save status=error reason={error:?}");
                            Reply::failure(0, 5)
                        }
                    }));
                }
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

#[cfg(test)]mod tests{
 use super::*;
 struct Fixture{base:PathBuf,root:PathBuf,source:PathBuf}
 impl Fixture{fn new()->Self{let parent=Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/test-data");std::fs::create_dir_all(&parent).unwrap();let base=parent.join(format!("replay-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));let root=base.join("local");let source=base.join("source");std::fs::create_dir_all(&root).unwrap();std::fs::create_dir(&source).unwrap();Self{base,root,source}}}
 impl Drop for Fixture{fn drop(&mut self){let p=self.base.canonicalize().unwrap();let parent=Path::new(env!("CARGO_MANIFEST_DIR")).join("../../out/test-data").canonicalize().unwrap();assert_eq!(p.parent(),Some(parent.as_path()));assert!(p.file_name().unwrap().to_string_lossy().starts_with("replay-"));std::fs::remove_dir_all(p).unwrap();}}
 fn call(c:&mut Replays,r:Request)->Reply{c.invoke(&r).unwrap().unwrap()}
 #[test]fn gallery_commit_roundtrip_is_local_and_rejects_wrong_save_families(){
  let f=Fixture::new();std::fs::write(f.source.join("GameCG00_02.cg"),b"source").unwrap();let mut c=Replays::new(&f.root,&f.source).unwrap();let bytes=vec![0x5a;138240];
  let h=call(&mut c,Request::OpenGalleryWrite{name:"GameCG00_02.cg".into()}).value;call(&mut c,Request::WriteFile{handle:h,bytes:bytes.clone(),written:0x1234});call(&mut c,Request::CloseHandle{handle:h});assert_eq!(std::fs::read(f.root.join("GameCG00_02.cg")).unwrap(),bytes);assert_eq!(std::fs::read(f.source.join("GameCG00_02.cg")).unwrap(),b"source");
  let h=call(&mut c,Request::OpenRead{path:".\\Data\\SaveData\\GameCG00_02.cg".into(),share:2,flags:0x10000080&!0x10000000}).value;assert_eq!(call(&mut c,Request::FileSize{handle:h,high:0}).value,138240);call(&mut c,Request::CloseHandle{handle:h});assert!(c.invoke(&Request::OpenGalleryWrite{name:"Replay.rep".into()}).is_err());assert!(c.invoke(&Request::OpenReplayWrite{name:"GameCG00_02.cg".into()}).is_err());
 }
 #[test]
 fn area_records_survive_reopen_and_reject_partial_writes() {
     let fixture = Fixture::new();
     let mut saves = Replays::new(&fixture.root, &fixture.source).unwrap();
     let read = Request::OpenRead {
         path: r".\Data\SaveData\AreaRecordTime.sav".into(),
         share: 1,
         flags: 0x80,
     };
     assert_eq!(call(&mut saves, read.clone()).value, u32::MAX);

     let mut data = vec![0xff; AREA_RECORD_SIZE];
     data[..4].copy_from_slice(&1u32.to_le_bytes());
     for time in [3000u32, 2400] {
         data[4..8].copy_from_slice(&time.to_le_bytes());
         let handle = call(&mut saves, Request::OpenAreaRecordWrite).value;
         for bytes in [&data[..4], &data[4..]] {
             assert_eq!(call(&mut saves, Request::WriteFile {
                 handle, bytes: bytes.to_vec(), written: 0x100,
             }).value, 1);
         }
         assert_eq!(call(&mut saves, Request::CloseHandle { handle }).value, 1);
     }
     let handle = call(&mut saves, Request::OpenAreaRecordWrite).value;
     call(&mut saves, Request::WriteFile {
         handle, bytes: 1u32.to_le_bytes().to_vec(), written: 0x100,
     });
     assert_eq!(call(&mut saves, Request::CloseHandle { handle }).value, 0);
     drop(saves);

     let mut saves = Replays::new(&fixture.root, &fixture.source).unwrap();
     let handle = call(&mut saves, read).value;
     assert_eq!(call(&mut saves, Request::FileSize { handle, high: 0 }).value, AREA_RECORD_SIZE as u32);
     let reply = call(&mut saves, Request::ReadFile {
         handle, destination: 0x200, count: AREA_RECORD_SIZE as u32, read_count: 0x100,
     });
     assert_eq!(reply.writes[1].bytes, data);
     assert!(!fixture.source.join(AREA_RECORD_NAME).exists());
 }
 #[test]
 fn ranking_top_export_roundtrip_preserves_source_and_main_table() {
     let f = Fixture::new();
     let mut c = Replays::new(&f.root, &f.source).unwrap();
     std::fs::write(f.root.join("TARanking.sav"), b"table").unwrap();
     for (name, size) in [("TARankingTop.sav", 1_300_388), ("TARankingTop.sim", 1_228_820)] {
         std::fs::write(f.source.join(name), b"source").unwrap();
         let h = call(&mut c, Request::OpenReplayWrite { name: name.into() }).value;
         call(&mut c, Request::WriteFile { handle: h, bytes: vec![7; size], written: 0x100 });
         assert!(!f.root.join(name).exists());
         call(&mut c, Request::CloseHandle { handle: h });
         let h = call(&mut c, Request::OpenRead {
             path: format!(".\\Data\\SaveData\\{name}"), share: 1, flags: 0x80,
         }).value;
         assert_eq!(call(&mut c, Request::FileSize { handle: h, high: 0 }).value as usize, size);
         call(&mut c, Request::CloseHandle { handle: h });
         assert_eq!(std::fs::read(f.source.join(name)).unwrap(), b"source");
     }
     assert_eq!(std::fs::read(f.root.join("TARanking.sav")).unwrap(), b"table");
 }
 #[test]fn scratch_replay_roundtrip_is_atomic_isolated_and_seekable(){
  let f=Fixture::new();std::fs::write(f.source.join("Replay.rep"),b"source unchanged").unwrap();assert!(Replays::new(&f.source,&f.source).is_err());let mut c=Replays::new(&f.root,&f.source).unwrap();
  let h=call(&mut c,Request::OpenReplayWrite{name:"Replay.rep".into()}).value;assert!(!f.root.join("Replay.rep").exists());
  let bytes:Vec<u8>=(0..1_300_388).map(|i|(i*17)as u8).collect();let reply=call(&mut c,Request::WriteFile{handle:h,bytes:bytes.clone(),written:0x1234});assert_eq!(reply.value,1);assert_eq!(reply.writes[0].bytes,(bytes.len()as u32).to_le_bytes());assert_eq!(call(&mut c,Request::CloseHandle{handle:h}).value,1);assert_eq!(std::fs::read(f.root.join("Replay.rep")).unwrap(),bytes);assert_eq!(std::fs::read(f.source.join("Replay.rep")).unwrap(),b"source unchanged");
  let h=call(&mut c,Request::OpenRead{path:".\\Data\\SaveData\\Replay.rep".into(),share:1,flags:0x80}).value;
  assert_eq!(call(&mut c,Request::FileSize{handle:h,high:0}).value,bytes.len()as u32);assert_eq!(call(&mut c,Request::SeekFile{handle:h,distance:-4,method:2,high:0}).value,bytes.len()as u32-4);let reply=call(&mut c,Request::ReadFile{handle:h,destination:0x2222,count:8,read_count:0x3333});assert_eq!(reply.writes[0].bytes,4u32.to_le_bytes());assert_eq!(reply.writes[1].bytes,&bytes[bytes.len()-4..]);assert_eq!(call(&mut c,Request::CloseHandle{handle:h}).value,1);
  // Replacing a previous committed local file is required on a second stage.
  let h=call(&mut c,Request::OpenReplayWrite{name:"Replay.rep".into()}).value;call(&mut c,Request::WriteFile{handle:h,bytes:vec![7;16],written:0x1234});call(&mut c,Request::CloseHandle{handle:h});assert_eq!(std::fs::read(f.root.join("Replay.rep")).unwrap(),vec![7;16]);
 }
 #[test]fn replay_names_limits_duplicate_handles_and_links_fail_without_touching_source(){
  let f=Fixture::new();let mut c=Replays::new(&f.root,&f.source).unwrap();assert!(c.invoke(&Request::OpenReplayWrite{name:"../Replay.rep".into()}).is_err());let h=call(&mut c,Request::OpenReplayWrite{name:"Replay00.sim".into()}).value;assert_eq!(call(&mut c,Request::OpenReplayWrite{name:"Replay00.sim".into()}).value,u32::MAX);
  assert!(c.invoke(&Request::WriteFile{handle:h,bytes:vec![0;LIMIT+1],written:0x1000}).is_err());assert_eq!(call(&mut c,Request::FileSize{handle:h,high:0}).value,0);assert_eq!(call(&mut c,Request::SeekFile{handle:h,distance:LIMIT as i64+1,method:0,high:0}).value,u32::MAX);call(&mut c,Request::CloseHandle{handle:h});
  std::fs::write(f.source.join("Replay.rep"),b"source").unwrap();std::fs::hard_link(f.source.join("Replay.rep"),f.root.join("Replay.rep")).unwrap();assert!(c.invoke(&Request::OpenReplayWrite{name:"Replay.rep".into()}).is_err());assert!(c.invoke(&Request::OpenRead{path:".\\Data\\SaveData\\Replay.rep".into(),share:1,flags:0x80}).is_err());assert_eq!(std::fs::read(f.source.join("Replay.rep")).unwrap(),b"source");
 }
}
