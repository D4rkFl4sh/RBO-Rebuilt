//! First bounded static-recompilation experiment. Not a game runtime.
#![forbid(unsafe_code)]
pub mod aot;
mod resources;

use iced_x86::{Code, Decoder, DecoderOptions, Register};
use object::{Object, ObjectSection};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub const BASE_SHA256: &str = "961d917fd9c0391763c319bc1421b0a5b93a5acce2d76ab769f7164da49ccdb3";
pub const PROBE_VA: u64 = 0x00418900;
pub const PROBE_LENGTH: usize = 6;
pub const PROBE_EXPECTED: u32 = 6;
const MAX_EXE_BYTES: u64 = 16 * 1024 * 1024;

pub fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn read_exe(path: &Path) -> Result<Vec<u8>> {
    use std::io::Read;
    let file = std::fs::File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err("Expected a regular executable file".into());
    }
    let mut bytes = Vec::new();
    file.take(MAX_EXE_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_EXE_BYTES {
        return Err("Executable exceeds the experiment's 16 MiB limit".into());
    }
    Ok(bytes)
}

#[derive(Debug, Serialize)]
pub struct Section {
    pub name: String,
    pub virtual_address: u64,
    pub virtual_size: u64,
    pub file_offset: Option<u64>,
    pub file_size: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct Inspection {
    pub schema_version: u32,
    pub sha256: String,
    pub bytes: usize,
    pub recognized_profile: Option<&'static str>,
    pub entry_virtual_address: u64,
    pub sections: Vec<Section>,
    pub imported_libraries: Vec<String>,
    pub imports: Vec<ImportSymbol>,
    pub import_count: usize,
    pub gameplay_supported: bool,
}

#[derive(Debug, Serialize)]
pub struct ImportSymbol {
    pub library: String,
    pub name: Option<String>,
    pub ordinal: Option<u16>,
}

fn imports_with_ordinals(bytes: &[u8]) -> Result<Vec<ImportSymbol>> {
    use object::endian::LittleEndian as LE;
    use object::read::pe::{Import, PeFile32};
    let file = PeFile32::parse(bytes)?;
    let mut imports = Vec::new();
    if let Some(table) = file.import_table()? {
        let mut descriptors = table.descriptors()?;
        let mut descriptor_count = 0;
        while let Some(descriptor) = descriptors.next()? {
            descriptor_count += 1;
            if descriptor_count > 1024 {
                return Err("Too many import descriptors".into());
            }
            let library =
                String::from_utf8_lossy(table.name(descriptor.name.get(LE))?).into_owned();
            let original = descriptor.original_first_thunk.get(LE);
            let address = if original != 0 {
                original
            } else {
                descriptor.first_thunk.get(LE)
            };
            let mut thunks = table.thunks(address)?;
            while let Some(thunk) = thunks.next::<object::pe::ImageNtHeaders32>()? {
                if imports.len() >= 65536 {
                    return Err("Too many imports".into());
                }
                let (name, ordinal) = match table.import::<object::pe::ImageNtHeaders32>(thunk)? {
                    Import::Name(_, name) => {
                        (Some(String::from_utf8_lossy(name).into_owned()), None)
                    }
                    Import::Ordinal(ordinal) => (None, Some(ordinal)),
                };
                imports.push(ImportSymbol {
                    library: library.clone(),
                    name,
                    ordinal,
                });
            }
        }
    }
    Ok(imports)
}

fn parse_pe(bytes: &[u8]) -> Result<object::File<'_>> {
    let file = object::File::parse(bytes)?;
    if file.format() != object::BinaryFormat::Pe
        || file.architecture() != object::Architecture::I386
    {
        return Err("This experiment requires an x86 PE32 executable".into());
    }
    Ok(file)
}

pub fn inspect(bytes: &[u8]) -> Result<Inspection> {
    let file = parse_pe(bytes)?;
    let hash = sha256(bytes);
    let profile = match hash.as_str() {
        BASE_SHA256 => Some("base-reference"),
        "6b62bda3e718d3164aeaebb527772ae9e47518278034fda9168ef9d331f4a5fb" => Some("ex1-reference"),
        "b41a9428be0560f461d412c1ed930421866c6262b352824140b142c6fdac555b" => Some("ex2-reference"),
        "05b14b047e49dabb026c96150f8d5aab497d20d9b2d52f5e59a8aef1af5b8dc0" => {
            Some("ex3-japanese-reference")
        }
        "7126d21bc8fa672dca1fbc660c19dc09b2c3a4866334baae18db016f39d6edb5" => {
            Some("ex3-patched-reference")
        }
        _ => None,
    };
    let sections = file
        .sections()
        .map(|section| {
            let range = section.file_range();
            Ok(Section {
                name: section.name()?.to_owned(),
                virtual_address: section.address(),
                virtual_size: section.size(),
                file_offset: range.map(|r| r.0),
                file_size: range.map(|r| r.1),
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let imports = imports_with_ordinals(bytes)?;
    let mut libraries = imports
        .iter()
        .map(|i| i.library.clone())
        .collect::<Vec<_>>();
    libraries.sort();
    libraries.dedup();
    Ok(Inspection {
        schema_version: 1,
        sha256: hash,
        bytes: bytes.len(),
        recognized_profile: profile,
        entry_virtual_address: file.entry(),
        sections,
        imported_libraries: libraries,
        import_count: imports.len(),
        imports,
        gameplay_supported: false,
    })
}

/// Return only initialized on-disk bytes from an executable section, never BSS.
pub fn executable_bytes(bytes: &[u8], va: u64, length: usize) -> Result<&[u8]> {
    let file = parse_pe(bytes)?;
    let end = va.checked_add(length as u64).ok_or("Address overflow")?;
    let mut found = None;
    for section in file.sections() {
        let executable = matches!(section.flags(), object::SectionFlags::Coff { characteristics }
            if characteristics & object::pe::IMAGE_SCN_MEM_EXECUTE != 0);
        if !executable {
            continue;
        }
        let start = section.address();
        let section_end = start
            .checked_add(section.size())
            .ok_or("Section address overflow")?;
        if va < start || end > section_end {
            continue;
        }
        let data = section.data()?;
        let offset = usize::try_from(va - start)?;
        let finish = offset.checked_add(length).ok_or("File range overflow")?;
        let slice = data
            .get(offset..finish)
            .ok_or("Range is not backed by file bytes")?;
        if found.replace(slice).is_some() {
            return Err("Ambiguous overlapping executable sections".into());
        }
    }
    found.ok_or_else(|| "Address is outside executable file-backed sections".into())
}

/// Scalar return-value experiment only: does not model EFLAGS, stack, or full ABI.
/// Unknown instructions and prefixes are rejected, not approximated.
pub fn translate_scalar(bytes: &[u8], va: u64) -> Result<String> {
    if bytes.is_empty() || bytes.len() > 256 {
        return Err("Probe must contain 1..256 bytes".into());
    }
    let mut decoder = Decoder::with_ip(32, bytes, va, DecoderOptions::NONE);
    let mut initialized = false;
    let mut body = String::from("#[allow(unused_assignments, unused_mut)]\nfn translated_scalar() -> u32 {\n    let mut eax: u32;\n");
    let mut returned = false;
    while decoder.can_decode() {
        let instruction = decoder.decode();
        if instruction.has_lock_prefix()
            || instruction.has_rep_prefix()
            || instruction.has_repne_prefix()
            || instruction.segment_prefix() != Register::None
        {
            return Err("Instruction prefixes are not supported by this scalar experiment".into());
        }
        match instruction.code() {
            Code::Mov_r32_imm32 if instruction.op0_register() == Register::EAX => {
                body.push_str(&format!("    eax = {}u32;\n", instruction.immediate32()));
                initialized = true;
            }
            Code::Xor_rm32_r32 | Code::Xor_r32_rm32
                if instruction.op0_register() == Register::EAX
                    && instruction.op1_register() == Register::EAX =>
            {
                body.push_str("    eax = 0;\n");
                initialized = true;
            }
            Code::Add_EAX_imm32 | Code::Sub_EAX_imm32 if initialized => {
                let operation = if instruction.code() == Code::Add_EAX_imm32 {
                    "wrapping_add"
                } else {
                    "wrapping_sub"
                };
                body.push_str(&format!(
                    "    eax = eax.{operation}({}u32);\n",
                    instruction.immediate32()
                ));
            }
            Code::Retnd if initialized && !decoder.can_decode() => {
                body.push_str("    eax\n}\n");
                returned = true;
            }
            _ => {
                return Err(format!(
                    "Unsupported scalar instruction {:?} at 0x{:08x}",
                    instruction.code(),
                    instruction.ip()
                )
                .into())
            }
        }
    }
    if !returned {
        return Err("Probe must terminate with RET and initialize EAX".into());
    }
    Ok(body)
}

/// Resolve the existing parent to catch symlink/junction aliases. Output must be new.
pub fn validate_destination(source: &Path, destination: &Path) -> Result<PathBuf> {
    let source_root = source
        .canonicalize()?
        .parent()
        .ok_or("Source needs a parent")?
        .to_owned();
    if destination.exists() {
        return Err("Destination already exists; choose a new build directory".into());
    }
    let name = destination
        .file_name()
        .ok_or("Destination needs a directory name")?;
    if name == "." || name == ".." {
        return Err("Invalid destination name".into());
    }
    let parent = destination
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let parent = parent.canonicalize()?;
    let output = parent.join(name);
    if output.starts_with(&source_root) || source_root.starts_with(&output) {
        return Err("Destination overlaps the original installation".into());
    }
    Ok(output)
}

pub fn prepare_probe(source: &Path, destination: &Path) -> Result<PathBuf> {
    let bytes = read_exe(source)?;
    if sha256(&bytes) != BASE_SHA256 {
        return Err("Probe requires the exact identified base rbo.exe SHA-256".into());
    }
    let destination = validate_destination(source, destination)?;
    let code = executable_bytes(&bytes, PROBE_VA, PROBE_LENGTH)?;
    let translated = translate_scalar(code, PROBE_VA)?;
    let generated = format!("// LOCAL GENERATED GAME-DERIVED EXPERIMENT. DO NOT DISTRIBUTE.\n// Not a game runtime. Scalar return only.\n{translated}\nfn main() {{\n    let result = translated_scalar();\n    assert_eq!(result, {PROBE_EXPECTED}u32);\n    println!(\"Static scalar probe passed: return={{result}}; gameplay=false\");\n}}\n");
    // All validation happens before the first filesystem mutation.
    std::fs::create_dir(&destination)?;
    std::fs::write(destination.join("probe.rs"), generated)?;
    let manifest = serde_json::json!({
        "schema_version": 1, "experiment": "base-scalar-return", "source_sha256": BASE_SHA256,
        "source_virtual_address": PROBE_VA, "source_length": PROBE_LENGTH,
        "source_range_sha256": sha256(code), "expected_scalar_return": PROBE_EXPECTED,
        "generated_source_sha256": sha256(std::fs::read(destination.join("probe.rs"))?.as_slice()),
        "tool_version": env!("CARGO_PKG_VERSION"), "gameplay_supported": false,
        "limitations": "Only EAX return value. No full ABI, flags, stack, imports, or game startup."
    });
    std::fs::write(
        destination.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest)?,
    )?;
    Ok(destination)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_truncated_and_wrong_formats() {
        for input in [&b""[..], &b"MZ"[..], &b"\x7fELF"[..]] {
            assert!(inspect(input).is_err());
        }
    }

    #[test]
    fn sha256_known_vector() {
        assert_eq!(
            sha256(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn scalar_translation_handles_wrapping_without_host_overflow() {
        let source = translate_scalar(
            &[0xb8, 0xff, 0xff, 0xff, 0xff, 0x05, 1, 0, 0, 0, 0xc3],
            0x1000,
        )
        .unwrap();
        assert!(source.contains("eax = 4294967295u32"));
        assert!(source.contains("wrapping_add(1u32)"));
    }

    #[test]
    fn rejects_unknown_side_effects_and_undefined_input() {
        for bytes in [
            vec![0xc3],
            vec![0xb8, 1],
            vec![0x31, 0xc0],
            vec![0x31, 0xc0, 0xc3, 0x90],
            vec![0x31, 0xc0, 0x89, 0x01, 0xc3],
            vec![0x31, 0xc0, 0xeb, 0, 0xc3],
            vec![0xf0, 0x31, 0xc0, 0xc3],
            vec![0x05, 1, 0, 0, 0, 0xc3],
        ] {
            assert!(translate_scalar(&bytes, 0x1000).is_err(), "{bytes:x?}");
        }
    }
}
