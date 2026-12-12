//! Testing channel. Patches refer to the original installed portable, never a
//! previous update. Encode runs of unchanged bytes and bounded XOR differences.
use super::{auth::read_bounded, Digest, Sha256, MAX_FILE};
use std::{fs::OpenOptions, io::Write, path::Path};

fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    file.write_all(bytes)
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())
}

fn encode(base: &[u8], target: &[u8]) -> Vec<u8> {
    let mut patch = b"RBO1".to_vec();
    patch.extend(Sha256::digest(base));
    patch.extend(Sha256::digest(target));
    patch.extend((target.len() as u32).to_le_bytes());
    let mut at = 0;
    for chunk in target.chunks(4096) {
        let end = at + chunk.len();
        if base.get(at..end) == Some(chunk) {
            patch.push(0);
        } else {
            patch.push(1);
            patch.extend(
                chunk
                    .iter()
                    .enumerate()
                    .map(|(i, v)| v ^ base[(at + i) % base.len()]),
            );
        }
        at = end;
    }
    patch
}

fn decode(base: &[u8], patch: &[u8]) -> Result<Vec<u8>, String> {
    if base.is_empty()
        || patch.len() < 72
        || &patch[..4] != b"RBO1"
        || Sha256::digest(base)[..] != patch[4..36]
    {
        return Err("Patch does not match the installed base".into());
    }
    let size = u32::from_le_bytes(patch[68..72].try_into().unwrap()) as usize;
    if size == 0 || size as u64 > MAX_FILE {
        return Err("Invalid target length".into());
    }
    let mut data = &patch[72..];
    let mut target = Vec::new();
    while target.len() < size {
        let at = target.len();
        let len = (size - at).min(4096);
        let (kind, rest) = data.split_first().ok_or("Truncated patch")?;
        data = rest;
        match kind {
            0 => target.extend_from_slice(base.get(at..at + len).ok_or("Invalid base range")?),
            1 if data.len() >= len => {
                target.extend(
                    data[..len]
                        .iter()
                        .enumerate()
                        .map(|(i, v)| v ^ base[(at + i) % base.len()]),
                );
                data = &data[len..];
            }
            _ => return Err("Invalid patch block".into()),
        }
    }
    if !data.is_empty() || Sha256::digest(&target)[..] != patch[36..68] {
        return Err("Rebuilt core digest mismatch".into());
    }
    Ok(target)
}

pub(super) fn create(base: &Path, target: &Path, output: &Path) -> Result<(), String> {
    let base = read_bounded(base, MAX_FILE)?;
    let target = read_bounded(target, MAX_FILE)?;
    if base.is_empty() || target.is_empty() {
        return Err("Empty build".into());
    }
    let patch = encode(&base, &target);
    if patch.len() as u64 > MAX_FILE {
        return Err("Patch too large".into());
    }
    write_new(output, &patch)
}

pub(super) fn rebuild(
    base: &Path,
    patch: &Path,
    expected: &str,
    output: &Path,
) -> Result<(), String> {
    let patch = read_bounded(patch, MAX_FILE)?;
    if !format!("{:x}", Sha256::digest(&patch)).eq_ignore_ascii_case(expected) {
        return Err("Signed patch digest mismatch".into());
    }
    let bytes = decode(&read_bounded(base, MAX_FILE)?, &patch)?;
    write_new(output, &bytes)?;
    println!("{:x}", Sha256::digest(&bytes));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_and_reject_untrusted_inputs() {
        let base = vec![42; 9000];
        for size in [1, 4096, 8100, 12345] {
            let mut target = vec![42; size];
            target[size - 1] = 32;
            let mut patch = encode(&base, &target);
            assert_eq!(decode(&base, &patch).unwrap(), target);
            assert!(decode(b"wrong", &patch).is_err());
            assert!(decode(&base, &patch[..patch.len() - 1]).is_err());
            patch.push(0);
            assert!(decode(&base, &patch).is_err());
            patch.pop();
            *patch.last_mut().unwrap() ^= 1;
            assert!(decode(&base, &patch).is_err());
        }
    }
}
