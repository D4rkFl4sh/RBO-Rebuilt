//! Group: authenticated source resources, never executable input at runtime.
use crate::{
    image::{digest, ImageManifest},
    Memory, Result,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IconResource {
    pub id: u16,
    pub language: u16,
    pub group_address: u32,
    pub group_size: u32,
    pub group_sha256: String,
    pub image_id: u16,
    pub image_address: u32,
    pub image_size: u32,
    pub image_sha256: String,
}
#[derive(Debug, Clone)]
pub struct SourceIcon {
    pub id: u16,
    pub language: u16,
    pub width: u32,
    pub height: u32,
    bytes: Vec<u8>,
}
impl SourceIcon {
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}
impl IconResource {
    /// Bounded to the identified single-image DIB icon. Unknown formats fail.
    pub fn authenticate(&self, group: &[u8], image: &[u8]) -> Result<SourceIcon> {
        if group.len() != self.group_size as usize
            || image.len() != self.image_size as usize
            || digest(group) != self.group_sha256
            || digest(image) != self.image_sha256
        {
            return Err("Source icon resource hash/size mismatch".into());
        }
        if group.len() != 20 || group[..6] != [0, 0, 1, 0, 1, 0] || image.len() < 40 {
            return Err("Source icon requires a single-image group and DIB header".into());
        }
        let u16_at = |offset| u16::from_le_bytes([group[offset], group[offset + 1]]);
        let declared = u32::from_le_bytes(group[14..18].try_into().unwrap());
        let width = if group[6] == 0 {
            256
        } else {
            u32::from(group[6])
        };
        let height = if group[7] == 0 {
            256
        } else {
            u32::from(group[7])
        };
        let dib = |offset| u32::from_le_bytes(image[offset..offset + 4].try_into().unwrap());
        if u16_at(18) != self.image_id
            || declared != self.image_size
            || group[9] != 0
            || u16_at(10) != 1
            || u16_at(12) != 8
            || dib(0) != 40
            || dib(4) != width
            || dib(8) != height * 2
            || image[12..16] != [1, 0, 8, 0]
            || dib(16) != 0
        {
            return Err("Source icon group/DIB fields outside verified 8-bit contract".into());
        }
        let palette = dib(32);
        if palette != 0 && palette != 256 {
            return Err("Unsupported source icon palette".into());
        }
        let xor_stride = (width + 3) & !3;
        let mask_stride = ((width + 31) / 32) * 4;
        let expected = 40 + 256 * 4 + (xor_stride + mask_stride) * height;
        if image.len() != expected as usize {
            return Err("Truncated or oversized source icon bitmap".into());
        }
        Ok(SourceIcon {
            id: self.id,
            language: self.language,
            width,
            height,
            bytes: image.to_vec(),
        })
    }
}
pub fn load_source_icons(memory: &Memory, manifest: &ImageManifest) -> Result<Vec<SourceIcon>> {
    let mut seen = std::collections::BTreeSet::new();
    manifest
        .icons
        .iter()
        .map(|icon| {
            if !seen.insert(icon.id) {
                return Err("Ambiguous source icon language/group selection".into());
            }
            if icon.group_size > 4096 || icon.image_size > 1024 * 1024 {
                return Err("Source icon exceeds bounded size".into());
            }
            icon.authenticate(
                memory.read(icon.group_address, icon.group_size as usize)?,
                memory.read(icon.image_address, icon.image_size as usize)?,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (IconResource, Vec<u8>, Vec<u8>) {
        let mut group = vec![0; 20];
        group[..6].copy_from_slice(&[0, 0, 1, 0, 1, 0]);
        group[6] = 32;
        group[7] = 32;
        group[10] = 1;
        group[12] = 8;
        group[18] = 1;
        let mut image = vec![0; 2216];
        for (offset, value) in [(0, 40u32), (4, 32), (8, 64)] {
            image[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        image[12..16].copy_from_slice(&[1, 0, 8, 0]);
        group[14..18].copy_from_slice(&(image.len() as u32).to_le_bytes());
        let meta = IconResource {
            id: 101,
            language: 1041,
            group_address: 0x400000,
            group_size: 20,
            group_sha256: digest(&group),
            image_id: 1,
            image_address: 0x400020,
            image_size: 2216,
            image_sha256: digest(&image),
        };
        (meta, group, image)
    }
    #[test]
    fn icon_hash_identity_format_and_exact_bitmap_length_are_checked() {
        let (mut meta, mut group, mut image) = fixture();
        let icon = meta.authenticate(&group, &image).unwrap();
        assert_eq!(
            (icon.width, icon.height, icon.bytes().len()),
            (32, 32, 2216)
        );
        image[100] ^= 1;
        assert!(meta.authenticate(&group, &image).is_err());
        image[100] ^= 1;
        group[18] = 2;
        meta.group_sha256 = digest(&group);
        assert!(meta.authenticate(&group, &image).is_err());
        group[18] = 1;
        meta.group_sha256 = digest(&group);
        image.pop();
        meta.image_size = image.len() as u32;
        meta.image_sha256 = digest(&image);
        group[14..18].copy_from_slice(&meta.image_size.to_le_bytes());
        meta.group_sha256 = digest(&group);
        assert!(meta
            .authenticate(&group, &image)
            .unwrap_err()
            .contains("bitmap"));
    }
    #[test]
    fn icon_manifest_ranges_limits_and_ambiguous_languages_fail() {
        let (meta, group, image) = fixture();
        let mut memory = Memory::default();
        memory
            .map(
                0x400000,
                4096,
                crate::Permission::ReadWrite,
                "own icon fixture",
                &[],
            )
            .unwrap();
        memory.write(meta.group_address, &group).unwrap();
        memory.write(meta.image_address, &image).unwrap();
        let mut manifest = ImageManifest {
            schema_version: 1,
            source_sha256: "synthetic".into(),
            image_base: 0x400000,
            image_size: 4096,
            segments: vec![],
            imports: vec![],
            icons: vec![meta.clone()],
        };
        assert_eq!(load_source_icons(&memory, &manifest).unwrap().len(), 1);
        manifest.icons[0].image_address = 0x500000;
        assert!(load_source_icons(&memory, &manifest).is_err());
        manifest.icons[0] = meta.clone();
        manifest.icons[0].image_size = 1024 * 1024 + 1;
        assert!(load_source_icons(&memory, &manifest).is_err());
        manifest.icons = vec![meta.clone(), meta];
        manifest.icons[1].language = 1033;
        assert!(load_source_icons(&memory, &manifest)
            .unwrap_err()
            .contains("Ambiguous"));
    }
}
