//! Launcher presentation preference; never writes source game audio settings.
use rbo_runtime::Result;

pub(crate) fn parse_percent(text:&str)->Result<u8> {
    let value=text.trim().parse::<u8>().map_err(|_|"Invalid launcher volume percentage")?;
    if value>100 {return Err("Launcher volume must be between0 and100 percent".into());}
    Ok(value)
}
pub(crate) fn read_percent(path: &std::path::Path) -> Result<u8> {
    match std::fs::metadata(path) {
        Ok(meta) if meta.len() <= 8 => parse_percent(&std::fs::read_to_string(path).map_err(|e| e.to_string())?),
        Ok(_) => Err("Launcher volume setting too large".into()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(100),
        Err(error) => Err(error.to_string()),
    }
}

pub(crate) fn combined_percent(master: u8, channel: u8) -> u8 {
    (u16::from(master) * u16::from(channel)).div_ceil(100) as u8
}

pub(crate) fn directsound_volume(source:i32,percent:u8)->Result<i32> {
    if !(-10000..=0).contains(&source) || percent>100 {return Err("Invalid source/master sound volume".into());}
    if percent==0 || source==-10000 {return Ok(-10000);}
    if percent==100 {return Ok(source);}
    // Output-only gain conversion; this floating arithmetic is not guest x87.
    let attenuation=(2000.0*(f64::from(percent)/100.0).log10()).round() as i32;
    Ok((source+attenuation).max(-10000))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn master_multiplies_channel_gain() {
        assert_eq!(combined_percent(75, 80), 60);
        assert_eq!(combined_percent(100, 55), 55);
        assert_eq!(combined_percent(0, 100), 0);
        assert_eq!(combined_percent(1, 1), 1);
    }
    #[test]
    fn percentages_preserve_source_gain_mute_and_order_without_amplification() {
        for source in [0,-100,-5000,-9999,-10000] {
            assert_eq!(directsound_volume(source,100).unwrap(),source);
            assert_eq!(directsound_volume(source,0).unwrap(),-10000);
            let mut previous=-10000;
            for percent in 0..=100 {
                let value=directsound_volume(source,percent).unwrap();
                assert!(value>=previous && value<=source);previous=value;
            }
        }
        assert_eq!(directsound_volume(0,50).unwrap(),-602);
        assert_eq!(directsound_volume(-1000,50).unwrap(),-1602);
        for bad in ["-1","101","1.5","abc",""] {assert!(parse_percent(bad).is_err());}
        for (text,value) in [("0",0),("50",50),("100\n",100)] {assert_eq!(parse_percent(text).unwrap(),value);}
        assert!(directsound_volume(1,50).is_err());assert!(directsound_volume(0,101).is_err());
    }
}
