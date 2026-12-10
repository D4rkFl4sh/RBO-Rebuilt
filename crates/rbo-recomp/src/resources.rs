//! Group: build-time PE icon metadata; payload stays in ignored image segments.
use crate::{sha256, Result};
use object::{endian::LittleEndian as LE, read::pe::PeFile32, Object, ObjectSection};
use rbo_runtime::resources::IconResource;
use std::collections::BTreeMap;

pub fn source_icons(bytes: &[u8]) -> Result<Vec<IconResource>> {
    let pe = PeFile32::parse(bytes)?;
    let base = pe.nt_headers().optional_header.image_base.get(LE);
    let directory = pe
        .data_directories()
        .resource_directory(bytes, &pe.section_table())?
        .ok_or("Source resource directory missing")?;
    let mut resources = BTreeMap::new();
    for kind in directory.root()?.entries {
        let Some(kind_id) = kind.name_or_id().id().filter(|id| matches!(id, 3 | 14)) else {
            continue;
        };
        for item in kind
            .data(directory)?
            .table()
            .ok_or("Invalid resource type table")?
            .entries
        {
            let id = item
                .name_or_id()
                .id()
                .ok_or("Named source icons outside selected contract")?;
            for language in item
                .data(directory)?
                .table()
                .ok_or("Invalid resource language table")?
                .entries
            {
                let language_id = language
                    .name_or_id()
                    .id()
                    .ok_or("Named resource language")?;
                let data = language
                    .data(directory)?
                    .data()
                    .ok_or("Invalid resource leaf")?;
                let address = base
                    .checked_add(data.offset_to_data.get(LE))
                    .ok_or("Resource address overflow")?;
                let size = data.size.get(LE);
                if size > 1024 * 1024 {
                    return Err("Source icon exceeds size contract".into());
                }
                let mut payload = None;
                for section in pe.sections() {
                    let start = section.address();
                    let raw = section.data()?;
                    if u64::from(address) >= start {
                        let offset = (u64::from(address) - start) as usize;
                        if let Some(slice) = offset
                            .checked_add(size as usize)
                            .and_then(|end| raw.get(offset..end))
                        {
                            payload = Some(slice);
                            break;
                        }
                    }
                }
                let payload = payload.ok_or("Source resource is not initialized file data")?;
                if resources
                    .insert((kind_id, id, language_id), (address, payload))
                    .is_some()
                {
                    return Err("Duplicate resource identity".into());
                }
            }
        }
    }
    let mut icons = vec![];
    for (&(kind, id, language), &(group_address, group)) in &resources {
        if kind != 14 {
            continue;
        }
        if group.len() != 20 || group[..6] != [0, 0, 1, 0, 1, 0] {
            return Err("Unsupported multi-image icon group".into());
        }
        let image_id = u16::from_le_bytes(group[18..20].try_into()?);
        let &(image_address, image) = resources
            .get(&(3, image_id, language))
            .ok_or("Source group icon image missing")?;
        let icon = IconResource {
            id,
            language,
            group_address,
            group_size: group.len().try_into()?,
            group_sha256: sha256(group),
            image_id,
            image_address,
            image_size: image.len().try_into()?,
            image_sha256: sha256(image),
        };
        icon.authenticate(group, image)
            .map_err(|e| format!("Source resource validation: {e}"))?;
        icons.push(icon);
    }
    if icons.is_empty() {
        return Err("Source has no supported icon group".into());
    }
    Ok(icons)
}
