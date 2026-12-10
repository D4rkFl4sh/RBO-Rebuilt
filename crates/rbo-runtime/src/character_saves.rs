//! Exact base slot filenames; storage remains host-owned and isolated.
pub fn slot(path: &str) -> Option<u8> {
    let lower = path.to_ascii_lowercase();
    let digits = lower
        .strip_prefix(".\\data\\savedata\\chr_data")?
        .strip_suffix(".sav")?;
    if digits.len() != 2 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let value = digits.parse::<u8>().ok()?;
    (value > 0).then_some(value)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_slot_names_cover_separate_slots() {
        assert_eq!(slot(".\\Data\\SaveData\\chr_data01.sav"), Some(1));
        assert_eq!(slot(".\\Data\\SaveData\\chr_data99.sav"), Some(99));
    }
    #[test]
    fn legacy_case_is_insensitive() {
        assert_eq!(slot(".\\DATA\\SAVEDATA\\CHR_DATA09.SAV"), Some(9));
    }
    #[test]
    fn rejects_out_of_namespace_names() {
        for x in [
            "chr_data01.sav",
            "C:\\Data\\SaveData\\chr_data01.sav",
            ".\\Data\\SaveData\\SystemConfig.cnf",
        ] {
            assert_eq!(slot(x), None);
        }
    }
    #[test]
    fn rejects_traversal_and_suffixes() {
        for x in [
            ".\\Data\\SaveData\\..\\chr_data01.sav",
            ".\\Data\\SaveData\\chr_data01.sav:stream",
            ".\\Data\\SaveData\\chr_data01.sav\\x",
        ] {
            assert_eq!(slot(x), None);
        }
    }
    #[test]
    fn rejects_invalid_numbers() {
        for x in ["00", "1", "100", "-1", "ab", "０１"] {
            assert_eq!(slot(&format!(".\\Data\\SaveData\\chr_data{x}.sav")), None);
        }
    }
}
