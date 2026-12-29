//! Host-only native canvas. Never changes guest coordinates or simulation.
use crate::Result;

pub(crate) fn classic_right_opacity(vertices: &[u8]) -> f32 {
    let Ok(quad) = <&[u8; 128]>::try_from(vertices) else { return 1.; };
    let mut left = f32::INFINITY;
    for v in quad.chunks_exact(32) {
        let x = f32::from_le_bytes(v[..4].try_into().unwrap());
        if !x.is_finite() {
            return 1.;
        }
        left = left.min(x);
    }
    let t = ((639.5 - left) / 48.).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Presentation {
    pub wide: bool,
    pub size: [u32; 2],
    keep_aspect_ratio: bool,
}
impl Default for Presentation {
    fn default() -> Self {
        Self {
            wide: false,
            size: [640, 480],
            keep_aspect_ratio: true,
        }
    }
}
impl Presentation {
    pub fn new(wide: bool, size: [u32; 2]) -> Result<Self> {
        if !(640..=3840).contains(&size[0]) || !(360..=2160).contains(&size[1]) {
            return Err("Native render resolution outside supported range".into());
        }
        if wide && size[0] * 9 != size[1] * 16 {
            return Err("Native16:9 requires a supported16:9 resolution".into());
        }
        Ok(Self { wide, size, keep_aspect_ratio: true })
    }
    pub fn with_aspect_ratio(mut self, enabled: bool) -> Self {
        self.keep_aspect_ratio = enabled;
        self
    }
    pub fn applies(self, source: [u32; 2]) -> bool {
        self.wide && source == [640, 480]
    }
    /// Resolution scaling is independent of the optional wider game framing.
    /// Guest surfaces, coordinates and captures still use their source sizes.
    pub fn renders_native(self, source: [u32; 2]) -> bool {
        source == [640, 480]
    }
    pub fn scale(self) -> [f32; 2] {
        [self.size[0] as f32 / self.width(), self.size[1] as f32 / 480.]
    }
    pub fn extent(self, source: [u32; 2]) -> [u32; 2] {
        if self.renders_native(source) {
            self.size
        } else {
            source
        }
    }
    pub fn width(self) -> f32 {
        if self.wide { 480.0 * 16.0 / 9.0 } else { 640. }
    }
    pub fn shift(self) -> f32 {
        (self.width() - 640.0) * 0.5
    }
    pub fn viewports(self, source: [u32; 2], v: [u32; 6]) -> ([f32; 4], [u32; 6]) {
        let mut logical = [v[0] as f32, v[1] as f32, v[2] as f32, v[3] as f32];
        let mut physical = v;
        if self.renders_native(source) {
            let [sx,sy] = self.scale();
            if v[..4] == [0, 0, 640, 480] {
                logical = [0., 0., self.width(), 480.];
                physical[..4].copy_from_slice(&[0, 0, self.size[0], self.size[1]]);
            } else {
                logical[0] += self.shift();
                physical[0] = ((v[0] as f32 + self.shift()) * sx).round() as u32;
                physical[1] = (v[1] as f32 * sy).round() as u32;
                physical[2] = (((v[0] as f32 + v[2] as f32 + self.shift()) * sx).round() as u32)
                    .saturating_sub(physical[0]);
                physical[3] = (((v[1] as f32 + v[3] as f32) * sy).round() as u32)
                    .saturating_sub(physical[1]);
            }
        }
        (logical, physical)
    }
    /// The host tags the complete source player-panel emission, including glyphs,
    /// bars and portraits. Geometry alone cannot distinguish UI from world sprites.
    pub fn translate(self, source: [u32; 2], scene: Option<u32>, vertices: &mut [u8]) {
        self.translate_anchored(source, scene, None, vertices);
    }
    pub fn translate_anchored(
        self,
        source: [u32; 2],
        scene: Option<u32>,
        player: Option<u8>,
        vertices: &mut [u8],
    ) {
        if !self.applies(source) {
            return;
        }
        let read = |v: &[u8], n| f32::from_le_bytes(v[n..n + 4].try_into().unwrap());
        // Most draws are projected world geometry. Avoid UI rectangle analysis
        // there, and in the tavern/title/map where only one anchor is needed.
        let first_flat = vertices.first().is_some() && [1., 100.].contains(&read(vertices, 12));
        // Scene 10 (View Ranking) calls 46B590 from 45262C,
        // sharing the scrolling backdrop with title scene 2.
        // Scene8 is startup/logos and keeps its original4:3 presentation.
        if matches!(scene,Some(2 | 3 | 10)) && player == Some(8) {
            // Source backdrop is wider than the new canvas. Preserve its scale
            // and pan, but clamp translation so neither side can expose black.
            let (mut left, mut right) = (f32::INFINITY, f32::NEG_INFINITY);
            for v in vertices.chunks_exact(32) { left = left.min(read(v,0)); right = right.max(read(v,0)); }
            let shift = if right-left >= self.width() { 0f32.clamp(self.width()-right, -left) } else { self.shift() };
            for v in vertices.chunks_exact_mut(32) { let x=read(v,0)+shift; v[..4].copy_from_slice(&x.to_le_bytes()); }
            return;
        }
        if scene == Some(10) && player == Some(13) {
            for v in vertices.chunks_exact_mut(32) {
                let x = read(v, 0);
                let x = if (-0.5..=0.).contains(&x) {
                    -0.5
                } else if (639.5..=640.).contains(&x) {
                    self.width()
                } else {
                    x * self.width() / 640.
                };
                v[..4].copy_from_slice(&x.to_le_bytes());
            }
            return;
        }
        if !matches!(scene, Some(0 | 1)) || !first_flat || matches!(player, Some(0..=2 | 10..=12 | 14 | 17)) {
            let shift = match (scene, player) {
                (Some(0 | 1), Some(0)) => 18.,
                (Some(0 | 1), Some(2)) => self.shift() * 2. - 16.,
                (Some(0 | 1), Some(10)) => -39., //Stage/area right aligned over P1, leaving room for FPS.
                (Some(0 | 1), Some(11)) => self.shift() - 42., //Clock centered over P2.
                (Some(0 | 1), Some(12)) => self.shift() * 2. - 33., //Resources centered over P3.
                (Some(2), Some(8)) => 0.,
                _ => self.shift(),
            };
            for v in vertices.chunks_exact_mut(32) {
                let x = read(v, 0) + shift;
                v[..4].copy_from_slice(&x.to_le_bytes());
            }
            return;
        }
        let (mut xmin, mut xmax, mut ymin, mut ymax, mut flat) = (
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            true,
        );
        for v in vertices.chunks_exact(32) {
            xmin = xmin.min(read(v, 0));
            xmax = xmax.max(read(v, 0));
            ymin = ymin.min(read(v, 4));
            ymax = ymax.max(read(v, 4));
            flat &= [1., 100.].contains(&read(v, 12));
        }
        let player_shift = |slot: u8| match slot {
            0 => 18.,
            1 => self.shift(),
            _ => self.shift() * 2. - 16.,
        };
        let shift = match (scene, player) {
            (Some(0 | 1), Some(slot @ 0..=2)) => player_shift(slot),
            (Some(2), Some(8)) => 0., //1024x512 source backdrop starts at the native left edge.
            (Some(0 | 1), Some(15))
                if flat && ymin >= -1. && ymax <= 16. && xmin >= 0. && xmax <= 128. =>
            {
                -4.
            }
            (Some(0 | 1), Some(15)) if flat && ymin>=-1. && ymax<=16. && xmin>=140. && xmax<=280. => -39.,
            (Some(0 | 1), Some(15)) if flat && ymin>=-1. && ymax<=16. && xmin>=280. && xmax<=460. => self.shift()-42.,
            (Some(0 | 1), Some(15)) if flat && ymin>=-1. && ymax<=16. && xmin>=460. && xmax<=640. => self.shift()*2.-33.,
            (Some(0 | 1), Some(15))
                if flat && ymin >= 50. && ymax <= 74. && xmin >= -2. && xmax <= 640. =>
            {
                let slot = (((xmin + xmax) * 0.5 + 2.) / 214.).floor().clamp(0., 2.) as u8;
                player_shift(slot)
            }
            _ => self.shift(),
        };
        // Native full-width screen bands (replay confirmation, fades/curtains).
        // Only flat UI spanning the complete source width; world quads are not scaled.
        let band = matches!(scene, Some(0 | 1))
            && flat
            && xmin >= -1.
            && xmin <= 0.5
            && xmax >= 639.5
            && xmax <= 641.
            && ymin >= -1.
            && ymax <= 481.
            && ymax - ymin <= 160.
            && ymax > ymin;
        for v in vertices.chunks_exact_mut(32) {
            let x = read(v, 0);
            let x = if band {
                x * self.width() / 640.
            } else {
                x + shift
            };
            v[..4].copy_from_slice(&x.to_le_bytes());
        }
    }
    /// A high queue layer alone does not make projected world geometry HUD.
    /// Explicit panel/header tags stay fixed; generic layer15 still contains
    /// scenery/effects and must use the same camera as other projected draws.
    pub fn camera_anchored(self,source:[u32;2],scene:Option<u32>,camera:[f32;2],tag:Option<u8>,vertices:&mut[u8]){
        if matches!(tag,None|Some(15)){self.camera(source,scene,camera,vertices);}
    }
    /// Only source401850 scenery carries this coefficient. Its original camera
    /// factor and reciprocal vertex depth preserve layered background motion;
    /// ordinary entity quads continue through camera_anchored unchanged.
    pub fn background_camera(self,source:[u32;2],scene:Option<u32>,projection:f32,vertices:&mut[u8]) {
        if !self.applies(source)||!matches!(scene,Some(0|1))||!projection.is_finite(){return;}
        for vertex in vertices.chunks_exact_mut(32) {
            let rhw=f32::from_le_bytes(vertex[12..16].try_into().unwrap());
            if rhw>0.&&rhw<1. {
                let x=f32::from_le_bytes(vertex[..4].try_into().unwrap())-projection*rhw;
                if x.is_finite(){vertex[..4].copy_from_slice(&x.to_le_bytes());}
            }
        }
    }
    /// Adjust only a GPU copy of projected world vertices. Original memory,
    /// collision extents, camera-follow state and simulation speed are untouched.
    pub fn camera(
        self,
        source: [u32; 2],
        scene: Option<u32>,
        camera: [f32; 2],
        vertices: &mut [u8],
    ) {
        if !self.applies(source)
            || !matches!(scene, Some(0 | 1))
            || camera[0] == 0.
            || camera[0].abs() > self.shift() + 0.001
            || !camera.iter().all(|v| v.is_finite())
        {
            return;
        }
        for v in vertices.chunks_exact_mut(32) {
            let rhw = f32::from_le_bytes(v[12..16].try_into().unwrap());
            if rhw > 0. && rhw < 1. {
                let x =
                    f32::from_le_bytes(v[..4].try_into().unwrap()) - camera[0];
                v[..4].copy_from_slice(&x.to_le_bytes());
            }
        }
    }
    pub fn scissor(self, source: [u32; 2], scene: Option<u32>, tag: Option<u8>) -> [u32; 4] {
        let size = self.extent(source);
        let centered_content = matches!((scene,tag),(Some(6),t) if t!=Some(9))
            || matches!((scene,tag),(Some(3),t) if t != Some(8))
            || matches!((scene,tag),(Some(10),t) if !matches!(t, Some(8 | 13)));
        if self.applies(source) && centered_content {
            let scale = size[1] as f32 / 480.;
            let left = (self.shift() * scale).round() as u32;
            let right = ((self.shift() + 640.) * scale).round() as u32;
            [left, 0, right - left, size[1]]
        } else {
            [0, 0, size[0], size[1]]
        }
    }
    pub fn playable(scene: Option<u32>) -> bool {
        matches!(scene, Some(0 | 1 | 2 | 3 | 4 | 6 | 10))
    }
    /// Full native texture is sampled proportionally. Non-world scenes expose only
    /// its central source 4:3 region; the rest stays black from the present clear.
    pub fn output(
        self,
        source: [u32; 2],
        size: [u32; 2],
        scene: Option<u32>,
    ) -> ([f32; 4], [u32; 4]) {
        let [w, h] = size;
        let wide = self.applies(source);
        let legacy = source == [640, 480] && !Self::playable(scene);
        let ratio = if self.keep_aspect_ratio && wide {
            [16u64, 9]
        } else if self.keep_aspect_ratio && source == [640, 480] {
            [4, 3]
        } else {
            [u64::from(w), u64::from(h)]
        };
        let (vw, vh) = if u64::from(w) * ratio[1] <= u64::from(h) * ratio[0] {
            (w as f32, w as f32 * ratio[1] as f32 / ratio[0] as f32)
        } else {
            (h as f32 * ratio[0] as f32 / ratio[1] as f32, h as f32)
        };
        let (x, y) = ((w as f32 - vw) * 0.5, (h as f32 - vh) * 0.5);
        let margin = if wide && legacy { vw / 8. } else { 0. };
        let x0 = (x + margin).round() as u32;
        let x1 = (x + vw - margin).round().min(w as f32) as u32;
        let y0 = y.round() as u32;
        let y1 = (y + vh).round().min(h as f32) as u32;
        (
            [x, y, vw, vh],
            [x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0)],
        )
    }
    pub fn overlay(self, source: [u32; 2], vertices: &mut [u8]) -> bool {
        if !self.applies(source) {
            return false;
        }
        let mut edges = [false;4];
        for v in vertices.chunks_exact(32) {
            let x=f32::from_le_bytes(v[..4].try_into().unwrap());
            let y=f32::from_le_bytes(v[4..8].try_into().unwrap());
            let side=if (-1.0..=0.5).contains(&x){0}else if (639.0..=641.0).contains(&x){1}else{return false;};
            let row=if (-1.0..=0.5).contains(&y){0}else if (479.0..=481.0).contains(&y){1}else{return false;};
            edges[side]=true;edges[2+row]=true;
        }
        if edges.iter().any(|v|!*v){return false;}
        // D3D transformed vertices use half-pixel edges. Cover the COMPLETE
        // physical target, including the first/last pixel at native resolutions.
        for v in vertices.chunks_exact_mut(32) {
            let x=f32::from_le_bytes(v[..4].try_into().unwrap());
            let y=f32::from_le_bytes(v[4..8].try_into().unwrap());
            v[..4].copy_from_slice(&(if x<320.{-0.5}else{self.width()-0.5}).to_le_bytes());
            v[4..8].copy_from_slice(&(if y<240.{-0.5f32}else{479.5}).to_le_bytes());
        }
        true
    }
    pub fn copy_rect(
        self,
        source: [u32; 2],
        destination: [u32; 2],
        rect: [u32; 4],
        origin: [u32; 2],
    ) -> Result<([u32; 4], [u32; 2])> {
        if !self.renders_native(source) && !self.renders_native(destination) {
            return Ok((rect, origin));
        }
        if source != destination {
            return Err(
                "Native canvas copy between different logical extents requires a scaled blit"
                    .into(),
            );
        }
        if rect == [0, 0, 640, 480] && origin == [0, 0] {
            return Ok(([0, 0, self.size[0], self.size[1]], [0, 0]));
        }
        let [sx,sy] = self.scale();
        let x = |n: u32| ((n as f32 + self.shift()) * sx).round() as u32;
        let y = |n: u32| (n as f32 * sy).round() as u32;
        Ok((
            [x(rect[0]), y(rect[1]), x(rect[2]), y(rect[3])],
            [x(origin[0]), y(origin[1])],
        ))
    }
    pub fn source_readback(self, source: [u32; 2], pixels: Vec<u8>) -> Result<Vec<u8>> {
        if !self.renders_native(source) || (!self.wide && self.size==source) {
            return Ok(pixels);
        }
        if pixels.len() != self.size[0] as usize * self.size[1] as usize * 4 {
            return Err("Physical readback dimensions mismatch".into());
        }
        let [sx,sy] = self.scale();
        let mut out = Vec::with_capacity(640 * 480 * 4);
        // Preserve pixel-center sampling while sharing horizontal offsets across rows.
        let columns: [usize; 640] = std::array::from_fn(|x| {
            let px = (((x as f32 + 0.5 + self.shift()) * sx) as u32).min(self.size[0] - 1);
            px as usize * 4
        });
        for y in 0..480 {
            let py = (((y as f32 + 0.5) * sy) as u32).min(self.size[1] - 1);
            let row = &pixels[py as usize * self.size[0] as usize * 4..];
            for &offset in &columns {
                out.extend_from_slice(&row[offset..offset + 4]);
            }
        }
        Ok(out)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clamped_camera_preserves_original_background_motion_at_each_layer_depth() {
        let p=Presentation::new(true,[1600,900]).unwrap();
        for left in [true,false] {for ground in [300f32,500.,700.] {for factor in [0f32,0.25,0.5,1.] {for depth in [500f32,1000.,2000.] {
            let half=p.width()*0.5*ground/500.;let source_half=320.*ground/500.;
            let target=if left{half}else{3000.-half};let original_edge=if left{source_half}else{3000.-source_half};
            let mut previous:Option<f32>=None;
            for progress in [0f32,0.25,0.75,1.] {
                let camera=original_edge+(target-original_edge)*progress;
                let shift=(target-camera)*500./ground;
                let source_x=(2000.-camera*factor)*500./depth+320.;
                let mut v=quad(source_x,100.,80.,120.,1./depth);let original=v.clone();
                p.background_camera([640,480],Some(0),shift*ground*factor,&mut v);p.translate([640,480],Some(0),&mut v);
                let expected=(2000.-target*factor)*500./depth+320.+p.shift();
                assert!((x(&v)-expected).abs()<0.001);
                if let Some(previous)=previous {assert!((x(&v)-previous).abs()<0.001,"layer reversed while native camera was clamped");}previous=Some(x(&v));
                for(a,b)in v.chunks_exact(32).zip(original.chunks_exact(32)){assert_eq!(&a[4..],&b[4..]);}
                assert!((x(&v[32..])-x(&v)-80.).abs()<0.001);
            }
        }}}}
        let mut flat=quad(10.,20.,100.,80.,1.);let original=flat.clone();p.background_camera([640,480],Some(0),30000.,&mut flat);assert_eq!(flat,original);
    }
    #[test]
    fn native_four_by_three_changes_resolution_without_changing_original_coordinates() {
        for size in [[640,480],[800,600],[1024,768],[1280,960],[1440,1080]] {
            let p=Presentation::new(false,size).unwrap();
            assert_eq!(p.extent([640,480]),size);assert_eq!(p.width(),640.);assert_eq!(p.shift(),0.);
            assert_eq!(p.extent([256,256]),[256,256]);
            let source=[0,0,640,480,0,1f32.to_bits()];let(l,v)=p.viewports([640,480],source);
            assert_eq!(l,[0.,0.,640.,480.]);assert_eq!(v[..4],[0,0,size[0],size[1]]);
            let(_,v)=p.viewports([640,480],[0,1,640,479,0,1f32.to_bits()]);assert_eq!(v[1]+v[3],size[1]);
            assert_eq!(p.copy_rect([640,480],[640,480],[0,0,640,480],[0,0]).unwrap(),([0,0,size[0],size[1]],[0,0]));
            let mut vertices=quad(12.,42.,80.,60.,0.002);let original=vertices.clone();
            p.camera([640,480],Some(0),[100.,1.],&mut vertices);p.translate([640,480],Some(0),&mut vertices);assert_eq!(vertices,original);
            assert_eq!(p.output([640,480],size,Some(0)).1,[0,0,size[0],size[1]]);
        }
        // Non-wide16:9 windows keep the user's existing stretched-game option;
        // only native-wide mode changes framing. Copy/capture scale each axis.
        let p=Presentation::new(false,[1280,720]).unwrap();
        assert_eq!(p.scale(),[2.,1.5]);
        assert_eq!(p.copy_rect([640,480],[640,480],[10,20,30,60],[40,80]).unwrap(),([20,30,60,90],[80,120]));
        assert!(Presentation::new(false,[0,0]).is_err());
    }
    #[test]
    fn aspect_ratio_fits_the_live_client_or_stretches_when_disabled() {
        let standard = Presentation::new(false, [1280, 960]).unwrap();
        let wide = Presentation::new(true, [1280, 720]).unwrap();
        for (p, client, expected) in [
            (standard, [1600, 900], [200, 0, 1200, 900]),
            (standard, [800, 1000], [0, 200, 800, 600]),
            (wide, [1600, 1200], [0, 150, 1600, 900]),
            (wide, [800, 450], [0, 0, 800, 450]),
        ] {
            assert_eq!(p.output([640, 480], client, Some(0)).1, expected);
            assert_eq!(
                p.with_aspect_ratio(false).output([640, 480], client, Some(0)).1,
                [0, 0, client[0], client[1]],
            );
        }
    }

    #[test]
    fn native_four_by_three_capture_returns_original_logical_pixels() {
        let p=Presentation::new(false,[1280,960]).unwrap();let mut pixels=vec![0;1280*960*4];
        for y in 0..960 {for x in 0..1280 {let i=(y*1280+x)*4;pixels[i..i+4].copy_from_slice(&[(x/2%256)as u8,(y/2%256)as u8,7,255]);}}
        let capture=p.source_readback([640,480],pixels).unwrap();assert_eq!(capture.len(),640*480*4);
        for y in [0,19,479] {for x in [0,301,639] {let i=(y*640+x)*4;assert_eq!(capture[i..i+4],[(x%256)as u8,(y%256)as u8,7,255]);}}
    }
    #[test]
    fn ranking_background_fills_wide_canvas_while_tables_keep_source_frame() {
        let p=Presentation::new(true,[1600,900]).unwrap();
        assert_eq!(p.output([640,480],[1600,900],Some(10)).1,[0,0,1600,900]);
        assert_eq!(p.scissor([640,480],Some(10),Some(8)),[0,0,1600,900]);
        assert_eq!(p.scissor([640,480],Some(10),Some(13)),[0,0,1600,900]);
        for y in [-0.5, 431.5] {
            let mut band = quad(-0.5, y, 640., 48., 1.);
            let original = band.clone();
            p.translate_anchored([640,480], Some(10), Some(13), &mut band);
            assert_eq!(x(&band), -0.5);
            assert_eq!(x(&band[32..]), p.width());
            for (a, b) in band.chunks_exact(32).zip(original.chunks_exact(32)) {
                assert_eq!(&a[4..], &b[4..]);
            }
        }
        for tag in [None,Some(15)] {assert_eq!(p.scissor([640,480],Some(10),tag),[200,0,1200,900]);}
        for left in [-170f32,-80.,0.,80.] {
            let mut bg=quad(left,0.,1024.,512.,1.);let original=bg.clone();
            p.translate_anchored([640,480],Some(10),Some(8),&mut bg);
            assert!(x(&bg)<=0.001&&x(&bg[32..])>=p.width()-0.001);
            assert_eq!(x(&bg[32..])-x(&bg),1024.);
            for(a,b)in bg.chunks_exact(32).zip(original.chunks_exact(32)){assert_eq!(&a[4..],&b[4..]);}
        }
        let mut table=quad(40.,40.,560.,400.,1.);p.translate_anchored([640,480],Some(10),Some(15),&mut table);
        assert!((x(&table)-40.-p.shift()).abs()<0.001);
    }
    #[test]
    fn actor_outside_classic_right_becomes_visible_when_its_animation_reaches_the_view() {
        assert_eq!(classic_right_opacity(&quad(680., 380., 50., 80., 0.5)), 0.);
        assert_eq!(classic_right_opacity(&quad(615.5, 380., 50., 80., 0.5)), 0.5);
        assert_eq!(classic_right_opacity(&quad(590., 380., 50., 80., 0.5)), 1.);
        assert_eq!(classic_right_opacity(&[]), 1.);
    }
    fn quad(x: f32, y: f32, w: f32, h: f32, rhw: f32) -> Vec<u8> {
        let mut v = vec![0; 128];
        for (i, b) in v.chunks_exact_mut(32).enumerate() {
            b[..4].copy_from_slice(&(x + if i % 2 == 0 { 0. } else { w }).to_le_bytes());
            b[4..8].copy_from_slice(&(y + if i < 2 { 0. } else { h }).to_le_bytes());
            b[12..16].copy_from_slice(&rhw.to_le_bytes());
        }
        v
    }
    fn x(v: &[u8]) -> f32 {
        f32::from_le_bytes(v[..4].try_into().unwrap())
    }
    #[test]
    fn title_background_hud_counters_and_replay_bands_have_independent_anchors() {
        let p = Presentation::new(true, [1600, 900]).unwrap();
        let mut bg = quad(0., 0., 1024., 512., 1.);
        p.translate_anchored([640, 480], Some(2), Some(8), &mut bg);
        assert_eq!(x(&bg), 0.);
        let mut logo = quad(48., 24., 544., 176., 1.);
        p.translate_anchored([640, 480], Some(2), None, &mut logo);
        assert!((x(&logo) - 48. - p.shift()).abs() < 0.001);
        for (pos, expected) in [
            (quad(4., 2., 80., 8., 1.), 0.),
            (quad(470., 2., 168., 12., 1.), 470. + p.shift() * 2. - 33.),
            (quad(10., 52., 130., 8., 1.), 28.),
        ] {
            let mut pos = pos;
            p.translate_anchored([640, 480], Some(0), Some(15), &mut pos);
            assert!((x(&pos) - expected).abs() < 0.001);
        }
        for y in [0., 420.] {
            let mut band = quad(0., y, 640., 60., 1.);
            p.translate_anchored([640, 480], Some(0), Some(15), &mut band);
            assert_eq!(x(&band), 0.);
            assert!((x(&band[32..]) - p.width()).abs() < 0.001);
            assert_eq!(f32::from_le_bytes(band[4..8].try_into().unwrap()), y);
        }
    }
    #[test]
    fn stage_select_background_is_wide_but_map_and_labels_keep_source_four_by_three() {
        let p = Presentation::new(true, [1600, 900]).unwrap();
        assert_eq!(
            p.output([640, 480], [1600, 900], Some(6)).1,
            [0, 0, 1600, 900]
        );
        assert_eq!(p.scissor([640, 480], Some(6), Some(9)), [0, 0, 1600, 900]);
        assert_eq!(p.scissor([640, 480], Some(6), None), [200, 0, 1200, 900]);
    }
    #[test]
    fn native_world_camera_moves_only_projected_gpu_vertices_and_keeps_ui_fixed() {
        let p = Presentation::new(true, [1600, 900]).unwrap();
        let source = quad(0., 100., 100., 100., 0.002);
        let original = source.clone();
        let mut gpu = source.clone();
        p.camera([640, 480], Some(0), [p.shift(), 500.], &mut gpu);
        p.translate([640, 480], Some(0), &mut gpu);
        assert!(x(&gpu).abs() < 0.001);
        assert_eq!(source, original);
        assert_eq!(&gpu[4..32], &source[4..32]);
        let mut ui = quad(10., 50., 200., 12., 1.);
        let old = ui.clone();
        p.camera([640, 480], Some(0), [100., 500.], &mut ui);
        assert_eq!(ui, old);
    }
    #[test]
    fn projected_scenery_and_effect_layers_share_original_area_edges_with_world_sprites(){
        let p=Presentation::new(true,[1600,900]).unwrap();
        for (dx,left,edge)in[(p.shift(),0.,0.),(-p.shift(),540.,p.width())]{for rhw in[0.0001f32,0.002,0.5]{
            let mut world=quad(left,100.,100.,100.,rhw);let mut high=world.clone();
            p.camera_anchored([640,480],Some(0),[dx,1.],None,&mut world);
            p.camera_anchored([640,480],Some(0),[dx,1.],Some(15),&mut high);
            assert_eq!(world,high);
            p.translate_anchored([640,480],Some(0),Some(15),&mut high);
            let boundary=if dx>0.{x(&high)}else{x(&high[32..])};assert!((boundary-edge).abs()<0.001);
        }}
        for tag in[0,1,2,10,11,12]{let mut v=quad(10.,20.,100.,100.,0.25);let old=v.clone();p.camera_anchored([640,480],Some(0),[p.shift(),1.],Some(tag),&mut v);assert_eq!(v,old);}
        let mut ui=quad(10.,20.,100.,10.,1.);let old=ui.clone();p.camera_anchored([640,480],Some(0),[p.shift(),1.],Some(15),&mut ui);assert_eq!(ui,old);
        let mut legacy=quad(10.,20.,100.,100.,0.002);let old=legacy.clone();Presentation::default().camera_anchored([640,480],Some(0),[p.shift(),1.],Some(15),&mut legacy);assert_eq!(legacy,old);
    }
    #[test]
    fn fps_aps_glyphs_stay_top_left_without_moving_damage_average_or_original_four_by_three(){
        let p=Presentation::new(true,[1600,900]).unwrap();
        for x0 in [4f32,20.,48.,88.,112.]{
            let source=quad(x0,0.5,8.,8.,1.);let mut v=source.clone();
            p.translate_anchored([640,480],Some(0),Some(15),&mut v);
            assert!((x(&v)-x0+4.).abs()<0.001);assert_eq!(f32::from_le_bytes(v[4..8].try_into().unwrap()),0.5);
            let mut legacy=source.clone();Presentation::default().translate_anchored([640,480],Some(0),Some(15),&mut legacy);assert_eq!(legacy,source);
        }
        let mut damage=quad(10.,52.,130.,8.,1.);p.translate_anchored([640,480],Some(0),Some(15),&mut damage);assert_eq!(x(&damage),28.);assert_eq!(f32::from_le_bytes(damage[4..8].try_into().unwrap()),52.);
        //TIME label, all digits and punctuation must use the SAME translation.
        for x0 in [297.5f32,336.5,360.5,380.5,420.5]{
            let mut v=quad(x0,0.5,8.,16.,1.);p.translate_anchored([640,480],Some(0),Some(11),&mut v);
            assert!((x(&v)-x0-(p.shift()-42.)).abs()<0.001);assert_eq!(f32::from_le_bytes(v[4..8].try_into().unwrap()),0.5);
        }
    }
    #[test]
    fn scrolling_title_always_covers_native_canvas_without_stretching() {
        let p=Presentation::new(true,[1600,900]).unwrap();
        for left in [-400f32,-200.,-80.,0.,80.,200.] {
            let mut v=quad(left,0.,1024.,512.,1.);let original=v.clone();
            p.translate_anchored([640,480],Some(2),Some(8),&mut v);
            assert!(x(&v)<=0.001 && x(&v[32..])>=p.width()-0.001);
            assert!((x(&v[32..])-x(&v)-1024.).abs()<0.001);
            for (a,b) in v.chunks_exact(32).zip(original.chunks_exact(32)){assert_eq!(&a[4..],&b[4..]);}
        }
    }
    #[test]
    fn camera_shift_is_bounded_uniform_across_depths_and_inactive_outside_gameplay() {
        let p=Presentation::new(true,[1600,900]).unwrap();
        for dx in [-p.shift(),0.,p.shift()] {for rhw in [0.00001f32,0.001,0.002,0.5,0.999] {
            let mut v=quad(50.,100.,200.,160.,rhw);let old=v.clone();
            p.camera([640,480],Some(0),[dx,1.],&mut v);
            assert!((x(&v)-(50.-dx)).abs()<0.001);
            assert!((x(&v[32..])-x(&v)-200.).abs()<0.001);
            for(a,b)in v.chunks_exact(32).zip(old.chunks_exact(32)){assert_eq!(&a[4..],&b[4..]);}
        }}
        for scene in [Some(2),Some(4),Some(6),Some(8),None] {let mut v=quad(10.,20.,100.,100.,0.002);let old=v.clone();p.camera([640,480],scene,[100.,1.],&mut v);assert_eq!(v,old);}
    }
    #[test]
    fn complete_header_groups_share_panel_alignment_and_minimap_stays_centered() {
        let p=Presentation::new(true,[1600,900]).unwrap();
        for(tag,left,width,center)in [(10,153f32,116f32,172f32),(11,297.,130.,426.66666),(12,470.,160.,730.3333)]{
            let mut v=quad(left,0.,width,14.,1.);p.translate_anchored([640,480],Some(0),Some(tag),&mut v);
            assert!((x(&v)+width*0.5-center).abs()<0.01);
        }
        let mut v=quad(192.,80.,256.,64.,1.);p.translate_anchored([640,480],Some(0),Some(15),&mut v);
        assert!((x(&v)-192.-p.shift()).abs()<0.001);
    }
    #[test]
    fn opening_logos_and_title_are_centered_four_by_three() {
        let p = Presentation::new(true, [1600, 900]).unwrap();
        for scene in [None, Some(8)] {
            assert_eq!(
                p.output([640, 480], [1600, 900], scene),
                ([0., 0., 1600., 900.], [200, 0, 1200, 900])
            );
        }
        for scene in [Some(0), Some(1), Some(2), Some(4), Some(6),Some(10)] {
            assert_eq!(
                p.output([640, 480], [1600, 900], scene).1,
                [0, 0, 1600, 900]
            );
        }
        assert_eq!(
            Presentation::default().output([640, 480], [1600, 900], Some(8)),
            ([200., 0., 1200., 900.], [200, 0, 1200, 900])
        );
        let (v, c) = p.output([640, 480], [1920, 1200], Some(8));
        assert_eq!(v, [0., 60., 1920., 1080.]);
        assert_eq!(c, [240, 60, 1440, 1080]);
    }
    #[test]
    fn title_canvas_is_wide_and_bezel_artwork_is_never_squeezed() {
        let p = Presentation::new(true, [1600, 900]).unwrap();
        assert_eq!(
            p.output([640, 480], [1600, 900], Some(2)).1,
            [0, 0, 1600, 900]
        );
        for size in [[1600, 900], [1920, 1200], [1024, 768]] {
            let v = super::bezel_viewport([1672, 941], size);
            assert!((v[2] / 1672. - v[3] / 941.).abs() < 0.0001);
            assert!(v[0] >= 0. && v[1] >= 0.);
            assert!(v[0] + v[2] <= size[0] as f32 + 0.01 && v[1] + v[3] <= size[1] as f32 + 0.01);
        }
    }
    #[test]
    fn one_panel_anchor_moves_all_its_parts_together_without_moving_world_sprites() {
        let p = Presentation::new(true, [1600, 900]).unwrap();
        for slot in 0..3 {
            for (x, y, rhw) in [(4f32, 5f32, 100f32), (208., 55., 1.), (50., 20., 0.25)] {
                let mut v = vec![0u8; 96];
                for b in v.chunks_exact_mut(32) {
                    b[..4].copy_from_slice(&x.to_le_bytes());
                    b[4..8].copy_from_slice(&y.to_le_bytes());
                    b[12..16].copy_from_slice(&rhw.to_le_bytes());
                }
                let original = v.clone();
                p.translate_anchored([640, 480], Some(0), Some(slot), &mut v);
                assert!(
                    (f32::from_le_bytes(v[..4].try_into().unwrap())
                        - x
                        - (match slot {
                            0 => 18.,
                            1 => p.shift(),
                            _ => p.shift() * 2. - 16.,
                        }))
                    .abs()
                        < 0.001
                );
                assert_eq!(&v[4..32], &original[4..32]);
                let mut world = original;
                p.translate([640, 480], Some(0), &mut world);
                assert!(
                    (f32::from_le_bytes(world[..4].try_into().unwrap()) - x - p.shift()).abs()
                        < 0.001
                );
            }
        }
    }
    #[test]
    fn reference_hud_slots_and_partial_viewports_keep_consistent_coordinates() {
        let p = Presentation::new(true, [1280, 720]).unwrap();
        for (slot, left) in [4f32, 215., 426.].into_iter().enumerate() {
            let mut vertices = vec![0u8; 128];
            for (i, v) in vertices.chunks_exact_mut(32).enumerate() {
                v[..4].copy_from_slice(&(left + if i % 2 == 0 { 0. } else { 210. }).to_le_bytes());
                v[4..8].copy_from_slice(&(if i < 2 { 18f32 } else { 48f32 }).to_le_bytes());
                v[12..16].copy_from_slice(&1f32.to_le_bytes());
            }
            p.translate_anchored([640, 480], Some(0), Some(slot as u8), &mut vertices);
            let x = f32::from_le_bytes(vertices[..4].try_into().unwrap());
            assert!(
                (x - left
                    - (match slot {
                        0 => 18.,
                        1 => p.shift(),
                        _ => p.shift() * 2. - 16.,
                    }))
                .abs()
                    < 0.001
            );
        }
        let (_, v) = p.viewports([640, 480], [0, 1, 640, 479, 0, 1f32.to_bits()]);
        assert_eq!(v[1] + v[3], 720);
    }
    #[test]
    fn native_canvas_preserves_proportions_and_original_mode() {
        let p = Presentation::new(true, [1600, 900]).unwrap();
        let (l, v) = p.viewports([640, 480], [0, 0, 640, 480, 0, 1f32.to_bits()]);
        assert!((v[2] as f32 / l[2] - v[3] as f32 / l[3]).abs() < 0.0001);
        assert_eq!(p.extent([256, 256]), [256, 256]);
        assert_eq!(p.extent([640, 480]), [1600, 900]);
        assert!(Presentation::new(true, [1024, 768]).is_err());
        let mut b = vec![0; 96];
        for v in b.chunks_exact_mut(32) {
            v[..4].copy_from_slice(&20f32.to_le_bytes());
            v[4..8].copy_from_slice(&100f32.to_le_bytes());
            v[12..16].copy_from_slice(&1f32.to_le_bytes());
        }
        let original = b.clone();
        Presentation::default().translate([640, 480], Some(0), &mut b);
        assert_eq!(b, original);
        p.translate([640, 480], Some(0), &mut b);
        assert!((f32::from_le_bytes(b[..4].try_into().unwrap()) - 126.66666).abs() < 0.001);
        assert_eq!(&b[4..32], &original[4..32]);
        assert_eq!(
            p.copy_rect([640, 480], [640, 480], [0, 0, 640, 480], [0, 0])
                .unwrap(),
            ([0, 0, 1600, 900], [0, 0])
        );
    }
}

/// Fit the full supplied artwork proportionally. The centered4:3 content covers
/// the inner artwork, as requested; the original side art is never squeezed.
pub fn bezel_viewport(image: [u32; 2], window: [u32; 2]) -> [f32; 4] {
    let scale = (window[0] as f32 / image[0] as f32).min(window[1] as f32 / image[1] as f32);
    let w = image[0] as f32 * scale;
    let h = image[1] as f32 * scale;
    [
        (window[0] as f32 - w) * 0.5,
        (window[1] as f32 - h) * 0.5,
        w,
        h,
    ]
}
