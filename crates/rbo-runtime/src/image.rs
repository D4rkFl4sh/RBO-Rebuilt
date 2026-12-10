//! Group: local build image. Only authenticated files within the artifact directory.
use crate::{Memory, Permission, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Component, Path, PathBuf};

/// A packaged runtime keeps its authenticated image beside its executable.
/// The marker also prevents silently falling back to the development tree if
/// someone moves an incomplete package. Image hash validation remains mandatory.
pub fn artifact_directory(executable: &Path, development: &Path) -> Result<PathBuf> {
    let adjacent=executable.parent().ok_or("Runtime executable has no directory")?;
    if adjacent.join("portable-runtime.json").is_file()
        || adjacent.join("image/image-manifest.json").is_file() {
        Ok(adjacent.to_path_buf())
    } else {
        Ok(development.to_path_buf())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Segment {
    pub base: u32,
    pub size: u32,
    pub permission: Permission,
    pub name: String,
    pub file: String,
    pub sha256: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Import {
    pub stub: u32,
    pub slot: u32,
    pub library: String,
    pub name: Option<String>,
    pub ordinal: Option<u16>,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct ImageManifest {
    pub schema_version: u32,
    pub source_sha256: String,
    pub image_base: u32,
    pub image_size: u32,
    pub segments: Vec<Segment>,
    pub imports: Vec<Import>,
    #[serde(default)]
    pub icons: Vec<crate::resources::IconResource>,
}

pub fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn load_image(directory: &Path) -> Result<(Memory, ImageManifest)> {
    let root = directory.canonicalize().map_err(|e| e.to_string())?;
    let raw = std::fs::read(root.join("image-manifest.json")).map_err(|e| e.to_string())?;
    let manifest: ImageManifest = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
    if manifest.schema_version != 1 || manifest.image_size > 64 * 1024 * 1024 {
        return Err("Unsupported image manifest".into());
    }
    let mut memory = Memory::default();
    for segment in &manifest.segments {
        let relative = Path::new(&segment.file);
        if relative
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
        {
            return Err("Unsafe segment path".into());
        }
        let path = root
            .join(relative)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if !path.starts_with(&root) {
            return Err("Segment symlink escapes build directory".into());
        }
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        if digest(&bytes) != segment.sha256 {
            return Err(format!("Image chunk changed: {}", segment.file));
        }
        if segment.base < manifest.image_base
            || u64::from(segment.base) + u64::from(segment.size)
                > u64::from(manifest.image_base) + u64::from(manifest.image_size)
        {
            return Err("Segment outside image range".into());
        }
        memory.map(
            segment.base,
            segment.size,
            segment.permission,
            &segment.name,
            &bytes,
        )?;
    }
    Ok((memory, manifest))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn relocated_artifacts_use_adjacent_image_and_never_hide_missing_portable_files() {
        let root=std::env::temp_dir().join(format!("rbo-portable-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let development=root.join("development");let portable=root.join("USB con espacios 日本語");
        std::fs::create_dir_all(portable.join("image")).unwrap();
        let exe=portable.join("rbo-bounded-init.exe");
        assert_eq!(artifact_directory(&exe,&development).unwrap(),development);
        std::fs::write(portable.join("image/image-manifest.json"),b"{}").unwrap();
        assert_eq!(artifact_directory(&exe,&development).unwrap(),portable);
        std::fs::remove_file(portable.join("image/image-manifest.json")).unwrap();
        std::fs::write(portable.join("portable-runtime.json"),b"{}").unwrap();
        assert_eq!(artifact_directory(&exe,&development).unwrap(),portable);
        assert!(load_image(&artifact_directory(&exe,&development).unwrap().join("image")).is_err());
        std::fs::remove_file(portable.join("portable-runtime.json")).unwrap();std::fs::remove_dir(portable.join("image")).unwrap();std::fs::remove_dir(&portable).unwrap();std::fs::remove_dir(root).unwrap();
    }
    #[test]
    fn tampered_chunks_paths_and_out_of_image_segments_fail_visibly() {
        let root = std::env::temp_dir().join(format!("rbo-image-contract-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let mut manifest = ImageManifest {
            schema_version: 1,
            source_sha256: "synthetic".into(),
            image_base: 0x400000,
            image_size: 4096,
            imports: vec![],
            icons: vec![],
            segments: vec![Segment {
                base: 0x400000,
                size: 4096,
                permission: Permission::ReadOnly,
                name: "synthetic".into(),
                file: "chunk.bin".into(),
                sha256: digest(&[1, 2, 3, 4]),
            }],
        };
        let save = |m: &ImageManifest| {
            std::fs::write(
                root.join("image-manifest.json"),
                serde_json::to_vec(m).unwrap(),
            )
            .unwrap()
        };
        std::fs::write(root.join("chunk.bin"), [1, 2, 3, 4]).unwrap();
        save(&manifest);
        let (memory, _) = load_image(&root).unwrap();
        assert_eq!(memory.read32(0x400000).unwrap(), 0x04030201);
        assert_eq!(memory.read32(0x400004).unwrap(), 0);
        std::fs::write(root.join("chunk.bin"), [4, 3, 2, 1]).unwrap();
        assert!(load_image(&root)
            .unwrap_err()
            .contains("Image chunk changed"));
        manifest.segments[0].file = "../escape.bin".into();
        save(&manifest);
        assert!(load_image(&root)
            .unwrap_err()
            .contains("Unsafe segment path"));
        manifest.segments[0].file = "chunk.bin".into();
        manifest.segments[0].sha256 = digest(&[4, 3, 2, 1]);
        manifest.segments[0].base = 0x401000;
        save(&manifest);
        assert!(load_image(&root)
            .unwrap_err()
            .contains("outside image range"));
        for name in ["chunk.bin", "image-manifest.json"] {
            std::fs::remove_file(root.join(name)).unwrap();
        }
        std::fs::remove_dir(root).unwrap();
    }
}
