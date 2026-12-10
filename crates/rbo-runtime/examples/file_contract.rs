//! Own deterministic file-service exercise for comparison with real Win32 APIs.
use rbo_runtime::{files::ReadOnlyFiles, services::Reply, Host, Request, Result};
use serde_json::json;
fn main() {
    if let Err(e) = run() {
        eprintln!("File contract failed: {e}");
        std::process::exit(1);
    }
}
fn run() -> Result<()> {
    let root = std::path::PathBuf::from(
        std::env::args()
            .nth(1)
            .ok_or("Fixture directory required")?,
    );
    let mut host = ReadOnlyFiles::new(&root)?;
    let mut rows = vec![];
    fn row(op: &str, r: &Reply, aux: u32, data: &[u8]) -> serde_json::Value {
        json!({"op":op,"value":r.value,"error":r.last_error.unwrap_or(0),"aux":aux,"data":data})
    }
    let open = |path: &str, share| Request::OpenRead {
        path: path.into(),
        share,
        flags: 128,
    };
    let h = host.invoke(&open("sample.bin", 1))?;
    let handle = h.value;
    rows.push(row(
        "open",
        &Reply::value((handle != u32::MAX) as u32),
        0,
        &[],
    ));
    let mut r = host.invoke(&open("sample.bin", 0))?;
    r.value = (r.value != u32::MAX) as u32;
    rows.push(row("sharing_conflict", &r, 0, &[]));
    let r = host.invoke(&Request::FileSize {
        handle,
        high: 0x2000,
    })?;
    let high = r
        .writes
        .first()
        .map(|w| u32::from_le_bytes(w.bytes[..4].try_into().unwrap()))
        .unwrap_or(0);
    rows.push(row("size", &r, high, &[]));
    let mut read = |op: &str, handle, count| -> Result<serde_json::Value> {
        let r = host.invoke(&Request::ReadFile {
            handle,
            destination: 0x1000,
            count,
            read_count: 0x2000,
        })?;
        let mut data = vec![0xa5u8; 8];
        let mut got = 999u32;
        for w in &r.writes {
            match w.address {
                0x1000 => data[..w.bytes.len()].copy_from_slice(&w.bytes),
                0x2000 => got = u32::from_le_bytes(w.bytes[..4].try_into().unwrap()),
                _ => return Err("Unexpected write".into()),
            }
        }
        Ok(row(op, &r, got, &data))
    };
    rows.push(read("read3", handle, 3)?);
    drop(read);
    for (op, distance, method) in [("position", 0, 1), ("end_minus2", -2, 2)] {
        let r = host.invoke(&Request::SeekFile {
            handle,
            distance,
            high: 0,
            method,
        })?;
        rows.push(row(op, &r, 0, &[]));
    }
    for op in ["partial", "eof"] {
        let r = host.invoke(&Request::ReadFile {
            handle,
            destination: 0x1000,
            count: 8,
            read_count: 0x2000,
        })?;
        let mut data = vec![0xa5; 8];
        let mut count = 999;
        for w in &r.writes {
            if w.address == 0x1000 {
                data[..w.bytes.len()].copy_from_slice(&w.bytes);
            } else {
                count = u32::from_le_bytes(w.bytes[..4].try_into().unwrap());
            }
        }
        rows.push(row(op, &r, count, &data));
    }
    for (op, distance, method) in [
        ("negative_begin", -1, 0),
        ("begin", 0, 0),
        ("invalid_method", 0, 99),
    ] {
        let r = host.invoke(&Request::SeekFile {
            handle,
            distance,
            high: 0,
            method,
        })?;
        rows.push(row(op, &r, 0, &[]));
    }
    let r = host.invoke(&Request::FileSize {
        handle: u32::MAX,
        high: 0,
    })?;
    rows.push(row("invalid_size", &r, 0, &[]));
    let r = host.invoke(&Request::ReadFile {
        handle: u32::MAX,
        destination: 0x1000,
        count: 8,
        read_count: 0x2000,
    })?;
    rows.push(row(
        "invalid_read",
        &r,
        u32::from_le_bytes(r.writes[0].bytes[..4].try_into().unwrap()),
        &[0xa5; 8],
    ));
    for op in ["close", "double_close"] {
        let r = host.invoke(&Request::CloseHandle { handle })?;
        rows.push(row(op, &r, 0, &[]));
    }
    for (op, path) in [
        ("missing_file", "missing.bin"),
        ("missing_directory", "missing/child.bin"),
        ("directory", "."),
    ] {
        let mut r = host.invoke(&open(path, 1))?;
        r.value = (r.value != u32::MAX) as u32;
        rows.push(row(op, &r, 0, &[]));
    }
    if host.open_count() != 0 {
        return Err("File handle leak".into());
    }
    println!(
        "{}",
        serde_json::to_string(&rows).map_err(|e| e.to_string())?
    );
    Ok(())
}
