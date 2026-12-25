//! Local generated KeyConfig storage. Source installation is never a destination.
//! Source I/O is redirected only for explicitly supported local state files.
use rbo_runtime::Result;
use std::{
    io::Write,
    path::{Path, PathBuf},
};
pub struct LocalConfiguration {
    root: PathBuf,
    source: PathBuf,
}
impl LocalConfiguration {
    pub fn new(root: &Path, source: &Path) -> Result<Self> {
        let root = root.canonicalize().map_err(|e| e.to_string())?;
        let source = source.canonicalize().map_err(|e| e.to_string())?;
        if !root.is_dir() || !source.is_dir() || root.starts_with(&source) {
            return Err("Configuration destination must be outside source installation".into());
        }
        Ok(Self { root, source })
    }
    pub fn write_key_config(&self, bytes: &[u8]) -> Result<()> {
        // Source writer 0x4378E0 emits DWORD version0 + 3*108 bytes, no assets.
        if bytes.len() != 328 || bytes[..4] != [0, 0, 0, 0] {
            return Err("Unverified KeyConfig write size/version".into());
        }
        let current = self.root.canonicalize().map_err(|e| e.to_string())?;
        if current != self.root || current.starts_with(&self.source) {
            return Err("Configuration root changed".into());
        }
        let path = self.root.join("KeyConfig.cdt");
        // Unlink the local directory entry before create_new: never follow a
        // pre-existing symlink or write through a hardlink into the source copy.
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.to_string()),
        }
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| e.to_string())?;
        file.write_all(bytes).map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())
    }
    pub fn read_key_config(&self) -> Result<Option<Vec<u8>>> {
        self.read_local_file("KeyConfig.cdt")
    }
    fn read_local_file(&self, name: &str) -> Result<Option<Vec<u8>>> {
        if !matches!(name, "KeyConfig.cdt" | "SystemConfig.cnf") {
            return Err("Unsupported local configuration file".into());
        }
        let path = self.root.join(name);
        match std::fs::symlink_metadata(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.to_string()),
            Ok(metadata) => {
                if !metadata.is_file() || metadata.file_type().is_symlink() {
                    return Err("Configuration file is not a regular local file".into());
                }
            }
        }
        let canonical = path.canonicalize().map_err(|e| e.to_string())?;
        if canonical.parent() != Some(self.root.as_path()) {
            return Err("Configuration file escapes local root".into());
        }
        if std::fs::metadata(&canonical)
            .map_err(|e| e.to_string())?
            .len()
            > 4096
        {
            return Err("Local configuration file exceeds bounded size".into());
        }
        let bytes = std::fs::read(canonical).map_err(|e| e.to_string())?;
        Ok(Some(bytes))
    }
}
// Adapter owns only local config handles. Original file services stay read-only.
pub(crate) struct ConfigHost {
    store: LocalConfiguration,
    ranking: super::ranking::RankingFiles,
    characters:super::character_saves::Characters,
    replays:super::replay_saves::Replays,
    reader: rbo_runtime::files::ReadOnlyFiles,
    writers: std::collections::BTreeMap<u32, Vec<u8>>,
    next: u32,
}
impl ConfigHost {
    pub(crate) fn new(root: &Path, source: &Path) -> Result<Self> {
        Ok(Self {
            store: LocalConfiguration::new(root, source)?,
            ranking: super::ranking::RankingFiles::new(root, source)?,
            characters:super::character_saves::Characters::new(root,source)?,
            replays:super::replay_saves::Replays::new(root,source)?,
            reader: rbo_runtime::files::ReadOnlyFiles::with_handle_base(root, 0xf3000001)?,
            writers: Default::default(),
            next: 0xf2000001,
        })
    }
    pub(crate) fn persist_online_character(&self, preferred: u8, previous: Option<[u8;32]>, bytes: &[u8]) -> Result<Option<u8>> {
        self.characters.persist_online(preferred, previous, bytes)
    }
    pub(crate) fn flush_open(&self) -> Result<()> {
        self.ranking.flush_open()
    }
    pub(crate) fn invoke(
        &mut self,
        request: &rbo_runtime::Request,
    ) -> Result<Option<rbo_runtime::services::Reply>> {
        use rbo_runtime::{services::Reply, Host, Request};
        if let Some(reply)=self.replays.invoke(request)?{return Ok(Some(reply));}
        if let Some(reply)=self.characters.invoke(request)? {return Ok(Some(reply));}
        if let Some(reply) = self.ranking.invoke(request)? {
            return Ok(Some(reply));
        }
        let failure = || Reply {
            value: 0,
            last_error: Some(6),
            writes: vec![],
        };
        match request {
            Request::OpenKeyConfigWrite => {
                if self.writers.len() >= 8 {
                    return Err("Local configuration handle cap".into());
                }
                let handle = self.next;
                self.next = self
                    .next
                    .checked_add(1)
                    .ok_or("Configuration identities exhausted")?;
                self.writers.insert(handle, vec![]);
                Ok(Some(Reply::value(handle)))
            }
            Request::WriteFile {
                handle,
                bytes,
                written,
            } => {
                let Some(buffer) = self.writers.get_mut(handle) else {
                    return Ok(Some(failure()));
                };
                if buffer.len() + bytes.len() > 328 {
                    return Err("Configuration write exceeds source format".into());
                }
                buffer.extend_from_slice(bytes);
                Ok(Some(Reply::with_bytes(
                    1,
                    *written,
                    (bytes.len() as u32).to_le_bytes().to_vec(),
                )))
            }
            Request::OpenRead { path, share, flags }
                if path.eq_ignore_ascii_case(".\\Data\\SaveData\\KeyConfig.cdt") =>
            {
                if self.store.read_key_config()?.is_none() {
                    return Ok(None);
                }
                Ok(Some(self.reader.invoke(&Request::OpenRead {
                    path: "KeyConfig.cdt".into(),
                    share: *share,
                    flags: *flags,
                })?))
            }
            Request::OpenRead { path, share, flags }
                if path.eq_ignore_ascii_case(".\\Data\\SaveData\\SystemConfig.cnf") =>
            {
                if self.store.read_local_file("SystemConfig.cnf")?.is_none() {
                    return Ok(None);
                }
                Ok(Some(self.reader.invoke(&Request::OpenRead {
                    path: "SystemConfig.cnf".into(),
                    share: *share,
                    flags: *flags,
                })?))
            }
            Request::CloseHandle { handle } if self.writers.contains_key(handle) => {
                let bytes = self.writers.remove(handle).unwrap();
                self.store.write_key_config(&bytes)?;
                Ok(Some(Reply::value(1)))
            }
            Request::CloseHandle { handle }
            | Request::ReadFile { handle, .. }
            | Request::FileSize { handle, .. }
            | Request::SeekFile { handle, .. }
                if *handle >= 0xf3000001 && *handle < 0xf4000000 =>
            {
                Ok(Some(self.reader.invoke(request)?))
            }
            _ => Ok(None),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn generated_config_cannot_target_source_and_replaces_local_links() {
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../out/f3-init/config-store-{id}"));
        let source = base.join("source");
        let build = base.join("build");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::create_dir(&build).unwrap();
        let original = source.join("KeyConfig.cdt");
        std::fs::write(&original, b"own original fixture").unwrap();
        assert!(LocalConfiguration::new(&source, &source).is_err());
        let config = LocalConfiguration::new(&build, &source).unwrap();
        assert!(config.read_key_config().unwrap().is_none());
        assert!(config
            .read_local_file("SystemConfig.cnf")
            .unwrap()
            .is_none());
        assert!(config.read_local_file("../SystemConfig.cnf").is_err());
        let system = build.join("SystemConfig.cnf");
        std::fs::write(&system, vec![0; 4097]).unwrap();
        assert!(config.read_local_file("SystemConfig.cnf").is_err());
        let mut system_bytes = vec![0; 76];
        system_bytes[0] = 2;
        std::fs::write(&system, &system_bytes).unwrap();
        assert_eq!(
            config.read_local_file("SystemConfig.cnf").unwrap().unwrap(),
            system_bytes
        );
        std::fs::hard_link(&original, build.join("KeyConfig.cdt")).unwrap();
        let mut bytes = vec![0; 328];
        bytes[4] = 123;
        config.write_key_config(&bytes).unwrap();
        assert_eq!(config.read_key_config().unwrap().unwrap(), bytes);
        assert_eq!(std::fs::read(&original).unwrap(), b"own original fixture");
        assert!(config.write_key_config(&bytes[..327]).is_err());
        use rbo_runtime::Request;
        let mut adapter = ConfigHost::new(&build, &source).unwrap();
        let system_handle = adapter
            .invoke(&Request::OpenRead {
                path: ".\\Data\\SaveData\\SystemConfig.cnf".into(),
                share: 1,
                flags: 128,
            })
            .unwrap()
            .unwrap()
            .value;
        let system_reply = adapter
            .invoke(&Request::ReadFile {
                handle: system_handle,
                destination: 0x200,
                count: 76,
                read_count: 0x300,
            })
            .unwrap()
            .unwrap();
        assert_eq!(system_reply.writes[0].bytes, system_bytes);
        adapter
            .invoke(&Request::CloseHandle {
                handle: system_handle,
            })
            .unwrap();
        let handle = adapter
            .invoke(&Request::OpenKeyConfigWrite)
            .unwrap()
            .unwrap()
            .value;
        adapter
            .invoke(&Request::WriteFile {
                handle,
                bytes: bytes[..4].to_vec(),
                written: 0x100,
            })
            .unwrap();
        adapter
            .invoke(&Request::WriteFile {
                handle,
                bytes: bytes[4..].to_vec(),
                written: 0x100,
            })
            .unwrap();
        assert_eq!(
            adapter
                .invoke(&Request::CloseHandle { handle })
                .unwrap()
                .unwrap()
                .value,
            1
        );
        let read = adapter
            .invoke(&Request::OpenRead {
                path: ".\\Data\\SaveData\\KeyConfig.cdt".into(),
                share: 1,
                flags: 128,
            })
            .unwrap()
            .unwrap()
            .value;
        let reply = adapter
            .invoke(&Request::ReadFile {
                handle: read,
                destination: 0x200,
                count: 328,
                read_count: 0x300,
            })
            .unwrap()
            .unwrap();
        assert_eq!(reply.writes[0].bytes, bytes);
        adapter
            .invoke(&Request::CloseHandle { handle: read })
            .unwrap();
        drop(adapter);
        assert_eq!(std::fs::read(&original).unwrap(), b"own original fixture");
        std::fs::remove_file(build.join("KeyConfig.cdt")).unwrap();
        std::fs::remove_file(system).unwrap();
        std::fs::remove_file(original).unwrap();
        std::fs::remove_dir(build).unwrap();
        std::fs::remove_dir(source).unwrap();
        std::fs::remove_dir(base).unwrap();
    }
}
