//! Exact base replay names; all storage remains isolated from source files.
pub fn name(path:&str)->Option<String>{
 let lower=path.to_ascii_lowercase();let file=lower.strip_prefix(".\\data\\savedata\\")?;
 // View Ranking 004308F0 exports a replay via 00433B60 and its
 // 640x480 preview via 00434980. These are not numbered replay slots.
 match file {
     "tarankingtop.sav" => return Some("TARankingTop.sav".into()),
     "tarankingtop.sim" => return Some("TARankingTop.sim".into()),
     _ => {}
 }
 let stem=file.strip_suffix(".rep").or_else(||file.strip_suffix(".sim"))?;
 let slot=stem.strip_prefix("replay")?;if !slot.is_empty()&&(slot.len()!=2||!slot.bytes().all(|c|c.is_ascii_digit())){return None;}
 let ext=if file.ends_with(".rep"){"rep"}else{"sim"};Some(format!("Replay{slot}.{ext}"))
}
#[cfg(test)]mod tests{use super::*;
 #[test]fn replay_names_accept_only_exact_scratch_and_two_digit_slots(){
  assert_eq!(name(".\\Data\\SaveData\\Replay.rep").as_deref(),Some("Replay.rep"));assert_eq!(name(".\\DATA\\SAVEDATA\\REPLAY09.SIM").as_deref(),Some("Replay09.sim"));
  for s in["Replay.rep","C:\\Data\\SaveData\\Replay.rep",".\\Data\\SaveData\\..\\Replay.rep",".\\Data\\SaveData\\Replay100.rep",".\\Data\\SaveData\\Replay00.rep:stream",".\\Data\\SaveData\\DemoReplay00.rep",".\\Data\\SaveData\\Replay-1.sim"]{assert!(name(s).is_none(),"{s}");}
 }
}

/// Exact pathname used by the base game reader and writer.
pub const AREA_RECORD_NAME: &str = "AreaRecordTime.sav";
pub fn is_area_record_path(path: &[u8]) -> bool {
    path.eq_ignore_ascii_case(b".\\Data\\SaveData\\AreaRecordTime.sav")
}
