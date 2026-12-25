//! Base-game character transfer envelope. The reviewed source loader at
//! 0044E960 reads magic, 0x598 encrypted bytes, seed and integrity word.
//! 00460190 decrypts dwords and accumulates their wrapping sum, then
//! 0045F5D0 supplies the final XOR. This validates the original file format;
//! the caller must still validate the decoded character's gameplay fields.
use crate::Result;
use sha2::{Digest, Sha256};
pub const RECORD_BYTES: usize = 0x598;
pub const FILE_BYTES: usize = RECORD_BYTES + 12;

fn next(seed: &mut u32) -> u32 {
    let step = |value: u32| 0x3fdu32.wrapping_sub(value.wrapping_mul(0x1521e397)) & 0x7fffffff;
    let first = step(*seed);
    *seed = step(first);
    ((first >> 15) & 0xffff) | (*seed & 0x7fff0000)
}

pub fn decode_record(file: &[u8]) -> Result<[u8; RECORD_BYTES]> {
    if file.len() != FILE_BYTES || file[..4] != 0x100001u32.to_le_bytes() {
        return Err("Invalid base-game character file length or magic".into());
    }
    let word = |offset: usize| u32::from_le_bytes(file[offset..offset + 4].try_into().unwrap());
    let mut seed = word(RECORD_BYTES + 4);
    let mut record = [0; RECORD_BYTES];
    let mut sum = 0u32;
    for (index, destination) in record.chunks_exact_mut(4).enumerate() {
        let decoded = word(4 + index * 4) ^ next(&mut seed);
        sum = sum.wrapping_add(decoded);
        destination.copy_from_slice(&decoded.to_le_bytes());
    }
    if sum ^ next(&mut seed) != word(RECORD_BYTES + 8) || record[..4] == u32::MAX.to_le_bytes() {
        return Err("Character integrity check failed or record is unoccupied".into());
    }
    Ok(record)
}

pub fn record_digest(file: &[u8]) -> Result<[u8; 32]> {
    Ok(Sha256::digest(decode_record(file)?).into())
}

#[cfg(test)]
pub(crate) fn fixture(identifier: u32, mut seed: u32) -> Vec<u8> {
    let original_seed = seed;
    let mut file = 0x100001u32.to_le_bytes().to_vec();
    let mut sum = 0u32;
    for index in 0..RECORD_BYTES / 4 {
        let word = if index == 0 { identifier } else { index as u32 };
        sum = sum.wrapping_add(word);
        file.extend_from_slice(&(word ^ next(&mut seed)).to_le_bytes());
    }
    file.extend_from_slice(&original_seed.to_le_bytes());
    file.extend_from_slice(&(sum ^ next(&mut seed)).to_le_bytes());
    file
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_character_integrity_checks_full_envelope() {
        let mut file = fixture(7, 0x01234567);
        assert_eq!(&decode_record(&file).unwrap()[..4], &7u32.to_le_bytes());
        assert_eq!(
            record_digest(&file).unwrap(),
            record_digest(&fixture(7, 99)).unwrap()
        );
        file[13] ^= 1;
        assert!(decode_record(&file).is_err());
        assert!(decode_record(&fixture(u32::MAX, 9)).is_err());
        assert!(decode_record(&file[..file.len() - 1]).is_err());
    }
}
/// Session-owned save data. Character slots start with the agreed roster;
/// subsequent source writes remain reversible and isolated from local profiles.
use std::{collections::BTreeMap, sync::{Arc, OnceLock}};
use crate::{Request, services::{Reply, Write}};

#[derive(Clone, Default)]
struct SaveBytes {
    bytes: Vec<u8>,
    digest: OnceLock<[u8; 32]>,
}
impl SaveBytes {
    fn new(bytes: Vec<u8>) -> Self {
        Self { bytes, digest: OnceLock::new() }
    }
    fn hash(&self) -> &[u8; 32] {
        self.digest.get_or_init(|| Sha256::digest(&self.bytes).into())
    }
}

#[derive(Clone)]
struct SaveHandle {
    name: String,
    data: Arc<SaveBytes>,
    position: u64,
    writable: bool,
}

#[derive(Clone)]
pub struct SessionCharacters {
    files: BTreeMap<String, Arc<SaveBytes>>,
    handles: BTreeMap<u32, SaveHandle>,
    next_read: u32,
    next_write: u32,
    // Zero denotes the older shared-slot fixture namespace.
    owners: usize,
    local_progress: bool,
    changes: Vec<CharacterSaveUpdate>,
}

/// A complete character file closed by the original save writer during a tick.
/// Only the owner may persist it after the tick has been confirmed.
#[derive(Clone)]
pub struct CharacterSaveUpdate {
    pub frame: u64,
    pub owner: usize,
    pub slot: u8,
    pub previous: Option<[u8; 32]>,
    pub bytes: Vec<u8>,
}

const HANDLE_START: u32 = 0x1a000001;
const HANDLE_END: u32 = 0x1b000000;
// Use the existing bounded replay WriteFile ABI for session-only writers.
const WRITE_START: u32 = 0xf7000001;
const WRITE_END: u32 = 0xf8000000;

fn character_name(slot: u8) -> String {
    format!("chr_data{slot:02}.sav")
}
fn save_name(path: &str) -> Option<String> {
    if let Some(slot) = crate::character_saves::slot(path) {
        return Some(character_name(slot));
    }
    if crate::replay_saves::is_area_record_path(path.as_bytes()) {
        return Some(crate::replay_saves::AREA_RECORD_NAME.into());
    }
    if path.eq_ignore_ascii_case(r".\Data\SaveData\KeyConfig.cdt") {
        return Some("KeyConfig.cdt".into());
    }
    // Returning to the title can probe optional attract-mode replays.
    // They are session-local and absent unless explicitly supplied by
    // the synchronized session; never read a peer's own save directory.
    if let Some(name) = path.to_ascii_lowercase().strip_prefix(r".\data\savedata\demoreplay") {
        if let Some(index) = name.strip_suffix(".rep") {
            if index.len() == 2 && index.bytes().all(|byte| byte.is_ascii_digit()) && index.parse::<u8>().is_ok_and(|index| index <= 6) {
                return Some(format!("DemoReplay{index}.rep"));
            }
        }
    }
    crate::replay_saves::name(path).or_else(|| crate::gallery_saves::name(path))
}
fn size_limit(name: &str) -> usize {
    match name {
        "KeyConfig.cdt" => 328,
        crate::replay_saves::AREA_RECORD_NAME => 0xd9c,
        name if name.starts_with("chr_data") => 1024 * 1024,
        _ => 2 * 1024 * 1024,
    }
}
fn hash_name(hash: &mut Sha256, name: &str) {
    hash.update((name.len() as u32).to_le_bytes());
    hash.update(name.as_bytes());
}

impl SessionCharacters {
    pub(crate) fn new(files: Vec<Vec<u8>>) -> Result<Self> {
        if files.len() > 15 {
            return Err("Invalid session character count".into());
        }
        let mut stored = BTreeMap::new();
        for (index, file) in files.into_iter().enumerate() {
            record_digest(&file)?;
            stored.insert(character_name(index as u8 + 1), Arc::new(SaveBytes::new(file)));
        }
        Ok(Self {
            files: stored,
            handles: Default::default(),
            next_read: HANDLE_START,
            next_write: WRITE_START,
            owners: 0,
            local_progress: false,
            changes: Vec::new(),
        })
    }

    /// Original local slot numbers, including empty gaps. No remote saves
    /// and no virtual character filenames are used in this mode.
    pub(crate) fn with_local_slots(catalog: &[super::connection::CharacterOffer], persist: bool) -> Result<Self> {
        let mut result = Self::new(Vec::new())?;
        result.local_progress = persist;
        for offer in catalog {
            if !(1..=15).contains(&offer.save_slot) {
                return Err("Invalid local character slot".into());
            }
            record_digest(&offer.bytes)?;
            if result.files.insert(character_name(offer.save_slot), Arc::new(SaveBytes::new(offer.bytes.clone()))).is_some() {
                return Err("Repeated local character slot".into());
            }
        }
        Ok(result)
    }

    pub(crate) fn with_owner_catalogs(catalogs: &[Vec<super::connection::CharacterOffer>]) -> Result<Self> {
        if !(1..=3).contains(&catalogs.len()) { return Err("Invalid character owner count".into()); }
        let mut result = Self::new(Vec::new())?;
        result.owners = catalogs.len();
        for (owner, catalog) in catalogs.iter().enumerate() {
            for offer in catalog {
                record_digest(&offer.bytes)?;
                let slot = result.virtual_slot(owner, offer.save_slot)?;
                if result.files.insert(character_name(slot), Arc::new(SaveBytes::new(offer.bytes.clone()))).is_some() {
                    return Err("Repeated character slot in owner catalog".into());
                }
            }
        }
        Ok(result)
    }

    pub(crate) fn has_owner_namespaces(&self) -> bool { self.owners != 0 }

    fn virtual_slot(&self, owner: usize, slot: u8) -> Result<u8> {
        if owner >= self.owners || !(1..=15).contains(&slot) { return Err("Invalid online character owner/slot".into()); }
        Ok((owner * 15) as u8 + slot)
    }

    /// The service request retains the original one-based slot number.
    /// Recover its owner from the reviewed caller frame and return a private
    /// session filename. No local paths or virtual indices enter the source UI.
    pub(crate) fn format_owner_path(&self, memory: &crate::Memory, sp: u32, caller: u32,
        selection: u32, destination: u32, index: u32) -> Result<Reply> {
        let read = |offset| memory.read32(sp.checked_add(offset).ok_or("Character frame overflow")?);
        let owner = match caller {
            0x44e980 => {
                // 0044E960 loader: caller return, index, output record.
                if read(1736)?.checked_add(1) != Some(index) { return Err("Character loader index mismatch".into()); }
                let output = read(1740)?;
                match (read(1732)?, output) {
                    (0x44ec1b | 0x44ec4e, 0) => 0, // Original global first-slot and occupancy probes.
                    (0x44ea91, address) if address >= 0x2657c88 && (address - 0x2657c88) % 0x598 == 0 =>
                        ((address - 0x2657c88) / 0x598) as usize,
                    _ => return Err("Unknown online character load frame".into()),
                }
            }
            0x44eb2c => {
                // 0044EAA0 writer: source player number followed by local index.
                if read(1764)?.checked_add(1) != Some(index) { return Err("Character writer index mismatch".into()); }
                read(1760)? as usize
            }
            0x44ebdb => {
                // 0044EBC0 deletion is called from the confirmed tavern menu.
                // ESI retains its selection object across the original call.
                if read(276)? != 0x4075c7 || read(280)?.checked_add(1) != Some(index)
                    || selection < 0x494200 || (selection - 0x494200) % 0x1018 != 0 {
                    return Err("Unreviewed online character deletion frame".into());
                }
                let owner = (selection - 0x494200) / 0x1018;
                if memory.read32(selection + 4)? != owner { return Err("Character deletion player mismatch".into()); }
                owner as usize
            }
            _ => return Err(format!("Unreviewed online character filename caller {caller:08x}")),
        };
        let slot = self.virtual_slot(owner, u8::try_from(index).map_err(|_| "Character slot overflow")?)?;
        let mut bytes = format!(r".\Data\SaveData\{}", character_name(slot)).into_bytes();
        let length = bytes.len() as u32;
        bytes.push(0);
        Ok(Reply::with_bytes(length, destination, bytes))
    }

    pub(crate) fn take_confirmed(&mut self, before: u64, owner: usize) -> Vec<CharacterSaveUpdate> {
        let mut ready = Vec::new();
        self.changes.retain(|change| {
            if change.frame >= before { true } else {
                if change.owner == owner { ready.push(change.clone()); }
                false
            }
        });
        ready
    }

    pub(crate) fn discard_confirmed(&mut self, before: u64) {
        self.changes.retain(|change| change.frame >= before);
    }

    pub(crate) fn update_hash(&self, hash: &mut Sha256) {
        hash.update((self.owners as u32).to_le_bytes());
        hash.update([u8::from(self.local_progress)]);
        hash.update(self.next_read.to_le_bytes());
        hash.update(self.next_write.to_le_bytes());
        hash.update((self.files.len() as u32).to_le_bytes());
        for (name, data) in &self.files {
            hash_name(hash, name);
            hash.update(data.hash());
        }
        hash.update((self.handles.len() as u32).to_le_bytes());
        for (handle, file) in &self.handles {
            hash.update(handle.to_le_bytes());
            hash_name(hash, &file.name);
            hash.update(file.position.to_le_bytes());
            hash.update([file.writable as u8]);
            hash.update(file.data.hash());
        }
    }

    pub fn record_digest(&self, slot: usize) -> Option<[u8; 32]> {
        let slot = u8::try_from(slot.checked_add(1)?).ok()?;
        record_digest(&self.files.get(&character_name(slot))?.bytes).ok()
    }

    fn open(&mut self, name: String, writable: bool) -> Result<Reply> {
        if self.handles.len() >= 8 {
            return Ok(Reply::failure(u32::MAX, 4));
        }
        if self.handles.values().any(|file| file.name == name && (writable || file.writable)) {
            return Ok(Reply::failure(u32::MAX, 32));
        }
        let data = if writable {
            Arc::new(SaveBytes::default())
        } else if let Some(data) = self.files.get(&name) {
            data.clone()
        } else {
            return Ok(Reply::failure(u32::MAX, 2));
        };
        let (next, end) = if writable {
            (&mut self.next_write, WRITE_END)
        } else {
            (&mut self.next_read, HANDLE_END)
        };
        let handle = *next;
        *next = next.checked_add(1).filter(|next| *next < end)
            .ok_or("Session save handles exhausted")?;
        if writable {
            rbo_diagnostics::line(format_args!("RBO_ONLINE save_open name={name} handle={handle:08x} scope=session"));
        }
        self.handles.insert(handle, SaveHandle { name, data, position: 0, writable });
        Ok(Reply::value(handle))
    }

    #[cfg(test)]
    pub(crate) fn invoke(&mut self, request: &Request) -> Result<Option<Reply>> { self.invoke_at(request, 0) }

    pub(crate) fn invoke_at(&mut self, request: &Request, frame: u64) -> Result<Option<Reply>> {
        let write_name = match request {
            Request::OpenCharacterWrite { slot } if (1..=if self.owners == 0 {99} else {(self.owners * 15) as u8}).contains(slot) =>
                Some(character_name(*slot)),
            Request::OpenReplayWrite { name }
                if crate::replay_saves::name(&format!(r".\Data\SaveData\{name}")).as_ref() == Some(name) =>
                Some(name.clone()),
            Request::OpenGalleryWrite { name }
                if crate::gallery_saves::name(&format!(r".\Data\SaveData\{name}")).as_ref() == Some(name) =>
                Some(name.clone()),
            Request::OpenAreaRecordWrite => Some(crate::replay_saves::AREA_RECORD_NAME.into()),
            Request::OpenKeyConfigWrite => Some("KeyConfig.cdt".into()),
            Request::OpenCharacterWrite { .. } | Request::OpenReplayWrite { .. } | Request::OpenGalleryWrite { .. } =>
                return Err("Invalid session save name".into()),
            _ => None,
        };
        if let Some(name) = write_name {
            return self.open(name, true).map(Some);
        }
        if let Request::OpenRead { path, share, flags } = request {
            let Some(name) = save_name(path) else { return Ok(None); };
            if share & !7 != 0 || flags & !0x08000080 != 0 {
                return Err("Unreviewed online save open flags".into());
            }
            return self.open(name, false).map(Some);
        }
        if let Request::SetCharacterAttributes { slot, attributes } = request {
            if *attributes != 0x80 { return Err("Unsupported session character attributes".into()); }
            let reply = if self.files.contains_key(&character_name(*slot)) {
                Reply::value(1)
            } else { Reply::failure(0, 2) };
            return Ok(Some(reply));
        }
        if let Request::DeleteCharacter { slot } = request {
            let name = character_name(*slot);
            let reply = if self.handles.values().any(|file| file.name == name) {
                Reply::failure(0, 32)
            } else if self.files.remove(&name).is_some() {
                Reply::value(1)
            } else { Reply::failure(0, 2) };
            return Ok(Some(reply));
        }
        let handle = match request {
            Request::ReadFile { handle, .. } | Request::WriteFile { handle, .. }
            | Request::FileSize { handle, .. } | Request::SeekFile { handle, .. }
            | Request::CloseHandle { handle } => *handle,
            _ => return Ok(None),
        };
        if !(HANDLE_START..HANDLE_END).contains(&handle) && !(WRITE_START..WRITE_END).contains(&handle) {
            return Ok(None);
        }
        let Some(file) = self.handles.get_mut(&handle) else {
            let mut reply = Reply::failure(
                if matches!(request, Request::FileSize { .. } | Request::SeekFile { .. }) {
                    u32::MAX
                } else { 0 }, 6,
            );
            if let Request::ReadFile { read_count, .. } | Request::WriteFile { written: read_count, .. } = request {
                reply.writes.push(Write { address: *read_count, bytes: 0u32.to_le_bytes().to_vec() });
            }
            return Ok(Some(reply));
        };
        let reply = match request {
            Request::ReadFile { destination, count, read_count, .. } => {
                if file.writable { return Ok(Some(Reply::failure(0, 5))); }
                let bytes = &file.data.bytes;
                let start = file.position.min(bytes.len() as u64) as usize;
                let n = (*count as usize).min(bytes.len() - start);
                let mut reply = Reply::with_bytes(1, *read_count, (n as u32).to_le_bytes().to_vec());
                if n != 0 {
                    reply.writes.push(Write { address: *destination, bytes: bytes[start..start + n].to_vec() });
                }
                file.position += n as u64;
                reply
            }
            Request::WriteFile { bytes, written, .. } => {
                if !file.writable { return Ok(Some(Reply::failure(0, 5))); }
                let Some(end) = file.position.checked_add(bytes.len() as u64)
                    .filter(|end| *end <= size_limit(&file.name) as u64) else {
                    return Ok(Some(Reply::failure(0, 87)));
                };
                if !bytes.is_empty() {
                    let data = Arc::make_mut(&mut file.data);
                    let end = end as usize;
                    data.bytes.resize(data.bytes.len().max(end), 0);
                    data.bytes[file.position as usize..end].copy_from_slice(bytes);
                    data.digest = OnceLock::new();
                    file.position = end as u64;
                }
                Reply::with_bytes(1, *written, (bytes.len() as u32).to_le_bytes().to_vec())
            }
            Request::FileSize { high, .. } => {
                let length = file.data.bytes.len() as u32;
                if *high == 0 { Reply::value(length) }
                else { Reply::with_bytes(length, *high, 0u32.to_le_bytes().to_vec()) }
            }
            Request::SeekFile { distance, high, method, .. } => {
                let base = match method {
                    0 => 0,
                    1 => file.position,
                    2 => file.data.bytes.len() as u64,
                    _ => return Ok(Some(Reply::failure(u32::MAX, 87))),
                };
                let limit = if file.writable { size_limit(&file.name) as u64 } else { i64::MAX as u64 };
                let Some(next) = base.checked_add_signed(*distance).filter(|next| *next <= limit) else {
                    return Ok(Some(Reply::failure(u32::MAX, 131)));
                };
                file.position = next;
                if *high == 0 { Reply::value(next as u32) }
                else { Reply::with_bytes(next as u32, *high, ((next >> 32) as u32).to_le_bytes().to_vec()) }
            }
            Request::CloseHandle { .. } => {
                let file = self.handles.remove(&handle).unwrap();
                if file.writable {
                    let bytes = &file.data.bytes;
                    if file.name == crate::replay_saves::AREA_RECORD_NAME &&
                        (bytes.len() != 0xd9c || !bytes.starts_with(&1u32.to_le_bytes())) {
                        return Ok(Some(Reply::failure(0, 5)));
                    }
                    if file.name == "KeyConfig.cdt" &&
                        (bytes.len() != 328 || !bytes.starts_with(&0u32.to_le_bytes())) {
                        return Ok(Some(Reply::failure(0, 5)));
                    }
                    if self.owners != 0 || self.local_progress {
                        if let Some(virtual_slot) = crate::character_saves::slot(&format!(r".\Data\SaveData\{}", file.name)) {
                            if virtual_slot == 0 || usize::from(virtual_slot) > self.owners.max(1) * 15 || record_digest(bytes).is_err() {
                                return Ok(Some(Reply::failure(0, 5)));
                            }
                            let previous = self.files.get(&file.name).map(|old| record_digest(&old.bytes)).transpose()?;
                            let updated = record_digest(bytes)?;
                            if previous != Some(updated) {
                                self.changes.push(CharacterSaveUpdate {frame,
                                    owner: usize::from(virtual_slot - 1) / 15,
                                    slot: (virtual_slot - 1) % 15 + 1,
                                    previous, bytes: bytes.clone()});
                            }
                        }
                    }
                    self.files.insert(file.name, file.data);
                }
                Reply::value(1)
            }
            _ => unreachable!(),
        };
        Ok(Some(reply))
    }
}

#[cfg(test)]
#[test]
fn virtual_character_files_restore_cursor_without_touching_local_saves() {
    use crate::Request;
    let files = vec![fixture(42, 1), fixture(43, 2)];
    let mut store = SessionCharacters::new(files.clone()).unwrap();
    let open = |slot| Request::OpenRead {
        path: format!(".\\Data\\SaveData\\chr_data{slot:02}.sav"),
        share: 1,
        flags: 0x80,
    };
    let handle = store.invoke(&open(2)).unwrap().unwrap().value;
    let read = Request::ReadFile {
        handle,
        destination: 100,
        count: 12,
        read_count: 200,
    };
    let first = store.invoke(&read).unwrap().unwrap();
    assert_eq!(first.writes[1].bytes, files[1][..12]);
    let checkpoint = store.clone();
    let second = store.invoke(&read).unwrap().unwrap();
    store.invoke(&Request::CloseHandle { handle }).unwrap();
    store = checkpoint;
    assert_eq!(
        store.invoke(&read).unwrap().unwrap().writes[1].bytes,
        second.writes[1].bytes
    );
    assert_eq!(store.invoke(&open(3)).unwrap().unwrap().value, u32::MAX);
}


#[cfg(test)]
#[test]
fn session_save_families_restore_partial_writes_and_keep_profiles_isolated() {
    let initial = fixture(42, 1);
    let updated = fixture(43, 2);
    let mut store = SessionCharacters::new(vec![initial.clone()]).unwrap();
    let cases = [
        (Request::OpenCharacterWrite { slot: 1 }, character_name(1), updated.clone()),
        (Request::OpenReplayWrite { name: "Replay.rep".into() }, "Replay.rep".into(), vec![7; 1300388]),
        (Request::OpenGalleryWrite { name: "GameCG00_02.cg".into() }, "GameCG00_02.cg".into(), vec![9; 138240]),
        (Request::OpenAreaRecordWrite, crate::replay_saves::AREA_RECORD_NAME.into(), {
            let mut bytes = vec![0; 0xd9c]; bytes[0] = 1; bytes
        }),
        (Request::OpenKeyConfigWrite, "KeyConfig.cdt".into(), vec![0; 328]),
    ];
    let state_hash = |store: &SessionCharacters| {
        let mut hash = Sha256::new();
        store.update_hash(&mut hash);
        hash.finalize()
    };
    for (request, name, bytes) in cases {
        let handle = store.invoke(&request).unwrap().unwrap().value;
        let split = bytes.len() / 2;
        let write = |store: &mut SessionCharacters, bytes: &[u8]| {
            let result = store.invoke(&Request::WriteFile {
                handle, bytes: bytes.to_vec(), written: 100,
            }).unwrap().unwrap();
            assert_eq!(result.value, 1);
            assert_eq!(result.writes[0].bytes, (bytes.len() as u32).to_le_bytes());
        };
        write(&mut store, &bytes[..split]);
        let checkpoint = store.clone();
        let close = |store: &mut SessionCharacters| {
            assert_eq!(store.invoke(&Request::CloseHandle { handle }).unwrap().unwrap().value, 1);
        };
        write(&mut store, &bytes[split..]);
        close(&mut store);
        let hash = state_hash(&store);
        store = checkpoint;
        write(&mut store, &bytes[split..]);
        close(&mut store);
        assert_eq!(hash, state_hash(&store));
        let handle = store.invoke(&Request::OpenRead {
            path: format!(r".\Data\SaveData\{name}"), share: 1, flags: 0x80,
        }).unwrap().unwrap().value;
        let read = store.invoke(&Request::ReadFile {
            handle, destination: 200, count: bytes.len() as u32, read_count: 100,
        }).unwrap().unwrap();
        assert_eq!(read.writes[1].bytes, bytes);
        store.invoke(&Request::CloseHandle { handle }).unwrap();
    }
    assert_eq!(store.record_digest(0), Some(record_digest(&updated).unwrap()));
    assert_ne!(store.record_digest(0), Some(record_digest(&initial).unwrap()));
    assert!(store.invoke(&Request::OpenReplayWrite { name: "..\\Replay.rep".into() }).is_err());
}

#[cfg(test)]
#[test]
fn optional_title_demo_replays_are_session_local_and_missing() {
    let mut store = SessionCharacters::new(vec![fixture(42, 1)]).unwrap();
    for index in 0..=6 {
        let reply = store.invoke(&Request::OpenRead {
            path: format!(r".\Data\SaveData\DemoReplay{index:02}.rep"),
            share: 1, flags: 0x80,
        }).unwrap().unwrap();
        assert_eq!(reply.value, u32::MAX);
    }
    assert!(save_name(r".\Data\SaveData\DemoReplay07.rep").is_none());
    assert!(save_name(r".\Data\SaveData\DemoReplay+0.rep").is_none());
}


#[cfg(test)]
#[test]
fn original_local_slots_and_solo_progress() {
    use super::connection::CharacterOffer;
    let initial = fixture(18, 17);
    let updated = fixture(19, 17);
    let catalog = [CharacterOffer { save_slot: 15, bytes: initial.clone() }];
    for persist in [true, false] {
        let mut store = SessionCharacters::with_local_slots(&catalog, persist).unwrap();
        assert!(!store.has_owner_namespaces());
        assert!(store.record_digest(0).is_none());
        assert_eq!(store.record_digest(14), Some(record_digest(&initial).unwrap()));
        let handle = store.invoke_at(&Request::OpenCharacterWrite { slot: 15 }, 10).unwrap().unwrap().value;
        assert_eq!(store.invoke_at(&Request::WriteFile { handle, bytes: updated.clone(), written: 0x100 }, 10).unwrap().unwrap().value, 1);
        assert_eq!(store.invoke_at(&Request::CloseHandle { handle }, 10).unwrap().unwrap().value, 1);
        assert!(store.take_confirmed(10, 0).is_empty());
        let updates = store.take_confirmed(11, 0);
        assert_eq!(updates.len(), usize::from(persist));
        if persist {
            assert_eq!(updates[0].slot, 15);
            assert_eq!(updates[0].bytes, updated);
        }
        assert!(store.take_confirmed(11, 0).is_empty());
    }
}

#[cfg(test)]
#[test]
fn owner_catalog_paths_and_confirmed_progress_are_isolated() {
    use super::connection::CharacterOffer;
    use crate::{Memory,Permission};
    let catalogs: Vec<Vec<CharacterOffer>> = (0..3).map(|owner| {
        (1..=15).map(|save_slot| CharacterOffer {save_slot,bytes:fixture(100*owner+u32::from(save_slot),17+owner)}).collect()
    }).collect();
    let mut store = SessionCharacters::with_owner_catalogs(&catalogs).unwrap();
    let mut memory = Memory::default();
    memory.map(0x10000,4096,Permission::ReadWrite,"format call frame",&[]).unwrap();
    memory.map(0x494200,0x1018*3,Permission::ReadWrite,"selection objects",&[]).unwrap();
    let sp=0x10000;
    for owner in 0..3u32 {
        for slot in [1u8,15] {
            let index=u32::from(slot);
            let virtual_slot=owner*15+index;
            let expected=format!(r".\Data\SaveData\chr_data{virtual_slot:02}.sav");
            assert_eq!(store.record_digest((virtual_slot-1)as usize),Some(record_digest(&catalogs[owner as usize][usize::from(slot-1)].bytes).unwrap()));
            memory.write32(sp+1732,0x44ea91).unwrap();
            memory.write32(sp+1736,index-1).unwrap();
            memory.write32(sp+1740,0x2657c88+0x598*owner).unwrap();
            let reply=store.format_owner_path(&memory,sp,0x44e980,0,0x10300,index).unwrap();
            assert_eq!(reply.writes[0].bytes[..expected.len()],*expected.as_bytes());
            memory.write32(sp+1760,owner).unwrap();memory.write32(sp+1764,index-1).unwrap();
            let reply=store.format_owner_path(&memory,sp,0x44eb2c,0,0x10300,index).unwrap();
            assert_eq!(reply.writes[0].bytes[..expected.len()],*expected.as_bytes());
            let selection=0x494200+0x1018*owner;
            memory.write32(selection+4,owner).unwrap();
            memory.write32(sp+276,0x4075c7).unwrap();memory.write32(sp+280,index-1).unwrap();
            let reply=store.format_owner_path(&memory,sp,0x44ebdb,selection,0x10300,index).unwrap();
            assert_eq!(reply.writes[0].bytes[..expected.len()],*expected.as_bytes());
        }
    }
    assert!(store.format_owner_path(&memory,sp,0x44eb2c,0,0x10300,1).is_err());
    let save = |state: &mut SessionCharacters, slot, bytes:Vec<u8>, frame| {
        let handle=state.invoke_at(&Request::OpenCharacterWrite {slot},frame).unwrap().unwrap().value;
        let len=bytes.len();
        assert_eq!(state.invoke_at(&Request::WriteFile {handle,bytes,written:0x100},frame).unwrap().unwrap().value,1);
        assert!(len>0);
        state.invoke_at(&Request::CloseHandle {handle},frame).unwrap().unwrap().value
    };
    let baseline=store.clone();
    let local=fixture(900,3);let remote=fixture(901,7);
    assert_eq!(save(&mut store,16,local.clone(),10),1);
    assert_eq!(save(&mut store,1,remote.clone(),10),1);
    assert!(store.take_confirmed(10,1).is_empty());
    let speculative=store.clone();
    store=baseline;
    assert_ne!(store.record_digest(15),Some(record_digest(&local).unwrap()));
    assert!(store.take_confirmed(11,1).is_empty());
    store=speculative.clone();
    let updates=store.take_confirmed(11,1);
    assert_eq!(updates.len(),1);
    assert_eq!((updates[0].owner,updates[0].slot,updates[0].frame),(1,1,10));
    assert_eq!(updates[0].previous,Some(record_digest(&catalogs[1][0].bytes).unwrap()));
    assert_eq!(updates[0].bytes,local);
    assert!(store.take_confirmed(11,1).is_empty());
    // A resident rollback snapshot cannot resubmit confirmed local effects.
    let mut restored=speculative;restored.discard_confirmed(11);
    assert!(restored.take_confirmed(12,1).is_empty());
    assert_eq!(restored.record_digest(0),Some(record_digest(&remote).unwrap()));
    let old=restored.record_digest(15);
    assert_eq!(save(&mut restored,16,vec![0;1444],12),0);
    assert_eq!(restored.record_digest(15),old);
    // Creation in an empty, non-imported player namespace has no predecessor.
    let mut empty=SessionCharacters::with_owner_catalogs(&[Vec::new(),Vec::new(),Vec::new()]).unwrap();
    let created=fixture(902,13);
    assert_eq!(save(&mut empty,45,created.clone(),8),1);
    let changes=empty.take_confirmed(9,2);
    assert_eq!(changes.len(),1);
    assert_eq!((changes[0].owner,changes[0].slot,changes[0].previous),(2,15,None));
    assert_eq!(changes[0].bytes,created);
}
