//! Local authenticated resource fingerprint/cache probe, not a game launcher.
#[cfg(windows)]
fn main() {
    if let Err(e) = run() {
        eprintln!("Source icon probe failed: {e}");
        std::process::exit(1);
    }
}
#[cfg(not(windows))]
fn main() {
    eprintln!("Windows required");
    std::process::exit(1);
}
#[cfg(windows)]
fn run() -> rbo_runtime::Result<()> {
    use rbo_runtime::{
        image::{digest, load_image},
        resources::load_source_icons,
        Host, Request,
    };
    let root = std::path::PathBuf::from(std::env::args().nth(1).ok_or("Build directory required")?);
    let raw = std::fs::read(root.join("image/image-manifest.json")).map_err(|e| e.to_string())?;
    let build: serde_json::Value = serde_json::from_slice(
        &std::fs::read(root.join("build-manifest.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    if Some(digest(&raw).as_str()) != build["image_manifest_sha256"].as_str() {
        return Err("Image manifest changed".into());
    }
    let (memory, image) = load_image(&root.join("image"))?;
    if Some(image.source_sha256.as_str()) != build["source_sha256"].as_str() {
        return Err("Source identity mismatch".into());
    }
    let icons = load_source_icons(&memory, &image)?;
    let mut host = rbo_host_win32::NativeHost::with_icons(None, icons)?;
    let request = Request::LoadIcon { module: 1, id: 101 };
    let first = host.invoke(&request)?.value;
    if first == 0 {
        return Err("Source icon creation failed".into());
    }
    let second = host.invoke(&request)?.value;
    let (width, height, color_sha256, mask_sha256) = host.icon_fingerprint(first)?;
    println!(
        "{}",
        serde_json::json!({"width":width,"height":height,"color_sha256":color_sha256,"mask_sha256":mask_sha256,"cache_identity_preserved":first==second,"game_started":false})
    );
    Ok(())
}
