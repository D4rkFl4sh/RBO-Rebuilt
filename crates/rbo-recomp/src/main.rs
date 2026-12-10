use rbo_recomp::{inspect, prepare_probe, read_exe, Result};
use std::path::Path;

fn main() {
    if let Err(error) = run() {
        eprintln!("rbo-recomp: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let arguments = std::env::args_os().skip(1).collect::<Vec<_>>();
    match arguments.as_slice() {
        [command,source,destination] if command=="prepare-title-frame"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::TitleFrame)?;
            println!("Prepared bounded title startup probe: {}",output.display());
        }
        [command,source,destination] if command=="prepare-intro-frame"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::IntroFrame)?;
            println!("Prepared F4 bounded visual-startup prefix: {}",output.display());
        }
        [command,source,destination] if command=="prepare-intro-init"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::IntroInit)?;
            println!("Prepared F4 bounded visual-startup prefix: {}",output.display());
        }
        [command,source,destination] if command=="prepare-pre-scene"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::PreScene)?;
            println!("Prepared F4 bounded visual-startup prefix: {}",output.display());
        }
        [command,source,destination] if command=="prepare-system-messages"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::SystemMessages)?;
            println!("Prepared F4 bounded visual-startup prefix: {}",output.display());
        }
        [command,source,destination] if command=="prepare-scene-tables"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::SceneTables)?;
            println!("Prepared F4 bounded visual-startup prefix: {}",output.display());
        }
        [command,source,destination] if command=="prepare-area-records"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::AreaRecords)?;
            println!("Prepared F4 bounded visual-startup prefix: {}",output.display());
        }
        [command,source,destination] if command=="prepare-audio-bootstrap"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::AudioBootstrap)?;
            println!("Prepared F4 bounded visual-startup prefix: {}",output.display());
        }
        [command,source,destination] if command=="prepare-font-tables"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::FontTables)?;
            println!("Prepared F4 bounded visual-startup prefix: {}",output.display());
        }
        [command,source,destination] if command=="prepare-game-tables"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::GameTables)?;
            println!("Prepared F4 bounded visual-startup prefix: {}",output.display());
        }
        [command,source,destination] if command=="prepare-uv-readback"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::UvReadback)?;
            println!("Prepared F4 bounded visual-startup prefix: {}",output.display());
        }
        [command,source,destination] if command=="prepare-uv-calibration"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::UvCalibration)?;
            println!("Prepared F4 bounded visual-startup prefix: {}",output.display());
        }
        [command,source,destination] if command=="prepare-uv-draw"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::UvDraw)?;
            println!("Prepared F4 bounded visual-startup prefix: {}",output.display());
        }
        [command,source,destination] if command=="prepare-uv-vertices"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::UvVertices)?;
            println!("Prepared F4 bounded visual-startup prefix: {}",output.display());
        }
        [command,source,destination] if command=="prepare-texture-upload"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::TextureUpload)?;
            println!("Prepared F4 bounded visual-startup prefix: {}",output.display());
        }
        [command,source,destination] if command=="prepare-image-decode"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::ImageDecode)?;
            println!("Prepared F4 bounded visual-startup prefix: {}",output.display());
        }
        [command,source,destination] if command=="prepare-visual-prefix"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::VisualPrefix)?;
            println!("Prepared F4 bounded visual-startup prefix: {}",output.display());
        }
        [command,source,destination] if command=="prepare-input-callback"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::InputCallback)?;
            println!("Prepared isolated source input callback: {}",output.display());
        }
        [command,source,destination] if command=="prepare-resource-lookup"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::ResourceLookup)?;
            println!("Prepared source PAC member lookup: {}",output.display());
        }
        [command,source,destination] if command=="prepare-resource-read"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::ResourceRead)?;
            println!("Prepared source resource resolver/read: {}",output.display());
        }
        [command,source,destination] if command=="prepare-audio-thread"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::AudioThread)?;
            println!("Prepared bounded audio worker: {}",output.display());
        }
        [command, source] if command == "inspect" => {
            let report = inspect(&read_exe(Path::new(source))?)?;
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        [command, source, destination] if command == "prepare-probe" => {
            let output = prepare_probe(Path::new(source), Path::new(destination))?;
            println!("Prepared local scalar probe: {}", output.display());
            println!("Compile probe.rs with rustc; this is not RBO startup.");
        }
        [command, source, destination] if command == "prepare-init" => {
            let output=rbo_recomp::aot::prepare_init(Path::new(source),Path::new(destination))?;
            println!("Prepared bounded initialization AOT build: {}",output.display());
            println!("Stops before RegisterClassA. Not game startup/title.");
        }
        [command, source, destination] if command == "prepare-pac" => {
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::PacDirectory)?;
            println!("Prepared base PAC directory reader AOT: {}",output.display());
        }
        [command,source,destination] if command=="prepare-wndproc"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::WindowProcedure)?;
            println!("Prepared bounded window procedure AOT: {}",output.display());
        }
        [command,source,destination] if command=="prepare-window"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::ApplicationWindow)?;
            println!("Prepared bounded application window AOT: {}",output.display());
        }
        [command,source,destination] if command=="prepare-timers"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::TimerGates)?;
            println!("Prepared bounded timer gates AOT: {}",output.display());
        }
        [command,source,destination] if command=="prepare-lifecycle"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::WindowLifecycle)?;
            println!("Prepared bounded window lifecycle AOT: {}",output.display());
        }
        [command,source,destination] if command=="prepare-seed"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::CalendarSeed)?;
            println!("Prepared bounded calendar seed AOT: {}",output.display());
        }
        [command,source,destination] if command=="prepare-pre-engine"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::PreEngine)?;
            println!("Prepared bounded pre-engine AOT: {}",output.display());
        }
        [command,source,destination] if command=="prepare-engine-prefix"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::EnginePrefix)?;
            println!("Prepared bounded engine entry AOT: {}",output.display());
        }
        [command,source,destination] if command=="prepare-system-data"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::SystemData)?;
            println!("Prepared bounded SystemData reader AOT: {}",output.display());
        }
        [command,source,destination] if command=="prepare-engine-system"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::EngineSystem)?;
            println!("Prepared engine/SystemData initialization AOT: {}",output.display());
        }
        [command,source,destination] if command=="prepare-engine-config"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::EngineConfig)?;
            println!("Prepared engine/configuration initialization AOT: {}",output.display());
        }
        [command,source,destination] if command=="prepare-device-arrays"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::DeviceArrays)?;
            println!("Prepared bounded device array AOT: {}",output.display());
        }
        [command,source,destination] if command=="prepare-condition-fragments"=>{
            let output=rbo_recomp::aot::prepare_profile(Path::new(source),Path::new(destination),rbo_recomp::aot::InitProfile::ConditionFragments)?;
            println!("Prepared bounded condition instruction probes: {}",output.display());
        }
        _ => {
            return Err(
                "Usage: rbo-recomp inspect <exe> | prepare-probe <base-exe> <new-output-directory> | prepare-init <base-exe> <new-output-directory>"
                    .into(),
            )
        }
    }
    Ok(())
}
