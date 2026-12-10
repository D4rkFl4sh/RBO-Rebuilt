//! Optional source-clock suspension. Audio workers keep their independent real
//! playback clock; only the paused main program excludes the unfocused interval.
#[derive(Default)]
pub(crate) struct Clock {
    paused: Option<(i64, u32, u32)>,
    offsets: (i64, u32, u32),
}
impl Clock {
    pub(crate) fn paused(&self) -> bool {
        self.paused.is_some()
    }
    pub(crate) fn set(&mut self, paused: bool, qpc: i64, ticks: u32, media: u32) {
        if paused {
            if self.paused.is_none() {
                self.paused = Some((qpc, ticks, media));
            }
        } else if let Some((q, t, m)) = self.paused.take() {
            self.offsets.0 = self.offsets.0.wrapping_add(qpc.wrapping_sub(q));
            self.offsets.1 = self.offsets.1.wrapping_add(ticks.wrapping_sub(t));
            self.offsets.2 = self.offsets.2.wrapping_add(media.wrapping_sub(m));
        }
    }
    pub(crate) fn counter(&self, raw: i64) -> i64 {
        self.paused
            .map_or(raw, |v| v.0)
            .wrapping_sub(self.offsets.0)
    }
    pub(crate) fn ticks(&self, raw: u32) -> u32 {
        self.paused
            .map_or(raw, |v| v.1)
            .wrapping_sub(self.offsets.1)
    }
    pub(crate) fn media(&self, raw: u32) -> u32 {
        self.paused
            .map_or(raw, |v| v.2)
            .wrapping_sub(self.offsets.2)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pause_excludes_exact_native_counter_units_and_keeps_millisecond_wrap() {
        let mut c = Clock::default();
        assert_eq!(c.counter(12000), 12000);
        c.set(true, 1000, u32::MAX - 2, u32::MAX - 10);
        c.set(true, 1200, 2, 2);
        assert_eq!(c.counter(2000), 1000);
        assert_eq!(c.ticks(99), u32::MAX - 2);
        assert_eq!(c.media(99), u32::MAX - 10);
        c.set(false, 3000, 7, 9);
        assert!(!c.paused());
        assert_eq!(c.counter(3100), 1100);
        assert_eq!(c.ticks(9), u32::MAX);
        assert_eq!(c.media(10), u32::MAX - 9);
        c.set(false, 9999, 9999, 9999);
        assert_eq!(c.counter(3200), 1200);
        c.set(true, 4000, 10, 20);
        c.set(false, 5000, 20, 30);
        assert_eq!(c.counter(5100), 2100);
        assert_eq!(c.ticks(22), 2);
    }
}
