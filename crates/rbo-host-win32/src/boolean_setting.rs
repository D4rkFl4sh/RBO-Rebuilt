//! Parser for launcher boolean settings.
pub(crate) fn parse_enabled(text: &str) -> Result<bool, String> {
    match text.trim() {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err("Boolean setting must be 0 or 1".into()),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn setting_accepts_only_explicit_zero_or_one() {
        assert!(!parse_enabled("0\n").unwrap());assert!(parse_enabled(" 1 ").unwrap());
        for text in ["", "true", "false", "2", "-1", "01", "1\n0"] {assert!(parse_enabled(text).is_err());}
    }
}
