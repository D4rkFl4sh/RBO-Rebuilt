use rbo_recomp::{
    executable_bytes, inspect, prepare_probe, translate_scalar, validate_destination,
};
use std::{
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT: AtomicU64 = AtomicU64::new(0);
fn scratch() -> PathBuf {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/test-data");
    std::fs::create_dir_all(&root).unwrap();
    loop {
        let path = root.join(format!(
            "{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        match std::fs::create_dir(&path) {
            Ok(()) => return path.canonicalize().unwrap(),
            // Windows can reuse a PID from a previous retained test run.
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("Cannot create independent test directory: {error}"),
        }
    }
}

// Completely synthetic PE32; no original game bytes.
fn synthetic_pe() -> Vec<u8> {
    let mut data = vec![0; 0x400];
    data[..2].copy_from_slice(b"MZ");
    data[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
    data[0x80..0x84].copy_from_slice(b"PE\0\0");
    data[0x84..0x86].copy_from_slice(&0x14cu16.to_le_bytes());
    data[0x86..0x88].copy_from_slice(&1u16.to_le_bytes());
    data[0x94..0x96].copy_from_slice(&224u16.to_le_bytes());
    data[0x96..0x98].copy_from_slice(&0x102u16.to_le_bytes());
    let optional = 0x98;
    data[optional..optional + 2].copy_from_slice(&0x10bu16.to_le_bytes());
    for (offset, value) in [
        (16, 0x1000u32),
        (28, 0x400000),
        (32, 0x1000),
        (36, 0x200),
        (56, 0x2000),
        (60, 0x200),
    ] {
        data[optional + offset..optional + offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    let section = optional + 224;
    data[section..section + 5].copy_from_slice(b".text");
    for (offset, value) in [
        (8, 0x200u32),
        (12, 0x1000),
        (16, 0x200),
        (20, 0x200),
        (36, 0x60000020),
    ] {
        data[section + offset..section + offset + 4].copy_from_slice(&value.to_le_bytes());
    }
    data[0x200..0x206].copy_from_slice(&[0xb8, 42, 0, 0, 0, 0xc3]);
    data
}

#[test]
fn pe_imports_include_ordinal_only_libraries() {
    let mut pe = synthetic_pe();
    let optional = 0x98;
    pe[optional + 92..optional + 96].copy_from_slice(&16u32.to_le_bytes());
    pe[optional + 104..optional + 108].copy_from_slice(&0x1100u32.to_le_bytes());
    pe[optional + 108..optional + 112].copy_from_slice(&40u32.to_le_bytes());
    for (offset, value) in [(0, 0x1140u32), (12, 0x1160), (16, 0x1140)] {
        pe[0x300 + offset..0x304 + offset].copy_from_slice(&value.to_le_bytes());
    }
    pe[0x340..0x344].copy_from_slice(&0x8000000bu32.to_le_bytes());
    pe[0x360..0x36b].copy_from_slice(b"DSOUND.dll\0");
    let report = inspect(&pe).unwrap();
    assert_eq!(report.import_count, 1);
    assert_eq!(report.imported_libraries, vec!["DSOUND.dll"]);
    assert_eq!(report.imports[0].ordinal, Some(11));
    assert_eq!(report.imports[0].name, None);
}

#[test]
fn pe_mapping_rejects_unmapped_and_non_executable_bytes() {
    let mut pe = synthetic_pe();
    let report = inspect(&pe).unwrap();
    assert_eq!(report.entry_virtual_address, 0x401000);
    assert_eq!(report.recognized_profile, None);
    assert_eq!(
        executable_bytes(&pe, 0x401000, 6).unwrap(),
        &[0xb8, 42, 0, 0, 0, 0xc3]
    );
    assert!(executable_bytes(&pe, 0x400000, 6).is_err());
    assert!(executable_bytes(&pe, 0x4011ff, 2).is_err());
    assert!(executable_bytes(&pe, u64::MAX, 2).is_err());
    let section_flags = 0x98 + 224 + 36;
    pe[section_flags..section_flags + 4].copy_from_slice(&0x40000040u32.to_le_bytes());
    assert!(executable_bytes(&pe, 0x401000, 6).is_err());
    pe.truncate(0x202);
    assert!(executable_bytes(&pe, 0x401000, 6).is_err());
}

#[test]
fn source_and_existing_destinations_are_rejected_without_writes() {
    let root = scratch();
    let source_dir = root.join("original");
    std::fs::create_dir(&source_dir).unwrap();
    let source = source_dir.join("synthetic.exe");
    std::fs::write(&source, synthetic_pe()).unwrap();
    let before = std::fs::read(&source).unwrap();
    assert!(validate_destination(&source, &source_dir.join("derived")).is_err());
    assert!(validate_destination(&source, &root).is_err());
    assert!(validate_destination(&source, &root.join("original/../original/derived")).is_err());
    let output = root.join("new-build");
    assert!(validate_destination(&source, &output).is_ok());
    assert!(prepare_probe(&source, &output).is_err()); // Unknown hash, even a valid PE.
    assert!(!output.exists());
    assert_eq!(std::fs::read(source).unwrap(), before);
}

#[test]
fn emitted_rust_compiles_and_runs_with_independent_expected_results() {
    let root = scratch();
    let cases = [
        (vec![0xb8, 42, 0, 0, 0, 0xc3], 42u32),
        (
            vec![0xb8, 0xff, 0xff, 0xff, 0xff, 0x05, 1, 0, 0, 0, 0xc3],
            0,
        ),
        (vec![0x31, 0xc0, 0x2d, 1, 0, 0, 0, 0xc3], u32::MAX),
    ];
    let mut source = String::new();
    for (i, (bytes, _)) in cases.iter().enumerate() {
        source.push_str(
            &translate_scalar(bytes, 0x1000)
                .unwrap()
                .replace("translated_scalar", &format!("case_{i}")),
        );
    }
    source.push_str("fn main() {\n");
    for (i, (_, expected)) in cases.iter().enumerate() {
        source.push_str(&format!("assert_eq!(case_{i}(), {expected}u32);\n"));
    }
    source.push_str("}\n");
    let input = root.join("synthetic.rs");
    let executable = root.join(format!("synthetic{}", std::env::consts::EXE_SUFFIX));
    std::fs::write(&input, source).unwrap();
    let compiler = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let status = Command::new(compiler)
        .args(["--edition=2021", "-C", "overflow-checks=yes"])
        .arg(&input)
        .arg("-o")
        .arg(&executable)
        .status()
        .unwrap();
    assert!(status.success());
    assert!(Command::new(executable).status().unwrap().success());
}
