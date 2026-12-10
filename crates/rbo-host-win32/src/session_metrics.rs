//! Own, bounded session measurements. Reads clocks only; never changes the game.
//! Loads run from scene teardown/initialization to the first successful Present
//! after initialization. This excludes menu dwell, fade-out before teardown,
//! movie playback and minimized time. FPS counts presentation intervals, not
//! simulation ticks or an arithmetic mean of sampled FPS values.
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

// Reviewed base-program boundaries: the main loop enters the initialization block at
// 439DEC (call instruction439DF3), resumes at439DF8, and begins old-scene teardown at439E67. These are
// descriptive observations, not game functions or replacement implementations.
pub(super) const INIT: u32 = 0x439dec;
pub(super) const INITIALIZED: u32 = 0x439df8;
pub(super) const TEARDOWN: u32 = 0x439e67;
pub(super) const SCENE: u32 = 0xd7d0c8;
pub(super) const NEXT_SCENE: u32 = 0xd7d0cc;
const REPORT_EVERY: Duration = Duration::from_secs(10);
pub(super) fn native_memory(){
 use windows_sys::Win32::System::{ProcessStatus::{GetProcessMemoryInfo,PROCESS_MEMORY_COUNTERS_EX,PROCESS_MEMORY_COUNTERS},Threading::GetCurrentProcess};
 let previous=unsafe{windows_sys::Win32::Foundation::GetLastError()};
 rbo_runtime::files::log_read_ahead();
 let mut counters:PROCESS_MEMORY_COUNTERS_EX=unsafe{std::mem::zeroed()};counters.cb=std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>()as u32;
 if unsafe{GetProcessMemoryInfo(GetCurrentProcess(),&mut counters as *mut _ as *mut PROCESS_MEMORY_COUNTERS,counters.cb)}!=0{rbo_diagnostics::line(format_args!("RBO_MEMORY process working_set_bytes={} private_bytes={}",counters.WorkingSetSize,counters.PrivateUsage));}
 unsafe{windows_sys::Win32::Foundation::SetLastError(previous);}
}
#[cfg(test)]mod native_memory_tests{#[test]fn diagnostic_query_preserves_source_last_error(){unsafe{let old=windows_sys::Win32::Foundation::GetLastError();windows_sys::Win32::Foundation::SetLastError(0x1234);super::native_memory();assert_eq!(windows_sys::Win32::Foundation::GetLastError(),0x1234);windows_sys::Win32::Foundation::SetLastError(old);}}}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Scene(u8);
impl Scene {
    fn from_raw(value: u32) -> Self {
        // Scene1 enters the same gameplay initializer as0, which normalizes it
        // to0. Both can represent gameplay/demonstration; do not claim to tell
        // those apart without an independently verified source mode marker.
        Self(match value {
            0 | 1 => 0,
            2..=11 => value as u8,
            _ => 12,
        })
    }
    fn label(self) -> String {
        match self.0 {
            0 => "gameplay_or_demonstration".into(),
            2 => "title".into(),
            4 => "tavern".into(),
            6 => "stage_select".into(),
            12 => "unknown".into(),
            n => format!("source_scene_{n}"),
        }
    }
}
fn label(scene: Option<Scene>) -> String {
    scene.map_or_else(|| "startup".into(), Scene::label)
}
fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}
#[derive(Default)]
struct Rate {
    low:crate::low_rate::LowRate,
    intervals: u64,
    elapsed: Duration,
}
impl Rate {
    fn add(&mut self, elapsed: Duration) {
        self.low.add(elapsed,1);
        self.intervals += 1;
        self.elapsed += elapsed;
    }
    fn fps(&self) -> Option<f64> {
        (self.intervals != 0 && !self.elapsed.is_zero())
            .then(|| self.intervals as f64 / self.elapsed.as_secs_f64())
    }
}
#[derive(Default)]
struct Loads {
    count: u64,
    elapsed: Duration,
    initialization: Duration,
}
struct Pending {
    from: Option<Scene>,
    to: Scene,
    started: Instant,
    init_started: Instant,
    initialized: Option<Instant>,
    excluded: Duration,
    pause: Option<Instant>,
    contaminated: bool,
}
/// Default-disabled so noninteractive differential/probe sessions are unchanged.
#[derive(Default)]
pub(super) struct Metrics {
    gameplay:crate::gameplay_metrics::GameplayMetrics,
    camera_report:Option<Instant>,
    logic_last: Option<(Instant,u64)>,
    logic_total: Rate,
    logic_scenes:BTreeMap<Scene,Rate>,
    gaps:BTreeMap<Scene,(u64,Duration,Duration)>,
    logic_window: Rate,
    enabled: bool,
    started:Option<Instant>,
    next: u32,
    scene: Option<Scene>,
    transition: Option<Instant>,
    transition_interrupted: bool,
    load: Option<Pending>,
    movie: bool,
    minimized: bool,
    paused:bool,
    last: Option<Instant>,
    rates: BTreeMap<Scene, Rate>,
    overall: Rate,
    window: Rate,
    loads: BTreeMap<(Option<Scene>, Scene), Loads>,
}
impl Metrics {
    pub(super) fn enable(&mut self) {
        self.enabled = true;self.started=Some(Instant::now());
        self.next = INIT;
        self.gameplay.enable_frame_trace();
    }
    pub(super) fn enabled(&self) -> bool {
        self.enabled
    }
    pub(super) fn next_boundary(&self) -> u32 {
        self.next
    }
    pub(super) fn boundary(&mut self, pc: u32, raw_scene: u32, next_scene: u32, now: Instant) {
        if !self.enabled {
            return;
        }
        match pc {
            TEARDOWN => {
                self.gameplay.reset("scene_end");
                self.report_fps("scene_end");
                self.last = None;self.logic_last=None;
                self.abort_load("replaced_before_first_present");
                self.transition = Some(now);
                self.transition_interrupted = self.movie || self.minimized || self.paused;
                self.next = INIT;
            }
            INIT => {
                self.gameplay.reset("load_begin");
                self.report_fps("load_begin");
                self.last = None;self.logic_last=None;
                self.abort_load("replaced_before_initialization");
                let paused = self.movie || self.minimized || self.paused;
                self.load = Some(Pending {
                    from: self.scene,
                    to: Scene::from_raw(raw_scene),
                    started: self.transition.take().unwrap_or(now),
                    init_started: now,
                    initialized: None,
                    excluded: Duration::ZERO,
                    pause: paused.then_some(now),
                    contaminated: paused || self.transition_interrupted,
                });
                self.transition_interrupted = false;
                self.next = INITIALIZED;
            }
            INITIALIZED => {
                if next_scene == 255 {
                    self.abort_load("initialization_failed");
                } else if let Some(load) = &mut self.load {
                    load.to = Scene::from_raw(raw_scene);
                    load.initialized = Some(now);
                    rbo_diagnostics::line(format_args!("RBO_METRIC load_initialized from={} to={} elapsed_ms={:.3} completed=false",label(load.from),load.to.label(),ms(now.saturating_duration_since(load.started))));
                }
                self.next = TEARDOWN;
            }
            _ => {}
        }
    }
    /// Feed only successful native presentations. First frame establishes the
    /// baseline; all later intervals, including hitches, contribute actual time.
    pub(super) fn presented(&mut self, now: Instant) {
        if !self.enabled || self.movie || self.minimized || self.paused {
            return;
        }
        // Some teardown paths can still present frames. They belong to the
        // measured transition, not to a gameplay FPS interval.
        if self.transition.is_some() {
            return;
        }
        if self.load.as_ref().is_some_and(|p| p.initialized.is_none()) {
            return;
        }
        if let Some(load) = self.load.take() {
            let initialized = load.initialized.unwrap();
            let total = now
                .saturating_duration_since(load.started)
                .saturating_sub(load.excluded);
            let init = initialized.saturating_duration_since(load.init_started);
            self.scene = Some(load.to);
            self.last = None;self.logic_last=None;
            if load.contaminated {
                // An interrupted load is useful evidence, but cannot be used
                // as a comparable load-time average or counted as completed.
                rbo_diagnostics::line(format_args!("RBO_METRIC load_excluded from={} to={} active_ms={:.3} reason=movie_or_minimized",label(load.from),load.to.label(),ms(total)));
            } else {
                let stats = self.loads.entry((load.from, load.to)).or_default();
                stats.count += 1;
                stats.elapsed += total;
                stats.initialization += init;
                rbo_diagnostics::line(format_args!("RBO_METRIC load from={} to={} elapsed_ms={:.3} mean_ms={:.3} initialization_ms={:.3} mean_initialization_ms={:.3} samples={} endpoint=first_successful_present",label(load.from),load.to.label(),ms(total),ms(stats.elapsed)/stats.count as f64,ms(init),ms(stats.initialization)/stats.count as f64,stats.count));
            }
        }
        let Some(scene) = self.scene else {
            return;
        };
        if let Some(last) = self.last.replace(now) {
            let elapsed = now.saturating_duration_since(last);
            // Zero/reversed timestamps do not form a valid measured interval.
            if elapsed.is_zero() {
                return;
            }
            if elapsed>=Duration::from_millis(100){
                let gap=self.gaps.entry(scene).or_default();gap.0+=1;gap.1+=elapsed;gap.2=gap.2.max(elapsed);
                let session_ms=ms(now.saturating_duration_since(self.started.unwrap_or(now)));
                rbo_diagnostics::line(format_args!("RBO_METRIC stutter scene={} gap_ms={:.3} threshold_ms=100 count={} max_gap_ms={:.3} session_ms={session_ms:.3} kind=presentation_gap",scene.label(),ms(elapsed),gap.0,ms(gap.2)));
            }
            self.rates.entry(scene).or_default().add(elapsed);
            self.overall.add(elapsed);
            self.window.add(elapsed);
            if self.window.elapsed >= REPORT_EVERY {
                self.report_fps("interval");
            }
        }
    }
    pub(super) fn set_movie(&mut self, movie: bool, now: Instant) {
        self.gameplay.reset("movie_boundary");
        if !self.enabled {
            return;
        }
        self.report_fps("movie_boundary");
        self.last = None;self.logic_last=None;
        self.movie = movie;
        self.update_load_pause(now);
    }
    pub(super) fn set_minimized(&mut self, minimized: bool, now: Instant) {
        if !self.enabled || self.minimized == minimized {
            return;
        }
        self.gameplay.reset("visibility_boundary");
        self.report_fps("visibility_boundary");
        self.last = None;self.logic_last=None;
        self.minimized = minimized;
        self.update_load_pause(now);
    }
    fn update_load_pause(&mut self, now: Instant) {
        if self.transition.is_some() && (self.movie || self.minimized) {
            self.transition_interrupted = true;
        }
        if let Some(load) = &mut self.load {
            if self.movie || self.minimized || self.paused {
                load.contaminated = true;
                if load.pause.is_none() {
                    load.pause = Some(now);
                }
            } else if let Some(start) = load.pause.take() {
                load.excluded += now.saturating_duration_since(start);
            }
        }
    }
    pub(super) fn set_paused(&mut self,paused:bool,now:Instant){
        if !self.enabled||self.paused==paused{return;}
        self.report_fps("pause_boundary");self.gameplay.reset("pause_boundary");self.last=None;self.logic_last=None;self.paused=paused;self.update_load_pause(now);
    }
    pub(super) fn observe_gameplay(&mut self,memory:&rbo_runtime::Memory,total:u64,now:Instant){
        if !self.enabled||self.movie||self.minimized||self.paused||self.transition.is_some()||self.load.is_some()||self.scene!=Some(Scene(0)){self.gameplay.reset("excluded");return;}
        let key=crate::gameplay_metrics::location(memory);
        self.gameplay.observe(key,now,total);
        if self.camera_report.is_none_or(|last|now.saturating_duration_since(last)>=Duration::from_secs(1)){
            self.camera_report=Some(now);
            if let Some((stage,area))=key {
                let words=[0x482c28,0x482c30,0xaf0460,0xaf0368,0xa2d054].map(|p|memory.read32(p).map(|v|v as i32).ok());
                rbo_diagnostics::line(format_args!("RBO_CAMERA stage={stage} area={area} source_x={:?} zoom_offset={:?} left={:?} right={:?} focal={:?} purpose=visual_edge_diagnostic",words[0],words[1],words[2],words[3],words[4]));
            }
        }
    }
    pub(super) fn observe_logic(&mut self,total:u64,now:Instant) {
        if !self.enabled||self.movie||self.minimized||self.paused||self.transition.is_some()||self.load.is_some()||!matches!(self.scene,Some(Scene(0|2|4|6))){self.logic_last=None;return;}
        if let Some((previous,n))=self.logic_last.replace((now,total)) {
            let elapsed=now.saturating_duration_since(previous);
            if let Some(updates)=total.checked_sub(n) {
                if !elapsed.is_zero(){for rate in [&mut self.logic_total,&mut self.logic_window,self.logic_scenes.entry(self.scene.unwrap()).or_default()]{rate.low.add(elapsed,updates);rate.intervals+=updates;rate.elapsed+=elapsed;}}
            }
        }
        if self.logic_window.elapsed>=REPORT_EVERY {self.report_logic("interval");}
    }
    fn report_logic(&mut self,reason:&str){
        if !self.logic_window.elapsed.is_zero(){
            rbo_diagnostics::line(format_args!("RBO_METRIC logic scene={} updates={} measured_ms={:.3} mean_updates_per_second={:.3} low_1pct_avg_aps={:.3} reason={reason}",label(self.scene),self.logic_window.intervals,ms(self.logic_window.elapsed),self.logic_window.fps().unwrap_or(0.),self.logic_window.low.mean().unwrap_or(0.)));
        }
        self.logic_window=Rate::default();
    }
    fn report_fps(&mut self, reason: &str) {
        self.report_logic(reason);
        if let Some(fps) = self.window.fps() {
            let scene = label(self.scene);
            let avg = self
                .scene
                .and_then(|s| self.rates.get(&s))
                .and_then(Rate::fps)
                .unwrap_or(fps);
            rbo_diagnostics::line(format_args!("RBO_METRIC fps scene={scene} window_fps={fps:.3} mean_fps={avg:.3} intervals={} measured_ms={:.3} low_1pct_avg_fps={:.3} reason={reason}",self.window.intervals,ms(self.window.elapsed),self.window.low.mean().unwrap_or(0.)));
        }
        self.window = Rate::default();
    }
    fn abort_load(&mut self, reason: &str) {
        if let Some(load) = self.load.take() {
            rbo_diagnostics::line(format_args!(
                "RBO_METRIC load_incomplete from={} to={} reason={reason} counted_in_mean=false",
                label(load.from),
                load.to.label()
            ));
        }
    }
    pub(super) fn finish(&mut self) {
        if !self.enabled {
            return;
        }
        self.report_fps("session_end");
        self.gameplay.finish();
        self.abort_load("session_ended");
        for (scene, rate) in &self.rates {
            if let Some(fps) = rate.fps() {
                rbo_diagnostics::line(format_args!("RBO_METRIC fps_summary scene={} mean_fps={fps:.3} intervals={} measured_ms={:.3} low_1pct_avg_fps={:.3}",scene.label(),rate.intervals,ms(rate.elapsed),rate.low.mean().unwrap_or(0.)));
            }
        }
        if let Some(fps) = self.overall.fps() {
            rbo_diagnostics::line(format_args!(
                "RBO_METRIC fps_summary scene=all mean_fps={fps:.3} intervals={} measured_ms={:.3} low_1pct_avg_fps={:.3}",
                self.overall.intervals,
                ms(self.overall.elapsed),self.overall.low.mean().unwrap_or(0.)
            ));
        }
        for ((from, to), stats) in &self.loads {
            rbo_diagnostics::line(format_args!("RBO_METRIC load_summary from={} to={} mean_ms={:.3} mean_initialization_ms={:.3} samples={}",label(*from),to.label(),ms(stats.elapsed)/stats.count as f64,ms(stats.initialization)/stats.count as f64,stats.count));
        }
        if !self.logic_total.elapsed.is_zero(){rbo_diagnostics::line(format_args!("RBO_METRIC logic_summary scene=all updates={} measured_ms={:.3} mean_updates_per_second={:.3} low_1pct_avg_aps={:.3}",self.logic_total.intervals,ms(self.logic_total.elapsed),self.logic_total.fps().unwrap_or(0.),self.logic_total.low.mean().unwrap_or(0.)));}
        for(scene,rate)in &self.logic_scenes{if !rate.elapsed.is_zero(){rbo_diagnostics::line(format_args!("RBO_METRIC logic_summary scene={} updates={} measured_ms={:.3} mean_updates_per_second={:.3} low_1pct_avg_aps={:.3}",scene.label(),rate.intervals,ms(rate.elapsed),rate.fps().unwrap_or(0.),rate.low.mean().unwrap_or(0.)));}}
        for(scene,(count,total,max))in &self.gaps{rbo_diagnostics::line(format_args!("RBO_METRIC stutter_summary scene={} count={count} total_gap_ms={:.3} max_gap_ms={:.3} threshold_ms=100 kind=presentation_gap",scene.label(),ms(*total),ms(*max)));}
        self.enabled = false;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]fn focus_pause_is_excluded_from_fps_aps_and_stutter_intervals(){
        let t=Instant::now();let mut m=Metrics::default();m.enable();load(&mut m,t,0,0.,1.,2.);
        m.observe_logic(0,at(t,2.));m.presented(at(t,3.));m.observe_logic(120,at(t,3.));
        m.set_paused(true,at(t,3.));m.presented(at(t,50.));m.observe_logic(120,at(t,50.));
        m.set_paused(false,at(t,100.));m.presented(at(t,100.));m.observe_logic(120,at(t,100.));
        m.presented(at(t,101.));m.observe_logic(240,at(t,101.));
        assert_eq!(m.logic_total.intervals,240);assert_eq!(m.logic_total.elapsed,Duration::from_secs(2));assert_eq!(m.overall.elapsed,Duration::from_secs(2));
        assert_eq!(m.gaps[&Scene(0)].0,2); // Two measured1s samples, never the97s pause.
        assert_eq!(m.gaps[&Scene(0)].2,Duration::from_secs(1));
    }
    fn at(start: Instant, seconds: f64) -> Instant {
        start + Duration::from_secs_f64(seconds)
    }
    fn load(m: &mut Metrics, t: Instant, scene: u32, start: f64, end: f64, first: f64) {
        m.boundary(INIT, scene, scene, at(t, start));
        m.boundary(INITIALIZED, scene, scene, at(t, end));
        m.presented(at(t, first));
    }
    #[test]fn stutter_events_measure_real_present_gaps_and_exclude_known_boundaries(){
        let t=Instant::now();let mut m=Metrics::default();m.enable();load(&mut m,t,4,0.,1.,2.);
        m.presented(at(t,2.01));assert!(m.gaps.is_empty());m.presented(at(t,2.26));m.presented(at(t,3.76));
        let g=&m.gaps[&Scene(4)];assert_eq!(g.0,2);assert_eq!(g.1,Duration::from_millis(1750));assert_eq!(g.2,Duration::from_millis(1500));
        m.set_minimized(true,at(t,4.));m.presented(at(t,40.));m.set_minimized(false,at(t,50.));m.presented(at(t,51.));assert_eq!(m.gaps[&Scene(4)].0,2);
        m.set_movie(true,at(t,52.));m.presented(at(t,60.));m.set_movie(false,at(t,70.));m.presented(at(t,71.));assert_eq!(m.gaps[&Scene(4)].0,2);
        m.boundary(TEARDOWN,4,0,at(t,72.));load(&mut m,t,0,73.,80.,81.);m.presented(at(t,81.01));assert!(!m.gaps.contains_key(&Scene(0)));
    }
    #[test]fn observed_logic_rates_are_separate_for_title_tavern_stage_select_and_gameplay(){
        let t=Instant::now();let mut m=Metrics::default();m.enable();let mut total=0;
        for(n,scene)in[2u32,4,6,0].into_iter().enumerate(){let at_start=n as f64*10.;if n>0{m.boundary(TEARDOWN,scene,scene,at(t,at_start));}load(&mut m,t,scene,at_start,at_start+1.,at_start+2.);m.observe_logic(total,at(t,at_start+2.));total+=120;m.observe_logic(total,at(t,at_start+3.));assert_eq!(m.logic_scenes[&Scene::from_raw(scene)].fps(),Some(120.));}
        assert_eq!(m.logic_scenes.len(),4);assert_eq!(m.logic_total.intervals,480);assert_eq!(m.logic_total.fps(),Some(120.));
    }
    #[test]
    fn logic_rate_counts_updates_and_excludes_loads_and_movie_time(){
        let t=Instant::now();let mut m=Metrics::default();m.enable();load(&mut m,t,0,0.,1.,2.);
        m.observe_logic(100,t+Duration::from_secs(2));m.observe_logic(190,t+Duration::from_secs(3));assert_eq!(m.logic_total.fps(),Some(90.));
        m.set_movie(true,t+Duration::from_secs(3));m.observe_logic(5000,t+Duration::from_secs(100));m.set_movie(false,t+Duration::from_secs(101));
        m.observe_logic(5000,t+Duration::from_secs(101));m.observe_logic(5120,t+Duration::from_secs(102));assert_eq!(m.logic_total.fps(),Some(105.));
        m.set_minimized(true,t+Duration::from_secs(103));m.observe_logic(9999,t+Duration::from_secs(150));m.set_minimized(false,t+Duration::from_secs(200));m.observe_logic(9999,t+Duration::from_secs(200));assert_eq!(m.logic_total.intervals,210);
    }
    #[test]
    fn load_means_use_only_completed_transitions_and_keep_destinations_separate() {
        let t = Instant::now();
        let mut m = Metrics::default();
        m.enable();
        load(&mut m, t, 2, 0., 1., 2.);
        m.boundary(TEARDOWN, 2, 4, at(t, 100.));
        m.presented(at(t, 100.1));
        m.presented(at(t, 100.5));
        assert_eq!(m.overall.intervals, 0);
        load(&mut m, t, 4, 101., 105., 106.);
        m.boundary(TEARDOWN, 4, 2, at(t, 110.));
        load(&mut m, t, 2, 111., 112., 113.);
        m.boundary(TEARDOWN, 2, 4, at(t, 120.));
        load(&mut m, t, 4, 121., 123., 124.);
        let stats = &m.loads[&(Some(Scene(2)), Scene(4))];
        assert_eq!(stats.count, 2);
        assert_eq!(ms(stats.elapsed) / 2., 5000.);
        assert_eq!(ms(stats.initialization) / 2., 3000.);
        // An unfinished/failed load cannot lower the mean.
        m.boundary(TEARDOWN, 4, 6, at(t, 130.));
        m.boundary(INIT, 6, 6, at(t, 131.));
        m.presented(at(t, 131.5));
        assert!(!m.loads.contains_key(&(Some(Scene(4)), Scene(6))));
        m.boundary(INITIALIZED, 6, 255, at(t, 132.));
        m.finish();
        assert_eq!(m.loads[&(Some(Scene(2)), Scene(4))].count, 2);
    }
    #[test]
    fn fps_is_elapsed_weighted_and_excludes_loads_movie_minimize_and_scene_dwell() {
        let t = Instant::now();
        let mut m = Metrics::default();
        m.enable();
        load(&mut m, t, 4, 0., 1., 2.);
        for i in 1..=60 {
            m.presented(at(t, 2. + i as f64 / 60.));
        }
        assert!((m.overall.fps().unwrap() - 60.).abs() < 1e-6);
        m.set_movie(true, at(t, 3.));
        m.presented(at(t, 50.));
        m.set_movie(false, at(t, 100.));
        m.presented(at(t, 100.));
        for i in 1..=30 {
            m.presented(at(t, 100. + i as f64 / 15.));
        }
        //90 intervals /3seconds =30fps, not the arithmetic mean37.5.
        assert!((m.overall.fps().unwrap() - 30.).abs() < 1e-6);
        m.set_minimized(true, at(t, 102.));
        m.set_minimized(false, at(t, 200.));
        m.presented(at(t, 200.));
        m.presented(at(t, 200.1));
        assert_eq!(m.overall.intervals, 91);
        assert!((m.overall.elapsed.as_secs_f64() - 3.1).abs() < 1e-6);
        m.boundary(TEARDOWN, 4, 0, at(t, 201.));
        load(&mut m, t, 0, 202., 300., 301.);
        m.presented(at(t, 301.5));
        assert_eq!(m.rates[&Scene(0)].intervals, 1);
        assert_eq!(m.rates[&Scene(0)].fps(), Some(2.));
        assert_eq!(m.rates[&Scene(4)].intervals, 91);
    }
    #[test]
    fn interrupted_loads_are_reported_but_excluded_and_disabled_metrics_are_inert() {
        let t = Instant::now();
        let mut m = Metrics::default();
        load(&mut m, t, 2, 0., 1., 2.);
        assert!(m.loads.is_empty());
        m.enable();
        m.boundary(INIT, 4, 4, t);
        m.set_minimized(true, at(t, 1.));
        m.boundary(INITIALIZED, 4, 4, at(t, 2.));
        m.set_minimized(false, at(t, 10.));
        m.presented(at(t, 11.));
        assert!(m.loads.is_empty());
        assert_eq!(m.scene, Some(Scene(4)));
        m.boundary(TEARDOWN, 4, 0, at(t, 12.));
        m.boundary(INIT, 0, 0, at(t, 13.));
        m.set_movie(true, at(t, 14.));
        m.boundary(INITIALIZED, 0, 0, at(t, 15.));
        m.set_movie(false, at(t, 20.));
        m.presented(at(t, 21.));
        assert!(m.loads.is_empty());
        for i in 0..100 {
            m.boundary(TEARDOWN, 1000, 1000, at(t, 22.));
            load(&mut m, t, 1000 + i, 23., 24., 25.);
        }
        assert!(m.loads.len() <= 2);
        assert_eq!(m.scene, Some(Scene(12)));
    }
}
