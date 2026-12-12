//! Mean of the lowest ceil(1% * N) interval rates. Fixed memory, O(1) recording.
//! Quarter-rate bins retain actual sums; only a partially selected boundary bin
//! is approximated by its mean (error <0.25 below1023.75 rates/second).
use std::time::Duration;

/// Strict tester floor. Compare durations before rounding displayed FPS.
pub(super) fn at_or_below_60(elapsed: Duration) -> bool {
    elapsed.as_nanos() * 60 >= 1_000_000_000
}

#[test]
fn tester_floor_is_strict_at_the_nanosecond_boundary() {
    assert!(!at_or_below_60(Duration::from_nanos(16_666_666)));
    assert!(at_or_below_60(Duration::from_nanos(16_666_667)));
    assert!(at_or_below_60(Duration::from_millis(25)));
}
#[derive(Clone,Default)]struct Bin{count:u64,sum:f64}
pub(super) struct LowRate{bins:[Option<Box<[Bin;64]>>;64],samples:u64}
impl Default for LowRate{fn default()->Self{Self{bins:std::array::from_fn(|_|None),samples:0}}}
impl LowRate{
 pub(super) fn add(&mut self,elapsed:Duration,count:u64){
  if elapsed.is_zero(){return;}
  let rate=count as f64/elapsed.as_secs_f64();let bin=((rate*4.)as usize).min(4095);
  let page=self.bins[bin/64].get_or_insert_with(||Box::new(std::array::from_fn(|_|Bin::default())));
  page[bin%64].count+=1;page[bin%64].sum+=rate;self.samples+=1;
 }
 pub(super) fn mean(&self)->Option<f64>{
  if self.samples==0{return None;}
  let target=self.samples.div_ceil(100);let mut remaining=target;let mut sum=0.;
  for bin in self.bins.iter().filter_map(|p|p.as_ref()).flat_map(|p|p.iter()){if bin.count==0{continue;}let n=remaining.min(bin.count);sum+=bin.sum*(n as f64/bin.count as f64);remaining-=n;if remaining==0{break;}}
  Some(sum/target as f64)
 }
}
#[cfg(test)]mod tests{use super::*;
 #[test]fn one_percent_mean_is_not_the_overall_mean_or_single_minimum(){
  let mut fps=LowRate::default();let mut aps=LowRate::default();
  assert_eq!(fps.mean(),None);
  for _ in 0..198{fps.add(Duration::from_millis(10),1);aps.add(Duration::from_millis(10),2);}
  fps.add(Duration::from_millis(50),1);fps.add(Duration::from_millis(100),1);
  aps.add(Duration::from_millis(50),2);aps.add(Duration::from_millis(100),0);
  assert_eq!(fps.mean(),Some(15.));assert_eq!(aps.mean(),Some(20.));
  fps.add(Duration::ZERO,1);assert_eq!(fps.mean(),Some(15.));
 }
 #[test]fn bounded_storage_and_partial_boundary_bin_use_actual_rates(){let mut m=LowRate::default();for _ in 0..10000{m.add(Duration::from_millis(20),1);}assert_eq!(m.bins.iter().filter(|p|p.is_some()).count(),1);assert!((m.mean().unwrap()-50.).abs()<1e-8);}
}
