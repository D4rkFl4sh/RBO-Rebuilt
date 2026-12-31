//! Explicit visual extensions for the identified base program. No simulation,
//! collision, spawn, camera-follow or game-state writes occur here.
use crate::{Memory, Result};
use std::collections::HashMap;
const LEFT: [u32; 12] = [
    0x401a5f, 0x401a72, 0x401a85, 0x401a98, 0x44692a, 0x44693d, 0x446950, 0x446963, 0x44756a,
    0x44757d, 0x447590, 0x4475a3,
];
const RIGHT: [u32; 12] = [
    0x401aab, 0x401abe, 0x401ad1, 0x401ae4, 0x446976, 0x446989, 0x44699c, 0x4469af, 0x4475b6,
    0x4475c9, 0x4475dc, 0x4475ef,
];
#[derive(Clone, Default)]
pub struct VisualState {
    pub wide: bool,
    panel: Option<u8>,
    anchors: HashMap<u32, Metadata>,
    // Queue nodes are repeatedly overwritten during recovery. Only spill
    // distinct colliding nodes. The current tag is observable immediately.
    queued: Vec<Option<(u32, Metadata, Option<QueueTag>)>>,
    pub camera: [f32; 2],
    cull_reserve: f32,
    landscape_edges: Option<(u8, bool)>,
    classic_actor_visibility: bool,
    directional_edge: bool,
    world_scale: Option<f32>,
}
#[derive(Clone,Copy,Default)]
pub struct Metadata {
    pub anchor: Option<u8>,
    /// Queued world translation: delta-camera-X * depth * layer factor.
    /// Multiply by each emitted reciprocal depth in the GPU vertex copy.
    pub background_projection: Option<f32>,
    pub world_scale:Option<f32>,
    /// One-based stage number and whether the missing edge is on the right.
    pub landscape_edges: Option<(u8, bool)>,
}
// Only values captured at emission, never borrowed guest memory.
#[derive(Clone, Copy, PartialEq)]
struct QueueTag {
    head: u32,
    origin: Option<u32>,
    caller: Option<u32>,
    panel: Option<u8>,
    classic: bool,
    directional: bool,
    edges: Option<(u8,bool)>,
    scale: Option<u32>,
}
impl VisualState {
    /// Emission of each player HUD is delimited by the reviewed source loop
    /// 464E64..4659B2 (EDI=player0..2). Tag the queued quad, never guest bytes.
    pub fn event(&mut self, pc: u32, regs: &[u32; 8], memory: &Memory) -> Result<()> {
        if !self.wide {
            return Ok(());
        }
        match pc {
            0x42f03e => {
                // Hor+: retain source view/zoom exactly. The renderer widens
                // only its horizontal canvas and recenters source coordinates.
                // No second camera, edge clamp or depth-dependent translation.
                self.camera=[0.,0.];self.cull_reserve=0.;
                // Snapshot the presentation room with the view and keep it on queued draws.
                let room = gameplay_room(memory);
                let right = match room {
                    Some((2, 2) | (1, 1)) => memory.read32(0xaf0368).ok(),
                    _ => None,
                };
                self.landscape_edges = landscape_room(room).filter(|_| match room {
                    // The exit cave is in the last section. Earlier combat
                    // sections have their own moving right limits and tile joins.
                    Some((2, 2)) => right == Some(13824) && near_right_edge(memory, 106.),
                    Some((2, 7)) => near_right_edge(memory, 8.),
                    _ => true,
                }).or_else(|| bridge_room_edge(room, memory));
                self.directional_edge = matches!(room, Some((3, 3)))
                    || (room == Some((5, 1)) && self.landscape_edges == Some((6, true)));
                self.classic_actor_visibility = room == Some((1, 1))
                    && right == Some(6144)
                    && near_right_edge(memory, 144.);
                self.world_scale = matches!(room, Some((1, 7 | 8))).then_some(1.1);

            }
            0x464c70 | 0x4659b2 => self.panel = None,
            0x464e64 => self.panel = u8::try_from(regs[7]).ok().filter(|n| *n < 3),
            0x410d80 => {
                // The queue also runs during catch-up. Keep its metadata even
                // when drawing is deferred. Read the three stack words together.
                let sp = regs[4];
                let command_slot = sp.checked_add(8).ok_or("Visual queue stack overflow")?;
                let stack = sp.checked_add(12).and_then(|_| memory.read(sp + 4, 12).ok());
                let command = match stack {
                    Some(args) => u32::from_le_bytes(args[4..8].try_into().unwrap()),
                    None => memory.read32(command_slot)?,
                };
                let vertices = command
                    .checked_add(0x80)
                    .ok_or("Visual vertex address overflow")?;
                let (head, origin) = match stack {
                    Some(args) => (
                        u32::from_le_bytes(args[..4].try_into().unwrap()),
                        Some(u32::from_le_bytes(args[8..].try_into().unwrap())),
                    ),
                    None => (memory.read32(sp + 4)?, sp.checked_add(12).and_then(|p| memory.read32(p).ok())),
                };

                //402D00 queues labels/delimiters through40D430 after saving
                //ESI/EDI. Its source caller is at SP+32, not the direct SP+12.
                let helper_caller=if origin==Some(0x402e25) {regs[4].checked_add(32).and_then(|p|memory.read32(p).ok())}else{None};
                let signature = QueueTag { head, origin, caller:helper_caller, panel:self.panel,
                    classic:self.classic_actor_visibility, directional:self.directional_edge,
                    edges:self.landscape_edges, scale:self.world_scale.map(f32::to_bits) };
                if let Some(Some((address, _, Some(last)))) = self.queued.get(Self::bucket(vertices)) {
                    if *address == vertices && *last == signature { return Ok(()); }
                }
                let layer = head.checked_sub(0x76a850)
                    .filter(|n| n % 12 == 0 && *n < 256 * 12).map(|n| n / 12);
                let tag = self.panel.or_else(|| match (origin,helper_caller) {
                    (Some(0x46b6c1),_) => Some(8),
                    (Some(0x45e1ac),_) => Some(9),
                    (Some(0x461faf | 0x4620a9 | 0x4621b7 | 0x4622b2),_) => Some(10), //Stage/area header.
                    (Some(0x46241b),_) => Some(11), //Clock.
                    (Some(0x465ac3 | 0x465c01 | 0x465d26 | 0x465e65 | 0x465fa3),_) => Some(12), //Currency group.
                    (Some(0x4525fd),_) => Some(13), //Both 640x48 ranking bands from the 452490 loop.
                    // The landscape emitter at 401850 can draw both flat and projected layers.
                    (Some(0x401c7e),_) if self.landscape_edges.is_some() || self.world_scale.is_some() =>
                        Some(if self.directional_edge { 17 } else { 14 }),
                    (Some(0x446b04 | 0x446fbd | 0x4476a2),_) if self.classic_actor_visibility => Some(16),
                    (Some(0x402e25),Some(0x462108)) => Some(10), //Stage/area separator.
                    (Some(0x402e25),Some(0x46231d)) => Some(11), //TIME label.
                    _ => layer.filter(|n| *n >= 25).map(|_| 15),
                });
                // Hor+ does not translate scenery or entities relative to
                // their source view. Only explicit interface anchors need tags.
                let background_projection=None;
                self.queue_metadata(vertices, Metadata{anchor:tag,background_projection,
                    world_scale:self.world_scale,landscape_edges:self.landscape_edges}, Some(signature));
            }
            _ => {}
        }
        Ok(())
    }
    pub fn constant(&self, pc: u32, value: u32, memory: &Memory) -> u32 {
        if !self.wide || memory.read32(0xd7d0c8).ok() != Some(6) {
            return value;
        }
        match (pc, value) {
            (0x45e02c | 0x45e1b2, 640) => 747,
            (0x45e031, u32::MAX) => {
                let tile = memory.read32(0x48e2d0).unwrap_or(128);
                if !(1..=1024).contains(&tile) {
                    return value;
                }
                (-(((107 + tile - 1) / tile) as i32) - 1) as u32
            }
            _ => value,
        }
    }
    pub fn anchor(&self, vertices: u32) -> Option<u8> {
        self.metadata(vertices).anchor
    }
    #[inline]
    fn bucket(vertices: u32) -> usize {
        (vertices.wrapping_mul(0x9e37_79b1) >> 21) as usize
    }
    fn queue_metadata(&mut self, vertices: u32, data: Metadata, signature: Option<QueueTag>) {
        if self.queued.is_empty() { self.queued.resize(2048, None); }
        let slot = &mut self.queued[Self::bucket(vertices)];
        if let Some((old, previous, _)) = slot.replace((vertices, data, signature)) {
            if old != vertices {
                if previous.anchor.is_some() || previous.world_scale.is_some()
                    || previous.landscape_edges.is_some() || previous.background_projection.is_some() {
                    self.anchors.insert(old, previous);
                } else {
                    self.anchors.remove(&old);
                }
            }
        }
    }
    pub fn metadata(&self,vertices:u32)->Metadata {
        if !self.wide { return Metadata::default(); }
        if let Some(Some((address, data, _))) = self.queued.get(Self::bucket(vertices)) {
            if *address == vertices { return *data; }
        }
        self.anchors.get(&vertices).copied().unwrap_or_default()
    }
    /// Only horizontal rejection of transformed visual quads is widened. The
    /// other uses of 0/640 (including42F32E/42F8D8) remain literal source logic.
    /// Preserve the source FCOMP/FNSTSW/TEST chain, FPU mode and every Y check.
    pub fn comparison(&self, pc: u32, value: u32, scene: Option<u32>) -> u32 {
        if !self.wide || !matches!(scene, Some(0 | 1 | 2 | 4)) {
            return value;
        }
        if LEFT.contains(&pc) && value == 0f32.to_bits() {
            return (-320f32 / 3. - self.cull_reserve).to_bits();
        }
        if RIGHT.contains(&pc) && value == 640f32.to_bits() {
            // Stage 2 Area 2 uses the source right cut-off for actor
            // projection (446740/4470E0). Keep the 401850 scenery wide.
            if self.classic_actor_visibility && matches!(scene, Some(0 | 1))
                && RIGHT[4..].contains(&pc)
            {
                return value;
            }
            return (640f32 + 320f32 / 3. + self.cull_reserve).to_bits();
        }
        value
    }
}
fn gameplay_room(memory: &Memory) -> Option<(u32, u32)> {
    if !matches!(memory.read32(0xd7d0c8).ok()?, 0 | 1) {
        return None;
    }
    let index = memory.read32(0xc1d688).ok()?;
    if index >= 10 {
        return None;
    }
    Some((memory.read32(0x4830c0 + index * 4).ok()?, memory.read32(0xaf036c).ok()?))
}

/// Compare the original right limit against the source view in screen pixels.
fn near_right_edge(memory: &Memory, margin: f32) -> bool {
    projected_edge_distance(memory, true).is_some_and(|distance| distance <= 320. + margin)
}

fn projected_edge_distance(memory: &Memory, right: bool) -> Option<f32> {
    let edge = if right { 0xaf0368 } else { 0xaf0460 };
    project_edge(memory, memory.read32(edge).ok()? as i32, right)
}

fn project_edge(memory: &Memory, edge: i32, right: bool) -> Option<f32> {
    let [x, zoom, focal] = [0x482c28, 0x482c30, 0xa2d054]
        .map(|address| memory.read32(address).ok().map(|word| word as i32 as f32));
    let focal = focal?;
    let depth = focal + zoom?;
    let distance = if right { edge as f32 - x? } else { x? - edge as f32 };
    (focal > 0. && depth > 0. && distance > 0.).then(|| distance * focal / depth)
}

fn bridge_room_edge(room: Option<(u32, u32)>, memory: &Memory) -> Option<(u8, bool)> {
    let stage = match room? {
        (3, 3 | 6) => 4,
        // The opening forest tiles remain visible beyond the moving combat
        // bound. Let each projected tile decide when it leaves the margin.
        (3, 4) => return project_edge(memory, 0, false)
            .filter(|distance| *distance <= 480.)
            .map(|_| (4, false)),
        (5, 1) => 6,
        _ => return None,
    };
    // In these rooms the opening scenery starts at world X zero. Combat
    // updates move the left camera limit as the party advances.
    let left = if memory.read32(0xaf0460).ok() == Some(0) {
        projected_edge_distance(memory, false).unwrap_or(f32::INFINITY)
    } else {
        f32::INFINITY
    };
    let right = projected_edge_distance(memory, true).unwrap_or(f32::INFINITY);
    (left.min(right) <= 320. + 320. / 3.).then_some((stage, right < left))
}
/// Stage numbers are one-based in presentation; source area and stage are zero-based.
fn landscape_room(room: Option<(u32, u32)>) -> Option<(u8, bool)> {
    match room? {
        (0, 2) => Some((1, false)),
        (0, 5) => Some((1, true)),
        (1, 7) => Some((2, false)),
        (2, 2 | 7) => Some((3, true)),
        (2, 8) => Some((3, false)),
        _ => None,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::Permission;
    #[test]
    fn queue_collision_cannot_restore_a_stale_hud_anchor() {
        let mut visual = VisualState { wide:true, ..Default::default() };
        let a = 0x2080;
        let b = (a+1..a+65536).find(|&x| VisualState::bucket(x) == VisualState::bucket(a)).unwrap();
        let tagged = Metadata { anchor:Some(15), ..Default::default() };
        visual.queue_metadata(a, tagged, None);
        visual.queue_metadata(b, tagged, None);
        assert_eq!(visual.anchor(a), Some(15));
        visual.queue_metadata(a, Metadata::default(), None);
        assert_eq!(visual.anchor(a), None);
        visual.queue_metadata(b, tagged, None);
        assert_eq!(visual.anchor(a), None);
        assert_eq!(visual.anchor(b), Some(15));
    }

    #[test]
    fn bridge_and_forest_extensions_follow_the_visible_room_edge() {
        let mut memory = Memory::default();
        for page in [0x482000, 0xa2d000, 0xaf0000] {
            memory.map(page, 4096, Permission::ReadWrite, "room bounds", &[]).unwrap();
        }
        for (address, value) in [(0x482c30, 280), (0xa2d054, 500), (0xaf0460, 0), (0xaf0368, 2048)] {
            memory.write32(address, value).unwrap();
        }
        for (x, expected_side) in [(499, Some(false)), (1024, None), (1549, Some(true))] {
            memory.write32(0x482c28, x).unwrap();
            for (room, stage) in [((3, 3), 4), ((3, 6), 4), ((5, 1), 6)] {
                assert_eq!(bridge_room_edge(Some(room), &memory), expected_side.map(|side| (stage, side)));
            }
            assert_eq!(bridge_room_edge(Some((3, 4)), &memory), (x == 499).then_some((4, false)));
            assert_eq!(bridge_room_edge(Some((4, 5)), &memory), None);
        }
        memory.write32(0xaf0460, 1536).unwrap();
        memory.write32(0x482c28, 2035).unwrap();
        assert_eq!(bridge_room_edge(Some((3, 4)), &memory), None);
        memory.write32(0x482c28, 690).unwrap();
        assert_eq!(bridge_room_edge(Some((3, 4)), &memory), Some((4, false)));
    }
    #[test]
    fn landscape_extension_is_queued_only_for_selected_wide_edges_without_memory_writes(){
        let mut m=Memory::default();for p in[0x1000,0x482000,0x483000,0xa2d000,0xc1d000,0xaf0000,0xd7d000]{m.map(p,4096,Permission::ReadWrite,"own room fixture",&[]).unwrap();}
        for (p, v) in [(0x482c28, 500), (0xaf0368, 820), (0xa2d054, 500)] {
            m.write32(p, v).unwrap();
        }
        m.write32(0x1008,0x2000).unwrap();m.write32(0x100c,0x401c7e).unwrap();m.write32(0x1004,0x76a850+14*12).unwrap();let mut regs=[0;8];regs[4]=0x1000;
        let mut visual=VisualState::default();visual.wide=true;
        for(scene,stage,area,expected)in[(0,0,2,Some((1,false))),(1,0,5,Some((1,true))),(0,1,7,Some((2,false))),(0,2,2,None),(0,2,7,Some((3,true))),(0,2,8,Some((3,false))),(0,6,0,None),(0,1,1,None),(10,1,7,None)]{
            for(p,v)in[(0xd7d0c8,scene),(0xc1d688,stage),(0x4830c0+stage*4,stage),(0xaf036c,area)]{m.write32(p,v).unwrap();}
            let pages:[Vec<u8>;5]=[0x1000,0x483000,0xc1d000,0xaf0000,0xd7d000].map(|p|m.read(p,4096).unwrap().to_vec());
            visual.event(0x42f03e,&regs,&m).unwrap();visual.event(0x410d80,&regs,&m).unwrap();
            let metadata = visual.metadata(0x2080);
            assert_eq!(metadata.landscape_edges, expected);
            assert_eq!(metadata.anchor, expected.map(|_| 14));
            assert_eq!(metadata.world_scale, (stage == 1 && area == 7 && scene == 0).then_some(1.1));
            for(p,bytes)in[0x1000,0x483000,0xc1d000,0xaf0000,0xd7d000].into_iter().zip(pages){assert_eq!(m.read(p,4096).unwrap(),bytes);}
        }
        m.write32(0xd7d0c8, 0).unwrap();
        m.write32(0xc1d688, 2).unwrap();
        m.write32(0xaf036c, 2).unwrap();
        m.write32(0x482c28, 13200).unwrap();
        m.write32(0x482c30, 280).unwrap();
        m.write32(0xaf0368, 13824).unwrap();
        visual.event(0x42f03e, &regs, &m).unwrap();
        visual.event(0x410d80, &regs, &m).unwrap();
        assert_eq!(visual.metadata(0x2080).landscape_edges, Some((3, true)));
        m.write32(0xaf0368, 13808).unwrap();
        visual.event(0x42f03e, &regs, &m).unwrap();
        visual.event(0x410d80, &regs, &m).unwrap();
        assert_eq!(visual.metadata(0x2080).landscape_edges, None);

        m.write32(0x482c28, 500).unwrap();
        m.write32(0x482c30, 0).unwrap();
        m.write32(0xaf036c, 7).unwrap();
        m.write32(0xaf0368, 1000).unwrap();
        visual.event(0x42f03e, &regs, &m).unwrap();
        visual.event(0x410d80, &regs, &m).unwrap();
        assert_eq!(visual.metadata(0x2080).landscape_edges, None);

        m.write32(0xc1d688, 1).unwrap();
        m.write32(0xaf036c, 8).unwrap();
        visual.event(0x42f03e, &regs, &m).unwrap();
        visual.event(0x410d80, &regs, &m).unwrap();
        assert_eq!(visual.metadata(0x2080).world_scale, Some(1.1));
        assert_eq!(visual.metadata(0x2080).landscape_edges, None);
        visual.wide=false;assert_eq!(visual.metadata(0x2080).landscape_edges,None);
        assert_eq!(super::gameplay_room(&Memory::default()),None);
    }
    #[test]
    fn stage_two_area_two_keeps_the_classic_right_edge_for_actors_only() {
        let mut memory = Memory::default();
        for p in [0x1000, 0x482000, 0x483000, 0xa2d000, 0xc1d000, 0xaf0000, 0xd7d000] {
            memory.map(p,4096,Permission::ReadWrite,"presentation room",&[]).unwrap();
        }
        for (p,v) in [(0xd7d0c8,0),(0xc1d688,1),(0x4830c4,1),(0xaf036c,1)] {
            memory.write32(p,v).unwrap();
        }
        let mut visual = VisualState {wide:true,..Default::default()};
        let original = 640f32.to_bits();
        let mut regs = [0; 8];
        regs[4] = 0x1000;
        memory.write32(0x1008, 0x2000).unwrap();
        for (p, v) in [(0x482c28, 5444), (0x482c30, 280), (0xaf0368, 6144), (0xa2d054, 500)] {
            memory.write32(p, v).unwrap();
        }
        visual.event(0x42f03e, &regs, &memory).unwrap();
        assert_eq!(visual.comparison(0x446976,original,Some(0)),original);
        assert_eq!(visual.comparison(0x4475b6,original,Some(0)),original);
        assert_ne!(visual.comparison(0x401aab,original,Some(0)),original);
        for (origin, tag) in [(0x446b04, Some(16)), (0x446fbd, Some(16)), (0x4476a2, Some(16)), (0x401c7e, None)] {
            memory.write32(0x100c, origin).unwrap();
            visual.event(0x410d80, &regs, &memory).unwrap();
            assert_eq!(visual.anchor(0x2080), tag);
        }
        memory.write32(0x482c28, 4622).unwrap();
        visual.event(0x42f03e, &regs, &memory).unwrap();
        assert_ne!(visual.comparison(0x446976,original,Some(0)),original);
        memory.write32(0x100c, 0x446b04).unwrap();
        visual.event(0x410d80, &regs, &memory).unwrap();
        assert_eq!(visual.anchor(0x2080), None);
    }
    #[test]
    fn hor_plus_keeps_source_background_and_entity_projection_without_extra_translation() {
        let mut memory=Memory::default();
        for address in [0x1000,0x3000,0x482000,0x489000,0xa2d000,0xaf0000,0xd7d000] {
            memory.map(address,4096,Permission::ReadWrite,"own background fixture",&[]).unwrap();
        }
        for(p,v)in[(0x482c28,320),(0x482c30,0),(0xaf0460,0),(0xaf0368,3000),(0xa2d054,500),(0x489a84,500f32.to_bits()),(0xd7d0c8,0),(0x1004,0x76a850+14*12),(0x1008,0x2000),(0x100c,0x401c7e)] {memory.write32(p,v).unwrap();}
        let mut regs=[0;8];regs[4]=0x1000;regs[3]=0x3000;let mut visual=VisualState::default();visual.wide=true;
        visual.event(0x42f03e,&regs,&memory).unwrap();
        // A new view setup precedes emission; retain that view in each command.
        memory.write32(0x482c28,400).unwrap();
        visual.event(0x42f03e,&regs,&memory).unwrap();
        for factor in [0f32,0.25,0.5,1.] {
            memory.write32(0x301c,factor.to_bits()).unwrap();let before=memory.read(0x3000,4096).unwrap().to_vec();
            visual.event(0x410d80,&regs,&memory).unwrap();let data=visual.metadata(0x2080);
            assert_eq!(data.anchor,None);assert_eq!(data.background_projection,None);
            assert_eq!(memory.read(0x3000,4096).unwrap(),before);
        }
        memory.write32(0x100c,0xdead).unwrap();memory.write32(0x1004,0x76a850+25*12).unwrap();
        visual.event(0x410d80,&regs,&memory).unwrap();let data=visual.metadata(0x2080);assert_eq!(data.anchor,Some(15));assert_eq!(data.background_projection,None);
        let queued=visual.metadata(0x2080).background_projection;
        memory.write32(0x482c28,1200).unwrap();visual.event(0x42f03e,&regs,&memory).unwrap();
        assert_eq!(visual.metadata(0x2080).background_projection,queued,"later views cannot move an already queued entity");
        memory.write32(0x1008,0x2200).unwrap();visual.event(0x410d80,&regs,&memory).unwrap();
        assert_eq!(visual.metadata(0x2280).background_projection,None);
        assert_eq!(visual.metadata(0x2080).background_projection,queued);
        visual.wide=false;assert_eq!(visual.metadata(0x2080).background_projection,None);
    }
    #[test]
    fn hor_plus_preserves_source_view_and_zoom_at_both_area_edges() {
        let mut memory=Memory::default();
        for address in [0x482000,0x489000,0xa2d000,0xaf0000,0xd7d000] {
            memory.map(address,4096,Permission::ReadWrite,"own camera fixture",&[]).unwrap();
        }
        memory.write32(0x489a84,500f32.to_bits()).unwrap();
        memory.write32(0xa2d054,500).unwrap();
        let regs=[0xabcdef01;8];
        let mut visual=VisualState::default();visual.wide=true;
        // Different area origins, lengths and zoom offsets, without stage IDs.
        for scene in [0,1] {for (left,right) in [(0i32,3000i32),(-900,800),(320,6400)] {
            for zoom in [-200i32,0,200] {
                let depth=(zoom+500)as f32;let original_half=320.*depth/500.;
                for edge in [0,1] {
                    let x=if edge==0{left as f32+original_half}else{right as f32-original_half};
                    // Source camera coordinates are signed integers.
                    let x=x as i32;
                    for (p,value) in [(0xd7d0c8,scene),(0x482c28,x as u32),(0x482c30,zoom as u32),(0xaf0460,left as u32),(0xaf0368,right as u32)] {
                        memory.write32(p,value).unwrap();
                    }
                    let before:[Vec<u8>;5]=[0x482000,0x489000,0xa2d000,0xaf0000,0xd7d000].map(|p|memory.read(p,4096).unwrap().to_vec());
                    visual.event(0x42f03e,&regs,&memory).unwrap();
                    assert_eq!(visual.camera,[0.,0.]);
                    assert_eq!(visual.cull_reserve,visual.camera[0].abs());
                    // The same source-projected edge must land at the new
                    // viewport edge after centering and the extra camera shift.
                    let world=if edge==0{left}else{right};
                    let projected=(world as f32-x as f32)*500./depth+320.;
                    let wide=projected+320./3.-visual.camera[0];
                    let expected=projected+320./3.;
                    assert!((wide-expected).abs()<0.001,"{left} {right} {zoom} {edge}: {wide}");
                    for (p,bytes) in [0x482000,0x489000,0xa2d000,0xaf0000,0xd7d000].into_iter().zip(before) {
                        assert_eq!(memory.read(p,4096).unwrap(),bytes);
                    }
                }
            }
        }}
        for scene in [2,4,6,8] {
            memory.write32(0xd7d0c8,scene).unwrap();visual.event(0x42f03e,&regs,&memory).unwrap();assert_eq!(visual.camera,[0.,0.]);
        }
        visual.wide=false;visual.event(0x42f03e,&regs,&Memory::default()).unwrap();
    }
    #[test]
    fn camera_clamps_to_playable_extents_without_changing_the_original_camera() {
        let x = 0f32;
        let c = clamp_camera(x, 500., -320., 3000., 500.);
        assert!((c[0] - 106.66666).abs() < 0.001);
        assert_eq!(x, 0.);
        assert_eq!(clamp_camera(1000., 500., -320., 3000., 500.), [0., 1.]);
        let c = clamp_camera(2680., 500., -320., 3000., 500.);
        assert!((c[0] + 106.66666).abs() < 0.001);
        assert_eq!(clamp_camera(0., 500., -320., 320., 500.), [0., 1.]);
        assert_eq!(clamp_camera(0., 0., 0., 3000., 500.), [0., 0.]);
        assert_eq!(clamp_camera(f32::NAN, 500., 0., 3000., 500.), [0., 0.]);
    }
    #[test]
    fn camera_extreme_and_near_depths_never_shift_more_than_one_native_margin() {
        for x in [-100000f32,-500.,0.,1000.,3000.,100000.] {for z in [1f32,100.,500.,10000.] {
            let c=clamp_camera(x,z,0.,3000.,500.);assert!(c[0].is_finite() && c[0].abs()<=320./3.);
        }}
    }
    #[test]
    fn native_pattern_iterator_preserves_original_phase_and_only_changes_visual_scene_six() {
        let mut m = Memory::default();
        m.map(0xd7d000, 512, Permission::ReadWrite, "own scene", &[])
            .unwrap();
        m.map(0x48e000, 1024, Permission::ReadWrite, "own tile", &[])
            .unwrap();
        m.write32(0xd7d0c8, 6).unwrap();
        m.write32(0x48e2d0, 128).unwrap();
        let mut v = VisualState::default();
        v.wide = true;
        assert_eq!(v.constant(0x45e031, u32::MAX, &m) as i32, -2);
        assert_eq!(v.constant(0x45e02c, 640, &m), 747);
        for offset in [-127f32, 0., 127.] {
            let left = -2. * 128. + offset;
            let right = 6. * 128. + offset + 128.;
            assert!(left <= -320. / 3. && right >= 640. + 320. / 3.);
        }
        for scene in [0, 1, 2, 4, 8] {
            m.write32(0xd7d0c8, scene).unwrap();
            assert_eq!(v.constant(0x45e031, u32::MAX, &m), u32::MAX);
            assert_eq!(v.constant(0x45e02c, 640, &m), 640);
        }
    }
    #[test]
    fn source_command_metadata_identifies_backgrounds_and_screen_ui() {
        let mut m = Memory::default();
        m.map(0x1000, 64, Permission::ReadWrite, "own queue stack", &[])
            .unwrap();
        m.write32(0x1008, 0x2000).unwrap();
        m.write32(0x1004, 0x76a850 + 25 * 12).unwrap();
        let mut regs = [0; 8];
        regs[4] = 0x1000;
        let mut v = VisualState::default();
        v.wide = true;
        for (origin, expected) in [(0x46b6c1, 8), (0x45e1ac, 9), (0x461faf, 10), (0x46241b, 11), (0x465fa3, 12), (0x4525fd, 13), (0x452728, 15), (0x4527dd, 15), (0xdead, 15)] {
            m.write32(0x100c, origin).unwrap();
            v.event(0x410d80, &regs, &m).unwrap();
            assert_eq!(v.anchor(0x2080), Some(expected));
        }
    }
    #[test]
    fn nested_time_label_and_stage_separator_keep_their_complete_header_anchor(){
        let mut m=Memory::default();m.map(0x1000,64,Permission::ReadWrite,"own nested helper stack",&[]).unwrap();
        m.write32(0x1004,0x76a850+25*12).unwrap();m.write32(0x1008,0x2000).unwrap();m.write32(0x100c,0x402e25).unwrap();
        let mut v=VisualState::default();v.wide=true;let mut regs=[0;8];regs[4]=0x1000;
        for (caller,tag) in [(0x46231d,11),(0x462108,10),(0x12345678,15)]{
            m.write32(0x1020,caller).unwrap();let before=m.read(0x1000,64).unwrap().to_vec();
            v.event(0x410d80,&regs,&m).unwrap();assert_eq!(v.anchor(0x2080),Some(tag));assert_eq!(m.read(0x1000,64).unwrap(),before);
        }
    }
    #[test]
    fn widened_visual_rejection_is_scoped_to_reviewed_x_checks_and_world_scenes() {
        let mut v = VisualState::default();
        for pc in LEFT {
            assert_eq!(v.comparison(pc, 0, Some(0)), 0);
        }
        v.wide = true;
        for scene in [Some(0), Some(1), Some(2), Some(4)] {
            for pc in LEFT {
                assert_eq!(f32::from_bits(v.comparison(pc, 0, scene)), -320f32 / 3.);
            }
            for pc in RIGHT {
                assert_eq!(
                    f32::from_bits(v.comparison(pc, 640f32.to_bits(), scene)),
                    640f32 + 320f32 / 3.
                );
            }
        }
        for scene in [None, Some(6), Some(8)] {
            assert_eq!(v.comparison(LEFT[0], 0, scene), 0);
            assert_eq!(
                v.comparison(RIGHT[0], 640f32.to_bits(), scene),
                640f32.to_bits()
            );
        }
        for pc in [0x42f32e, 0x42f8d8, 0x401afb, 0x4469c6, 0x447606] {
            for n in [0, 640f32.to_bits()] {
                assert_eq!(v.comparison(pc, n, Some(0)), n);
            }
        }
        assert_eq!(
            v.comparison(LEFT[0], 1f32.to_bits(), Some(0)),
            1f32.to_bits()
        );
    }
    #[test]
    fn panel_metadata_tracks_reused_queue_nodes_without_changing_source_memory() {
        let mut memory = Memory::default();
        memory
            .map(0x1000, 64, Permission::ReadWrite, "own stack", &[])
            .unwrap();
        memory.write32(0x1008, 0x2000).unwrap();
        let before = memory.read(0x1000, 64).unwrap().to_vec();
        let mut v = VisualState::default();
        v.wide = true;
        let mut regs = [0u32; 8];
        regs[4] = 0x1000;
        for slot in 0..3 {
            regs[7] = slot;
            v.event(0x464e64, &regs, &memory).unwrap();
            v.event(0x410d80, &regs, &memory).unwrap();
            assert_eq!(v.anchor(0x2080), Some(slot as u8));
        }
        v.event(0x4659b2, &regs, &memory).unwrap();
        v.event(0x410d80, &regs, &memory).unwrap();
        assert_eq!(v.anchor(0x2080), None);
        assert_eq!(memory.read(0x1000, 64).unwrap(), before);
        v.wide = false;
        v.event(0x410d80, &[0; 8], &memory).unwrap();
    }
}

/// Additional camera used only when emitting GPU vertices. The original camera,
/// player limits, projection matrix, update state and source memory stay intact.
pub fn clamp_camera(x: f32, z: f32, left: f32, right: f32, focal: f32) -> [f32; 2] {
    if ![x, z, left, right, focal].iter().all(|v| v.is_finite())
        || z <= 0.
        || focal <= 0.
        || right <= left
    {
        return [0., 0.];
    }
    let half = (480. * 16. / 9.) * 0.5 * z / focal;
    let target = if right - left < half * 2. {
        (left + right) * 0.5
    } else {
        x.clamp(left + half, right - half)
    };
    // One bounded screen-space offset for every world depth; never reproject
    // each vertex independently from global camera state.
    [((target - x) * focal / z).clamp(-320. / 3., 320. / 3.), 1.]
}
