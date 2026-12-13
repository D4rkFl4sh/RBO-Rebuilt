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
#[derive(Default)]
pub struct VisualState {
    pub wide: bool,
    panel: Option<u8>,
    anchors: HashMap<u32, Metadata>,
    pub camera: [f32; 2],
    cull_reserve: f32,
    world_scale:Option<f32>,
    landscape_edges:bool,
}
#[derive(Clone,Copy,Default)]
pub struct Metadata {
    pub anchor: Option<u8>,
    /// Queued world translation: delta-camera-X * depth * layer factor.
    /// Multiply by each emitted reciprocal depth in the GPU vertex copy.
    pub background_projection: Option<f32>,
    pub world_scale:Option<f32>,
    pub landscape_edges:bool,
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
                // Presentation experiment only: base Stage2, zero-based Area7
                // (Phreeoni). Snapshot with the view; queued nodes keep their scope.
                self.landscape_edges=phreeoni_room(memory);
                // User-approved crop of only the world in these narrow rooms.
                // Snapshot at view setup; never change guest camera/zoom state.
                self.world_scale=(||{
                    if !matches!(memory.read32(0xd7d0c8).ok()?,0|1){return None;}
                    let index=memory.read32(0xc1d688).ok()?;if index>=10{return None;}
                    if memory.read32(0x4830c0+index*4).ok()?==0&&matches!(memory.read32(0xaf036c).ok()?,2|5){Some(4./3.)}else{None}
                })();
            }
            0x464c70 | 0x4659b2 => self.panel = None,
            0x464e64 => self.panel = u8::try_from(regs[7]).ok().filter(|n| *n < 3),
            0x410d80 => {
                let command = memory.read32(
                    regs[4]
                        .checked_add(8)
                        .ok_or("Visual queue stack overflow")?,
                )?;
                let vertices = command
                    .checked_add(0x80)
                    .ok_or("Visual vertex address overflow")?;
                let origin = regs[4].checked_add(12).and_then(|p| memory.read32(p).ok());
                let head = memory.read32(regs[4] + 4)?;
                let layer = head
                    .checked_sub(0x76a850)
                    .filter(|n| n % 12 == 0 && *n < 256 * 12)
                    .map(|n| n / 12);
                //402D00 queues labels/delimiters through40D430 after saving
                //ESI/EDI. Its source caller is at SP+32, not the direct SP+12.
                let helper_caller=if origin==Some(0x402e25) {regs[4].checked_add(32).and_then(|p|memory.read32(p).ok())}else{None};
                let tag = self.panel.or_else(|| match (origin,helper_caller) {
                    (Some(0x46b6c1),_) => Some(8),
                    (Some(0x45e1ac),_) => Some(9),
                    (Some(0x461faf | 0x4620a9 | 0x4621b7 | 0x4622b2),_) => Some(10), //Stage/area header.
                    (Some(0x46241b),_) => Some(11), //Clock.
                    (Some(0x465ac3 | 0x465c01 | 0x465d26 | 0x465e65 | 0x465fa3),_) => Some(12), //Currency group.
                    (Some(0x402e25),Some(0x462108)) => Some(10), //Stage/area separator.
                    (Some(0x402e25),Some(0x46231d)) => Some(11), //TIME label.
                    _ => layer.filter(|n| *n >= 25).map(|_| 15),
                });
                // Hor+ does not translate scenery or entities relative to
                // their source view. Only explicit interface anchors need tags.
                let background_projection=None;
                let world_scale=self.world_scale;
                if tag.is_some() || background_projection.is_some() || world_scale.is_some() || self.landscape_edges {
                    self.anchors.insert(vertices, Metadata{anchor:tag,background_projection,world_scale,landscape_edges:self.landscape_edges});
                } else {
                    self.anchors.remove(&vertices);
                }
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
    pub fn metadata(&self,vertices:u32)->Metadata {
        if self.wide {self.anchors.get(&vertices).copied().unwrap_or_default()}else{Metadata::default()}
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
            return (640f32 + 320f32 / 3. + self.cull_reserve).to_bits();
        }
        value
    }
}
fn phreeoni_room(memory:&Memory)->bool{
    (||->Option<bool>{
        if !matches!(memory.read32(0xd7d0c8).ok()?,0|1){return Some(false);}
        let index=memory.read32(0xc1d688).ok()?;
        Some(index<10&&memory.read32(0x4830c0+index*4).ok()?==1&&memory.read32(0xaf036c).ok()?==7)
    })().unwrap_or(false)
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::Permission;
    #[test]
    fn landscape_extension_is_only_queued_for_base_stage_two_phreeoni_without_memory_writes(){
        let mut m=Memory::default();for p in[0x1000,0x483000,0xc1d000,0xaf0000,0xd7d000]{m.map(p,4096,Permission::ReadWrite,"own room fixture",&[]).unwrap();}
        m.write32(0x1008,0x2000).unwrap();m.write32(0x100c,0x401c7e).unwrap();m.write32(0x1004,0x76a850+14*12).unwrap();let mut regs=[0;8];regs[4]=0x1000;
        let mut visual=VisualState::default();visual.wide=true;
        for(scene,stage,area,expected)in[(0,1,7,true),(1,1,7,true),(0,0,7,false),(0,1,6,false),(0,2,7,false),(2,1,7,false)]{
            for(p,v)in[(0xd7d0c8,scene),(0xc1d688,stage),(0x4830c0+stage*4,stage),(0xaf036c,area)]{m.write32(p,v).unwrap();}
            let pages:[Vec<u8>;5]=[0x1000,0x483000,0xc1d000,0xaf0000,0xd7d000].map(|p|m.read(p,4096).unwrap().to_vec());
            visual.event(0x42f03e,&regs,&m).unwrap();visual.event(0x410d80,&regs,&m).unwrap();assert_eq!(visual.metadata(0x2080).landscape_edges,expected);
            for(p,bytes)in[0x1000,0x483000,0xc1d000,0xaf0000,0xd7d000].into_iter().zip(pages){assert_eq!(m.read(p,4096).unwrap(),bytes);}
        }
        visual.wide=false;assert!(!visual.metadata(0x2080).landscape_edges);
        assert!(!super::phreeoni_room(&Memory::default()));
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
        for (origin, expected) in [(0x46b6c1, 8), (0x45e1ac, 9), (0x461faf, 10), (0x46241b, 11), (0x465fa3, 12), (0xdead, 15)] {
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
