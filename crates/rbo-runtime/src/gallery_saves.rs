//! Exact generated gallery names. Only isolated local storage may own writes.
pub fn name(path: &str) -> Option<String> {
    let lower = path.to_ascii_lowercase();
    let tail = lower
        .strip_prefix(".\\data\\savedata\\gamecg")?
        .strip_suffix(".cg")?;
    if tail.len() != 5
        || tail.as_bytes()[2] != b'_'
        || !tail
            .bytes()
            .enumerate()
            .all(|(i, c)| i == 2 || c.is_ascii_digit())
    {
        return None;
    }
    Some(format!("GameCG{tail}.cg"))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gallery_names_are_exact_two_digit_pairs() {
        assert_eq!(
            name(".\\Data\\SaveData\\GameCG00_02.cg").as_deref(),
            Some("GameCG00_02.cg")
        );
        for n in [
            "GameCG00_02.cg",
            ".\\Data\\SaveData\\GameCG0_02.cg",
            ".\\Data\\SaveData\\GameCG00_02.cg:stream",
            ".\\Data\\SaveData\\..\\GameCG00_02.cg",
        ] {
            assert!(name(n).is_none());
        }
    }
}
