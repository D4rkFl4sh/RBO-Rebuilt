//! Group: guest COM identities/vtable stubs for the bounded IDirectDraw7 query.
//! These are data and AOT service targets, never native pointers or source code.
use crate::{image::Import, Memory, Permission, Result};
pub const OBJECT_BASE: u32 = 0x76000000;
pub const LEGACY_OBJECT_SLOTS: u32 = 64;
pub const OBJECT_SLOTS: u32 = 4096;
pub const EXTRA_OBJECT_BASE: u32 = 0x76010000;
pub const VTABLE: u32 = 0x76000100;
pub const STUB_BASE: u32 = 0x21000000;
pub const METHODS: u32 = 30;
pub const CLIPPER_VTABLE: u32 = 0x76000800;
pub const CLIPPER_STUB_BASE: u32 = 0x21007000;
pub fn clipper_imports() -> Vec<Import> {
    (0..9)
        .map(|slot| Import {
            stub: CLIPPER_STUB_BASE + slot * 16,
            slot: 0,
            library: "RBOCOM".into(),
            ordinal: None,
            name: Some(match slot {
                2 => "IDirectDrawClipper::Release".into(),
                8 => "IDirectDrawClipper::SetHWnd".into(),
                _ => format!("IDirectDrawClipper::UnsupportedSlot{slot}"),
            }),
        })
        .collect()
}

pub const SURFACE_VTABLE: u32 = 0x76000700;
pub const SURFACE_STUB_BASE: u32 = 0x21006000;
pub fn surface_imports() -> Vec<Import> {
    (0..49)
        .map(|slot| Import {
            stub: SURFACE_STUB_BASE + slot * 16,
            slot: 0,
            library: "RBOCOM".into(),
            ordinal: None,
            name: Some(match slot {
                2 => "IDirectDrawSurface7::Release".into(),
                3 => "IDirectDrawSurface7::AddAttachedSurface".into(),
                5 => "IDirectDrawSurface7::Blt".into(),
                7 => "IDirectDrawSurface7::BltFast".into(),
                22 => "IDirectDrawSurface7::GetSurfaceDesc".into(),
                25 => "IDirectDrawSurface7::Lock".into(),
                32 => "IDirectDrawSurface7::Unlock".into(),
                28 => "IDirectDrawSurface7::SetClipper".into(),
                29 => "IDirectDrawSurface7::SetColorKey".into(),
                _ => format!("IDirectDrawSurface7::UnsupportedSlot{slot}"),
            }),
        })
        .collect()
}
pub const D3D_VTABLE: u32 = 0x76000600;
pub const D3D_DEVICE_VTABLE: u32 = 0x76000900;
pub const D3D_DEVICE_STUB: u32 = 0x21008000;
pub fn d3d_device_imports() -> Vec<Import> {
    (0..49)
        .map(|slot| Import {
            stub: D3D_DEVICE_STUB + slot * 16,
            slot: 0,
            library: "RBOCOM".into(),
            ordinal: None,
            name: Some(match slot {
                2 => "IDirect3DDevice7::Release".into(),
                5 => "IDirect3DDevice7::BeginScene".into(),
                6 => "IDirect3DDevice7::EndScene".into(),
                8 => "IDirect3DDevice7::SetRenderTarget".into(),
                10 => "IDirect3DDevice7::Clear".into(),
                26 => "IDirect3DDevice7::DrawIndexedPrimitive".into(),
                3 => "IDirect3DDevice7::GetCaps".into(),
                4 => "IDirect3DDevice7::EnumTextureFormats".into(),
                11 => "IDirect3DDevice7::SetTransform".into(),
                13 => "IDirect3DDevice7::SetViewport".into(),
                20 => "IDirect3DDevice7::SetRenderState".into(),
                35 => "IDirect3DDevice7::SetTexture".into(),
                37 => "IDirect3DDevice7::SetTextureStageState".into(),
                _ => format!("IDirect3DDevice7::UnsupportedSlot{slot}"),
            }),
        })
        .collect()
}
pub const D3D_STUB_BASE: u32 = 0x21005000;
pub const IID_D3D7: [u8; 16] = [
    0x77, 0x9e, 0x04, 0xf5, 0x61, 0x48, 0xd2, 0x11, 0xa4, 0x07, 0x00, 0xa0, 0xc9, 0x06, 0x29, 0xa8,
];
pub fn d3d_imports() -> Vec<Import> {
    (0..8)
        .map(|slot| Import {
            stub: D3D_STUB_BASE + slot * 16,
            slot: 0,
            library: "RBOCOM".into(),
            ordinal: None,
            name: Some(match slot {
                2 => "IDirect3D7::Release".into(),
                3 => "IDirect3D7::EnumDevices".into(),
                4 => "IDirect3D7::CreateDevice".into(),
                6 => "IDirect3D7::EnumZBufferFormats".into(),
                _ => format!("IDirect3D7::UnsupportedSlot{slot}"),
            }),
        })
        .collect()
}
pub const INPUT_VTABLE: u32 = 0x76000200;
pub const INPUT_STUB_BASE: u32 = 0x21001000;
pub const INPUT_METHODS: u32 = 11;
pub const DEVICE_VTABLE: u32 = 0x76000300;
pub const DEVICE_STUB_BASE: u32 = 0x21002000;
pub const DEVICE_METHODS: u32 = 32;
pub const GUID_KEYBOARD: [u8; 16] = [
    0x61, 0x2b, 0x1d, 0x6f, 0xa0, 0xd5, 0xcf, 0x11, 0xbf, 0xc7, 0x44, 0x45, 0x53, 0x54, 0, 0,
];
pub const GUID_MOUSE: [u8; 16] = [
    0x60, 0x2b, 0x1d, 0x6f, 0xa0, 0xd5, 0xcf, 0x11, 0xbf, 0xc7, 0x44, 0x45, 0x53, 0x54, 0, 0,
];
pub fn device_imports() -> Vec<Import> {
    (0..DEVICE_METHODS)
        .map(|slot| Import {
            stub: DEVICE_STUB_BASE + slot * 16,
            slot: 0,
            library: "RBOCOM".into(),
            ordinal: None,
            name: Some(match slot {
                2 => "IDirectInputDevice8A::Release".into(),
                4 => "IDirectInputDevice8A::EnumObjects".into(),
                5 => "IDirectInputDevice8A::GetProperty".into(),
                6 => "IDirectInputDevice8A::SetProperty".into(),
                7 => "IDirectInputDevice8A::Acquire".into(),
                8 => "IDirectInputDevice8A::Unacquire".into(),
                9 => "IDirectInputDevice8A::GetDeviceState".into(),
                25 => "IDirectInputDevice8A::Poll".into(),
                11 => "IDirectInputDevice8A::SetDataFormat".into(),
                13 => "IDirectInputDevice8A::SetCooperativeLevel".into(),
                _ => format!("IDirectInputDevice8A::UnsupportedSlot{slot}"),
            }),
        })
        .collect()
}
pub const SOUND_NOTIFY_VTABLE: u32 = 0x76000a00;
pub const SOUND_NOTIFY_STUB: u32 = 0x21009000;
pub const IID_SOUND_NOTIFY: [u8; 16] = [
    0x83, 0x07, 0x21, 0xb0, 0xcd, 0x89, 0xd0, 0x11, 0xaf, 8, 0, 0xa0, 0xc9, 0x25, 0xcd, 0x16,
];
pub fn sound_notify_imports() -> Vec<Import> {
    (0..4)
        .map(|slot| Import {
            stub: SOUND_NOTIFY_STUB + slot * 16,
            slot: 0,
            library: "RBOCOM".into(),
            ordinal: None,
            name: Some(match slot {
                2 => "IDirectSoundNotify::Release".into(),
                3 => "IDirectSoundNotify::SetNotificationPositions".into(),
                _ => format!("IDirectSoundNotify::UnsupportedSlot{slot}"),
            }),
        })
        .collect()
}
pub const SOUND_BUFFER_VTABLE: u32 = 0x76000500;
pub const SOUND_BUFFER_STUB: u32 = 0x21004000;
pub fn sound_buffer_imports() -> Vec<Import> {
    (0..21)
        .map(|slot| Import {
            stub: SOUND_BUFFER_STUB + slot * 16,
            slot: 0,
            library: "RBOCOM".into(),
            ordinal: None,
            name: Some(match slot {
                0 => "IDirectSoundBuffer::QueryInterface".into(),
                2 => "IDirectSoundBuffer::Release".into(),
                9 => "IDirectSoundBuffer::GetStatus".into(),
                11 => "IDirectSoundBuffer::Lock".into(),
                12 => "IDirectSoundBuffer::Play".into(),
                13 => "IDirectSoundBuffer::SetCurrentPosition".into(),
                15 => "IDirectSoundBuffer::SetVolume".into(),
                19 => "IDirectSoundBuffer::Unlock".into(),
                18 => "IDirectSoundBuffer::Stop".into(),
                _ => format!("IDirectSoundBuffer::UnsupportedSlot{slot}"),
            }),
        })
        .collect()
}
pub const SOUND_VTABLE: u32 = 0x76000400;
pub const SOUND_STUB_BASE: u32 = 0x21003000;
pub fn sound_imports() -> Vec<Import> {
    (0..12)
        .map(|slot| Import {
            stub: SOUND_STUB_BASE + slot * 16,
            slot: 0,
            library: "RBOCOM".into(),
            ordinal: None,
            name: Some(match slot {
                2 => "IDirectSound8::Release".into(),
                3 => "IDirectSound8::CreateSoundBuffer".into(),
                5 => "IDirectSound8::DuplicateSoundBuffer".into(),
                6 => "IDirectSound8::SetCooperativeLevel".into(),
                _ => format!("IDirectSound8::UnsupportedSlot{slot}"),
            }),
        })
        .collect()
}
pub const IID_INPUT8: [u8; 16] = [
    0x30, 0x80, 0x79, 0xbf, 0x3a, 0x48, 0xa2, 0x4d, 0xaa, 0x99, 0x5d, 0x64, 0xed, 0x36, 0x97, 0x00,
];
pub fn input_imports() -> Vec<Import> {
    (0..INPUT_METHODS)
        .map(|slot| Import {
            stub: INPUT_STUB_BASE + slot * 16,
            slot: 0,
            library: "RBOCOM".into(),
            ordinal: None,
            name: Some(match slot {
                2 => "IDirectInput8A::Release".into(),
                3 => "IDirectInput8A::CreateDevice".into(),
                4 => "IDirectInput8A::EnumDevices".into(),
                5 => "IDirectInput8A::GetDeviceStatus".into(),
                _ => format!("IDirectInput8A::UnsupportedSlot{slot}"),
            }),
        })
        .collect()
}
pub const IID_DDRAW7: [u8; 16] = [
    0xc0, 0x5e, 0xe6, 0x15, 0x9c, 0x3b, 0xd2, 0x11, 0xb9, 0x2f, 0x00, 0x60, 0x97, 0x97, 0xea, 0x5b,
];
pub fn imports() -> Vec<Import> {
    (0..METHODS)
        .map(|slot| Import {
            stub: STUB_BASE + slot * 16,
            slot: 0,
            library: "RBOCOM".into(),
            ordinal: None,
            name: Some(match slot {
                0 => "IDirectDraw7::QueryDirect3D7".into(),
                2 => "IDirectDraw7::Release".into(),
                4 => "IDirectDraw7::CreateClipper".into(),
                6 => "IDirectDraw7::CreateSurface".into(),
                8 => "IDirectDraw7::EnumDisplayModes".into(),
                12 => "IDirectDraw7::GetDisplayMode".into(),
                20 => "IDirectDraw7::SetCooperativeLevel".into(),
                27 => "IDirectDraw7::GetDeviceIdentifier".into(),
                _ => format!("IDirectDraw7::UnsupportedSlot{slot}"),
            }),
        })
        .collect()
}
pub fn map_arena(memory: &mut Memory) -> Result<()> {
    let devices = (0..49)
        .flat_map(|slot| (D3D_DEVICE_STUB + slot * 16).to_le_bytes())
        .collect::<Vec<_>>();
    memory.map(
        D3D_DEVICE_VTABLE,
        devices.len() as u32,
        Permission::ReadOnly,
        "guest Direct3DDevice7 vtable",
        &devices,
    )?;
    let clippers = (0..9)
        .flat_map(|slot| (CLIPPER_STUB_BASE + slot * 16).to_le_bytes())
        .collect::<Vec<_>>();
    memory.map(
        CLIPPER_VTABLE,
        clippers.len() as u32,
        Permission::ReadOnly,
        "guest clipper vtable",
        &clippers,
    )?;
    let surfaces = (0..49)
        .flat_map(|slot| (SURFACE_STUB_BASE + slot * 16).to_le_bytes())
        .collect::<Vec<_>>();
    memory.map(
        SURFACE_VTABLE,
        surfaces.len() as u32,
        Permission::ReadOnly,
        "guest surface vtable",
        &surfaces,
    )?;
    let d3d = (0..8)
        .flat_map(|slot| (D3D_STUB_BASE + slot * 16).to_le_bytes())
        .collect::<Vec<_>>();
    memory.map(
        D3D_VTABLE,
        d3d.len() as u32,
        Permission::ReadOnly,
        "guest Direct3D7 vtable",
        &d3d,
    )?;
    let notify = (0..4)
        .flat_map(|slot| (SOUND_NOTIFY_STUB + slot * 16).to_le_bytes())
        .collect::<Vec<_>>();
    memory.map(
        SOUND_NOTIFY_VTABLE,
        notify.len() as u32,
        Permission::ReadOnly,
        "guest sound notify vtable",
        &notify,
    )?;
    let sound_buffer = (0..21)
        .flat_map(|slot| (SOUND_BUFFER_STUB + slot * 16).to_le_bytes())
        .collect::<Vec<_>>();
    memory.map(
        SOUND_BUFFER_VTABLE,
        sound_buffer.len() as u32,
        Permission::ReadOnly,
        "guest sound buffer vtable",
        &sound_buffer,
    )?;
    let sound = (0..12)
        .flat_map(|slot| (SOUND_STUB_BASE + slot * 16).to_le_bytes())
        .collect::<Vec<_>>();
    memory.map(
        SOUND_VTABLE,
        sound.len() as u32,
        Permission::ReadOnly,
        "guest IDirectSound vtable",
        &sound,
    )?;

    memory.map(
        OBJECT_BASE,
        LEGACY_OBJECT_SLOTS * 4,
        Permission::ReadWrite,
        "guest COM object identities",
        &[],
    )?;
    // Keep the original identities and every vtable address stable. The new
    // bounded bank is disjoint from the read-only method tables.
    memory.map(EXTRA_OBJECT_BASE,(OBJECT_SLOTS-LEGACY_OBJECT_SLOTS)*4,
        Permission::ReadWrite,"additional guest COM identities",&[])?;
    let vtable = (0..METHODS)
        .flat_map(|slot| (STUB_BASE + slot * 16).to_le_bytes())
        .collect::<Vec<_>>();
    memory.map(
        VTABLE,
        vtable.len() as u32,
        Permission::ReadOnly,
        "guest IDirectDraw7 vtable",
        &vtable,
    )?;
    let input = (0..INPUT_METHODS)
        .flat_map(|slot| (INPUT_STUB_BASE + slot * 16).to_le_bytes())
        .collect::<Vec<_>>();
    memory.map(
        INPUT_VTABLE,
        input.len() as u32,
        Permission::ReadOnly,
        "guest IDirectInput8A vtable",
        &input,
    )?;
    let device = (0..DEVICE_METHODS)
        .flat_map(|slot| (DEVICE_STUB_BASE + slot * 16).to_le_bytes())
        .collect::<Vec<_>>();
    memory.map(
        DEVICE_VTABLE,
        device.len() as u32,
        Permission::ReadOnly,
        "guest IDirectInputDevice8A vtable",
        &device,
    )
}
pub fn object_slot(index: u32) -> Result<u32> {
    if index >= OBJECT_SLOTS {
        return Err(format!("Bounded guest COM identities exhausted (capacity {OBJECT_SLOTS})"));
    }
    Ok(if index<LEGACY_OBJECT_SLOTS {OBJECT_BASE+index*4}
        else {EXTRA_OBJECT_BASE+(index-LEGACY_OBJECT_SLOTS)*4})
}

/// Validate identity cells in either bank; vtables/padding are not objects.
pub fn object_index(address: u32) -> Result<u32> {
    if let Some(offset)=address.checked_sub(OBJECT_BASE) {
        if offset<LEGACY_OBJECT_SLOTS*4 && offset%4==0 {return Ok(offset/4);}
    }
    if let Some(offset)=address.checked_sub(EXTRA_OBJECT_BASE) {
        if offset<(OBJECT_SLOTS-LEGACY_OBJECT_SLOTS)*4 && offset%4==0 {
            return Ok(LEGACY_OBJECT_SLOTS+offset/4);
        }
    }
    Err("Unknown or unaligned guest COM identity".into())
}

/// Native x64 DDSURFACEDESC2 to source x86, verified against SDK layouts.
/// GetDisplayMode is supported only when no native surface pointer is returned.
pub fn display_descriptor(native: &[u8; 136]) -> Result<Vec<u8>> {
    if u32::from_le_bytes(native[..4].try_into().unwrap()) != 136 || native[40..48] != [0; 8] {
        return Err("DirectDraw descriptor size/surface pointer outside query contract".into());
    }
    let mut guest = vec![0u8; 124];
    guest[..36].copy_from_slice(&native[..36]);
    guest[..4].copy_from_slice(&124u32.to_le_bytes());
    guest[40..].copy_from_slice(&native[48..132]);
    Ok(guest)
}
/// Bounded offscreen surface generated by source 00413420. The wrapper
/// rounds dimensions to eight pixels and leaves the pixel format implicit.
pub fn rollback_offscreen_dimensions(descriptor: &[u8]) -> Result<[u32; 2]> {
    native_surface_descriptor(descriptor)?;
    let word = |offset| u32::from_le_bytes(descriptor[offset..offset + 4].try_into().unwrap());
    let dimensions = [word(12), word(8)];
    let caps = word(104);
    if word(4) != 7
        || !matches!(caps, 0x40 | 0x840 | 0x4040 | 0x2040 | 0x2840 | 0x6040)
        || dimensions.iter().any(|&n| n == 0 || n > 4096 || n % 8 != 0)
        || descriptor[16..104].iter().chain(&descriptor[108..]).any(|&byte| byte != 0)
    {
        return Err(format!("Unreviewed rollback offscreen surface descriptor: flags={:08x} caps={caps:08x} dimensions={dimensions:?}", word(4)));
    }
    Ok(dimensions)
}

/// Source DDSURFACEDESC2 -> native x64. This creation contract never accepts a
/// guest/native lpSurface pointer. All other value bytes keep their SDK offsets.
pub fn native_surface_descriptor(guest: &[u8]) -> Result<[u8; 136]> {
    if guest.len() != 124 || guest[..4] != 124u32.to_le_bytes() || guest[36..40] != [0; 4] {
        return Err("Unsupported source surface descriptor/pointer".into());
    }
    let mut native = [0; 136];
    native[..36].copy_from_slice(&guest[..36]);
    native[..4].copy_from_slice(&136u32.to_le_bytes());
    native[48..132].copy_from_slice(&guest[40..]);
    Ok(native)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rollback_offscreen_descriptor_accepts_source_layout_and_rejects_unreviewed_variants() {
        let mut descriptor = [0u8; 124];
        for (offset, value) in [(0, 124u32), (4, 7), (8, 480), (12, 640)] {
            descriptor[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        for caps in [0x40u32, 0x840, 0x4040, 0x2040, 0x2840, 0x6040] {
            descriptor[104..108].copy_from_slice(&caps.to_le_bytes());
            assert_eq!(rollback_offscreen_dimensions(&descriptor).unwrap(), [640, 480]);
        }
        for caps in [0x200u32, 0x1000, 0x20000, 0x80000000] {
            descriptor[104..108].copy_from_slice(&caps.to_le_bytes());
            assert!(rollback_offscreen_dimensions(&descriptor).is_err());
        }
        descriptor[104..108].copy_from_slice(&0x4040u32.to_le_bytes());
        descriptor[12..16].copy_from_slice(&641u32.to_le_bytes());
        assert!(rollback_offscreen_dimensions(&descriptor).is_err());
        descriptor[12..16].copy_from_slice(&640u32.to_le_bytes());
        descriptor[36] = 1;
        assert!(rollback_offscreen_dimensions(&descriptor).is_err());
    }
    #[test]
    fn descriptor_layout_preserves_all_data_fields_and_rejects_native_pointers() {
        let mut native = [0u8; 136];
        for (i, b) in native.iter_mut().enumerate() {
            *b = i as u8;
        }
        native[..4].copy_from_slice(&136u32.to_le_bytes());
        native[40..48].fill(0);
        let guest = display_descriptor(&native).unwrap();
        assert_eq!(&guest[4..36], &native[4..36]);
        assert_eq!(&guest[36..40], &[0; 4]);
        assert_eq!(&guest[40..], &native[48..132]);
        assert_eq!(u32::from_le_bytes(guest[..4].try_into().unwrap()), 124);
        native[40] = 1;
        assert!(display_descriptor(&native).is_err());
    }
    #[test]
    fn com_objects_do_not_overlap_vtable_and_vtable_is_read_only() {
        let mut memory = Memory::default();
        map_arena(&mut memory).unwrap();
        assert_eq!(memory.read32(VTABLE + 12 * 4).unwrap(), STUB_BASE + 12 * 16);
        assert!(memory.write32(VTABLE, 0).is_err());
        assert_eq!(
            memory.read32(INPUT_VTABLE + 8).unwrap(),
            INPUT_STUB_BASE + 32
        );
        assert!(memory.write32(INPUT_VTABLE, 0).is_err());
        assert_ne!(
            memory.read32(VTABLE).unwrap(),
            memory.read32(INPUT_VTABLE).unwrap()
        );
        assert_eq!(object_slot(63).unwrap() + 4, VTABLE);
        assert_eq!(object_slot(64).unwrap(),EXTRA_OBJECT_BASE);
        assert!(object_slot(OBJECT_SLOTS).is_err());
    }
    #[test]
    fn expanded_identities_are_unique_writable_and_never_alias_method_tables() {
        let mut memory=Memory::default();map_arena(&mut memory).unwrap();
        let mut addresses=std::collections::BTreeSet::new();
        for i in 0..OBJECT_SLOTS {
            let address=object_slot(i).unwrap();assert!(addresses.insert(address));
            assert_eq!(object_index(address).unwrap(),i);
            memory.write32(address,SURFACE_VTABLE).unwrap();
        }
        for address in [VTABLE,INPUT_VTABLE,DEVICE_VTABLE,SOUND_VTABLE,SOUND_BUFFER_VTABLE,D3D_VTABLE,
            SURFACE_VTABLE,CLIPPER_VTABLE,D3D_DEVICE_VTABLE,SOUND_NOTIFY_VTABLE] {
            assert!(object_index(address).is_err());assert!(memory.write32(address,0).is_err());
        }
        for address in [OBJECT_BASE-4,OBJECT_BASE+1,EXTRA_OBJECT_BASE-4,EXTRA_OBJECT_BASE+1,
            EXTRA_OBJECT_BASE+(OBJECT_SLOTS-LEGACY_OBJECT_SLOTS)*4,u32::MAX] {
            assert!(object_index(address).is_err());
        }
    }
}
