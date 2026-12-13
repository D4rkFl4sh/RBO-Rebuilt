//! Optional presentation-rate measurement. No guest clock, waits or frame cap.
use std::time::{Duration, Instant};
pub(crate) fn parse_enabled(text: &str) -> Result<bool, String> {
    match text.trim() {"0"=>Ok(false),"1"=>Ok(true),_=>Err("FPS setting must be 0 or 1".into())}
}
pub(crate) enum Reading { WarmingUp, Rate(f64) }
#[derive(Default)]
pub(crate) struct FrameRate { start: Option<Instant>, frames: u64 }
impl FrameRate {
    pub(crate) fn reset(&mut self) { self.start=None; self.frames=0; }
    /// Only successful native Presents count. Start at the first presentation,
    /// exclude movie playback via reset, and use actual elapsed wall time.
    pub(crate) fn presented(&mut self, now: Instant) -> Option<Reading> {
        let Some(start)=self.start else {self.start=Some(now);return Some(Reading::WarmingUp)};
        self.frames+=1;
        let elapsed=now.checked_duration_since(start)?;
        if elapsed<Duration::from_secs(1) {return None;}
        let rate=self.frames as f64/elapsed.as_secs_f64();
        self.start=Some(now);self.frames=0;Some(Reading::Rate(rate))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rate_uses_real_elapsed_time_and_excludes_movie_after_reset() {
        let start=Instant::now();let mut counter=FrameRate::default();
        assert!(matches!(counter.presented(start),Some(Reading::WarmingUp)));
        for frame in 1..60 {assert!(counter.presented(start+Duration::from_secs_f64(frame as f64/60.0)).is_none());}
        assert!(matches!(counter.presented(start+Duration::from_secs(1)),Some(Reading::Rate(rate)) if (rate-60.0).abs()<1e-9));
        for frame in 1..10 {assert!(counter.presented(start+Duration::from_secs(1)+Duration::from_millis(frame*100)).is_none());}
        assert!(matches!(counter.presented(start+Duration::from_secs(3)),Some(Reading::Rate(rate)) if (rate-5.0).abs()<1e-9));
        counter.reset();let after_movie=start+Duration::from_secs(100);
        assert!(matches!(counter.presented(after_movie),Some(Reading::WarmingUp)));
        assert!(matches!(counter.presented(after_movie+Duration::from_secs(2)),Some(Reading::Rate(rate)) if rate==0.5));
    }
    #[test]
    fn setting_accepts_only_explicit_zero_or_one() {
        assert!(!parse_enabled("0\n").unwrap());assert!(parse_enabled(" 1 ").unwrap());
        for text in ["", "true", "false", "2", "-1", "01", "1\n0"] {assert!(parse_enabled(text).is_err());}
    }
}
