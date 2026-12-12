mod auth;
mod delta;

use std::{
    collections::BTreeSet,
    env, fs,
    io::{BufReader, Read, Write},
    path::{Path, PathBuf},
};

use serde::Deserialize;
use sha2::{Digest, Sha256};

const MAX_MANIFEST: u64 = 64 * 1024;
const MAX_FILE: u64 = 256 * 1024 * 1024;
const MAX_TOTAL: u64 = 512 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    schema_version: u32,
    channel: String,
    target: String,
    sequence: u64,
    version: String,
    source_commit: String,
    launcher_version: String,
    core_version: String,
    tools_version: String,
    dependencies_version: String,
    minimum_launcher: String,
    rebuild_required: bool,
    notes: String,
    files: Vec<Payload>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Payload {
    name: String,
    component: String,
    size: u64,
    sha256: String,
}

fn version(s: &str) -> Option<[u64; 3]> {
    let mut parts = s.split('.');
    let mut values = [0; 3];
    for value in &mut values {
        let part = parts.next()?;
        if part.is_empty()
            || !part.bytes().all(|b| b.is_ascii_digit())
            || (part.len() > 1 && part.starts_with('0'))
        {
            return None;
        }
        *value = part.parse().ok()?;
    }
    parts.next().is_none().then_some(values)
}

fn safe_name(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL", "COM0", "LPT0"];
    (1..=100).contains(&name.len())
        && name.as_bytes()[0].is_ascii_alphanumeric()
        && !name.ends_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
        && !reserved.contains(&stem.as_str())
        && !(stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit())
}

impl Manifest {
    fn check(&self, installed: u64, launcher: &str) -> Result<(), String> {
        let current_launcher = version(launcher).ok_or("Invalid installed launcher version")?;
        let minimum = version(&self.minimum_launcher).ok_or("Invalid minimum launcher version")?;
        if self.schema_version != 1
            || self.channel != "testing"
            || self.target != "windows-x86_64"
            || self.sequence <= installed
            || current_launcher < minimum
        {
            return Err("Schema, channel, target, sequence, or launcher is incompatible".into());
        }
        if [
            &self.version,
            &self.launcher_version,
            &self.core_version,
            &self.tools_version,
            &self.dependencies_version,
        ]
        .into_iter()
        .any(|v| version(v).is_none())
            || self.source_commit.len() != 40
            || !self.source_commit.bytes().all(|b| b.is_ascii_hexdigit())
            || self.notes.len() > 8_192
        {
            return Err("Invalid update version metadata".into());
        }
        let mut names = BTreeSet::new();
        let mut total = 0;
        for file in &self.files {
            if !safe_name(&file.name)
                || !names.insert(file.name.to_ascii_lowercase())
                || matches!(
                    file.name.to_ascii_lowercase().as_str(),
                    "manifest.json" | "manifest.sig"
                )
                || !matches!(
                    file.component.as_str(),
                    "launcher" | "core" | "tools" | "dependencies"
                )
                || !(1..=MAX_FILE).contains(&file.size)
                || file.sha256.len() != 64
                || !file.sha256.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return Err(format!("Invalid or duplicate payload: {}", file.name));
            }
            total += file.size;
            if total > MAX_TOTAL {
                return Err("Update exceeds the staging size limit".into());
            }
        }
        if self.files.is_empty() {
            return Err("Update contains no payloads".into());
        }
        Ok(())
    }
}

// The fixture source and storage directory are local, operator-selected paths.
// Child names in the signed document are single components on Windows.
fn copy_checked(source: &Path, target: &Path, file: &Payload) -> Result<(), String> {
    let source = source.join(&file.name);
    let input = fs::File::open(&source).map_err(|err| format!("{}: {err}", source.display()))?;
    if input.metadata().map_err(|err| err.to_string())?.len() != file.size {
        return Err(format!("Size mismatch: {}", file.name));
    }
    let mut input = BufReader::new(input).take(file.size + 1);
    let mut output = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(target.join(&file.name))
        .map_err(|err| err.to_string())?;
    let mut hash = Sha256::new();
    let mut total = 0;
    let mut buffer = [0; 32 * 1024];
    loop {
        let read = input.read(&mut buffer).map_err(|err| err.to_string())?;
        if read == 0 {
            break;
        }
        output
            .write_all(&buffer[..read])
            .map_err(|err| err.to_string())?;
        hash.update(&buffer[..read]);
        total += read as u64;
    }
    if total != file.size || !format!("{:x}", hash.finalize()).eq_ignore_ascii_case(&file.sha256) {
        return Err(format!("SHA-256 or size mismatch: {}", file.name));
    }
    output.sync_all().map_err(|err| err.to_string())
}

struct Staging(PathBuf);

impl Drop for Staging {
    fn drop(&mut self) {
        // This path was created exclusively by this process and is never
        // taken from a manifest. Removal is best effort on an interrupted write.
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if let [cmd, base, target, output] = args.as_slice() {
        if cmd == "make-delta" {
            return delta::create(Path::new(base), Path::new(target), Path::new(output));
        }
    }
    let [command, source, store, key, installed, launcher, extra @ ..] = args.as_slice() else {
        return Err("usage: rbo-update stage <local-source> <local-store> <trusted-key-blob> <installed-sequence> <launcher-version>".into());
    };
    if !matches!(command.to_str(), Some("inspect" | "rebuild" | "stage"))
        || extra.len() != usize::from(command == "rebuild")
    {
        return Err("Expected the stage command".into());
    }
    let source = Path::new(source);
    let manifest_bytes = auth::read_bounded(&source.join("manifest.json"), MAX_MANIFEST)?;
    let signature = auth::read_bounded(&source.join("manifest.sig"), 64)?;
    let key = auth::read_bounded(Path::new(key), 72)?;
    auth::verify(&key, &signature, &manifest_bytes)?;
    let manifest: Manifest =
        serde_json::from_slice(&manifest_bytes).map_err(|err| err.to_string())?;
    let installed = installed
        .to_str()
        .ok_or("Invalid installed sequence")?
        .parse::<u64>()
        .map_err(|_| "Invalid installed sequence")?;
    manifest.check(
        installed,
        launcher
            .to_str()
            .ok_or("Invalid installed launcher version")?,
    )?;
    if command != "stage" {
        let [file] = manifest.files.as_slice() else {
            return Err("Expected one core patch".into());
        };
        if file.name != "core.patch" || file.component != "core" || !manifest.rebuild_required {
            return Err("Only local core rebuilds are supported".into());
        }
        if command == "inspect" {
            println!(
                "{}",
                serde_json::json!({"sequence":manifest.sequence,"size":file.size,"version":manifest.version,"commit":manifest.source_commit})
            );
            return Ok(());
        }
        let patch = source.join("core.patch");
        if fs::metadata(&patch).map_err(|e| e.to_string())?.len() != file.size {
            return Err("Wrong patch length".into());
        }
        return delta::rebuild(Path::new(store), &patch, &file.sha256, Path::new(&extra[0]));
    }
    let store = Path::new(store)
        .canonicalize()
        .map_err(|err| err.to_string())?;
    let final_path = store.join(format!("testing-{}", manifest.sequence));
    if final_path.exists() {
        return Err("This sequence already has a staged package".into());
    }
    let staging = store.join(format!(
        ".testing-{}-{}.partial",
        manifest.sequence,
        std::process::id()
    ));
    fs::create_dir(&staging).map_err(|err| err.to_string())?;
    let cleanup = Staging(staging);
    for file in &manifest.files {
        copy_checked(source, &cleanup.0, file)?;
    }
    fs::write(cleanup.0.join("manifest.json"), manifest_bytes).map_err(|err| err.to_string())?;
    fs::write(cleanup.0.join("manifest.sig"), signature).map_err(|err| err.to_string())?;
    fs::rename(&cleanup.0, &final_path).map_err(|err| err.to_string())?;
    println!(
        "Verified and staged {}. Local rebuild required: {}. {}",
        manifest.version,
        manifest.rebuild_required,
        final_path.display()
    );
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
