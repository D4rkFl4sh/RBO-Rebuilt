//! Rollback-owned writable media shadows. Native device resources are updated
//! only after the corresponding logical tick has been confirmed.
use crate::{
    services::{MediaPayload, Reply, Write},
    Memory, Request, Result,
};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, sync::{Arc, OnceLock}};

#[derive(Clone)]
pub struct TextureResource {
    descriptor: Vec<u8>,
    pitch: u32,
    pixels: Arc<[u8]>,
    digest: Arc<OnceLock<[u8; 32]>>,
}
impl TextureResource {
    pub fn new(descriptor: Vec<u8>, pitch: u32, pixels: Vec<u8>) -> Result<Self> {
        if descriptor.len() != 124 {
            return Err("Invalid texture descriptor length".into());
        }
        let word =
            |offset: usize| u32::from_le_bytes(descriptor[offset..offset + 4].try_into().unwrap());
        let (width, height, bits) = (word(12), word(8), word(84));
        if word(0) != 124
            || width == 0
            || height == 0
            || !matches!(bits, 16 | 32)
            || width.checked_mul(bits / 8).is_none_or(|row| pitch < row)
            || pitch.checked_mul(height).map(|n| n as usize) != Some(pixels.len())
            || pixels.is_empty()
            || pixels.len() > crate::memory::MAX_TEXTURE_LOCK_BYTES
        {
            return Err("Invalid rollback texture dimensions or payload".into());
        }
        Ok(Self {
            descriptor,
            pitch,
            pixels: pixels.into(),
            digest: Default::default(),
        })
    }
}

#[derive(Clone, Copy)]
struct AudioLock {
    base: u32,
    offset: u32,
    first: u32,
    second: u32,
}

const PCM_PAGE: usize = 4096;
/// Shared PCM blocks copy only modified pages during an Unlock.
#[derive(Clone)]
struct PagedPcm {
    pages: Vec<Arc<[u8]>>,
    len: usize,
    digest: Arc<OnceLock<[u8; 32]>>,
}
impl PagedPcm {
    fn new(bytes: &[u8]) -> Self {
        Self {
            pages: bytes.chunks(PCM_PAGE).map(Arc::from).collect(),
            len: bytes.len(),
            digest: Default::default(),
        }
    }
    fn read(&self, offset: usize, count: usize) -> Vec<u8> {
        debug_assert!(offset + count <= self.len);
        let mut out = Vec::with_capacity(count);
        let mut position = offset;
        while position < offset + count {
            let page = &self.pages[position / PCM_PAGE];
            let start = position % PCM_PAGE;
            let n = (offset + count - position).min(page.len() - start);
            out.extend_from_slice(&page[start..start + n]);
            position += n;
        }
        out
    }
    fn write(&mut self, offset: usize, bytes: &[u8]) {
        debug_assert!(offset + bytes.len() <= self.len);
        let mut position = offset;
        let mut source = bytes;
        let mut changed = false;
        while !source.is_empty() {
            let page = &mut self.pages[position / PCM_PAGE];
            let start = position % PCM_PAGE;
            let n = source.len().min(page.len() - start);
            if page[start..start + n] != source[..n] {
                Arc::make_mut(page)[start..start + n].copy_from_slice(&source[..n]);
                changed = true;
            }
            position += n;
            source = &source[n..];
        }
        if changed { self.digest = Default::default(); }
    }
    fn digest(&self) -> [u8; 32] {
        *self.digest.get_or_init(|| {
            let mut hash = Sha256::new();
            for page in &self.pages { hash.update(page); }
            hash.finalize().into()
        })
    }
}

#[derive(Clone)]
pub struct SoundResource {
    pcm: crate::audio::PcmBuffer,
    group: u64,
    bytes: PagedPcm,
    cursor: u32,
    sample_remainder: u32,
    volume: i32,
    playing: bool,
    looping: bool,
    lock: Option<AudioLock>,
    notifications: Vec<[u32; 2]>,
}
impl SoundResource {
    pub fn new(
        pcm: crate::audio::PcmBuffer,
        bytes: Vec<u8>,
        cursor: u32,
        volume: i32,
        playing: bool,
        looping: bool,
    ) -> Result<Self> {
        crate::audio::PcmBuffer::checked(pcm.bytes, pcm.format)?;
        if bytes.len() != pcm.bytes as usize
            || cursor >= pcm.bytes
            || !(-10000..=0).contains(&volume)
        {
            return Err("Invalid rollback sound buffer state".into());
        }
        Ok(Self {
            pcm,
            group: 0,
            bytes: PagedPcm::new(&bytes),
            cursor,
            sample_remainder: 0,
            volume,
            playing,
            looping: playing && looping,
            lock: None,
            notifications: Vec::new(),
        })
    }
    fn signal_stop(&mut self, signaled: &mut Vec<u32>) {
        if self.playing {
            signaled.extend(
                self.notifications
                    .iter()
                    .filter(|p| p[0] == u32::MAX)
                    .map(|p| p[1]),
            );
        }
        self.playing = false;
        self.looping = false;
    }
    fn advance(&mut self, signaled: &mut Vec<u32>) {
        if !self.playing {
            return;
        }
        let hz = crate::online::TICKS_PER_SECOND as u32;
        let sample_rate = u32::from_le_bytes(self.pcm.format[4..8].try_into().unwrap());
        let align = u16::from_le_bytes(self.pcm.format[12..14].try_into().unwrap()) as u32;
        let samples = sample_rate + self.sample_remainder;
        self.sample_remainder = samples % hz;
        let distance = u64::from(samples / hz) * u64::from(align);
        let start = u64::from(self.cursor);
        let end = start + distance;
        let capacity = u64::from(self.pcm.bytes);
        let traversed_end = if self.looping { end } else { end.min(capacity) };
        for &[offset, event] in &self.notifications {
            if offset == u32::MAX {
                continue;
            }
            let offset = u64::from(offset);
            let next = if offset > start {
                offset
            } else {
                offset + capacity
            };
            if next <= traversed_end && (self.looping || next < capacity) {
                signaled.push(event);
            }
        }
        if !self.looping && end >= capacity {
            self.cursor = 0;
            self.sample_remainder = 0;
            self.signal_stop(signaled);
        } else {
            self.cursor = (end % capacity) as u32;
        }
    }
}

#[derive(Clone, Default)]
pub struct MediaResources {
    device_caps: BTreeMap<u32, [u8; 236]>,
    offscreen: BTreeMap<u32, Vec<u8>>,
    textures: BTreeMap<u32, TextureResource>,
    sounds: BTreeMap<u32, SoundResource>,
    notifications: BTreeMap<u32, u32>,
    texture_lock: Option<u32>,
    identity_pool: Option<(u32, Vec<u32>)>,
    next_sound_group: u64,
}

pub(crate) struct ResourceReply {
    pub reply: Reply,
    pub command: Option<Request>,
    pub signaled: Vec<u32>,
}
impl ResourceReply {
    fn local(reply: Reply) -> Self {
        Self {
            reply,
            command: None,
            signaled: Vec::new(),
        }
    }
    fn command(request: Request) -> Self {
        Self {
            reply: Reply::value(0),
            command: Some(request),
            signaled: Vec::new(),
        }
    }
}

impl MediaResources {
    pub fn insert_device_caps(&mut self, object: u32, descriptor: [u8; 236]) -> Result<()> {
        crate::com32::object_index(object)?;
        if self.device_caps.contains_key(&object) {
            return Err("Duplicate rollback graphics device capability identity".into());
        }
        self.device_caps.insert(object, descriptor);
        Ok(())
    }
    pub fn set_identity_pool(&mut self, next: u32, free: Vec<u32>) -> Result<()> {
        if next > crate::com32::OBJECT_SLOTS
            || free.iter().enumerate().any(|(index, &id)| {
                crate::com32::object_index(id).map_or(true, |slot| slot >= next)
                    || free[..index].contains(&id)
            })
        {
            return Err("Invalid rollback COM allocation pool".into());
        }
        self.identity_pool = Some((next, free));
        Ok(())
    }
    fn allocate_identity(&mut self, memory: &Memory) -> Result<u32> {
        let (next, free) = self
            .identity_pool
            .as_mut()
            .ok_or("Native COM allocation pool missing")?;
        let object = free
            .last()
            .copied()
            .map_or_else(|| crate::com32::object_slot(*next), Ok)?;
        if memory.read32(object)? != 0 {
            return Err("Rollback COM identity is still occupied".into());
        }
        if free.pop().is_none() {
            *next += 1;
        }
        Ok(object)
    }
    pub fn insert_texture(&mut self, object: u32, texture: TextureResource) -> Result<()> {
        crate::com32::object_index(object)?;
        if self.textures.contains_key(&object) || self.sounds.contains_key(&object) {
            return Err("Duplicate media resource identity".into());
        }
        self.textures.insert(object, texture);
        Ok(())
    }
    pub fn insert_sound(&mut self, object: u32, sound: SoundResource) -> Result<()> {
        let group = self
            .next_sound_group
            .checked_add(1)
            .ok_or("Sound sample group overflow")?;
        self.insert_sound_group(object, sound, group)
    }
    pub fn insert_sound_group(
        &mut self,
        object: u32,
        mut sound: SoundResource,
        group: u64,
    ) -> Result<()> {
        crate::com32::object_index(object)?;
        if group == 0 || self.textures.contains_key(&object) || self.sounds.contains_key(&object) {
            return Err("Invalid or repeated sound identity".into());
        }
        if let Some(shared) = self.sounds.values().find(|other| other.group == group) {
            if shared.pcm.bytes != sound.pcm.bytes
                || shared.pcm.format != sound.pcm.format
                || (!shared
                    .bytes
                    .pages
                    .iter()
                    .zip(&sound.bytes.pages)
                    .all(|(a, b)| Arc::ptr_eq(a, b))
                    && shared.bytes.digest() != sound.bytes.digest())
            {
                return Err("Native duplicated PCM shadows differ".into());
            }
            sound.bytes = shared.bytes.clone();
        }
        sound.group = group;
        self.next_sound_group = self.next_sound_group.max(group);
        self.sounds.insert(object, sound);
        Ok(())
    }
    pub fn insert_notification(
        &mut self,
        object: u32,
        sound: u32,
        positions: Vec<[u32; 2]>,
    ) -> Result<()> {
        crate::com32::object_index(object)?;
        if self.notifications.contains_key(&object)
            || self.textures.contains_key(&object)
            || self.sounds.contains_key(&object)
        {
            return Err("Duplicate notification identity".into());
        }
        let buffer = self
            .sounds
            .get_mut(&sound)
            .ok_or("Notification sound missing")?;
        Self::validate_positions(buffer.pcm.bytes, &positions)?;
        buffer.notifications = positions;
        self.notifications.insert(object, sound);
        Ok(())
    }
    pub fn set_initial_notifications(
        &mut self,
        sound: u32,
        positions: Vec<[u32; 2]>,
    ) -> Result<()> {
        let buffer = self
            .sounds
            .get_mut(&sound)
            .ok_or("Notification sound missing")?;
        Self::validate_positions(buffer.pcm.bytes, &positions)?;
        buffer.notifications = positions;
        Ok(())
    }
    fn validate_positions(capacity: u32, positions: &[[u32; 2]]) -> Result<()> {
        if positions.len() > 3
            || positions
                .iter()
                .any(|p| p[0] != u32::MAX && p[0] >= capacity)
        {
            return Err("Invalid sound notification positions".into());
        }
        Ok(())
    }
    pub(crate) fn validate_shadows(&self, memory: &Memory) -> Result<()> {
        let (texture, audio) = memory.rollback_shadow_layout();
        let expected_texture = self
            .texture_lock
            .map(|object| self.textures[&object].pixels.len());
        let expected_audio: BTreeMap<_, _> = self
            .sounds
            .values()
            .filter_map(|sound| {
                sound
                    .lock
                    .map(|lock| (lock.base, (lock.first + lock.second) as usize))
            })
            .collect();
        if texture != expected_texture || audio != expected_audio {
            return Err("Rollback media shadows differ from their owned locks".into());
        }
        Ok(())
    }
    pub(crate) fn advance(&mut self) -> Vec<u32> {
        let mut events = Vec::new();
        for sound in self.sounds.values_mut() {
            sound.advance(&mut events);
        }
        events
    }
    pub(crate) fn check_bindings(
        &self,
        objects: &BTreeMap<u32, super::media::MediaObject>,
    ) -> Result<()> {
        use super::media::MediaObject;
        let bindings = self.device_caps.keys().map(|id| (id, MediaObject::Device))
            .chain(self.textures.keys().map(|id| (id, MediaObject::Surface)))
            .chain(self.offscreen.keys().map(|id| (id, MediaObject::Surface)))
            .chain(self.sounds.keys().map(|id| (id, MediaObject::SoundBuffer)))
            .chain(self.notifications.keys().map(|id| (id, MediaObject::SoundNotify)));
        for (id, expected) in bindings {
            if objects.get(id) != Some(&expected) {
                return Err(format!(
                    "Rollback resource {id:08x} expects {expected:?}, native identity is {:?}",
                    objects.get(id)
                ));
            }
        }
        Ok(())
    }
    pub(crate) fn invoke(
        &mut self,
        memory: &mut Memory,
        request: &Request,
        mut event_exists: impl FnMut(u32) -> bool,
    ) -> Result<Option<ResourceReply>> {
        let result = match request {
            Request::Direct3DDeviceGetCaps { object, destination } => {
                let descriptor = self.device_caps.get(object)
                    .ok_or("No captured rollback graphics device capabilities")?;
                memory.validate_write(*destination, descriptor.len())?;
                ResourceReply::local(Reply::with_bytes(0, *destination, descriptor.to_vec()))
            }
            Request::CreateDrawSurface {
                object: parent,
                descriptor,
                destination,
            } if self.identity_pool.is_some()
                && descriptor.len() == 124
                && u32::from_le_bytes(descriptor[104..108].try_into().unwrap()) == 0x1000 =>
            {
                crate::com32::native_surface_descriptor(descriptor)?;
                let word = |offset: usize| {
                    u32::from_le_bytes(descriptor[offset..offset + 4].try_into().unwrap())
                };
                let (width, height, bits) = (word(12), word(8), word(84));
                if word(4) != 0x101007
                    || !matches!(word(108), 0 | 16)
                    || width == 0
                    || width > 4096
                    || height == 0
                    || height > 4096
                    || !matches!(bits, 16 | 32)
                {
                    return Err("Unreviewed rollback texture creation descriptor".into());
                }
                let pitch = (width * (bits / 8) + 3) & !3;
                let length = (pitch as usize)
                    .checked_mul(height as usize)
                    .filter(|&n| n <= crate::memory::MAX_TEXTURE_LOCK_BYTES)
                    .ok_or("Rollback texture exceeds lock budget")?;
                memory.validate_write(*destination, 4)?;
                let object = self.allocate_identity(memory)?;
                self.insert_texture(
                    object,
                    TextureResource::new(descriptor.clone(), pitch, vec![0; length])?,
                )?;
                let mut reply = Reply::with_bytes(0, *destination, object.to_le_bytes().to_vec());
                reply.writes.push(Write {
                    address: object,
                    bytes: crate::com32::SURFACE_VTABLE.to_le_bytes().to_vec(),
                });
                ResourceReply {
                    reply,
                    command: Some(Request::OnlineTextureCreate {
                        parent: *parent,
                        object,
                        descriptor: descriptor.clone(),
                    }),
                    signaled: Vec::new(),
                }
            }
            Request::CreateDrawSurface { object: parent, descriptor, destination }
                if self.identity_pool.is_some() =>
            {
                let [width, height] = crate::com32::rollback_offscreen_dimensions(descriptor)?;
                memory.validate_write(*destination, 4)?;
                let object = self.allocate_identity(memory)?;
                self.offscreen.insert(object, descriptor.clone());
                let mut reply = Reply::with_bytes(0, *destination, object.to_le_bytes().to_vec());
                reply.writes.push(Write {
                    address: object,
                    bytes: crate::com32::SURFACE_VTABLE.to_le_bytes().to_vec(),
                });
                let caps = u32::from_le_bytes(descriptor[104..108].try_into().unwrap());
                rbo_diagnostics::line(format_args!("RBO_ONLINE surface_create object={object:08x} caps={caps:08x} width={width} height={height}"));
                ResourceReply {
                    reply,
                    command: Some(Request::OnlineSurfaceCreate {
                        parent: *parent, object, descriptor: descriptor.clone(),
                    }),
                    signaled: Vec::new(),
                }
            }
            Request::DrawSurfaceRelease { object }
                if self.identity_pool.is_some() && self.offscreen.contains_key(object) =>
            {
                self.offscreen.remove(object);
                self.identity_pool.as_mut().unwrap().1.push(*object);
                ResourceReply {
                    reply: Reply::with_bytes(0, *object, 0u32.to_le_bytes().to_vec()),
                    command: Some(Request::OnlineSurfaceRelease { object: *object }),
                    signaled: Vec::new(),
                }
            }
            Request::DrawSurfaceRelease { object }
                if self.identity_pool.is_some() && self.textures.contains_key(object) =>
            {
                if self.texture_lock == Some(*object) {
                    return Err("Release of locked rollback texture".into());
                }
                self.textures.remove(object);
                self.identity_pool.as_mut().unwrap().1.push(*object);
                ResourceReply {
                    reply: Reply::with_bytes(0, *object, 0u32.to_le_bytes().to_vec()),
                    command: Some(Request::OnlineTextureRelease { object: *object }),
                    signaled: Vec::new(),
                }
            }
            Request::CreateSecondarySoundBuffer {
                object: parent,
                destination,
                flags,
                pcm,
            } if self.identity_pool.is_some() => {
                if ![0x101e8, 0x180e0].contains(flags) {
                    return Err("Unreviewed rollback sound allocation flags".into());
                }
                memory.validate_write(*destination, 4)?;
                crate::audio::PcmBuffer::checked(pcm.bytes, pcm.format)?;
                let object = self.allocate_identity(memory)?;
                self.insert_sound(
                    object,
                    SoundResource::new(*pcm, vec![0; pcm.bytes as usize], 0, 0, false, false)?,
                )?;
                let mut reply = Reply::with_bytes(0, *destination, object.to_le_bytes().to_vec());
                reply.writes.push(Write {
                    address: object,
                    bytes: crate::com32::SOUND_BUFFER_VTABLE.to_le_bytes().to_vec(),
                });
                ResourceReply {
                    reply,
                    command: Some(Request::OnlineSoundCreate {
                        parent: *parent,
                        object,
                        flags: *flags,
                        pcm: *pcm,
                    }),
                    signaled: Vec::new(),
                }
            }
            Request::DuplicateSoundBuffer {
                object: parent,
                source,
                destination,
            } if self.identity_pool.is_some() && self.sounds.contains_key(source) => {
                let mut duplicate = self.sounds[source].clone();
                if duplicate.lock.is_some() {
                    return Err("Duplicate of locked rollback PCM".into());
                }
                duplicate.cursor = 0;
                duplicate.sample_remainder = 0;
                duplicate.playing = false;
                duplicate.looping = false;
                duplicate.notifications.clear();
                memory.validate_write(*destination, 4)?;
                let object = self.allocate_identity(memory)?;
                let group = duplicate.group;
                self.insert_sound_group(object, duplicate, group)?;
                let mut reply = Reply::with_bytes(0, *destination, object.to_le_bytes().to_vec());
                reply.writes.push(Write {
                    address: object,
                    bytes: crate::com32::SOUND_BUFFER_VTABLE.to_le_bytes().to_vec(),
                });
                ResourceReply {
                    reply,
                    command: Some(Request::OnlineSoundDuplicate {
                        parent: *parent,
                        source: *source,
                        object,
                    }),
                    signaled: Vec::new(),
                }
            }
            Request::SoundBufferRelease { object }
                if self.identity_pool.is_some() && self.sounds.contains_key(object) =>
            {
                if self.sounds[object].lock.is_some()
                    || self.notifications.values().any(|id| id == object)
                {
                    return Err("Release of leased rollback sound resource".into());
                }
                let mut sound = self.sounds.remove(object).unwrap();
                let mut signaled = Vec::new();
                sound.signal_stop(&mut signaled);
                self.identity_pool.as_mut().unwrap().1.push(*object);
                ResourceReply {
                    reply: Reply::with_bytes(0, *object, 0u32.to_le_bytes().to_vec()),
                    command: Some(Request::OnlineSoundRelease { object: *object }),
                    signaled,
                }
            }
            Request::QuerySoundNotify {
                object: sound,
                destination,
            } if self.identity_pool.is_some() && self.sounds.contains_key(sound) => {
                memory.validate_write(*destination, 4)?;
                let object = self.allocate_identity(memory)?;
                self.notifications.insert(object, *sound);
                let mut reply = Reply::with_bytes(0, *destination, object.to_le_bytes().to_vec());
                reply.writes.push(Write {
                    address: object,
                    bytes: crate::com32::SOUND_NOTIFY_VTABLE.to_le_bytes().to_vec(),
                });
                ResourceReply {
                    reply,
                    command: Some(Request::OnlineNotifyCreate {
                        object,
                        sound: *sound,
                    }),
                    signaled: Vec::new(),
                }
            }
            Request::SoundNotifyRelease { object }
                if self.identity_pool.is_some() && self.notifications.contains_key(object) =>
            {
                self.notifications.remove(object);
                self.identity_pool.as_mut().unwrap().1.push(*object);
                ResourceReply {
                    reply: Reply::with_bytes(0, *object, 0u32.to_le_bytes().to_vec()),
                    command: Some(Request::OnlineNotifyRelease { object: *object }),
                    signaled: Vec::new(),
                }
            }
            Request::DrawSurfaceGetDesc {
                object,
                destination,
            } if self.textures.contains_key(object) => ResourceReply::local(Reply::with_bytes(
                0,
                *destination,
                self.textures[object].descriptor.clone(),
            )),
            Request::DrawSurfaceLock {
                object,
                destination,
                flags,
            } if self.textures.contains_key(object) => {
                if *flags != 0x4800 || self.texture_lock.is_some() {
                    return Err("Invalid rollback texture Lock".into());
                }
                let texture = &self.textures[object];
                memory.validate_write(*destination, 124)?;
                memory.map_rollback_texture_lock(&texture.pixels)?;
                let mut descriptor = texture.descriptor.clone();
                descriptor[4..8].copy_from_slice(&0x10180fu32.to_le_bytes());
                descriptor[16..20].copy_from_slice(&texture.pitch.to_le_bytes());
                descriptor[36..40]
                    .copy_from_slice(&crate::memory::TEXTURE_LOCK_SHADOW.to_le_bytes());
                self.texture_lock = Some(*object);
                ResourceReply::local(Reply::with_bytes(0, *destination, descriptor))
            }
            Request::DrawSurfaceUnlock { object, sha256 } if self.textures.contains_key(object) => {
                if self.texture_lock != Some(*object) || memory.texture_lock_digest()? != sha256 {
                    return Err("Rollback texture Unlock identity/digest mismatch".into());
                }
                let pixels: Arc<[u8]> = memory.texture_lock_bytes()?.into();
                if pixels.len() != self.textures[object].pixels.len() {
                    return Err("Rollback texture length changed".into());
                }
                memory.unmap_texture_lock(pixels.len() as u32)?;
                self.texture_lock = None;
                let texture = self.textures.get_mut(object).unwrap();
                texture.pixels = pixels.clone();
                texture.digest = Default::default();
                ResourceReply::command(Request::OnlineTextureUpload {
                    object: *object,
                    pixels: MediaPayload(pixels),
                })
            }
            Request::DrawSurfaceClearBlack { object } if self.textures.contains_key(object) => {
                if self.texture_lock == Some(*object) {
                    return Err("Clear of locked rollback texture".into());
                }
                let texture = self.textures.get_mut(object).unwrap();
                Arc::make_mut(&mut texture.pixels).fill(0);
                texture.digest = Default::default();
                ResourceReply::command(request.clone())
            }
            Request::LockSoundBuffer {
                object,
                offset,
                bytes,
                outputs,
                flags,
            } if self.sounds.contains_key(object) => {
                let group = self.sounds[object].group;
                if self
                    .sounds
                    .values()
                    .any(|other| other.group == group && other.lock.is_some())
                {
                    return Err("Duplicate PCM storage is already locked".into());
                }
                let sound = self.sounds.get_mut(object).unwrap();
                let capacity = sound.pcm.bytes;
                let count = if *flags == 2 { capacity } else { *bytes };
                if sound.lock.is_some()
                    || *offset >= capacity
                    || count == 0
                    || count > capacity
                    || ![0, 2].contains(flags)
                {
                    return Err("Invalid rollback PCM Lock".into());
                }
                for address in outputs {
                    memory.validate_write(*address, 4)?;
                }
                let first = count.min(capacity - offset);
                let second = count - first;
                let mut shadow = sound.bytes.read(*offset as usize, first as usize);
                shadow.extend_from_slice(&sound.bytes.read(0, second as usize));
                let base = memory.lease_rollback_audio_lock(&shadow)?;
                sound.lock = Some(AudioLock {
                    base,
                    offset: *offset,
                    first,
                    second,
                });
                let mut reply = Reply::value(0);
                for (&address, value) in outputs.iter().zip([
                    base,
                    first,
                    if second == 0 { 0 } else { base + first },
                    second,
                ]) {
                    reply.writes.push(Write {
                        address,
                        bytes: value.to_le_bytes().to_vec(),
                    });
                }
                ResourceReply::local(reply)
            }
            Request::UnlockSoundBuffer {
                object,
                first,
                second,
                first_bytes,
                second_bytes,
            } if self.sounds.contains_key(object) => {
                let sound = self.sounds.get_mut(object).unwrap();
                let lock = sound.lock.ok_or("Rollback PCM Unlock without Lock")?;
                if *first != lock.base
                    || first_bytes.len() != lock.first as usize
                    || second_bytes.len() != lock.second as usize
                    || *second
                        != if lock.second == 0 {
                            0
                        } else {
                            lock.base + lock.first
                        }
                    || memory.read(lock.base, lock.first as usize)? != first_bytes.as_slice()
                    || (lock.second != 0
                        && memory.read(lock.base + lock.first, lock.second as usize)?
                            != second_bytes.as_slice())
                {
                    return Err("Rollback PCM Unlock span mismatch".into());
                }
                memory.unmap_rollback_audio_lock(lock.base, lock.first + lock.second)?;
                sound.bytes.write(lock.offset as usize, first_bytes);
                sound.bytes.write(0, second_bytes);
                sound.lock = None;
                let group = sound.group;
                let pages = sound.bytes.clone();
                for (&id, other) in &mut self.sounds {
                    if id != *object && other.group == group {
                        other.bytes = pages.clone();
                    }
                }
                ResourceReply::command(Request::OnlineAudioWrite {
                    object: *object,
                    offset: lock.offset,
                    bytes: MediaPayload(
                        [first_bytes.as_slice(), second_bytes.as_slice()]
                            .concat()
                            .into(),
                    ),
                })
            }
            Request::SoundBufferStatus {
                object,
                destination,
            } if self.sounds.contains_key(object) => {
                let sound = &self.sounds[object];
                let status = u32::from(sound.playing) | (u32::from(sound.looping) << 2);
                ResourceReply::local(Reply::with_bytes(
                    0,
                    *destination,
                    status.to_le_bytes().to_vec(),
                ))
            }
            Request::SetSoundPosition { object, offset } if self.sounds.contains_key(object) => {
                let sound = self.sounds.get_mut(object).unwrap();
                if *offset >= sound.pcm.bytes {
                    return Err("Rollback sound position outside buffer".into());
                }
                sound.cursor = *offset;
                sound.sample_remainder = 0;
                ResourceReply::command(request.clone())
            }
            Request::SetSoundVolume { object, volume } if self.sounds.contains_key(object) => {
                if !(-10000..=0).contains(volume) {
                    return Err("Rollback sound volume outside range".into());
                }
                self.sounds.get_mut(object).unwrap().volume = *volume;
                ResourceReply::command(request.clone())
            }
            Request::PlaySoundBuffer { object } | Request::PlaySoundBufferOnce { object }
                if self.sounds.contains_key(object) =>
            {
                let sound = self.sounds.get_mut(object).unwrap();
                let mut result = ResourceReply::command(request.clone());
                if !sound.playing {
                    result.signaled.extend(
                        sound
                            .notifications
                            .iter()
                            .filter(|p| p[0] == sound.cursor)
                            .map(|p| p[1]),
                    );
                }
                sound.playing = true;
                sound.looping = matches!(request, Request::PlaySoundBuffer { .. });
                result
            }
            Request::StopSoundBuffer { object } if self.sounds.contains_key(object) => {
                let mut result = ResourceReply::command(request.clone());
                self.sounds
                    .get_mut(object)
                    .unwrap()
                    .signal_stop(&mut result.signaled);
                result
            }
            Request::SetSoundNotifications { object, positions }
                if self.notifications.contains_key(object) =>
            {
                let sound = self.sounds.get_mut(&self.notifications[object]).unwrap();
                Self::validate_positions(sound.pcm.bytes, positions)?;
                if positions.is_empty() || positions.iter().any(|p| !event_exists(p[1])) {
                    return Err("Unknown virtual notification event".into());
                }
                sound.notifications = positions.clone();
                ResourceReply::local(Reply::value(0))
            }
            _ => return Ok(None),
        };
        Ok(Some(result))
    }
    pub(crate) fn update_hash(&self, hash: &mut Sha256) {
        self.update_identity_hash(hash);
        self.update_graphics_hash(hash);
        self.update_audio_hash(hash);
    }

    /// The title's stopped buffers and surviving background loops retain
    /// a native wall-clock playback cursor. Synchronize their phase at
    /// the title transition boundaries. Leave active one-shot effects untouched.
    pub(crate) fn synchronize_title_audio_cursors(&mut self) -> Vec<Request> {
        let mut commands = Vec::new();
        for (&object, sound) in &mut self.sounds {
            if (!sound.playing || sound.looping) && sound.lock.is_none() {
                if sound.cursor != 0 || sound.looping {
                    commands.push(Request::SetSoundPosition { object, offset: 0 });
                }
                sound.cursor = 0;
                sound.sample_remainder = 0;
            }
        }
        commands
    }

    pub(crate) fn log_checkpoint_objects(&self) {
        for (&id, texture) in self.textures.iter().take(256) {
            let digest = texture.digest.get_or_init(|| Sha256::digest(&texture.pixels).into());
            rbo_diagnostics::line(format_args!("RBO_ONLINE checkpoint_texture id={id:08x} pixels={:02x?} pitch={} bytes={}", &digest[..8], texture.pitch, texture.pixels.len()));
        }
        for (&id, sound) in self.sounds.iter().take(256) {
            let digest = sound.bytes.digest();
            rbo_diagnostics::line(format_args!("RBO_ONLINE checkpoint_sound id={id:08x} pcm={:02x?} cursor={} playing={} looping={} bytes={}", &digest[..8], sound.cursor, sound.playing, sound.looping, sound.pcm.bytes));
        }
    }

    pub(crate) fn checkpoint_hashes(&self) -> [[u8; 32]; 3] {
        let mut identity = Sha256::new();
        let mut graphics = Sha256::new();
        let mut audio = Sha256::new();
        self.update_identity_hash(&mut identity);
        self.update_graphics_hash(&mut graphics);
        self.update_audio_hash(&mut audio);
        [identity.finalize().into(), graphics.finalize().into(), audio.finalize().into()]
    }

    fn update_identity_hash(&self, hash: &mut Sha256) {
        hash.update([self.identity_pool.is_some() as u8]);
        if let Some((next, free)) = &self.identity_pool {
            hash.update(next.to_le_bytes());
            hash.update((free.len() as u64).to_le_bytes());
            for id in free {
                hash.update(id.to_le_bytes());
            }
        }
    }

    fn update_graphics_hash(&self, hash: &mut Sha256) {
        hash.update((self.device_caps.len() as u64).to_le_bytes());
        for (id, descriptor) in &self.device_caps {
            hash.update(id.to_le_bytes());
            hash.update(descriptor);
        }
        hash.update((self.offscreen.len() as u64).to_le_bytes());
        for (id, descriptor) in &self.offscreen {
            hash.update(id.to_le_bytes());
            hash.update(descriptor);
        }
        hash.update((self.textures.len() as u64).to_le_bytes());
        for (id, texture) in &self.textures {
            hash.update(id.to_le_bytes());
            hash.update(&texture.descriptor);
            hash.update(texture.pitch.to_le_bytes());
            hash.update(texture.digest.get_or_init(|| Sha256::digest(&texture.pixels).into()));
        }
        hash.update(self.texture_lock.unwrap_or(0).to_le_bytes());
    }

    fn update_audio_hash(&self, hash: &mut Sha256) {
        hash.update(self.next_sound_group.to_le_bytes());
        hash.update((self.sounds.len() as u64).to_le_bytes());
        for (id, sound) in &self.sounds {
            hash.update(id.to_le_bytes());
            hash.update(sound.group.to_le_bytes());
            hash.update(sound.pcm.format);
            hash.update(sound.bytes.digest());
            hash.update(sound.cursor.to_le_bytes());
            hash.update(sound.sample_remainder.to_le_bytes());
            hash.update(sound.volume.to_le_bytes());
            hash.update([sound.playing as u8, sound.looping as u8]);
            hash.update([sound.lock.is_some() as u8]);
            if let Some(lock) = sound.lock {
                for word in [lock.base, lock.offset, lock.first, lock.second] {
                    hash.update(word.to_le_bytes());
                }
            }
            hash.update((sound.notifications.len() as u64).to_le_bytes());
            for p in &sound.notifications {
                for word in p {
                    hash.update(word.to_le_bytes());
                }
            }
        }
        hash.update((self.notifications.len() as u64).to_le_bytes());
        for (id, sound) in &self.notifications {
            hash.update(id.to_le_bytes());
            hash.update(sound.to_le_bytes());
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::Permission;
    const TEXTURE: u32 = crate::com32::OBJECT_BASE;
    const SOUND: u32 = TEXTURE + 4;
    const NOTIFY: u32 = TEXTURE + 8;
    const DATA: u32 = 0x2000;

    fn texture() -> TextureResource {
        let mut descriptor = vec![0; 124];
        for (offset, value) in [
            (0, 124u32),
            (4, 0x101007),
            (8, 2),
            (12, 2),
            (72, 32),
            (76, 0x41),
            (84, 32),
            (88, 0xff0000),
            (92, 0xff00),
            (96, 0xff),
            (100, 0xff000000),
            (104, 0x1000),
        ] {
            descriptor[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        TextureResource::new(descriptor, 8, vec![7; 16]).unwrap()
    }
    fn sound() -> SoundResource {
        let format = [
            1, 0, 2, 0, 0x44, 0xac, 0, 0, 0x10, 0xb1, 2, 0, 4, 0, 16, 0, 0, 0,
        ];
        let pcm = crate::audio::PcmBuffer::checked(8192, format).unwrap();
        SoundResource::new(pcm, vec![3; 8192], 0, 0, false, false).unwrap()
    }
    #[test]
    fn online_title_rewind_preserves_playing_pcm() {
        let mut resources = MediaResources::default();
        let mut stopped = sound();
        stopped.cursor = 1024;
        let mut playing = sound();
        playing.cursor = 2048;
        playing.playing = true;
        playing.looping = true;
        let mut one_shot = sound();
        one_shot.cursor = 4096;
        one_shot.playing = true;
        resources.insert_sound(SOUND, stopped).unwrap();
        resources.insert_sound(SOUND + 8, playing).unwrap();
        resources.insert_sound(SOUND + 12, one_shot).unwrap();
        let commands = resources.synchronize_title_audio_cursors();
        assert_eq!(commands.len(), 2);
        assert!(matches!(commands[0], Request::SetSoundPosition { object: SOUND, offset: 0 }));
        assert!(matches!(commands[1], Request::SetSoundPosition { object, offset: 0 } if object == SOUND + 8));
        assert_eq!(resources.sounds[&SOUND].cursor, 0);
        assert_eq!(resources.sounds[&(SOUND + 8)].cursor, 0);
        assert!(resources.sounds[&(SOUND + 8)].playing);
        assert_eq!(resources.sounds[&(SOUND + 12)].cursor, 4096);
        assert_eq!(resources.sounds[&SOUND].bytes.digest(), resources.sounds[&(SOUND + 8)].bytes.digest());
    }

    #[test]
    fn rollback_resource_shadows_restore_locked_texture_and_wrapped_pcm() {
        let mut memory = Memory::default();
        memory
            .map(DATA, 4096, Permission::ReadWrite, "test outputs", &[])
            .unwrap();
        let mut resources = MediaResources::default();
        resources.insert_texture(TEXTURE, texture()).unwrap();
        resources.insert_sound(SOUND, sound()).unwrap();
        resources
            .invoke(
                &mut memory,
                &Request::DrawSurfaceLock {
                    object: TEXTURE,
                    destination: DATA,
                    flags: 0x4800,
                },
                |_| true,
            )
            .unwrap()
            .unwrap();
        let audio = resources
            .invoke(
                &mut memory,
                &Request::LockSoundBuffer {
                    object: SOUND,
                    offset: 8188,
                    bytes: 12,
                    outputs: [DATA + 128, DATA + 132, DATA + 136, DATA + 140],
                    flags: 0,
                },
                |_| true,
            )
            .unwrap()
            .unwrap();
        let base = u32::from_le_bytes(audio.reply.writes[0].bytes.as_slice().try_into().unwrap());
        assert_eq!(memory.read(base, 12).unwrap(), [3; 12]);
        resources.validate_shadows(&memory).unwrap();
        let checkpoint = memory.capture_owned_snapshot(1024 * 1024, 0).unwrap();
        let saved = resources.clone();
        let replay = |memory: &mut Memory, resources: &mut MediaResources| {
            memory
                .write(crate::memory::TEXTURE_LOCK_SHADOW, &[21; 16])
                .unwrap();
            let digest = memory.texture_lock_digest().unwrap().to_string();
            let texture = resources
                .invoke(
                    memory,
                    &Request::DrawSurfaceUnlock {
                        object: TEXTURE,
                        sha256: digest,
                    },
                    |_| true,
                )
                .unwrap()
                .unwrap();
            assert!(
                matches!(texture.command,Some(Request::OnlineTextureUpload{pixels,..}) if pixels.0.as_ref()==[21;16])
            );
            memory.write(base, &[9; 12]).unwrap();
            let audio = resources
                .invoke(
                    memory,
                    &Request::UnlockSoundBuffer {
                        object: SOUND,
                        first: base,
                        second: base + 4,
                        first_bytes: vec![9; 4],
                        second_bytes: vec![9; 8],
                    },
                    |_| true,
                )
                .unwrap()
                .unwrap();
            assert!(
                matches!(audio.command,Some(Request::OnlineAudioWrite{offset:8188,bytes,..}) if bytes.0.as_ref()==[9;12])
            );
            resources.validate_shadows(memory).unwrap();
            let mut hash = Sha256::new();
            resources.update_hash(&mut hash);
            hash.finalize()
        };
        let expected = replay(&mut memory, &mut resources);
        memory.restore_owned_snapshot(&checkpoint, 0).unwrap();
        resources = saved;
        resources.validate_shadows(&memory).unwrap();
        assert_eq!(replay(&mut memory, &mut resources), expected);
        assert_eq!(resources.sounds[&SOUND].bytes.read(0, 8), [9; 8]);
        assert_eq!(resources.sounds[&SOUND].bytes.read(8188, 4), [9; 4]);
    }
    #[test]
    fn speculative_lifetimes_reuse_native_ids_and_duplicate_pcm_pages() {
        use crate::online::media::{MediaContext, MediaJournal, MediaObject};
        let mut memory = Memory::default();
        crate::com32::map_arena(&mut memory).unwrap();
        memory
            .map(DATA, 4096, Permission::ReadWrite, "test outputs", &[])
            .unwrap();
        memory.write32(TEXTURE, crate::com32::VTABLE).unwrap();
        memory.write32(SOUND, crate::com32::SOUND_VTABLE).unwrap();
        let mut resources = MediaResources::default();
        resources.set_identity_pool(2, Vec::new()).unwrap();
        let mut journal = MediaJournal::new(BTreeMap::from([
            (TEXTURE, MediaObject::DrawRoot),
            (SOUND, MediaObject::SoundRoot),
        ]))
        .unwrap();
        fn apply(
            memory: &mut Memory,
            resources: &mut MediaResources,
            journal: &mut MediaJournal,
            request: Request,
        ) -> Reply {
            let result = resources
                .invoke(memory, &request, |_| true)
                .unwrap()
                .unwrap();
            if let Some(command) = result.command {
                journal
                    .enqueue(0, &command, MediaContext::default())
                    .unwrap()
                    .unwrap();
            }
            for write in &result.reply.writes {
                memory.write(write.address, &write.bytes).unwrap();
            }
            result.reply
        }
        let snapshot = memory.capture_owned_snapshot(1024 * 1024, 0).unwrap();
        let saved = resources.clone();
        let saved_journal = journal.clone();
        let create = Request::CreateDrawSurface {
            object: TEXTURE,
            descriptor: texture().descriptor,
            destination: DATA,
        };
        apply(&mut memory, &mut resources, &mut journal, create.clone());
        assert_eq!(memory.read32(DATA).unwrap(), NOTIFY);
        apply(
            &mut memory,
            &mut resources,
            &mut journal,
            Request::DrawSurfaceRelease { object: NOTIFY },
        );
        let create_pcm = Request::CreateSecondarySoundBuffer {
            object: SOUND,
            destination: DATA,
            flags: 0x180e0,
            pcm: sound().pcm,
        };
        apply(
            &mut memory,
            &mut resources,
            &mut journal,
            create_pcm.clone(),
        );
        assert_eq!(memory.read32(DATA).unwrap(), NOTIFY);
        apply(
            &mut memory,
            &mut resources,
            &mut journal,
            Request::DuplicateSoundBuffer {
                object: SOUND,
                source: NOTIFY,
                destination: DATA,
            },
        );
        let duplicate = memory.read32(DATA).unwrap();
        apply(
            &mut memory,
            &mut resources,
            &mut journal,
            Request::LockSoundBuffer {
                object: NOTIFY,
                offset: 0,
                bytes: 4,
                outputs: [DATA, DATA + 4, DATA + 8, DATA + 12],
                flags: 0,
            },
        );
        let address = memory.read32(DATA).unwrap();
        memory.write(address, &[12; 4]).unwrap();
        apply(
            &mut memory,
            &mut resources,
            &mut journal,
            Request::UnlockSoundBuffer {
                object: NOTIFY,
                first: address,
                second: 0,
                first_bytes: vec![12; 4],
                second_bytes: Vec::new(),
            },
        );
        assert_eq!(resources.sounds[&duplicate].bytes.read(0, 4), [12; 4]);
        let mut submitted = Vec::new();
        journal
            .flush(1, |req, _| {
                submitted.push(format!("{req:?}"));
                Ok(Reply::value(0))
            })
            .unwrap();
        assert_eq!(submitted.len(), 5);
        assert!(submitted[0].contains("OnlineTextureCreate"));
        assert!(submitted[1].contains("OnlineTextureRelease"));
        assert!(submitted[3].contains("OnlineSoundDuplicate"));
        // A separate speculative branch restores native identities without
        // sending the discarded create/release sequence to the host.
        memory.restore_owned_snapshot(&snapshot, 0).unwrap();
        resources = saved;
        journal = saved_journal;
        apply(&mut memory, &mut resources, &mut journal, create);
        assert_eq!(memory.read32(DATA).unwrap(), NOTIFY);
        assert_eq!(
            journal
                .flush(1, |req, _| {
                    assert!(matches!(req, Request::OnlineTextureCreate { .. }));
                    Ok(Reply::value(0))
                })
                .unwrap(),
            1
        );
    }

    #[test]
    fn media_snapshot_cost_with_shared_textures_and_pcm() {
        use std::time::Instant;
        let mut resources = MediaResources::default();
        let mut descriptor = texture().descriptor;
        descriptor[8..12].copy_from_slice(&1024u32.to_le_bytes());
        descriptor[12..16].copy_from_slice(&1024u32.to_le_bytes());
        for slot in 0..8 {
            resources
                .insert_texture(
                    crate::com32::object_slot(slot).unwrap(),
                    TextureResource::new(
                        descriptor.clone(),
                        4096,
                        vec![slot as u8; 4 * 1024 * 1024],
                    )
                    .unwrap(),
                )
                .unwrap();
        }
        let format = sound().pcm.format;
        let pcm = crate::audio::PcmBuffer::checked(512 * 1024, format).unwrap();
        for slot in 8..16 {
            resources
                .insert_sound(
                    crate::com32::object_slot(slot).unwrap(),
                    SoundResource::new(pcm, vec![0; pcm.bytes as usize], 0, 0, false, false)
                        .unwrap(),
                )
                .unwrap();
        }
        let object = crate::com32::object_slot(8).unwrap();
        let mut history = std::collections::VecDeque::new();
        let mut captures = Vec::new();
        let mut restores = Vec::new();
        for frame in 0..120 {
            resources
                .sounds
                .get_mut(&object)
                .unwrap()
                .bytes
                .write((frame % 128) * 4096, &[frame as u8; 4096]);
            let start = Instant::now();
            let snapshot = resources.clone();
            captures.push(start.elapsed().as_secs_f64() * 1000.);
            history.push_back(snapshot);
            if history.len() > 8 {
                history.pop_front();
            }
            let start = Instant::now();
            let restored = history.front().unwrap().clone();
            restores.push(start.elapsed().as_secs_f64() * 1000.);
            assert_eq!(restored.textures.len(), 8);
            assert_eq!(restored.sounds.len(), 8);
        }
        captures.sort_by(f64::total_cmp);
        restores.sort_by(f64::total_cmp);
        eprintln!("MEDIA SNAPSHOT 32 MiB textures + 4 MiB PCM, 120 checkpoints, capture_p95_ms={:.4} restore_p95_ms={:.4}",captures[113],restores[113]);
    }

    #[test]
    fn pcm_pages_are_shared_and_clock_notifications_replay_exactly() {
        let mut resources = MediaResources::default();
        resources.insert_sound(SOUND, sound()).unwrap();
        resources
            .insert_notification(NOTIFY, SOUND, vec![[0, 1], [4096, 2], [u32::MAX, 3]])
            .unwrap();
        let mut memory = Memory::default();
        let play = resources
            .invoke(
                &mut memory,
                &Request::PlaySoundBuffer { object: SOUND },
                |_| true,
            )
            .unwrap()
            .unwrap();
        assert_eq!(play.signaled, vec![1]);
        let saved = resources.clone();
        let mut events = Vec::new();
        for _ in 0..120 {
            events.extend(resources.advance());
        }
        let end = resources.sounds[&SOUND].cursor;
        assert_eq!(end, (44100 * 4) % 8192);
        assert!(events.contains(&1) && events.contains(&2));
        let mut restored = saved.clone();
        let mut replay = Vec::new();
        for _ in 0..120 {
            replay.extend(restored.advance());
        }
        assert_eq!(events, replay);
        assert_eq!(end, restored.sounds[&SOUND].cursor);
        let before = &saved.sounds[&SOUND].bytes;
        let after = &mut restored.sounds.get_mut(&SOUND).unwrap().bytes;
        after.write(20, &[9; 16]);
        assert!(!Arc::ptr_eq(&before.pages[0], &after.pages[0]));
        assert!(Arc::ptr_eq(&before.pages[1], &after.pages[1]));
        let stopped = restored
            .invoke(
                &mut memory,
                &Request::StopSoundBuffer { object: SOUND },
                |_| true,
            )
            .unwrap()
            .unwrap();
        assert_eq!(stopped.signaled, vec![3]);
    }
}
