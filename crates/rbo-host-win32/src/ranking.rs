//! Local TARanking.sav only. Buffer writes and replace the local entry on close;
//! never open the source installation for writing or follow a local link to it.
use rbo_runtime::{services::Reply, Request, Result};
use std::{
    collections::BTreeMap,
    io::{Read, Seek, SeekFrom, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

const LIMIT: usize = 160 * 1024 * 1024;
const FIRST: u32 = 0xf4000001;
// 00430E70 reads only the version and the 0xAE0-byte index on a valid save.
// Hold the same file open without sharing writes. Materialize the complete
// buffer only on the first edit so partial writes preserve all other records.
struct OpenFile {
    backing: Option<(std::fs::File, usize)>,
    dirty: bool,
    bytes: Vec<u8>,
    position: usize,
}
impl OpenFile {
    fn len(&self) -> usize {
        self.backing.as_ref().map_or(self.bytes.len(), |(_, len)| *len)
    }

    fn read_at(&mut self, offset: usize, length: usize) -> Result<Vec<u8>> {
        if let Some((stream, _)) = &mut self.backing {
            let mut data = vec![0; length];
            stream.seek(SeekFrom::Start(offset as u64))
                .and_then(|_| stream.read_exact(&mut data))
                .map_err(|e| e.to_string())?;
            Ok(data)
        } else {
            Ok(self.bytes[offset..offset + length].to_vec())
        }
    }
}
pub(crate) struct RankingFiles {
    root: PathBuf,
    source: PathBuf,
    open: BTreeMap<u32, OpenFile>,
    next: u32,
}
impl RankingFiles {
    pub(crate) fn new(root: &Path, source: &Path) -> Result<Self> {
        let root = root.canonicalize().map_err(|e| e.to_string())?;
        let source = source.canonicalize().map_err(|e| e.to_string())?;
        if root.starts_with(&source) || !root.is_dir() || !source.is_dir() {
            return Err("Ranking root must be outside source".into());
        }
        Ok(Self {
            root,
            source,
            open: BTreeMap::new(),
            next: FIRST,
        })
    }
    fn path(&self) -> Result<PathBuf> {
        let current = self.root.canonicalize().map_err(|e| e.to_string())?;
        if current != self.root || current.starts_with(&self.source) {
            return Err("Ranking root changed".into());
        }
        Ok(current.join("TARanking.sav"))
    }
    fn commit(&self, bytes: &[u8]) -> Result<()> {
        let path = self.path()?;
        // Keep the previous ranking until all records are safely on disk.
        let pending = path.with_extension(format!("sav.{}.tmp", std::process::id()));
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&pending)
            .map_err(|e| e.to_string())?;
        let result = file.write_all(bytes).and_then(|_| file.sync_all());
        drop(file);
        if let Err(error) = result.and_then(|_| std::fs::rename(&pending, &path)) {
            let _ = std::fs::remove_file(&pending);
            return Err(error.to_string());
        }
        Ok(())
    }
    /// Bounded probe shutdown emulates process-owned file closure without invoking game teardown.
    pub(crate) fn flush_open(&self) -> Result<()> {
        for file in self.open.values() {
            if file.dirty {
                self.commit(&file.bytes)?;
            }
        }
        Ok(())
    }
    pub(crate) fn invoke(&mut self, request: &Request) -> Result<Option<Reply>> {
        if let Request::OpenLocalRanking { truncate } = request {
            if !self.open.is_empty() {
                return Ok(Some(Reply::failure(u32::MAX, 32)));
            }
            let path = self.path()?;
            let existed = match std::fs::symlink_metadata(&path) {
                Ok(m) => {
                    if !m.is_file() || m.file_type().is_symlink() || m.len() > LIMIT as u64 {
                        return Err("Invalid or oversized local ranking file".into());
                    }
                    true
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
                Err(e) => return Err(e.to_string()),
            };
            let backing = if existed && !truncate {
                let stream = std::fs::OpenOptions::new().read(true)
                    .share_mode(1) // FILE_SHARE_READ
                    .open(path).map_err(|e| e.to_string())?;
                let size = stream.metadata().map_err(|e| e.to_string())?.len();
                if size > LIMIT as u64 {
                    return Err("Ranking file exceeds limit".into());
                }
                Some((stream, size as usize))
            } else {
                None
            };
            let handle = self.next;
            self.next = self
                .next
                .checked_add(1)
                .filter(|v| *v < 0xf5000000)
                .ok_or("Ranking handles exhausted")?;
            self.open.insert(
                handle,
                OpenFile {
                    backing,
                    bytes: Vec::new(),
                    position: 0,
                    dirty: !existed || *truncate,
                },
            );
            let mut reply = Reply::value(handle);
            reply.last_error = Some(if existed { 183 } else { 0 });
            return Ok(Some(reply));
        }
        let handle = match request {
            Request::ReadFile { handle, .. }
            | Request::WriteFile { handle, .. }
            | Request::SeekFile { handle, .. }
            | Request::FileSize { handle, .. }
            | Request::CloseHandle { handle } => *handle,
            _ => return Ok(None),
        };
        if !(FIRST..0xf5000000).contains(&handle) {
            return Ok(None);
        }
        let Some(file) = self.open.get_mut(&handle) else {
            return Ok(Some(Reply::failure(
                if matches!(request, Request::SeekFile { .. } | Request::FileSize { .. }) {
                    u32::MAX
                } else {
                    0
                },
                6,
            )));
        };
        let reply = match request {
            Request::WriteFile { bytes, written, .. } => {
                let end = file
                    .position
                    .checked_add(bytes.len())
                    .filter(|n| *n <= LIMIT)
                    .ok_or("Ranking write cap exceeded")?;
                if !bytes.is_empty() {
                    if file.backing.is_some() {
                        file.bytes = file.read_at(0, file.len())?;
                        file.backing = None;
                    }
                    if end > file.bytes.len() {
                        file.dirty = true;
                        file.bytes.resize(end, 0);
                    }
                    if file.bytes[file.position..end] != bytes[..] {
                        file.dirty = true;
                        file.bytes[file.position..end].copy_from_slice(bytes);
                    }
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
                let length = (*count as usize).min(file.len().saturating_sub(file.position));
                let mut reply =
                    Reply::with_bytes(1, *read_count, (length as u32).to_le_bytes().to_vec());
                if length != 0 {
                    reply.writes.push(rbo_runtime::services::Write {
                        address: *destination,
                        bytes: file.read_at(file.position, length)?,
                    });
                }
                file.position += length;
                reply
            }
            Request::FileSize { high, .. } => {
                let mut reply = Reply::value(file.len() as u32);
                if *high != 0 {
                    reply.writes.push(rbo_runtime::services::Write {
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
                    2 => file.len() as i64,
                    _ => return Ok(Some(Reply::failure(u32::MAX, 87))),
                };
                let Some(position) = base.checked_add(*distance) else {
                    return Ok(Some(Reply::failure(u32::MAX, 87)));
                };
                if position < 0 {
                    return Ok(Some(Reply::failure(u32::MAX, 131)));
                }
                if position > LIMIT as i64 {
                    return Err("Ranking seek cap exceeded".into());
                }
                file.position = position as usize;
                let mut reply = Reply::value(position as u32);
                if *high != 0 {
                    reply.writes.push(rbo_runtime::services::Write {
                        address: *high,
                        bytes: 0u32.to_le_bytes().to_vec(),
                    });
                }
                reply
            }
            Request::CloseHandle { .. } => {
                let file = self.open.remove(&handle).unwrap();
                if file.dirty {
                    self.commit(&file.bytes)?;
                }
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
    use std::io::{Read, Seek, SeekFrom};
    fn fixture() -> (PathBuf, PathBuf) {
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../out/f3-init/ranking-test-{id}"));
        let source = root.join("source");
        let local = root.join("local");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::create_dir_all(&local).unwrap();
        (source, local)
    }
    fn call(store: &mut RankingFiles, request: Request) -> Reply {
        store.invoke(&request).unwrap().unwrap()
    }
    #[test]
    fn ranking_index_is_lazy_and_first_edit_preserves_the_tail() {
        let (source, local) = fixture();
        let path = local.join("TARanking.sav");
        let mut expected = vec![0x51; 8192];
        std::fs::write(&path, &expected).unwrap();
        let mut store = RankingFiles::new(&local, &source).unwrap();
        let handle = call(&mut store, Request::OpenLocalRanking { truncate: false }).value;
        for count in [4, 0xae0] {
            let reply = call(&mut store, Request::ReadFile {
                handle, destination: 0x200, count, read_count: 0x100,
            });
            assert_eq!(reply.writes[1].bytes, vec![0x51; count as usize]);
        }
        assert!(store.open[&handle].bytes.is_empty());
        assert_eq!(store.open[&handle].position, 2788);
        call(&mut store, Request::WriteFile { handle, bytes: vec![7], written: 0x100 });
        expected[2788] = 7;
        call(&mut store, Request::CloseHandle { handle });
        assert_eq!(std::fs::read(path).unwrap(), expected);
    }

    #[test]
    fn unchanged_ranking_skips_commit_and_failed_replace_keeps_previous_data() {
        let (source, local) = fixture();
        let path = local.join("TARanking.sav");
        std::fs::write(&path, b"original").unwrap();
        let mut store = RankingFiles::new(&local, &source).unwrap();
        let pending = path.with_extension(format!("sav.{}.tmp", std::process::id()));
        std::fs::write(&pending, b"occupied").unwrap();
        let handle = call(&mut store, Request::OpenLocalRanking { truncate: false }).value;
        store.flush_open().unwrap();
        call(&mut store, Request::CloseHandle { handle });
        assert!(store.commit(b"replacement").is_err());
        assert_eq!(std::fs::read(path).unwrap(), b"original");
        assert_eq!(std::fs::read(pending).unwrap(), b"occupied");
    }

    #[test]
    fn buffered_sparse_io_matches_native_file_and_preserves_source_hardlink() {
        let (source, local) = fixture();
        let original = source.join("TARanking.sav");
        std::fs::write(&original, b"own source fixture").unwrap();
        std::fs::hard_link(&original, local.join("TARanking.sav")).unwrap();
        assert!(RankingFiles::new(&source, &source).is_err());
        let mut store = RankingFiles::new(&local, &source).unwrap();
        let handle = call(&mut store, Request::OpenLocalRanking { truncate: true }).value;
        let mut native = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(local.join("native.ref"))
            .unwrap();
        for bytes in [vec![1, 2, 3, 4], vec![5, 6]] {
            call(
                &mut store,
                Request::WriteFile {
                    handle,
                    bytes: bytes.clone(),
                    written: 0x100,
                },
            );
            native.write_all(&bytes).unwrap();
            assert_eq!(
                call(&mut store, Request::FileSize { handle, high: 0 }).value as u64,
                native.metadata().unwrap().len()
            );
            call(
                &mut store,
                Request::SeekFile {
                    handle,
                    distance: 3,
                    high: 0,
                    method: 2,
                },
            );
            native.seek(SeekFrom::End(3)).unwrap();
            let length = call(&mut store, Request::FileSize { handle, high: 0 }).value;
            call(
                &mut store,
                Request::WriteFile {
                    handle,
                    bytes: vec![],
                    written: 0x100,
                },
            );
            assert_eq!(
                call(&mut store, Request::FileSize { handle, high: 0 }).value,
                length
            );
        }
        call(
            &mut store,
            Request::SeekFile {
                handle,
                distance: 0,
                high: 0,
                method: 0,
            },
        );
        native.rewind().unwrap();
        let mut expected = vec![];
        native.read_to_end(&mut expected).unwrap();
        let reply = call(
            &mut store,
            Request::ReadFile {
                handle,
                destination: 0x200,
                count: 100,
                read_count: 0x100,
            },
        );
        assert_eq!(reply.writes[1].bytes, expected);
        assert_eq!(std::fs::read(&original).unwrap(), b"own source fixture");
        call(&mut store, Request::CloseHandle { handle });
        assert_eq!(
            std::fs::read(local.join("TARanking.sav")).unwrap(),
            expected
        );
        assert_eq!(std::fs::read(&original).unwrap(), b"own source fixture");
        let reply = call(&mut store, Request::OpenLocalRanking { truncate: false });
        assert_eq!(reply.last_error, Some(183));
        assert_eq!(
            call(
                &mut store,
                Request::FileSize {
                    handle: reply.value,
                    high: 0
                }
            )
            .value,
            expected.len() as u32
        );
    }
    #[test]
    fn sharing_invalid_handles_and_bounded_seek_have_no_external_writes() {
        let (source, local) = fixture();
        let mut store = RankingFiles::new(&local, &source).unwrap();
        let opened = call(&mut store, Request::OpenLocalRanking { truncate: false });
        assert_eq!(opened.last_error, Some(0));
        assert_eq!(
            call(&mut store, Request::OpenLocalRanking { truncate: false }).last_error,
            Some(32)
        );
        let handle = opened.value;
        assert_eq!(
            call(
                &mut store,
                Request::SeekFile {
                    handle,
                    distance: -1,
                    high: 0,
                    method: 0
                }
            )
            .last_error,
            Some(131)
        );
        assert!(store
            .invoke(&Request::SeekFile {
                handle,
                distance: LIMIT as i64 + 1,
                high: 0,
                method: 0
            })
            .is_err());
        call(&mut store, Request::CloseHandle { handle });
        assert_eq!(
            call(&mut store, Request::CloseHandle { handle }).last_error,
            Some(6)
        );
        assert!(!source.join("TARanking.sav").exists());
        assert!(std::fs::read(local.join("TARanking.sav"))
            .unwrap()
            .is_empty());
    }
}
