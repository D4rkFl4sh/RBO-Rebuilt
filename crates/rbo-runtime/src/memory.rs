//! Group: guest memory. Virtual guest addresses never become host pointers.
use crate::Result;
pub const TEXTURE_LOCK_SHADOW: u32 = 0x7c000000;
pub const MAX_TEXTURE_LOCK_BYTES: usize = 8 * 1024 * 1024;
use serde::{Deserialize, Serialize};
use std::sync::Arc;


const PAGE_EMPTY: u32 = u32::MAX;
const PAGE_SHARED: u32 = 1 << 31;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Permission {
    ReadOnly,
    ReadWrite,
}

#[derive(Debug)]
pub struct Region {
    pub base: u32,
    pub name: String,
    pub permission: Permission,
    bytes: Vec<u8>,
    snapshot_pages: Option<TrackedPages>,
}

const SNAPSHOT_PAGE_BYTES: usize = 4096;
const SNAPSHOT_PAGES_PER_GROUP: usize = 64;
type SnapshotPage = Arc<[u8]>;
type PageTable = Arc<PageTableData>;

#[derive(Debug, Clone)]
struct SnapshotGroup {
    pages: Vec<SnapshotPage>,
    digest: std::sync::OnceLock<[u8; 32]>,
}

impl SnapshotGroup {
    fn digest(&self) -> &[u8; 32] {
        use sha2::Digest;
        self.digest.get_or_init(|| {
            let mut hash = sha2::Sha256::new();
            for page in &self.pages { hash.update(page); }
            hash.finalize().into()
        })
    }
}

// Copy only the top-level references and changed 64-page groups when an
// older snapshot still owns the table. A large guest heap no longer incurs
// a reference-count operation for every page on every capture.
#[derive(Debug, Clone)]
struct PageTableData {
    groups: Vec<Arc<SnapshotGroup>>,
    length: usize,
}
impl PageTableData {
    fn from_bytes(bytes: &[u8], transfer: &mut SnapshotTransfer) -> Self {
        let groups = bytes.chunks(SNAPSHOT_PAGE_BYTES * SNAPSHOT_PAGES_PER_GROUP)
            .map(|group| Arc::new(SnapshotGroup {
                pages: group.chunks(SNAPSHOT_PAGE_BYTES).map(|page| {
                    transfer.record(page.len());
                    Arc::from(page)
                }).collect(),
                digest: Default::default(),
            }))
            .collect();
        Self { groups, length: bytes.len().div_ceil(SNAPSHOT_PAGE_BYTES) }
    }
    fn len(&self) -> usize { self.length }
    fn page(&self, index: usize) -> &SnapshotPage {
        &self.groups[index / SNAPSHOT_PAGES_PER_GROUP].pages[index % SNAPSHOT_PAGES_PER_GROUP]
    }
    fn replace(&mut self, index: usize, page: SnapshotPage) {
        let group = Arc::make_mut(&mut self.groups[index / SNAPSHOT_PAGES_PER_GROUP]);
        group.pages[index % SNAPSHOT_PAGES_PER_GROUP] = page;
        group.digest.take();
    }
    fn iter(&self) -> impl Iterator<Item = &SnapshotPage> {
        self.groups.iter().flat_map(|group| group.pages.iter())
    }
}

#[derive(Debug)]
struct TrackedPages {
    pages: PageTable,
    dirty_flags: Vec<bool>,
    dirty: Vec<usize>,
}

impl TrackedPages {
    fn clean(pages: PageTable) -> Self {
        Self { dirty_flags: vec![false; pages.len()], pages, dirty: Vec::new() }
    }
    fn mark(&mut self, offset: usize, length: usize) {
        if length == 0 { return; }
        for page in offset / SNAPSHOT_PAGE_BYTES..=(offset + length - 1) / SNAPSHOT_PAGE_BYTES {
            if !self.dirty_flags[page] {
                self.dirty_flags[page] = true;
                self.dirty.push(page);
            }
        }
    }
    fn clear_dirty(&mut self) {
        for page in self.dirty.drain(..) {
            self.dirty_flags[page] = false;
        }
    }
}

/// Payload copied in one snapshot operation. Metadata and shared page-table
/// references are excluded from the guest byte payload counts.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SnapshotTransfer {
    pub pages: usize,
    pub bytes: usize,
}
impl SnapshotTransfer {
    fn record(&mut self, bytes: usize) {
        self.pages += 1;
        self.bytes += bytes;
    }
}

impl Region {
    #[inline]
    fn mark_snapshot_dirty(&mut self, offset: usize, length: usize) {
        if let Some(tracked) = &mut self.snapshot_pages {
            tracked.mark(offset, length);
        }
    }

    fn capture_pages(&mut self, transfer: &mut SnapshotTransfer) -> PageTable {
        let tracked = self.snapshot_pages.get_or_insert_with(|| {
            TrackedPages::clean(Arc::new(PageTableData::from_bytes(&self.bytes, transfer)))
        });
        for &index in &tracked.dirty {
            let start = index * SNAPSHOT_PAGE_BYTES;
            let end = (start + SNAPSHOT_PAGE_BYTES).min(self.bytes.len());
            let bytes = &self.bytes[start..end];
            // A marked store may have written the original value again.
            if tracked.pages.page(index).as_ref() != bytes {
                Arc::make_mut(&mut tracked.pages).replace(index, Arc::from(bytes));
                transfer.record(bytes.len());
            }
        }
        tracked.clear_dirty();
        tracked.pages.clone()
    }
}

// Atlas locks often replace just a few rows. Reuse SHA-256 chaining states
// only after comparing every preceding byte, even across surface changes.
// Keep at most one 512 KiB prefix per VM and never expose it to diagnostics.
#[derive(Default)]
struct TexturePrefix {
    previous: Vec<u8>,
    states: Vec<sha2::Sha256>,
    measurement: Option<(u64, u64, u64, std::time::Duration)>,
    snapshots: (u64, u64, std::time::Duration),
}

impl std::fmt::Debug for TexturePrefix {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TexturePrefix").field("bytes", &self.previous.len()).finish()
    }
}

impl TexturePrefix {
    fn digest(&mut self, bytes: &[u8]) -> String {
        use sha2::Digest;
        const BLOCK: usize = 8192;
        const LIMIT: usize = 512 * 1024;
        let started = self.measurement.as_ref().map(|_| std::time::Instant::now());
        let prefix = bytes.len().min(LIMIT) / BLOCK * BLOCK;
        let common = bytes[..prefix].chunks_exact(BLOCK)
            .zip(self.previous.chunks_exact(BLOCK))
            .take_while(|(a, b)| a == b).count();
        self.states.truncate(common);
        let mut hash = self.states.last().cloned().unwrap_or_default();
        let reused = common * BLOCK;
        self.previous.truncate(reused);
        for block in bytes[reused..prefix].chunks_exact(BLOCK) {
            hash.update(block);
            self.states.push(hash.clone());
            self.previous.extend_from_slice(block);
        }
        hash.update(&bytes[prefix..]);
        let result = format!("{:x}", hash.finalize());
        if let (Some((calls, total, skipped, elapsed)), Some(start)) = (&mut self.measurement, started) {
            *calls += 1;
            *total += bytes.len() as u64;
            *skipped += reused as u64;
            *elapsed += start.elapsed();
        }
        result
    }
}

#[derive(Debug, Default)]
pub struct Memory {
    regions: Vec<Region>,
    // Shared only between request construction and verification of the same
    // live shadow. Never trust a guest-supplied or caller-supplied digest.
    texture_sha: std::sync::OnceLock<String>,
    local_texture: Option<u32>,
    texture_prefix: std::sync::Mutex<TexturePrefix>,
    // Host-only 64 KiB page index. The high bit marks shared pages and the
    // remaining bits identify their contiguous range of sorted regions.
    // Every hit still checks the actual region bounds; quarantine and write
    // permissions are checked independently and are never cached away.
    page_regions: Vec<u32>,
    shared_page_regions: Vec<std::ops::Range<usize>>,
    total: usize,
    // Sorted disjoint nonempty intervals. Binary lookup preserves quarantine
    // without scanning hundreds of freed temporaries on every resource byte.
    released: Vec<(u32, u32)>,
    // A zero entry proves that a single-page access cannot hit quarantine.
    // Positive entries remain conservative and use the exact interval search.
    released_pages: Vec<u8>,
}

/// In-process snapshots share immutable pages across captures.
pub(crate) struct MemorySnapshot {
    worker_slots: u16,
    regions: Vec<SnapshotRegion>,
    released: Vec<(u32, u32)>,
    total: usize,
    transfer: SnapshotTransfer,
}

struct SnapshotRegion {
    base: u32,
    name: String,
    permission: Permission,
    length: usize,
    pages: PageTable,
}

impl SnapshotRegion {
    fn matches(&self, region: &Region) -> bool {
        self.base == region.base && self.length == region.bytes.len()
            && self.permission == region.permission && self.name == region.name
    }
    fn create_region(&self, transfer: &mut SnapshotTransfer) -> Result<Region> {
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(self.length).map_err(|e| e.to_string())?;
        for page in self.pages.iter() {
            bytes.extend_from_slice(page);
            transfer.record(page.len());
        }
        Ok(Region {
            base: self.base, name: self.name.clone(), permission: self.permission,
            bytes, snapshot_pages: Some(TrackedPages::clean(self.pages.clone())),
        })
    }
    fn restore_matching(&self, region: &mut Region, transfer: &mut SnapshotTransfer) {
        debug_assert!(self.matches(region));
        if let Some(tracked) = &mut region.snapshot_pages {
            // Unsaved stores must be restored even when the retained table
            // is identical. Skip shared groups when comparing history.
            for &index in &tracked.dirty {
                self.restore_page(index, &mut region.bytes, transfer);
            }
            if !Arc::ptr_eq(&tracked.pages, &self.pages) {
                for (group_index, (live, saved)) in tracked.pages.groups.iter()
                    .zip(&self.pages.groups).enumerate()
                {
                    if Arc::ptr_eq(live, saved) { continue; }
                    for (offset, (live_page, saved_page)) in live.pages.iter().zip(saved.pages.iter()).enumerate() {
                        if !Arc::ptr_eq(live_page, saved_page) {
                            self.restore_page(group_index * SNAPSHOT_PAGES_PER_GROUP + offset,
                                &mut region.bytes, transfer);
                        }
                    }
                }
            }
            tracked.clear_dirty();
            tracked.pages = self.pages.clone();
        } else {
            for index in 0..self.pages.len() {
                self.restore_page(index, &mut region.bytes, transfer);
            }
            region.snapshot_pages = Some(TrackedPages::clean(self.pages.clone()));
        }
    }
    fn restore_page(&self, index: usize, bytes: &mut [u8], transfer: &mut SnapshotTransfer) {
        let page = self.pages.page(index);
        let start = index * SNAPSHOT_PAGE_BYTES;
        let destination = &mut bytes[start..start + page.len()];
        if destination != page.as_ref() {
            destination.copy_from_slice(page);
            transfer.record(page.len());
        }
    }
}

impl MemorySnapshot {
    pub(crate) fn update_hash(&self, hash: &mut sha2::Sha256) {
        use sha2::Digest;
        hash.update((self.regions.len() as u64).to_le_bytes());
        for region in &self.regions {
            hash.update(region.base.to_le_bytes());
            hash.update([u8::from(region.permission == Permission::ReadWrite)]);
            hash.update((region.name.len() as u64).to_le_bytes());
            hash.update(region.name.as_bytes());
            hash.update((region.length as u64).to_le_bytes());
            // Immutable groups retain their digest across snapshot and
            // rollback history. Only changed groups must be hashed again.
            for group in &region.pages.groups {
                hash.update(group.digest());
            }
        }
        hash.update((self.released.len() as u64).to_le_bytes());
        for (address, length) in &self.released {
            hash.update(address.to_le_bytes());
            hash.update(length.to_le_bytes());
        }
    }

    /// Digest region contents using the already-cached page-group hashes.
    /// No guest bytes, region names or local filesystem paths leave the owner.
    #[cfg(feature = "online-experiment")]
    pub(crate) fn checkpoint_regions(&self) -> Vec<(u32, u64, [u8; 32])> {
        self.regions.iter().flat_map(|region| {
            region.pages.groups.iter().enumerate().map(move |(index, group)| {
                let offset = index * SNAPSHOT_PAGE_BYTES * SNAPSHOT_PAGES_PER_GROUP;
                let length = (region.length - offset)
                    .min(SNAPSHOT_PAGE_BYTES * SNAPSHOT_PAGES_PER_GROUP);
                (region.base + offset as u32, length as u64, *group.digest())
            })
        }).take(1024).collect()
    }

    /// Hash bounded spans of a captured region for divergence diagnosis.
    /// Never expose source bytes through the checkpoint protocol.
    #[cfg(feature = "online-experiment")]
    pub(crate) fn checkpoint_span_hashes(&self, base: u32, length: u32, chunk: usize) -> Result<Vec<[u8; 16]>> {
        use sha2::Digest;
        if length == 0 || length as usize > SNAPSHOT_PAGE_BYTES * SNAPSHOT_PAGES_PER_GROUP
            || !matches!(chunk, 4 | 16 | SNAPSHOT_PAGE_BYTES) {
            return Err("Invalid checkpoint diagnostic span".into());
        }
        let end = u64::from(base) + u64::from(length);
        let region = self.regions.iter().find(|region| base >= region.base
            && end <= u64::from(region.base) + region.length as u64)
            .ok_or("Unknown checkpoint diagnostic span")?;
        let offset = (base - region.base) as usize;
        if offset % chunk != 0 { return Err("Unaligned checkpoint diagnostic span".into()); }
        let mut hashes = Vec::with_capacity((length as usize).div_ceil(chunk));
        let end = offset + length as usize;
        for position in (offset..end).step_by(chunk) {
            let page = region.pages.page(position / SNAPSHOT_PAGE_BYTES);
            let start = position % SNAPSHOT_PAGE_BYTES;
            let count = (end - position).min(chunk);
            let digest = sha2::Sha256::digest(&page[start..start + count]);
            hashes.push(digest[..16].try_into().unwrap());
        }
        Ok(hashes)
    }

    /// Local-only aligned candidate references in the original writable image.
    #[cfg(feature = "online-experiment")]
    pub(crate) fn checkpoint_image_references(&self, pointer: u32) -> Vec<u32> {
        let target = pointer.to_le_bytes();
        let mut references = Vec::new();
        for region in &self.regions {
            if region.base < 0x00400000 || region.base >= 0x03000000 || region.permission != Permission::ReadWrite {
                continue;
            }
            for (page_index, page) in region.pages.iter().enumerate() {
                for (word_index, word) in page.chunks_exact(4).enumerate() {
                    if word == target {
                        references.push(region.base + (page_index * SNAPSHOT_PAGE_BYTES + word_index * 4) as u32);
                        if references.len() == 16 { return references; }
                    }
                }
            }
        }
        references
    }

    pub(crate) fn bytes(&self) -> usize { self.total }
    pub(crate) fn worker_slots(&self) -> u16 { self.worker_slots }
    pub(crate) fn transfer(&self) -> SnapshotTransfer { self.transfer }
}

impl Memory {
    #[cfg(feature = "online-experiment")]
    pub(crate) fn rollback_shadow_layout(&self) -> (Option<usize>, std::collections::BTreeMap<u32,usize>) {
        let mut texture=None; let mut audio=std::collections::BTreeMap::new();
        for region in &self.regions {
            if region.name == "rollback texture lock shadow" { texture=Some(region.bytes.len()); }
            if region.name == "rollback audio lock shadow" { audio.insert(region.base,region.bytes.len()); }
        }
        (texture,audio)
    }
    pub(crate) fn check_isolated_snapshot_boundary(&self) -> Result<()> {
        self.check_owned_snapshot_boundary(0)
    }

    /// A cooperative execution owner must account for every worker stack
    /// and TEB. Native texture/audio leases cannot be copied safely.
    pub(crate) fn check_owned_snapshot_boundary(&self, worker_slots: u16) -> Result<()> {
        if self.local_texture.is_some() || self.regions.iter().any(|region|
            (region.base == TEXTURE_LOCK_SHADOW && region.name != "rollback texture lock shadow") || region.name == "host audio lock shadow")
        {
            return Err("Snapshot requires a guest without active native leases".into());
        }
        let mut stacks = 0u16;
        let mut tebs = 0u16;
        for region in &self.regions {
            let (base, stride, size, mask) = match region.name.as_str() {
                "thread stack" => (0x60000000, 0x20000, 0x10000, &mut stacks),
                "thread TEB" => (0x68000000, 0x2000, 0x1000, &mut tebs),
                _ => continue,
            };
            let delta = region.base.checked_sub(base).ok_or("Invalid worker mapping")?;
            if delta % stride != 0 || delta / stride >= 16 || region.bytes.len() != size
                || region.permission != Permission::ReadWrite
            {
                return Err("Invalid worker mapping".into());
            }
            *mask |= 1 << (delta / stride);
        }
        if stacks != worker_slots || tebs != worker_slots {
            return Err("Snapshot worker mappings differ from the execution owner".into());
        }
        Ok(())
    }

    pub(crate) fn capture_isolated_snapshot(&mut self, maximum_bytes: usize) -> Result<MemorySnapshot> {
        self.check_isolated_snapshot_boundary()?;
        self.capture_owned_snapshot(maximum_bytes, 0)
    }

    pub(crate) fn capture_owned_snapshot(&mut self, maximum_bytes: usize, worker_slots: u16) -> Result<MemorySnapshot> {
        if self.total > maximum_bytes {
            return Err("Snapshot exceeds configured memory budget".into());
        }
        self.check_owned_snapshot_boundary(worker_slots)?;
        let mut transfer = SnapshotTransfer::default();
        let regions = self.regions.iter_mut().map(|region| {
            let pages = region.capture_pages(&mut transfer);
            SnapshotRegion { base: region.base, name: region.name.clone(),
                permission: region.permission, length: region.bytes.len(), pages }
        }).collect();
        Ok(MemorySnapshot {
            worker_slots,
            regions,
            released: self.released.clone(),
            total: self.total,
            transfer,
        })
    }

    pub(crate) fn restore_isolated_snapshot(&mut self, snapshot: &MemorySnapshot) -> Result<SnapshotTransfer> {
        if snapshot.worker_slots != 0 {
            return Err("Isolated restore cannot install worker mappings".into());
        }
        self.restore_owned_snapshot(snapshot, 0)
    }

    pub(crate) fn restore_owned_snapshot(&mut self, snapshot: &MemorySnapshot, current_worker_slots: u16) -> Result<SnapshotTransfer> {
        self.check_owned_snapshot_boundary(current_worker_slots)?;
        let mut transfer = SnapshotTransfer::default();
        let same_layout = self.regions.len() == snapshot.regions.len()
            && snapshot.regions.iter().zip(&self.regions).all(|(saved, live)| saved.matches(live));
        if same_layout {
            for (saved, live) in snapshot.regions.iter().zip(&mut self.regions) {
                saved.restore_matching(live, &mut transfer);
            }
        } else {
            // Prepare only newly required mappings before changing existing
            // ones. Retain matching regions even if another mapping changed.
            let mut replacements = Vec::with_capacity(snapshot.regions.len());
            for saved in &snapshot.regions {
                let existing = self.regions.binary_search_by_key(&saved.base, |r| r.base)
                    .ok().is_some_and(|index| saved.matches(&self.regions[index]));
                replacements.push(if existing { None } else { Some(saved.create_region(&mut transfer)?) });
            }
            let mut previous: std::collections::BTreeMap<_, _> =
                std::mem::take(&mut self.regions).into_iter().map(|r| (r.base, r)).collect();
            self.regions = snapshot.regions.iter().zip(replacements).map(|(saved, new)| {
                if let Some(region) = new { return region; }
                let mut region = previous.remove(&saved.base).expect("prechecked snapshot region");
                saved.restore_matching(&mut region, &mut transfer);
                region
            }).collect();
            self.reindex();
        }
        self.total = snapshot.total;
        if self.released != snapshot.released {
            self.released = snapshot.released.clone();
            self.released_pages.clear();
            for (address, size) in snapshot.released.iter().copied() {
                self.mark_released_pages(address, size);
            }
        }
        self.texture_sha.take();
        self.texture_prefix = Default::default();
        Ok(transfer)
    }

    /// Attempt a whole-span RAM copy. On any failed precondition, leave memory
    /// untouched so the caller can retain precise per-iteration fault effects.
    pub(crate) fn try_copy_disjoint(&mut self, source: u32, destination: u32, bytes: u32) -> bool {
        let len = bytes as usize;
        if bytes == 0
            || !(u64::from(source) + u64::from(bytes) <= u64::from(destination)
                || u64::from(destination) + u64::from(bytes) <= u64::from(source))
        {
            return false;
        }
        let Ok((si, so)) = self.locate(source, len) else {
            return false;
        };
        let Ok((di, doff)) = self.locate(destination, len) else {
            return false;
        };
        if self.regions[di].permission != Permission::ReadWrite {
            return false;
        }
        self.invalidate_texture_write(destination);
        self.regions[di].mark_snapshot_dirty(doff, len);
        if si == di {
            self.regions[si].bytes.copy_within(so..so + len, doff);
        } else if si < di {
            let (left, right) = self.regions.split_at_mut(di);
            right[0].bytes[doff..doff + len].copy_from_slice(&left[si].bytes[so..so + len]);
        } else {
            let (left, right) = self.regions.split_at_mut(si);
            left[di].bytes[doff..doff + len].copy_from_slice(&right[0].bytes[so..so + len]);
        }
        true
    }
    pub(crate) fn try_fill_pattern(
        &mut self,
        destination: u32,
        bytes: u32,
        pattern: &[u8],
    ) -> bool {
        if bytes == 0 || pattern.is_empty() || bytes as usize % pattern.len() != 0 {
            return false;
        }
        let Ok((i, o)) = self.locate(destination, bytes as usize) else {
            return false;
        };
        if self.regions[i].permission != Permission::ReadWrite {
            return false;
        }
        self.invalidate_texture_write(destination);
        self.regions[i].mark_snapshot_dirty(o, bytes as usize);
        let dest = &mut self.regions[i].bytes[o..o + bytes as usize];
        if pattern.len() == 1 {
            dest.fill(pattern[0]);
        } else {
            for chunk in dest.chunks_exact_mut(pattern.len()) {
                chunk.copy_from_slice(pattern);
            }
        }
        true
    }
    fn reindex(&mut self) {
        self.page_regions.resize(65536, PAGE_EMPTY);
        self.page_regions.fill(PAGE_EMPTY);
        self.shared_page_regions.clear();
        self.index_from(0);
    }

    // The texture shadow starts on a page boundary. Sorted, disjoint regions
    // below it cannot share that page. Only the suffix changes indices on
    // insertion/removal. Include the old shadow extent when removing it.
    fn reindex_texture_suffix(&mut self, index: usize, size: u32) {
        let first = TEXTURE_LOCK_SHADOW as usize >> 16;
        let end = u64::from(TEXTURE_LOCK_SHADOW) + u64::from(size);
        let end = self.regions.last().map_or(end, |r| {
            end.max(u64::from(r.base) + r.bytes.len() as u64)
        });
        self.page_regions.resize(65536, PAGE_EMPTY);
        self.page_regions[first..=((end - 1) >> 16) as usize].fill(PAGE_EMPTY);
        // Shared ranges are appended in page order by index_from.
        let keep = self.shared_page_regions.partition_point(|range| range.start < index);
        self.shared_page_regions.truncate(keep);
        self.index_from(index);
    }

    fn index_from(&mut self, start: usize) {
        for (index, region) in self.regions.iter().enumerate().skip(start) {
            let first = region.base as usize >> 16;
            let last = ((u64::from(region.base) + region.bytes.len() as u64 - 1) >> 16) as usize;
            for entry in &mut self.page_regions[first..=last] {
                if *entry == PAGE_EMPTY {
                    // map() reserves the high index bit for shared pages.
                    *entry = index as u32;
                } else if *entry & PAGE_SHARED == 0 {
                    let first = *entry as usize;
                    *entry = PAGE_SHARED | self.shared_page_regions.len() as u32;
                    self.shared_page_regions.push(first..index + 1);
                } else {
                    self.shared_page_regions[(*entry & !PAGE_SHARED) as usize].end = index + 1;
                }
            }
        }
    }
    pub fn map(
        &mut self,
        base: u32,
        size: u32,
        permission: Permission,
        name: &str,
        initial: &[u8],
    ) -> Result<()> {
        let end = u64::from(base) + u64::from(size);
        if size == 0 || end > (1u64 << 32) || initial.len() > size as usize {
            return Err(format!("Invalid region {name}"));
        }
        // The guest address range and overlap checks bound mapped storage.
        // The page index tag limits region count, not aggregate bytes.
        if self.regions.len() >= PAGE_SHARED as usize {
            return Err("Guest region index exhausted".into());
        }
        self.total.checked_add(size as usize).ok_or("Map size overflow")?;
        let index = self.regions.partition_point(|r| r.base < base);
        if (index > 0 && {
            let prev = &self.regions[index - 1];
            u64::from(prev.base) + prev.bytes.len() as u64 > u64::from(base)
        }) || self.regions.get(index).is_some_and(|next| u64::from(next.base) < end) {
            return Err(format!("Overlapping guest region {name}"));
        }
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(size as usize)
            .map_err(|error| format!("Unable to allocate guest region {name}: {error}"))?;
        bytes.extend_from_slice(initial);
        bytes.resize(size as usize, 0);
        self.regions.insert(index, Region {
            base,
            name: name.into(),
            permission,
            bytes,
            snapshot_pages: None,
        });
        if base == TEXTURE_LOCK_SHADOW {
            self.local_texture = None;
            self.texture_sha.take();
            self.reindex_texture_suffix(index, size);
        } else {
            self.reindex();
        }
        self.total += size as usize;
        Ok(())
    }
    #[inline]
    fn locate(&self, address: u32, size: usize) -> Result<(usize, usize)> {
        let end = u64::from(address) + size as u64;
        if end > (1u64 << 32) {
            return Err(Self::wrap_error(address, size));
        }
        if size != 0 {
            let page = address as usize >> 16;
            let one_page = page == ((end - 1) >> 16) as usize;
            let clean = one_page && self.released_pages.get(page) == Some(&0);
            if !clean && !self.released.is_empty() {
                self.check_quarantine(address, end)?;
            }
            if let Some(&index) = self.page_regions.get(page) {
                if let Some(region) = self.regions.get(index as usize) {
                    if address >= region.base
                        && end <= u64::from(region.base) + region.bytes.len() as u64
                    {
                        return Ok((index as usize, (address - region.base) as usize));
                    }
                }
            }
        }
        self.locate_region_slow(address, size, end)
    }

    fn locate_shared_page(&self, entry: u32, address: u32, end: u64) -> Option<(usize, usize)> {
        let range = &self.shared_page_regions[(entry & !PAGE_SHARED) as usize];
        let candidates = &self.regions[range.clone()];
        let local_index = if candidates.len() <= 4 {
            candidates
                .iter()
                .rposition(|region| region.base <= address)?
        } else {
            candidates
                .partition_point(|region| region.base <= address)
                .checked_sub(1)?
        };
        let region = &candidates[local_index];
        if end <= u64::from(region.base) + region.bytes.len() as u64 {
            return Some((range.start + local_index, (address - region.base) as usize));
        }
        None
    }
    #[cold]
    fn wrap_error(address: u32, size: usize) -> String {
        format!("Guest address wraps: {address:08x}+{size}")
    }
    fn check_quarantine(&self, address: u32, end: u64) -> Result<()> {
        if self
            .released
            .first()
            .is_some_and(|&(base, _)| end > u64::from(base))
            && self
                .released
                .last()
                .is_some_and(|&(base, len)| u64::from(address) < u64::from(base) + u64::from(len))
        {
            let index = self
                .released
                .partition_point(|&(base, _)| u64::from(base) < end);
            if index > 0 {
                let (base, len) = self.released[index - 1];
                if u64::from(address) < u64::from(base) + u64::from(len) {
                    return Err(
                        "Access after guest release is outside the bounded allocator contract"
                            .into(),
                    );
                }
            }
        }
        Ok(())
    }
    #[cold]
    fn locate_region_slow(&self, address: u32, size: usize, end: u64) -> Result<(usize, usize)> {
        // A nonempty access can only belong to a region intersecting its
        // first page, even if that region extends into later pages.
        if size != 0 {
            let page = address as usize >> 16;
            let entry = self.page_regions.get(page).copied().unwrap_or(PAGE_EMPTY);
            if entry != PAGE_EMPTY && entry & PAGE_SHARED != 0 {
                if let Some(hit) = self.locate_shared_page(entry, address, end) {
                    return Ok(hit);
                }
            } else {
                // Retain the general search for partial pages and unindexed maps.
                let next = self.regions.partition_point(|region| region.base <= address);
                if next != 0 {
                    let index = next - 1;
                    let region = &self.regions[index];
                    if end <= u64::from(region.base) + region.bytes.len() as u64 {
                        return Ok((index, (address - region.base) as usize));
                    }
                }
            }
            return Err(format!("Unmapped or cross-region guest access: {address:08x}+{size}"));
        }
        self.regions.iter().enumerate().find_map(|(i,r)|{
            (address>=r.base&&end<=u64::from(r.base)+r.bytes.len()as u64).then_some((i,address.wrapping_sub(r.base)as usize))
        }).ok_or_else(||format!("Unmapped or cross-region guest access: {address:08x}+{size}"))
    }

    fn mark_released_pages(&mut self, address: u32, size: u32) {
        if size == 0 {
            return;
        }
        self.released_pages.resize(65536, 0);
        let first = (address >> 16) as usize;
        let last = ((u64::from(address) + u64::from(size) - 1) >> 16) as usize;
        self.released_pages[first..=last].fill(1);
    }
    fn refresh_released_pages(&mut self,address:u32,size:u32){
        // Reactivation can only clear protection within its own span. Refresh
        // those pages against the exact remaining intervals, not all65536 pages.
        let first=(address>>16)as usize;let last=((u64::from(address)+u64::from(size)-1)>>16)as usize;
        for page in first..=last{
            let base=(page as u64)<<16;let end=base+65536;
            let index=self.released.partition_point(|&(start,_)|u64::from(start)<end);
            self.released_pages[page]=(index>0&&{let(start,len)=self.released[index-1];u64::from(start)+u64::from(len)>base})as u8;
        }
    }
    #[inline]
    pub fn read(&self, address: u32, size: usize) -> Result<&[u8]> {
        let (i, o) = self.locate(address, size)?;
        Ok(&self.regions[i].bytes[o..o + size])
    }
    pub(crate) fn thread_slot_available(&self, index: u32) -> bool {
        if index >= 16 {
            return false;
        }
        let ranges: [(u32, u32); 2] = [
            (0x60000000 + index * 0x20000, 0x10000),
            (0x68000000 + index * 0x2000, 0x1000),
        ];
        ranges.iter().all(|(base, size)| {
            !self.regions.iter().any(|r| {
                u64::from(*base) < u64::from(r.base) + r.bytes.len() as u64
                    && u64::from(r.base) < u64::from(*base) + u64::from(*size)
            })
        })
    }
    pub(crate) fn map_thread_slot(&mut self, index: u32) -> Result<(u32, u32)> {
        if !self.thread_slot_available(index) || self.regions.len() > PAGE_SHARED as usize - 2 {
            return Err("Thread slot or guest region index unavailable".into());
        }
        let stack = 0x60000000 + index * 0x20000;
        let teb = 0x68000000 + index * 0x2000;
        self.map(stack, 0x10000, Permission::ReadWrite, "thread stack", &[])?;
        self.map(teb, 0x1000, Permission::ReadWrite, "thread TEB", &[])?;
        Ok((stack, teb))
    }
    pub(crate) fn retire_thread_slot(&mut self, index: u32) -> Result<()> {
        if index >= 16 {
            return Err("Unknown thread slot".into());
        }
        let expected = [
            (0x60000000 + index * 0x20000, 0x10000, "thread stack"),
            (0x68000000 + index * 0x2000, 0x1000, "thread TEB"),
        ];
        let mut found = vec![];
        for (base, size, name) in expected {
            found.push(
                self.regions
                    .iter()
                    .position(|r| {
                        r.base == base
                            && r.bytes.len() == size
                            && r.name == name
                            && r.permission == Permission::ReadWrite
                    })
                    .ok_or("Not an exact owned thread region")?,
            );
        }
        found.sort_unstable();
        for i in found.into_iter().rev() {
            self.total -= self.regions[i].bytes.len();
            self.regions.remove(i);
            self.reindex();
        }
        Ok(())
    }
    /// One owned texture lock at a time. No arbitrary guest mapping removal.
    pub fn map_texture_lock(&mut self, bytes: &[u8]) -> Result<()> {
        if bytes.is_empty() || bytes.len() > MAX_TEXTURE_LOCK_BYTES {
            return Err("Invalid texture lock size".into());
        }
        self.map(
            TEXTURE_LOCK_SHADOW,
            bytes.len() as u32,
            Permission::ReadWrite,
            "host texture lock shadow",
            bytes,
        )
    }
    /// A logical texture shadow owned by rollback can be snapshotted.
    #[cfg(feature = "online-experiment")]
    pub(crate) fn map_rollback_texture_lock(&mut self, bytes: &[u8]) -> Result<()> {
        if bytes.is_empty() || bytes.len() > MAX_TEXTURE_LOCK_BYTES { return Err("Invalid rollback texture lock size".into()); }
        self.map(TEXTURE_LOCK_SHADOW, bytes.len() as u32, Permission::ReadWrite, "rollback texture lock shadow", bytes)
    }
    #[cfg(feature = "online-experiment")]
    pub(crate) fn lease_rollback_audio_lock(&mut self, bytes: &[u8]) -> Result<u32> {
        self.lease_audio_lock_named(bytes, "rollback audio lock shadow")
    }
    #[cfg(feature = "online-experiment")]
    pub(crate) fn unmap_rollback_audio_lock(&mut self, base: u32, bytes: u32) -> Result<()> {
        self.unmap_audio_lock_named(base, bytes, "rollback audio lock shadow")
    }
    /// Opt in only for a live in-process texture. Failed/nested locks
    /// cannot change the owner of an existing mapping.
    pub fn map_local_texture_lock(&mut self, object: u32, bytes: &[u8]) -> Result<()> {
        self.map_texture_lock(bytes)?;
        self.local_texture = Some(object);
        Ok(())
    }

    pub fn is_local_texture(&self, object: u32) -> bool {
        self.local_texture == Some(object)
    }

    pub(crate) fn snapshot_texture(&self) -> Result<Box<[u8]>> {
        let bytes = self.texture_lock_bytes()?;
        let start = std::time::Instant::now();
        let snapshot = Box::<[u8]>::from(bytes);
        if let Ok(mut cache) = self.texture_prefix.lock() {
            if cache.measurement.is_some() {
                cache.snapshots.0 += 1;
                cache.snapshots.1 += bytes.len() as u64;
                cache.snapshots.2 += start.elapsed();
            }
        }
        Ok(snapshot)
    }

    pub(crate) fn take_snapshot_stats(&mut self) -> (u64, u64, std::time::Duration) {
        self.texture_prefix.get_mut().map(|cache| std::mem::take(&mut cache.snapshots)).unwrap_or_default()
    }

    pub fn texture_lock_bytes(&self) -> Result<&[u8]> {
        self.texture_lock_index()
            .map(|i| self.regions[i].bytes.as_slice())
            .ok_or("No owned texture lock mapping".into())
    }
    /// The host still checks the full lock length, ownership and permissions.
    /// All writable paths invalidate before exposing a mutable slice. A valid
    /// write cannot straddle mappings, so its start address suffices.
    #[inline]
    fn invalidate_texture_write(&mut self, address: u32) {
        if address.wrapping_sub(TEXTURE_LOCK_SHADOW) < MAX_TEXTURE_LOCK_BYTES as u32
            && self.texture_sha.get().is_some()
        {
            self.clear_texture_digest();
        }
    }
    #[cold]
    fn clear_texture_digest(&mut self) {
        self.texture_sha.take();
    }
    pub fn texture_lock_digest(&self) -> Result<&str> {
        let bytes = self.texture_lock_bytes()?;
        if bytes.len() > MAX_TEXTURE_LOCK_BYTES {
            return Err("Invalid texture lock length".into());
        }
        Ok(self.texture_sha.get_or_init(|| {
            match self.texture_prefix.lock() {
                Ok(mut cache) => cache.digest(bytes),
                Err(_) => crate::image::digest(bytes),
            }
        }).as_str())
    }
    pub(crate) fn profile_texture_hashes(&mut self, begin: bool) -> (u64, u64, u64, std::time::Duration) {
        let Ok(cache) = self.texture_prefix.get_mut() else { return Default::default() };
        let result = cache.measurement.take().unwrap_or_default();
        if begin { cache.measurement = Some(Default::default()); }
        result
    }
    fn texture_lock_index(&self) -> Option<usize> {
        let i = self.regions.binary_search_by_key(&TEXTURE_LOCK_SHADOW, |r| r.base).ok()?;
        let r = &self.regions[i];
        (matches!(r.name.as_str(), "host texture lock shadow" | "rollback texture lock shadow") && r.permission == Permission::ReadWrite).then_some(i)
    }
    pub fn unmap_texture_lock(&mut self, bytes: u32) -> Result<()> {
        let index = self.texture_lock_index()
            .filter(|&i| self.regions[i].bytes.len() == bytes as usize)
            .ok_or("Not the exact texture lock shadow")?;
        self.local_texture = None;
        self.texture_sha.take();
        self.regions.remove(index);
        self.reindex_texture_suffix(index, bytes);
        self.total -= bytes as usize;
        Ok(())
    }
    /// Only the host audio bridge may create this bounded writable shadow.
    /// Lifetime ends after successful native Unlock; arbitrary regions cannot
    /// be removed through this narrow interface.
    pub fn map_audio_lock(&mut self, bytes: &[u8]) -> Result<()> {
        if bytes.is_empty() || bytes.len() > crate::audio::MAX_BUFFER_BYTES as usize {
            return Err("Invalid audio shadow length".into());
        }
        self.map(
            crate::audio::LOCK_SHADOW,
            bytes.len() as u32,
            Permission::ReadWrite,
            "host audio lock shadow",
            bytes,
        )
    }
    pub fn unmap_audio_lock(&mut self, bytes: u32) -> Result<()> {
        self.unmap_audio_lock_at(crate::audio::LOCK_SHADOW, bytes)
    }
    /// Each outstanding native buffer Lock gets a separate, bounded lease.
    pub fn lease_audio_lock(&mut self, bytes: &[u8]) -> Result<u32> {
        self.lease_audio_lock_named(bytes, "host audio lock shadow")
    }
    fn lease_audio_lock_named(&mut self, bytes: &[u8], name: &str) -> Result<u32> {
        if bytes.is_empty() || bytes.len() > crate::audio::MAX_BUFFER_BYTES as usize {
            return Err("Invalid audio shadow length".into());
        }
        for slot in 0..8 {
            let base = crate::audio::LOCK_SHADOW + slot * crate::audio::MAX_BUFFER_BYTES;
            if self.regions.iter().any(|r| {
                u64::from(base) < u64::from(r.base) + r.bytes.len() as u64
                    && u64::from(r.base) < u64::from(base) + bytes.len() as u64
            }) {
                continue;
            }
            self.map(
                base,
                bytes.len() as u32,
                Permission::ReadWrite,
                name,
                bytes,
            )?;
            return Ok(base);
        }
        Err("Concurrent audio shadow capacity exhausted".into())
    }
    pub fn unmap_audio_lock_at(&mut self, base: u32, bytes: u32) -> Result<()> {
        self.unmap_audio_lock_named(base, bytes, "host audio lock shadow")
    }
    fn unmap_audio_lock_named(&mut self, base: u32, bytes: u32, name: &str) -> Result<()> {
        if base < crate::audio::LOCK_SHADOW
            || base >= TEXTURE_LOCK_SHADOW
            || (base - crate::audio::LOCK_SHADOW) % crate::audio::MAX_BUFFER_BYTES != 0
        {
            return Err("Invalid audio shadow identity".into());
        }
        let index = self
            .regions
            .iter()
            .position(|r| {
                r.base == base
                    && r.bytes.len() == bytes as usize
                    && r.name == name
                    && r.permission == Permission::ReadWrite
            })
            .ok_or("Not the exact audio lock shadow")?;
        self.regions.remove(index);
        self.reindex();
        self.total -= bytes as usize;
        Ok(())
    }
    /// Host callback scratch only: never remove a writable or partial region.
    pub fn unmap_readonly(&mut self, address: u32, size: u32) -> Result<()> {
        let index = self
            .regions
            .iter()
            .position(|r| {
                r.base == address
                    && r.bytes.len() == size as usize
                    && r.permission == Permission::ReadOnly
            })
            .ok_or("Not an exact read-only mapping")?;
        self.regions.remove(index);
        self.reindex();
        self.total -= size as usize;
        Ok(())
    }
    pub(crate) fn release_range(&mut self, address: u32, size: u32) -> Result<()> {
        self.validate_write(address, size as usize)?;
        // A zero-length release previously blocked no access. Do not insert an
        // empty interval inside a quarantined range and violate disjointness.
        if size != 0 {
            let index = self.released.partition_point(|&(base, _)| base < address);
            self.released.insert(index, (address, size));
            self.mark_released_pages(address, size);
        }
        Ok(())
    }
    /// At an agreed multiplayer scene boundary, remove stale bytes of
    /// released allocations. These spans are already inaccessible to guest
    /// code; the next lifetime starts from deterministic zero storage.
    #[cfg(feature = "online-experiment")]
    pub(crate) fn clear_released_at_online_start(&mut self) -> Result<usize> {
        let mut cleared = 0;
        for (address, length) in self.released.clone() {
            let end = u64::from(address) + u64::from(length);
            let (index, offset) = self.locate_region_slow(address, length as usize, end)?;
            let region = &mut self.regions[index];
            if region.permission != Permission::ReadWrite {
                return Err("Released allocation in read-only memory".into());
            }
            let bytes = &mut region.bytes[offset..offset + length as usize];
            if bytes.iter().any(|&byte| byte != 0) {
                bytes.fill(0);
                region.mark_snapshot_dirty(offset, length as usize);
                cleared += length as usize;
            }
        }
        Ok(cleared)
    }

    /// Allocator-only transition to a new lifetime. Require the entire span to
    /// be quarantined, including adjacent frees, before removing any protection.
    /// Bytes remain unspecified until the new owner initializes them.
    pub(crate) fn reactivate_range(&mut self, address: u32, size: u32) -> Result<()> {
        let end = u64::from(address) + u64::from(size);
        if size == 0 || end > (1u64 << 32) {
            return Err("Invalid heap reactivation extent".into());
        }
        if !self.regions.iter().any(|region| {
            region.permission == Permission::ReadWrite
                && address >= region.base
                && end <= u64::from(region.base) + region.bytes.len() as u64
        }) {
            return Err("Heap reactivation requires one writable mapping".into());
        }
        let mut cursor = u64::from(address);
        for &(base, len) in &self.released {
            let first = u64::from(base);
            let last = first + u64::from(len);
            if last <= cursor {
                continue;
            }
            if first > cursor {
                break;
            }
            cursor = last.min(end);
            if cursor == end {
                break;
            }
        }
        if cursor != end {
            return Err("Heap reactivation includes bytes that were not released".into());
        }
        let mut retained = Vec::with_capacity(self.released.len() + 1);
        for &(base, len) in &self.released {
            let first = u64::from(base);
            let last = first + u64::from(len);
            if last <= u64::from(address) || first >= end {
                retained.push((base, len));
                continue;
            }
            if base < address {
                retained.push((base, address - base));
            }
            if last > end {
                retained.push((end as u32, (last - end) as u32));
            }
        }
        self.released = retained;
        self.refresh_released_pages(address,size);
        Ok(())
    }
    pub fn validate_write(&self, address: u32, size: usize) -> Result<()> {
        let (i, _) = self.locate(address, size)?;
        if self.regions[i].permission != Permission::ReadWrite {
            return Err(format!(
                "Write to read-only guest region {}",
                self.regions[i].name
            ));
        }
        Ok(())
    }
    // Check the destination before rounding/popping. A failed FPU operation
    // must not dirty a snapshot page or invalidate a texture.
    #[inline]
    pub(crate) fn store_x87_word(&mut self, address:u32, convert:impl FnOnce()->Result<u32>) -> Result<()> {
        let (i,o) = self.locate(address,4)?;
        if self.regions[i].permission != Permission::ReadWrite {
            return Err(format!("Write to read-only guest region {}", self.regions[i].name));
        }
        let value = convert()?;
        self.invalidate_texture_write(address);
        let region = &mut self.regions[i];
        region.mark_snapshot_dirty(o,4);
        region.bytes[o..o+4].copy_from_slice(&value.to_le_bytes());
        Ok(())
    }
    // Expose fixed-width source stores to the caller's optimizer. All range,
    // quarantine and permission checks remain in locate()/this same body.
    #[inline]
    pub fn write(&mut self, address: u32, bytes: &[u8]) -> Result<()> {
        self.writable_bytes(address, bytes.len())?.copy_from_slice(bytes);
        Ok(())
    }

    /// Borrow two checked output spans in distinct guest mappings. A caller
    /// can commit both after every possible access fault has been ruled out.
    #[inline]
    pub(crate) fn distinct_write_spans(
        &mut self, first: (u32,usize), second: (u32,usize),
    ) -> Option<(&mut [u8], &mut [u8])> {
        let (a,x)=self.locate(first.0,first.1).ok()?;
        let (b,y)=self.locate(second.0,second.1).ok()?;
        self.invalidate_texture_write(first.0);
        self.invalidate_texture_write(second.0);
        let [ra,rb]=self.regions.get_disjoint_mut([a,b]).ok()?;
        if ra.permission != Permission::ReadWrite || rb.permission != Permission::ReadWrite {
            return None;
        }
        ra.mark_snapshot_dirty(x, first.1);
        rb.mark_snapshot_dirty(y, second.1);
        Some((&mut ra.bytes[x..x+first.1], &mut rb.bytes[y..y+second.1]))
    }

    /// A checked destination held for one uninterrupted calculation. The
    /// borrow prevents region, quarantine or permission changes before commit.
    #[inline]
    pub(crate) fn stack_frame<const N: usize>(&mut self, start: u32, saved: usize, args: u32)
        -> Option<(&mut [u8], [u32; N])>
    {
        let offset = args.checked_sub(start)? as usize;
        if offset < saved { return None; }
        let (i, o) = self.locate(start, offset.checked_add(4 * N)?).ok()?;
        if self.regions[i].permission != Permission::ReadWrite { return None; }
        self.invalidate_texture_write(start);
        let region = &mut self.regions[i];
        let values = std::array::from_fn(|j| {
            let pos = o + offset + 4 * j;
            u32::from_le_bytes(region.bytes[pos..pos+4].try_into().unwrap())
        });
        region.mark_snapshot_dirty(o, saved);
        Some((&mut region.bytes[o..o+saved], values))
    }

    #[inline]
    pub(crate) fn writable_bytes(&mut self, address: u32, size: usize) -> Result<&mut [u8]> {
        let (i, o) = self.locate(address, size)?;
        if self.regions[i].permission != Permission::ReadWrite {
            return Err(format!(
                "Write to read-only guest region {} at {address:08x}",
                self.regions[i].name
            ));
        }
        self.invalidate_texture_write(address);
        self.regions[i].mark_snapshot_dirty(o, size);
        Ok(&mut self.regions[i].bytes[o..o + size])
    }
    /// Read a scalar from a clean, single-region page in one lookup.
    /// Shared pages, quarantine and mapping errors use the general reader.
    #[inline]
    fn read_scalar<const N: usize>(&self, address: u32) -> Result<[u8; N]> {
        let page = address as usize >> 16;
        if (address as usize & 0xffff) <= 0x10000 - N
            && (self.released.is_empty() || self.released_pages.get(page) == Some(&0))
        {
            if let Some(region) = self.page_regions.get(page)
                .and_then(|&index| self.regions.get(index as usize))
            {
                if let Some(offset) = address.checked_sub(region.base) {
                    let offset = offset as usize;
                    if let Some(bytes) = region.bytes.get(offset..offset + N) {
                        return Ok(bytes.try_into().unwrap());
                    }
                }
            }
        }
        Ok(self.read(address, N)?.try_into().unwrap())
    }
    #[inline]
    pub fn read8(&self, a: u32) -> Result<u8> {
        Ok(self.read_scalar::<1>(a)?[0])
    }
    #[inline]
    pub fn read16(&self, a: u32) -> Result<u16> {
        Ok(u16::from_le_bytes(self.read_scalar(a)?))
    }
    #[inline]
    pub fn read32(&self, a: u32) -> Result<u32> {
        Ok(u32::from_le_bytes(self.read_scalar(a)?))
    }
    /// Borrow only the clean portion of one uniquely mapped 64 KiB page.
    /// Never reuse the view across writes, releases or mapping changes.
    #[inline]
    pub(crate) fn clean_page(&self, address: u32) -> Option<(u32, &[u8])> {
        let page = address as usize >> 16;
        if !self.released.is_empty() && self.released_pages.get(page) != Some(&0) {
            return None;
        }
        let region = self.regions.get(*self.page_regions.get(page)? as usize)?;
        let start = (address & !0xffff).max(region.base);
        let offset = (start - region.base) as usize;
        let tail = region.bytes.get(offset..)?;
        let length = tail.len().min(0x10000 - (start as usize & 0xffff));
        Some((start, &tail[..length]))
    }

    #[inline]
    pub(crate) fn page_word((base, bytes): (u32, &[u8]), address: u32) -> Option<u32> {
        let offset = address.checked_sub(base)? as usize;
        Some(u32::from_le_bytes(bytes.get(offset..offset.checked_add(4)?)?.try_into().ok()?))
    }

    #[inline]
    pub(crate) fn page_triple(&self, a: u32, b: u32, c: u32) -> Option<[u32; 3]> {
        if ((a ^ b) | (a ^ c)) >= 0x10000 { return None; }
        let page = self.clean_page(a)?;
        Some([Self::page_word(page, a)?, Self::page_word(page, b)?, Self::page_word(page, c)?])
    }

    #[inline]
    pub(crate) fn page_pair(&self, a:u32, b:u32) -> Option<(u32,u32)> {
        if (a ^ b) >= 0x10000 { return None; }
        let page = self.clean_page(a)?;
        if a.abs_diff(b) == 4 {
            let start = a.min(b).checked_sub(page.0)? as usize;
            let pair = page.1.get(start..start+8)?;
            let lo = u32::from_le_bytes(pair[..4].try_into().ok()?);
            let hi = u32::from_le_bytes(pair[4..].try_into().ok()?);
            return Some(if a < b { (lo, hi) } else { (hi, lo) });
        }
        Some((Self::page_word(page,a)?, Self::page_word(page,b)?))
    }

    /// FOB program and offset pointers are often in the same context page.
    #[inline]
    pub(crate) fn read_word_pair(&self, a: u32, b: u32) -> Result<(u32, u32)> {
        if let Some(pair) = self.page_pair(a,b) { return Ok(pair); }
        Ok((self.read32(a)?, self.read32(b)?))
    }
    #[inline]
    pub fn write8(&mut self, a: u32, v: u8) -> Result<()> {
        self.write(a, &[v])
    }
    #[inline]
    pub fn write16(&mut self, a: u32, v: u16) -> Result<()> {
        self.write(a, &v.to_le_bytes())
    }
    #[inline]
    pub fn write32(&mut self, a: u32, v: u32) -> Result<()> {
        // Same single-page contract as read_scalar. Retain both write barriers.
        let page = (a >> 16) as usize;
        if a & 0xffff <= 0xfffc
            && (self.released.is_empty() || self.released_pages.get(page) == Some(&0))
        {
            if let Some(&index) = self.page_regions.get(page) {
                let i = index as usize;
                if let Some(region) = self.regions.get(i) {
                    let offset = a.wrapping_sub(region.base) as usize;
                    if region.permission == Permission::ReadWrite && a >= region.base
                        && offset <= region.bytes.len() && region.bytes.len() - offset >= 4
                    {
                        self.invalidate_texture_write(a);
                        let region = &mut self.regions[i];
                        region.mark_snapshot_dirty(offset, 4);
                        region.bytes[offset..offset + 4].copy_from_slice(&v.to_le_bytes());
                        return Ok(());
                    }
                }
            }
        }
        self.write(a, &v.to_le_bytes())
    }
    pub fn c_string(&self, a: u32, limit: usize) -> Result<Vec<u8>> {
        let mut result = Vec::new();
        for i in 0..limit {
            let at = a.checked_add(i as u32).ok_or("String address overflow")?;
            let byte = self.read8(at)?;
            if byte == 0 {
                return Ok(result);
            }
            result.push(byte);
        }
        Err(format!("Guest string missing terminator at {a:08x}"))
    }
    pub fn mapped_bytes(&self) -> usize {
        self.total
    }
}

#[cfg(test)]
mod indexed_lookup_tests {
    use super::*;
    #[cfg(feature = "online-experiment")]
    #[test]
    fn online_start_clears_only_released_bytes() {
        let mut memory = Memory::default();
        memory.map(0x1000, 64, Permission::ReadWrite, "heap", &[9; 64]).unwrap();
        memory.release_range(0x1010, 16).unwrap();
        assert_eq!(memory.clear_released_at_online_start().unwrap(), 16);
        assert!(memory.read(0x1010, 16).is_err());
        assert_eq!(memory.read(0x1000, 16).unwrap(), &[9; 16]);
        assert_eq!(memory.read(0x1020, 32).unwrap(), &[9; 32]);
        memory.reactivate_range(0x1010, 16).unwrap();
        assert_eq!(memory.read(0x1010, 16).unwrap(), &[0; 16]);
    }

    #[test]
    fn snapshot_group_hashes_are_shared_and_invalidated_on_write() {
        use sha2::{Digest, Sha256};
        let hash = |snapshot: &MemorySnapshot| {
            let mut value = Sha256::new();
            snapshot.update_hash(&mut value);
            <[u8; 32]>::from(value.finalize())
        };
        let mut memory = Memory::default();
        let size = SNAPSHOT_PAGE_BYTES * SNAPSHOT_PAGES_PER_GROUP * 2;
        memory.map(0x10000, size as u32, Permission::ReadWrite, "hash fixture", &[]).unwrap();
        let baseline = memory.capture_isolated_snapshot(size).unwrap();
        let original = hash(&baseline);
        memory.write8(0x10000, 7).unwrap();
        let changed = memory.capture_isolated_snapshot(size).unwrap();
        assert!(Arc::ptr_eq(&baseline.regions[0].pages.groups[1], &changed.regions[0].pages.groups[1]));
        assert!(changed.regions[0].pages.groups[0].digest.get().is_none());
        assert_ne!(hash(&changed), original);
        memory.restore_isolated_snapshot(&baseline).unwrap();
        assert_eq!(hash(&memory.capture_isolated_snapshot(size).unwrap()), original);
        assert_ne!(hash(&changed), original);
    }

    #[test]
    fn incremental_snapshots_track_all_write_paths_and_mapping_changes() {
        let mut memory = Memory::default();
        memory.map(0x10000, 0x3000, Permission::ReadWrite, "first", &[]).unwrap();
        memory.map(0x20000, 0x2000, Permission::ReadWrite, "second", &[]).unwrap();
        let baseline = memory.capture_isolated_snapshot(0x10000).unwrap();
        assert_eq!(baseline.transfer(), SnapshotTransfer {pages: 5, bytes: 0x5000});
        let unchanged = memory.capture_isolated_snapshot(0x10000).unwrap();
        assert_eq!(unchanged.transfer(), SnapshotTransfer::default());
        memory.write32(0x10ffe, 0x11223344).unwrap();
        assert!(memory.try_fill_pattern(0x12000, 16, &[0x12, 0x34]));
        assert!(memory.try_copy_disjoint(0x12000, 0x20000, 16));
        let (a, b) = memory.distinct_write_spans((0x10000, 1), (0x21000, 1)).unwrap();
        a[0] = 0x77;
        b[0] = 0x88;
        let changed = memory.capture_isolated_snapshot(0x10000).unwrap();
        assert_eq!(changed.transfer(), SnapshotTransfer {pages: 5, bytes: 0x5000});
        memory.write8(0x10000, 0x77).unwrap();
        assert_eq!(memory.capture_isolated_snapshot(0x10000).unwrap().transfer(), SnapshotTransfer::default());
        memory.write8(0x10000, 0x99).unwrap();
        // A dirty page that has not yet been captured must still be restored.
        assert_eq!(memory.restore_isolated_snapshot(&changed).unwrap().pages, 1);
        assert_eq!(memory.read8(0x10000).unwrap(), 0x77);
        memory.map(0x30000, 0x1000, Permission::ReadOnly, "new mapping", &[0x42]).unwrap();
        let grown = memory.capture_isolated_snapshot(0x10000).unwrap();
        assert_eq!(grown.transfer(), SnapshotTransfer {pages: 1, bytes: 0x1000});
        assert_eq!(memory.restore_isolated_snapshot(&baseline).unwrap().pages, 5);
        assert!(memory.read8(0x30000).is_err());
        assert_eq!(memory.read32(0x10ffe).unwrap(), 0);
        assert_eq!(memory.restore_isolated_snapshot(&grown).unwrap().pages, 6);
        assert_eq!(memory.read32(0x10ffe).unwrap(), 0x11223344);
        assert_eq!(memory.read8(0x21000).unwrap(), 0x88);
        assert_eq!(memory.read8(0x30000).unwrap(), 0x42);
        assert!(memory.write8(0x30000, 0).is_err());
    }
    fn compare(m: &mut Memory) {
        for address in [
            0xfff,
            0x1000,
            0x1ffe,
            0x2000,
            0x2fff,
            0x3000,
            0x3fff,
            0x4000,
            0x30000000,
            0x30000020,
            0x30000024,
            0x3000002b,
            0x3000002f,
            0x30000030,
            0x3000ffff,
            0x3001fffe,
            0x30020000,
            u32::MAX,
        ] {
            for length in [0, 1, 2, 4, 17] {
                let fast = m.read(address, length).map(|v| v.to_vec());
                let pages = std::mem::take(&mut m.page_regions);
                let slow = m.read(address, length).map(|v| v.to_vec());
                m.page_regions = pages;
                assert_eq!(fast, slow, "read{address:08x}+{length}");
            }
            let fast = m.write32(address, 0x11223344);
            let pages = std::mem::take(&mut m.page_regions);
            let slow = m.write32(address, 0x11223344);
            m.page_regions = pages;
            assert_eq!(fast, slow, "write{address:08x}");
        }
    }
    #[test]
    fn page_index_preserves_holes_boundaries_permissions_quarantine_and_unmapping() {
        let mut m = Memory::default();
        m.map(
            0x1000,
            0x1000,
            Permission::ReadOnly,
            "read only",
            &[0x11; 32],
        )
        .unwrap();
        m.map(
            0x3000,
            0x1000,
            Permission::ReadWrite,
            "shared page",
            &[0x22; 32],
        )
        .unwrap();
        m.map(
            0x30000000,
            0x20000,
            Permission::ReadWrite,
            "heap",
            &[0x33; 64],
        )
        .unwrap();
        compare(&mut m);
        m.release_range(0x30000020, 16).unwrap();
        compare(&mut m);
        m.reactivate_range(0x30000024, 8).unwrap();
        compare(&mut m);
        m.unmap_readonly(0x1000, 0x1000).unwrap();
        compare(&mut m);
        m.map(
            0x1000,
            0x1000,
            Permission::ReadOnly,
            "replacement",
            &[0x99; 32],
        )
        .unwrap();
        compare(&mut m);
        assert_eq!(m.read8(0x1000).unwrap(), 0x99);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn heap_reactivation_requires_full_coverage_and_preserves_adjacent_quarantine() {
        let mut m = Memory::default();
        m.map(
            0x1000,
            64,
            Permission::ReadWrite,
            "own reuse fixture",
            &[0x5a; 64],
        )
        .unwrap();
        m.release_range(0x1010, 16).unwrap();
        m.release_range(0x1020, 16).unwrap();
        m.reactivate_range(0x1018, 16).unwrap();
        assert_eq!(m.read(0x1018, 16).unwrap(), [0x5a; 16]);
        assert!(m.read8(0x1017).is_err());
        assert!(m.read8(0x1028).is_err());
        let before = m.released.clone();
        for (address, size) in [(0x1010, 32), (0x1010, 0), (0x1038, 16), (u32::MAX, 2)] {
            assert!(m.reactivate_range(address, size).is_err());
            assert_eq!(m.released, before);
        }
        assert_eq!(m.read32(0x1000).unwrap(), 0x5a5a5a5a);
        m.reactivate_range(0x1010, 8).unwrap();
        m.reactivate_range(0x1028, 8).unwrap();
        assert!(m.released.is_empty());
    }
    #[test]
    fn quarantine_binary_lookup_matches_byte_oracle_for_disjoint_out_of_order_frees() {
        let mut m = Memory::default();
        m.map(
            0x1000,
            256,
            Permission::ReadWrite,
            "own quarantine oracle",
            &[],
        )
        .unwrap();
        let mut blocked = [false; 256];
        for (offset, size) in [(200u32, 20u32), (32, 16), (180, 20), (0, 4), (80, 50)] {
            m.release_range(0x1000 + offset, size).unwrap();
            blocked[offset as usize..(offset + size) as usize].fill(true);
        }
        m.release_range(0x1028, 0).unwrap();
        assert!(m.release_range(0x1020, 4).is_err());
        for offset in 0..=256 {
            for size in 0..=24 {
                let end = offset + size;
                let valid = end <= 256 && (size == 0 || !blocked[offset..end].iter().any(|&b| b));
                assert_eq!(
                    m.read(0x1000 + offset as u32, size).is_ok(),
                    valid,
                    "offset={offset},size={size}"
                );
            }
        }
        assert!(m.read(u32::MAX, 2).is_err());
    }
    #[test]
    fn permissions_bss_and_overlap_are_enforced() {
        let mut m = Memory::default();
        m.map(0x1000, 16, Permission::ReadOnly, "image", &[7, 8])
            .unwrap();
        assert_eq!(m.read32(0x1000).unwrap(), 0x807);
        assert!(m.write8(0x1000, 9).is_err());
        assert!(m
            .map(0x100f, 16, Permission::ReadWrite, "overlap", &[])
            .is_err());
        assert!(m.read8(0).is_err());
        assert!(m.read32(u32::MAX).is_err());
    }
    #[test]
    fn simultaneous_audio_leases_preserve_independent_bytes_and_lifetimes() {
        let mut m = Memory::default();
        let a = m.lease_audio_lock(&[1, 2, 3, 4]).unwrap();
        let b = m.lease_audio_lock(&[5, 6, 7, 8]).unwrap();
        assert_ne!(a, b);
        m.write32(a, 0xaabbccdd).unwrap();
        assert_eq!(m.read(b, 4).unwrap(), [5, 6, 7, 8]);
        m.unmap_audio_lock_at(a, 4).unwrap();
        assert!(m.read8(a).is_err());
        assert_eq!(m.read(b, 4).unwrap(), [5, 6, 7, 8]);
        assert_eq!(m.lease_audio_lock(&[9; 4]).unwrap(), a);
        assert_eq!(m.read(b, 4).unwrap(), [5, 6, 7, 8]);
    }
    #[test]
    fn audio_lease_capacity_is_bounded_without_overwriting_live_locks() {
        let mut m = Memory::default();
        let baseline = m.mapped_bytes();
        let mut bases = Vec::new();
        for i in 0..8 {
            bases.push(m.lease_audio_lock(&[i; 8]).unwrap());
        }
        assert!(m.lease_audio_lock(&[9; 8]).is_err());
        for (i, b) in bases.into_iter().enumerate() {
            assert_eq!(m.read(b, 8).unwrap(), [i as u8; 8]);
            m.unmap_audio_lock_at(b, 8).unwrap();
        }
        assert_eq!(m.mapped_bytes(), baseline);
    }
    #[test]
    fn audio_lease_release_rejects_partial_and_foreign_regions() {
        let mut m = Memory::default();
        let a = m.lease_audio_lock(&[1; 8]).unwrap();
        assert!(m.unmap_audio_lock_at(a + 1, 7).is_err());
        assert!(m.unmap_audio_lock_at(a, 7).is_err());
        assert!(m.unmap_audio_lock_at(TEXTURE_LOCK_SHADOW, 8).is_err());
        assert_eq!(m.read(a, 8).unwrap(), [1; 8]);
        m.unmap_audio_lock_at(a, 8).unwrap();
        assert!(m.unmap_audio_lock_at(a, 8).is_err());
    }
    #[test]
    fn mapped_accounting_crosses_two_gib_without_allocating_gib_in_tests() {
        let mut m = Memory::default();
        // Exercise the accounting boundary independently from backing storage.
        m.total = (1usize << 31) - 1;
        m.map(0x1000, 8, Permission::ReadWrite, "test", &[]).unwrap();
        assert_eq!(m.mapped_bytes(), (1usize << 31) + 7);
        assert!(m.map(0x1004, 8, Permission::ReadWrite, "overlap", &[]).is_err());
        assert!(m.map(u32::MAX - 3, 8, Permission::ReadWrite, "wrap", &[]).is_err());
    }
    #[test]
    fn callback_mapping_removal_is_exact_and_releases_budget() {
        let mut m = Memory::default();
        m.map(0x1000, 580, Permission::ReadOnly, "own callback", &[1, 2])
            .unwrap();
        assert!(m.unmap_readonly(0x1001, 579).is_err());
        assert_eq!(m.mapped_bytes(), 580);
        m.unmap_readonly(0x1000, 580).unwrap();
        assert_eq!(m.mapped_bytes(), 0);
        assert!(m.read8(0x1000).is_err());
        m.map(0x1000, 580, Permission::ReadWrite, "own writable", &[])
            .unwrap();
        assert!(m.unmap_readonly(0x1000, 580).is_err());
    }
    #[test]
    fn audio_shadow_is_temporary_bounded_and_cannot_remove_other_regions() {
        let mut m = Memory::default();
        assert!(m.map_audio_lock(&[]).is_err());
        m.map_audio_lock(&[1, 2, 3, 4]).unwrap();
        assert!(m.map_audio_lock(&[0; 4]).is_err());
        assert!(m.unmap_audio_lock(3).is_err());
        m.write32(crate::audio::LOCK_SHADOW, 7).unwrap();
        m.unmap_audio_lock(4).unwrap();
        assert!(m.read32(crate::audio::LOCK_SHADOW).is_err());
        m.map(
            crate::audio::LOCK_SHADOW,
            4,
            Permission::ReadWrite,
            "unrelated",
            &[],
        )
        .unwrap();
        assert!(m.unmap_audio_lock(4).is_err());
    }
    #[test]
    fn prefix_cache_matches_whole_surface_sha_for_changed_rows_and_sizes() {
        let mut cache = TexturePrefix::default();
        cache.measurement = Some(Default::default());
        let mut bytes = vec![33u8; 600_001];
        for len in [8191, 8192, 8193, 32768, 32768, 600_001, 600_000, 16384, 3] {
            for pos in [len - 1, len / 2, 0] {
                bytes[pos] ^= 1;
                assert_eq!(cache.digest(&bytes[..len]), crate::image::digest(&bytes[..len]));
                assert_eq!(cache.digest(&bytes[..len]), crate::image::digest(&bytes[..len]));
                assert!(cache.previous.len() <= 512 * 1024);
            }
        }
        assert!(cache.measurement.unwrap().2 > 0);
    }

    #[test]
    fn texture_digest_tracks_writes_and_mapping_lifetime() {
        let mut m = Memory::default();
        let base = TEXTURE_LOCK_SHADOW;
        m.map(0x1000, 8, Permission::ReadWrite, "source", &[1; 8]).unwrap();
        m.map_texture_lock(&[0; 8]).unwrap();
        let check = |m: &Memory| {
            let expected = crate::image::digest(m.read(base, 8).unwrap());
            assert_eq!(m.texture_lock_digest().unwrap(), expected.as_str());
            assert_eq!(m.texture_lock_digest().unwrap(), expected.as_str());
        };
        check(&m);
        m.write8(base + 7, 8).unwrap();
        check(&m);
        assert!(m.try_copy_disjoint(0x1000, base, 4));
        check(&m);
        assert!(m.try_copy_disjoint(base, base + 4, 4));
        check(&m);
        assert!(m.try_fill_pattern(base, 8, &[2]));
        check(&m);
        m.distinct_write_spans((0x1000, 1), (base, 1)).unwrap().1[0] = 3;
        check(&m);
        m.distinct_write_spans((base, 1), (0x1000, 1)).unwrap().0[0] = 4;
        check(&m);
        m.unmap_texture_lock(8).unwrap();
        assert!(m.texture_lock_digest().is_err());
        m.map_texture_lock(&[5; 8]).unwrap();
        check(&m);
    }
    #[test]
    fn texture_suffix_matches_full_index_with_shared_pages_and_holes() {
        let mut m = Memory::default();
        let base = TEXTURE_LOCK_SHADOW;
        for address in [base + 0x20004, 16, base + 0x20000, 8, base - 4, 0xffff_fffc] {
            m.map(address, 4, Permission::ReadOnly, "neighbor", &[7]).unwrap();
        }
        let check = |m: &mut Memory| {
            let pages = m.page_regions.clone();
            let shared = m.shared_page_regions.clone();
            m.reindex();
            assert_eq!(m.page_regions, pages);
            assert_eq!(m.shared_page_regions, shared);
        };
        for size in [1, 65536, 65537, 131072] {
            m.map_texture_lock(&vec![5; size]).unwrap();
            assert_eq!(m.read8(base + size as u32 - 1).unwrap(), 5);
            assert_eq!(m.read8(base + 0x20004).unwrap(), 7);
            check(&mut m);
            m.unmap_texture_lock(size as u32).unwrap();
            assert!(m.read8(base).is_err());
            check(&mut m);
        }
        assert!(m.map_texture_lock(&vec![0; 131073]).is_err());
    }
    #[test]
    fn texture_shadow_is_bounded_exact_and_disjoint_from_audio() {
        let mut m = Memory::default();
        assert!(m.map_texture_lock(&[]).is_err());
        m.map_texture_lock(&[1, 2, 3, 4]).unwrap();
        m.map_audio_lock(&[9, 8]).unwrap();
        assert!(m.map_texture_lock(&[0; 4]).is_err());
        assert!(m.unmap_texture_lock(3).is_err());
        assert!(m.write32(TEXTURE_LOCK_SHADOW + 2, 0).is_err());
        m.unmap_texture_lock(4).unwrap();
        assert!(m.read8(TEXTURE_LOCK_SHADOW).is_err());
        assert_eq!(m.read(crate::audio::LOCK_SHADOW, 2).unwrap(), [9, 8]);
        assert!(m.unmap_texture_lock(4).is_err());
    }
    #[test]
    fn failed_write_does_not_modify_partial_destination() {
        let mut m = Memory::default();
        m.map(0x2000, 4, Permission::ReadWrite, "stack", &[1, 2, 3, 4])
            .unwrap();
        assert!(m.write32(0x2002, 0).is_err());
        assert_eq!(m.read(0x2000, 4).unwrap(), &[1, 2, 3, 4]);
    }
}

#[cfg(test)]
mod quarantine_fast_tests {
    use super::*;
    #[test]
    fn fast_quarantine_bounds_match_exhaustive_interval_lookup() {
        let mut m = Memory::default();
        m.map(0x1000, 0x40000, Permission::ReadWrite, "test", &[])
            .unwrap();
        for i in 0..128 {
            m.release_range(0x10000 + i * 1024, 17 + i % 13).unwrap();
        }
        for i in (0..128).step_by(3) {
            m.reactivate_range(0x10000 + i * 1024, 17 + i % 13).unwrap();
        }
        for a in (0xff0..0x41010).step_by(7) {
            for n in [0usize, 1, 2, 4, 17, 1025] {
                let end = a as u64 + n as u64;
                let expected = a >= 0x1000
                    && end <= 0x41000
                    && (n == 0
                        || !m.released.iter().any(|&(b, len)| {
                            (a as u64) < (b as u64 + len as u64) && (b as u64) < end
                        }));
                assert_eq!(m.read(a, n).is_ok(), expected, "address{a:x} size{n}");
            }
        }
        for a in [0xfffffff0u32, 0xffffffff] {
            assert!(m.read(a, 32).is_err());
        }
    }
}

#[cfg(test)]
mod quarantine_page_tests {
    use super::*;
    fn matches_model(m: &Memory, address: u32, size: usize) {
        let end = u64::from(address) + size as u64;
        let expected = if end > (1u64 << 32) {
            Err(format!("Guest address wraps: {address:08x}+{size}"))
        } else if size != 0
            && m.released.iter().any(|&(b, n)| {
                u64::from(address) < u64::from(b) + u64::from(n) && u64::from(b) < end
            })
        {
            Err("Access after guest release is outside the bounded allocator contract".into())
        } else {
            m.regions
                .iter()
                .enumerate()
                .find_map(|(i, r)| {
                    (address >= r.base && end <= u64::from(r.base) + r.bytes.len() as u64)
                        .then_some((i, (address.wrapping_sub(r.base)) as usize))
                })
                .ok_or_else(|| {
                    format!("Unmapped or cross-region guest access: {address:08x}+{size}")
                })
        };
        assert_eq!(
            m.locate(address, size),
            expected,
            "at{address:08x} size{size}"
        );
    }
    #[test]
    fn page_filter_tracks_cross_page_release_partial_reactivation_and_last_address() {
        let mut m = Memory::default();
        m.map(0x10000, 0x40000, Permission::ReadWrite, "fixture", &[])
            .unwrap();
        m.map(0xffff0000, 0x10000, Permission::ReadWrite, "last", &[])
            .unwrap();
        for phase in 0..6 {
            match phase {
                0 => {}
                1 => {
                    m.release_range(0x1fff8, 32).unwrap();
                    m.release_range(0x30010, 8).unwrap();
                    m.release_range(0xfffffffc, 4).unwrap();
                }
                2 => m.reactivate_range(0x20000, 8).unwrap(),
                3 => {
                    m.reactivate_range(0x1fff8, 8).unwrap();
                    m.reactivate_range(0x20008, 16).unwrap();
                }
                4 => m.reactivate_range(0xfffffffc, 4).unwrap(),
                _ => m.reactivate_range(0x30010, 8).unwrap(),
            }
            for a in [
                0xffff, 0x10000, 0x1fff0, 0x1fff8, 0x1ffff, 0x20000, 0x20007, 0x20008, 0x20017,
                0x20018, 0x30000, 0x30010, 0x30018, 0x4ffff, 0x50000, 0xffff0000, 0xfffffff8,
                0xfffffffc, 0xffffffff,
            ] {
                for n in [0, 1, 2, 4, 8, 16, 32, 65536] {
                    matches_model(&m, a, n);
                }
            }
            if !m.released_pages.is_empty() {
                for page in [1usize, 2, 3, 4, 65535] {
                    let start = (page as u64) << 16;
                    let end = start + 65536;
                    let marked = m
                        .released
                        .iter()
                        .any(|&(b, n)| u64::from(b) < end && u64::from(b) + u64::from(n) > start);
                    assert_eq!(m.released_pages[page] != 0, marked);
                }
            }
        }
        assert!(m.released_pages.iter().all(|v| *v == 0));
    }
    #[test]
    fn region_cache_misses_keep_holes_boundaries_zero_length_and_permissions() {
        let mut m = Memory::default();
        m.map(0x1001, 17, Permission::ReadOnly, "one", &[]).unwrap();
        m.map(0x1020, 23, Permission::ReadWrite, "two", &[])
            .unwrap();
        m.release_range(0x1028, 3).unwrap();
        for a in 0xff0..0x1040 {
            for n in [0usize, 1, 2, 4, 17, 24] {
                matches_model(&m, a, n);
            }
        }
        assert!(m.write32(0x1001, 0).is_err());
        assert!(m.write32(0x1028, 0).is_err());
        m.reactivate_range(0x1028, 3).unwrap();
        assert!(m.write32(0x1028, 0).is_ok());
    }

    #[test]
    fn shared_page_reindex_preserves_all_owners_and_quarantine() {
        let mut m = Memory::default();
        let bases = [0x11000, 0x12000, 0x13000, 0x14000, 0x15000, 0x16000];
        for base in bases {
            m.map(base, 0x800, Permission::ReadWrite, "fixture", &[])
                .unwrap();
        }
        m.release_range(0x12008, 8).unwrap();
        // This insertion shifts every saved region index on the shared page.
        m.map(0x10100, 0x100, Permission::ReadOnly, "temporary", &[])
            .unwrap();
        for remove in [false, true] {
            if remove {
                m.unmap_readonly(0x10100, 0x100).unwrap();
            }
            for base in [0x10100].into_iter().chain(bases) {
                for offset in [0, 7, 8, 15, 16, 0x7fc, 0x7ff, 0x800] {
                    for size in [0, 1, 4, 8, 0x10000] {
                        matches_model(&m, base + offset, size);
                    }
                }
            }
        }
    }
}
