//! Bounded, low-rate CPU block samples. Costs are sampled block durations,
//! not GPU time, complete frame time, or time spent in host services.
use std::{collections::BTreeMap, time::Instant};
pub(crate) struct Profiler {
    pub detailed: bool,
    pub graphics_ns: [u64;6],
    random: u32,
    remaining: u32,
    since: Instant,
    blocks: u64,
    samples: BTreeMap<u32, (u64, u128)>,
    dots: [u64; 2],
    render_paths: [[u64; 3]; 9],
    startup_reported: bool,
    loading: Option<BTreeMap<u32, (u64, u128)>>,
}
impl Default for Profiler {
    fn default() -> Self {
        Self {
            detailed: false,
            graphics_ns: [0;6],
            random: 0xa39b71d5,
            remaining: 4096,
            since: Instant::now(),
            blocks: 0,
            samples: BTreeMap::new(),
            dots: [0; 2],
            render_paths: [[0; 3]; 9],
            startup_reported: false,
            loading: None,
        }
    }
}
impl Profiler {
    // Only active on diagnostic frames. Measure complete linked dispatch
    // entries, independently of the existing randomized block sampler.
    #[inline]
    pub fn graphics_start(&self, pc:u32) -> Option<(usize,Instant)> {
        if !self.detailed { return None; }
        let slot = match pc {
            0x410590 => 0, 0x4101d0 => 1, 0x40f7b5 => 2,
            0x410890 => 3, 0x410430 => 4, 0x44690b => 5,
            _ => return None,
        };
        Some((slot,Instant::now()))
    }

    pub fn load_boundary(&mut self, begin: bool, scene: u32) {
        if begin {
            if !self.startup_reported {
                self.startup_reported = true;
                // Snapshot the current sampling window without clearing the
                // ten-second profile or mixing in the first scene's blocks.
                let mut rows: Vec<_> = self.samples.iter().collect();
                top_samples(&mut rows);
                let top: Vec<_> = rows.into_iter()
                    .map(|(pc, (n, ns))| format!("{pc:08x}:{n}:{ns}")).collect();
                rbo_diagnostics::line(format_args!(
                    "RBO_PROFILE pre_scene_blocks window_ms={:.3} blocks={} samples={} top_pc_count_sample_ns={:?}",
                    self.since.elapsed().as_secs_f64() * 1000.0, self.blocks,
                    self.samples.values().map(|v| v.0).sum::<u64>(), top));
            }
            self.loading = Some(BTreeMap::new());
        } else if let Some(samples) = self.loading.take() {
            let mut rows: Vec<_> = samples.iter().collect();
            top_samples(&mut rows);
            let top: Vec<_> = rows.into_iter().map(|(pc,(n,ns))| format!("{pc:08x}:{n}:{ns}")).collect();
            rbo_diagnostics::line(format_args!(
                "RBO_PROFILE init_blocks scene_id={} samples={} top_pc_count_sample_ns={:?}",
                scene, samples.values().map(|v| v.0).sum::<u64>(), top));
        }
    }
    #[inline]
    pub fn render_attempt(&mut self, path: usize) { self.render_paths[path][0] += 1; }
    #[inline]
    pub fn render_hit(&mut self, path: usize, units: u32) {
        self.render_paths[path][1] += 1;
        self.render_paths[path][2] += u64::from(units);
    }
    pub fn dot_counts(&self) -> [u64; 2] {
        self.dots
    }
    #[inline]
    pub fn dot_hits(&mut self, count: u64) {
        self.dots[0] += count;
        self.dots[1] += count;
    }
    #[inline]
    pub fn dot(&mut self, hit: bool) {
        self.dots[0] += 1;
        if hit {
            self.dots[1] += 1;
        }
    }
    #[inline]
    pub fn start(&mut self) -> Option<Instant> {
        self.blocks += 1;
        self.remaining -= 1;
        if self.remaining != 0 {
            return None;
        }
        let mut x = self.random;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.random = x;
        self.remaining = 2048 + (x & 4095);
        Some(Instant::now())
    }
    pub fn end(&mut self, pc: u32, start: Instant) {
        let ns = start.elapsed().as_nanos();
        if let Some(samples) = &mut self.loading {
            if samples.len() < 4096 || samples.contains_key(&pc) {
                let entry = samples.entry(pc).or_default();
                entry.0 += 1;
                entry.1 += ns;
            }
        }
        if self.samples.len() < 4096 || self.samples.contains_key(&pc) {
            let v = self.samples.entry(pc).or_default();
            v.0 += 1;
            v.1 += ns;
        }
        if self.since.elapsed().as_secs() < 10 {
            return;
        }
        let mut rows: Vec<_> = self.samples.iter().collect();
        // Keep the same top16 and address tie-break without sorting all entries.
        top_samples(&mut rows);
        rbo_diagnostics::line(format_args!("RBO_PROFILE AOT sampled CPU blocks: blocks={} samples={} wall_ms={:.3} top_pc_count_sample_ns={:?}",self.blocks,self.samples.values().map(|v|v.0).sum::<u64>(),self.since.elapsed().as_secs_f64()*1000.,rows.into_iter().take(16).map(|(pc,(n,ns))|format!("{pc:08x}:{n}:{ns}")).collect::<Vec<_>>()));
        rbo_diagnostics::line(format_args!(
            "RBO_PROFILE ordered dot expressions: attempts={} hits={}",
            self.dots[0], self.dots[1]
        ));
        for (name, counters) in ["collect", "sort", "reciprocal", "vertex_offset_batch", "fob_opcode", "entity_walk", "truncate_call", "matrix_cache", "vertex_group"].into_iter().zip(self.render_paths) {
            if counters[0] != 0 {
                rbo_diagnostics::line(format_args!("RBO_PROFILE render_kernel name={name} attempts={} hits={} source_units={}", counters[0], counters[1], counters[2]));
            }
        }
        self.render_paths = [[0; 3]; 9];
        self.dots = [0; 2];
        self.samples.clear();
        self.blocks = 0;
        self.since = Instant::now();
    }
}

fn top_samples(rows:&mut Vec<(&u32,&(u64,u128))>){
    let key=|(pc,value):&(&u32,&(u64,u128))|(std::cmp::Reverse(value.1),**pc);
    if rows.len()>16{rows.select_nth_unstable_by_key(16,key);rows.truncate(16);}
    rows.sort_unstable_by_key(key);
}
#[cfg(test)]mod tests{
    #[test]
    fn grouped_products_preserve_counts() {
        let mut grouped = super::Profiler::default();
        let mut scalar = super::Profiler::default();
        for count in [2, 9, 16, 9] {
            grouped.dot(false);
            scalar.dot(false);
            grouped.dot_hits(count);
            for _ in 0..count { scalar.dot(true); }
            assert_eq!(grouped.dot_counts(), scalar.dot_counts());
        }
    }

 use super::*;
 #[test]fn partial_profile_sort_matches_full_stable_sort_including_ties(){
  for count in[0,1,15,16,17,100,4096]{
   let values:BTreeMap<u32,(u64,u128)>=(0..count).map(|i|(i,(i as u64,(i%31)as u128))).collect();
   let mut expected:Vec<_>=values.iter().collect();expected.sort_by_key(|(_,v)|std::cmp::Reverse(v.1));expected.truncate(16);
   let mut actual:Vec<_>=values.iter().collect();top_samples(&mut actual);assert_eq!(actual,expected);
  }
 }
}
