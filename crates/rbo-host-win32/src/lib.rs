//! Group: narrow Windows host calls. Guest addresses are never native pointers.
//! Shared system icons/cursors/stock objects are borrowed; no ownership is invented.
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(windows)]
mod calendar;
#[cfg(windows)]
pub mod callback_probe;
#[cfg(windows)]
pub mod configuration;
#[cfg(windows)]
mod icon_diagnostics;
#[cfg(windows)]
mod ranking;
#[cfg(windows)]
mod character_saves;
#[cfg(windows)]
mod replay_saves;
#[cfg(windows)]
mod path_names;
#[cfg(windows)]
mod master_volume;
#[cfg(windows)]
mod boolean_setting;
#[cfg(windows)]
mod session_metrics;
#[cfg(windows)]
mod gameplay_metrics;
mod low_rate;
#[cfg(windows)]
mod focus_pause;
#[cfg(windows)]
mod online_dialog;
#[cfg(windows)]
mod display_mode;
#[cfg(windows)]
mod sync;
#[cfg(windows)]
pub mod threads;

#[cfg(windows)]
mod platform {
    use rbo_runtime::{
        files::ReadOnlyFiles, resources::SourceIcon, services::Reply, Host, Request, Result,
    };
    use std::{collections::BTreeMap, path::Path, ptr};
    use windows_sys::Win32::{
        Foundation::GetLastError,
        Graphics::Gdi::GetStockObject,
        Media::timeGetTime,
        System::{
            LibraryLoader::GetModuleHandleA,
            Performance::{QueryPerformanceCounter, QueryPerformanceFrequency},
        },
        UI::WindowsAndMessaging::{
            CreateIconFromResourceEx, DestroyIcon, GetSystemMetrics, LoadCursorA, LoadIconA,
            SM_CXICON, SM_CYICON,
        },
    };

    /// Windows scales the authenticated icon DIB to the requested system size.
    /// This is window decoration only; source bytes and game rendering stay intact.
    pub(super) fn scaled_source_icon(asset:&SourceIcon,width:i32,height:i32)->Result<usize>{
        if !(1..=512).contains(&width)||!(1..=512).contains(&height){return Err(format!("Invalid system icon dimensions {width}x{height}"));}
        let data=asset.bytes();let mut aligned=vec![0u32;(data.len()+3)/4];
        for(word,chunk)in aligned.iter_mut().zip(data.chunks(4)){let mut bytes=[0;4];bytes[..chunk.len()].copy_from_slice(chunk);*word=u32::from_le_bytes(bytes);}
        // Authenticated RT_ICON DIB, aligned storage, no shared ownership.
        let icon=unsafe{CreateIconFromResourceEx(aligned.as_mut_ptr().cast(),data.len()as u32,1,0x30000,width,height,0)};
        if icon.is_null(){return Err(format!("CreateIconFromResourceEx failed for {width}x{height}: {}",unsafe{GetLastError()}));}
        Ok(icon as usize)
    }
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Kind {
        Module,
        Icon,
        Cursor,
        StockObject,
    }
    pub struct NativeHost {
        movie_root: Option<std::path::PathBuf>,
        prepared_opening: Option<std::path::PathBuf>,
        bezel_asset:Option<(std::path::PathBuf,String)>,
        display_size: Option<[u32; 2]>,
        native_widescreen:bool,
        pause_on_focus_loss:bool,
        source_clock:crate::focus_pause::Clock,
        window_mode:crate::display_mode::Mode,
        master_volume: u8,
        sfx_volume: u8,
        music_volume: u8,
        keep_aspect_ratio: bool,
        diagnostic_pcm: Option<std::sync::Arc<std::sync::Mutex<ReadOnlyFiles>>>,
        thread_audio: Option<crate::callback_probe::ThreadAudioHost>,
        config: Option<std::sync::Arc<std::sync::Mutex<super::configuration::ConfigHost>>>,
        events: super::sync::Events,
        handles: BTreeMap<u32, (Kind, usize)>,
        next: u32,
        next_icon: u32,
        files: Option<std::sync::Arc<std::sync::Mutex<ReadOnlyFiles>>>,
        icon_assets: BTreeMap<u16, SourceIcon>,
        source_icons: BTreeMap<u16, u32>,
        owned_icons: Vec<usize>,
    }
    impl NativeHost {
        pub(crate) fn persist_online_character(&self, preferred: u8, previous: Option<[u8;32]>, bytes: &[u8]) -> Result<Option<u8>> {
            self.config.as_ref().ok_or("Local character profile unavailable")?.lock()
                .map_err(|_| "Poisoned local character profile")?.persist_online_character(preferred, previous, bytes)
        }
        pub(crate) fn online_clock_origin(&self) -> Result<rbo_runtime::threads::rollback::ClockOrigin> {
            let (mut counter, mut frequency) = (0i64, 0i64);
            let old = unsafe { GetLastError() };
            let ok = unsafe { QueryPerformanceCounter(&mut counter) != 0 && QueryPerformanceFrequency(&mut frequency) != 0 };
            let ticks = unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount() };
            let media = unsafe { timeGetTime() };
            let (local_calendar, utc_calendar) = crate::calendar::online_calendar_origins();
            let timezone_status = crate::calendar::online_timezone_status();
            unsafe { windows_sys::Win32::Foundation::SetLastError(old); }
            if !ok || frequency <= 0 { return Err("Cannot capture native source clock".into()); }
            Ok(rbo_runtime::threads::rollback::ClockOrigin {
                milliseconds: self.source_clock.ticks(ticks),
                media_milliseconds: self.source_clock.media(media),
                counter: self.source_clock.counter(counter) as u64,
                frequency: frequency as u64,
                local_calendar,
                utc_calendar,
                timezone_status,
            })
        }
        pub(crate) fn display_size(&self) -> Option<[u32; 2]> { self.display_size }
        pub(crate) fn native_widescreen(&self)->bool{self.native_widescreen}
        pub(crate) fn pause_on_focus_loss(&self)->bool{self.pause_on_focus_loss}
        pub(crate) fn set_source_paused(&mut self,paused:bool)->Result<()>{
            if self.source_clock.paused()==paused{return Ok(());}
            let old=unsafe{GetLastError()};let mut counter=0i64;
            let ok=unsafe{QueryPerformanceCounter(&mut counter)};
            let ticks=unsafe{windows_sys::Win32::System::SystemInformation::GetTickCount()};let media=unsafe{timeGetTime()};
            unsafe{windows_sys::Win32::Foundation::SetLastError(old);}
            if ok==0{return Err("Cannot capture source pause clock".into());}
            self.source_clock.set(paused,counter,ticks,media);Ok(())
        }
        pub(crate) fn window_mode(&self)->crate::display_mode::Mode{self.window_mode}
        pub(crate) fn set_window_mode(&mut self, mode: crate::display_mode::Mode) { self.window_mode = mode; }
        pub(crate) fn keep_aspect_ratio(&self) -> bool { self.keep_aspect_ratio }
        pub(crate) fn bezel(&self)->Result<Option<(u32,u32,Vec<u8>)>>{
            let Some((path,expected))=&self.bezel_asset else{return Ok(None)};
            let len=std::fs::metadata(path).map_err(|e|e.to_string())?.len();if !(12..=64*1024*1024+12).contains(&len){return Err("Local bezel size outside limits".into());}
            let mut b=std::fs::read(path).map_err(|e|e.to_string())?;if rbo_runtime::image::digest(&b)!=*expected||&b[..4]!=b"RBOB"{return Err("Local bezel hash/header mismatch".into());}
            let w=u32::from_le_bytes(b[4..8].try_into().unwrap());let h=u32::from_le_bytes(b[8..12].try_into().unwrap());if w==0||h==0||w>4096||h>4096||len!=12+u64::from(w)*u64::from(h)*4{return Err("Local bezel dimensions invalid".into());}
            b.drain(..12);for p in b.chunks_exact_mut(4){p.swap(0,2);}Ok(Some((w,h,b)))
        }
        pub(crate) fn opening_path(&self) -> Result<std::path::PathBuf> {
            if let Some(path) = &self.prepared_opening { return Ok(path.clone()); }
            let root = self.movie_root.as_ref().ok_or("Movie data root not configured")?;
            let path = root.join("DATA/Movie/opening.mpg").canonicalize().map_err(|e| e.to_string())?;
            if !path.starts_with(root) || !path.is_file() { return Err("Movie escapes source data root".into()); }
            Ok(path)
        }
        /// Own diagnostic PCM only. This does not redirect ordinary OpenRead or
        /// replace the original/configuration file registries.
        pub(crate) fn open_diagnostic_pcm(&mut self, root: &Path) -> Result<u32> {
            if self.diagnostic_pcm.is_some() {
                return Err("Diagnostic PCM root already installed".into());
            }
            let mut files = ReadOnlyFiles::with_handle_base(root, 0xf5000001)?;
            let file = files
                .invoke(&Request::OpenRead {
                    path: "silence.pcm".into(),
                    share: 1,
                    flags: 0x80,
                })?
                .value;
            if file == u32::MAX {
                return Err("Own diagnostic PCM could not be opened".into());
            }
            self.diagnostic_pcm = Some(std::sync::Arc::new(std::sync::Mutex::new(files)));
            Ok(file)
        }
        pub(crate) fn set_thread_audio(
            &mut self,
            audio: Option<crate::callback_probe::ThreadAudioHost>,
        ) {
            self.thread_audio = audio;
        }
        pub(crate) fn warm_stage_one(&self) {
            if let Some(files) = &self.files {
                if let Ok(mut registry) = files.try_lock() { registry.warm_stage_one(); }
            }
        }
        pub(crate) fn channel_volume_percent(&self, music: bool) -> u8 {
            let channel = if music { self.music_volume } else { self.sfx_volume };
            crate::master_volume::combined_percent(self.master_volume, channel)
        }
        pub(crate) fn fork_online_files(&self) -> Result<Option<ReadOnlyFiles>> {
            self.files.as_ref().map(|files| files.lock().map_err(|_|"Poisoned source file registry".to_string())?.fork_for_rollback()).transpose()
        }
        pub(crate) fn snapshot_online_events(&self) -> Result<rbo_runtime::threads::rollback::EventHandoff> {
            self.events.snapshot_for_rollback()
        }
        pub(crate) fn audio_events(&self, tokens: &[u32]) -> Result<super::sync::AudioEvents> {
            self.events.duplicate_for_audio(tokens)
        }
        pub(crate) fn window_resources(
            &self,
            module: u32,
            icon: u32,
            cursor: u32,
            brush: u32,
        ) -> Result<[usize; 4]> {
            let lookup = |token, kind| {
                if token == 0 {
                    Ok(0)
                } else {
                    match self.handles.get(&token) {
                        Some((k, v)) if *k == kind => Ok(*v),
                        _ => Err(format!("Unknown/wrong-kind native resource {token:08x}")),
                    }
                }
            };
            Ok([
                lookup(module, Kind::Module)?,
                lookup(icon, Kind::Icon)?,
                lookup(cursor, Kind::Cursor)?,
                lookup(brush, Kind::StockObject)?,
            ])
        }
        /// Experimental thread host: shares event identities and read-only file handles.
        /// COM state is deliberately absent; do not use for the untranslated audio worker yet.
        pub fn experimental_thread_host(&self) -> Result<Self> {
            let mut host = Self::new(None)?;
            // Streaming audio continues on its own real clock while the optional
            // main-program focus pause is active. Do not clone source_clock.
            host.master_volume=self.master_volume;
            host.sfx_volume=self.sfx_volume;
            host.music_volume=self.music_volume;
            host.events = self.events.clone();
            host.files = self.files.clone();
            host.diagnostic_pcm = self.diagnostic_pcm.clone();
            host.config = self.config.clone();
            Ok(host)
        }
        pub(crate) fn flush_local_state(&self) -> Result<()> {
            if let Some(config) = &self.config {
                config
                    .lock()
                    .map_err(|_| "Local state lock poisoned")?
                    .flush_open()?;
            }
            Ok(())
        }
        pub fn enable_local_configuration(&mut self, root: &Path, source: &Path) -> Result<()> {
            self.config = Some(std::sync::Arc::new(std::sync::Mutex::new(
                super::configuration::ConfigHost::new(root, source)?,
            )));
            let language_policy = root.join("resource-language.txt");
            let original_language = if language_policy.exists() {
                if std::fs::metadata(&language_policy).map_err(|e| e.to_string())?.len() > 32 {
                    return Err("Resource language setting too large".into());
                }
                match std::fs::read_to_string(language_policy).map_err(|e| e.to_string())?.trim() {
                    "original" => true,
                    "loose-overrides" => false,
                    _ => return Err("Unknown resource language setting".into()),
                }
            } else { true };
            self.files.as_ref().ok_or("Original source root missing")?
                .lock().map_err(|_| "Source file registry poisoned")?
                .prefer_original_language_assets(original_language);
            // Base profiles choose reviewed original archive members instead
            // of incompatible loose overrides. Each choice is explicit/local.
            for(flag,resources)in[
                ("prefer-packed-stage01.txt",&["Data/Script/Stage01.fob"][..]),
                ("prefer-packed-stage02.txt",&["Data/Script/Stage02.fob"][..]),
                ("prefer-packed-stage-select.txt",&["Data/CG/StageSelect/ST_SELECT.IMG"][..]),
                ("prefer-packed-base-stage-scripts.txt",&rbo_runtime::files::BASE_STAGE_SCRIPT_RESOURCES[..]),
            ]{
                let packed=root.join(flag);
                if packed.exists(){
                    if std::fs::metadata(&packed).map_err(|e|e.to_string())?.len()>8{return Err("Resource preference setting too large".into());}
                    if crate::boolean_setting::parse_enabled(&std::fs::read_to_string(packed).map_err(|e|e.to_string())?)? {
                        let mut files=self.files.as_ref().ok_or("Original source root missing")?.lock().map_err(|_|"Source file registry poisoned")?;
                        for resource in resources {files.prefer_packed_resource(resource)?;}
                    }
                }
            }
            let volume=root.join("audio-volume-percent.txt");
            let aspect = root.join("keep-aspect-ratio.txt");
            self.keep_aspect_ratio = if aspect.exists() {
                if std::fs::metadata(&aspect).map_err(|e| e.to_string())?.len() > 8 {
                    return Err("Aspect ratio setting too large".into());
                }
                crate::boolean_setting::parse_enabled(&std::fs::read_to_string(aspect).map_err(|e| e.to_string())?)?
            } else {
                true
            };
            self.master_volume=crate::master_volume::read_percent(&volume)?;
            self.sfx_volume=crate::master_volume::read_percent(&root.join("audio-sfx-percent.txt"))?;
            self.music_volume=crate::master_volume::read_percent(&root.join("audio-music-percent.txt"))?;
            let display = root.join("display-size.txt");
            self.display_size = if display.exists() {
                let text = std::fs::read_to_string(display).map_err(|e| e.to_string())?;
                let (w,h) = text.trim().split_once('x').ok_or("Invalid display size")?;
                let size = [w.parse::<u32>().map_err(|e|e.to_string())?, h.parse::<u32>().map_err(|e|e.to_string())?];
                if !(640..=3840).contains(&size[0]) || !(480..=2160).contains(&size[1]) { return Err("Display size outside supported range".into()); }
                Some(size)
            } else { None };
            let wide=root.join("native-widescreen.txt");let mode=root.join("window-mode.txt");
            let pause=root.join("pause-on-focus-loss.txt");
            self.pause_on_focus_loss=if pause.exists(){if std::fs::metadata(&pause).map_err(|e|e.to_string())?.len()>8{return Err("Pause setting too large".into());}crate::boolean_setting::parse_enabled(&std::fs::read_to_string(pause).map_err(|e|e.to_string())?)?}else{false};
            self.native_widescreen=if wide.exists(){if std::fs::metadata(&wide).map_err(|e|e.to_string())?.len()>8{return Err("Wide setting too large".into());}crate::boolean_setting::parse_enabled(&std::fs::read_to_string(wide).map_err(|e|e.to_string())?)?}else{false};
            self.window_mode=if mode.exists(){if std::fs::metadata(&mode).map_err(|e|e.to_string())?.len()>32{return Err("Window mode setting too large".into());}crate::display_mode::Mode::parse(&std::fs::read_to_string(mode).map_err(|e|e.to_string())?)?}else{Default::default()};
            rbo_render_vulkan::presentation::Presentation::new(self.native_widescreen,self.display_size.unwrap_or([640,480]))?;
            // Explicit experimental prepared asset; wrapper verifies source/asset SHA.
            // Reference lives only in the isolated test configuration, never in OG.
            self.bezel_asset=None;
            let bezel=root.join("bezel-asset.path");if bezel.exists(){
                if std::fs::metadata(&bezel).map_err(|e|e.to_string())?.len()>8192{return Err("Bezel reference too large".into());}
                let text=std::fs::read_to_string(bezel).map_err(|e|e.to_string())?;let mut lines=text.lines();let path=std::path::PathBuf::from(lines.next().ok_or("Bezel path missing")?).canonicalize().map_err(|e|e.to_string())?;let hash=lines.next().ok_or("Bezel hash missing")?;
                if lines.next().is_some()||hash.len()!=64||!hash.bytes().all(|b|b.is_ascii_hexdigit())||path.starts_with(source.canonicalize().map_err(|e|e.to_string())?)||!path.is_file(){return Err("Invalid independent local bezel reference".into());}self.bezel_asset=Some((path,hash.to_owned()));
            }
            self.prepared_opening = None;
            let reference = root.join("opening-asset.path");
            if reference.exists() {
                if std::fs::metadata(&reference).map_err(|e| e.to_string())?.len() > 4096 { return Err("Opening asset reference too large".into()); }
                let text = std::fs::read_to_string(reference).map_err(|e| e.to_string())?;
                let asset = std::path::PathBuf::from(text.trim()).canonicalize().map_err(|e| e.to_string())?;
                let original = source.canonicalize().map_err(|e| e.to_string())?;
                if asset.starts_with(&original) || !asset.is_file() || asset.extension().and_then(|s| s.to_str()) != Some("avi") { return Err("Prepared opening must be an independent local AVI".into()); }
                use std::io::Read;
                let mut header = [0u8; 12];
                std::fs::File::open(&asset).map_err(|e| e.to_string())?.read_exact(&mut header).map_err(|e| e.to_string())?;
                if &header[..4] != b"RIFF" || &header[8..] != b"AVI " { return Err("Invalid prepared AVI header".into()); }
                self.prepared_opening = Some(asset);
            }
            Ok(())
        }
        pub fn new(source_data: Option<&Path>) -> Result<Self> {
            Self::with_icons(source_data, vec![])
        }
        pub fn with_icons(source_data: Option<&Path>, icons: Vec<SourceIcon>) -> Result<Self> {
            let mut icon_assets = BTreeMap::new();
            for icon in icons {
                if icon_assets.insert(icon.id, icon).is_some() {
                    return Err("Ambiguous source icon group/language".into());
                }
            }

            // SAFETY: NULL requests the currently running native module, not the original EXE.
            let module = unsafe { GetModuleHandleA(ptr::null()) };
            if module.is_null() {
                return Err("GetModuleHandleA(NULL) failed".into());
            }
            let mut handles = BTreeMap::new();
            handles.insert(1, (Kind::Module, module as usize));
            Ok(Self {
                movie_root: source_data.map(|p| p.canonicalize().map_err(|e| e.to_string())).transpose()?,
                prepared_opening: None,bezel_asset:None,
                display_size: None,
                native_widescreen:false,window_mode:Default::default(),pause_on_focus_loss:false,source_clock:Default::default(),
                master_volume:100,
                sfx_volume:100,
                music_volume:100,
                keep_aspect_ratio:true,
                diagnostic_pcm: None,
                thread_audio: None,
                config: None,
                events: Default::default(),
                handles,
                next: 0x10002,
                next_icon: 0x16000000,
                files: source_data
                    .map(ReadOnlyFiles::new)
                    .transpose()?
                    .map(|files| std::sync::Arc::new(std::sync::Mutex::new(files))),
                icon_assets,
                source_icons: BTreeMap::new(),
                owned_icons: vec![],
            })
        }
        /// Pixel fingerprints for local fidelity probes (not game presentation).
        pub fn icon_fingerprint(&self, token: u32) -> Result<(u32, u32, String, String)> {
            crate::icon_diagnostics::fingerprint(self.icon_pointer(token)?)
        }
        pub(crate) fn icon_pointer(&self, token: u32) -> Result<usize> {
            if token == 0 {
                return Ok(0);
            }
            match self.handles.get(&token) {
                Some((Kind::Icon, p)) => Ok(*p),
                _ => Err("Unknown/wrong-kind HICON token".into()),
            }
        }
        pub(crate) fn icon_token(&mut self, pointer: usize) -> Result<u32> {
            if pointer == 0 {
                return Ok(0);
            }
            Ok(self.token(Kind::Icon, pointer)?.value)
        }
        fn module(&self, token: u32) -> Result<*mut std::ffi::c_void> {
            if token == 0 {
                return Ok(ptr::null_mut());
            }
            match self.handles.get(&token) {
                Some((Kind::Module, value)) => Ok(*value as *mut _),
                _ => Err(format!("Unknown module token {token:08x}")),
            }
        }
        fn token(&mut self, kind: Kind, pointer: usize) -> Result<Reply> {
            if pointer == 0 {
                // SAFETY: read this thread's native error immediately after failed Win32 call.
                return Ok(Reply::failure(0, unsafe { GetLastError() }));
            }
            if let Some((&token, _)) = self
                .handles
                .iter()
                .find(|(_, value)| **value == (kind, pointer))
            {
                return Ok(Reply::value(token));
            }
            // Keep icon/resource tokens disjoint from Session's fixed HWND,
            // borrowed-window/DC/HRGN identities. Original code may compare them.
            let token = if kind == Kind::Icon {
                let token = self.next_icon;
                self.next_icon = self
                    .next_icon
                    .checked_add(1)
                    .ok_or("Icon token table exhausted")?;
                token
            } else {
                if self.next == 0x10004 {
                    self.next = 0x17000000;
                }
                let token = self.next;
                self.next = self
                    .next
                    .checked_add(1)
                    .ok_or("Native token table exhausted")?;
                token
            };
            self.handles.insert(token, (kind, pointer));
            Ok(Reply::value(token))
        }
    }
    impl Drop for NativeHost {
        fn drop(&mut self) {
            // SAFETY: these handles were created by us; borrowed system/class
            // icons are absent. Session destroys its windows before host drop.
            for &icon in &self.owned_icons {
                unsafe {
                    DestroyIcon(icon as _);
                }
            }
        }
    }
    impl Host for NativeHost {
        fn worker_failed(&mut self,_message:&str) {
            if let Some(audio)=&self.thread_audio {
                if let Err(error)=audio.stop_failed_worker(){eprintln!("Failed audio worker cleanup: {error}");}
            }
        }
        fn invoke(&mut self, request: &Request) -> Result<Reply> {
            if let Some(audio) = &self.thread_audio {
                if let Some(reply) = audio.invoke(request) {
                    return reply;
                }
            }
            let diagnostic_handle = match request {
                Request::ReadFile { handle, .. }
                | Request::FileSize { handle, .. }
                | Request::SeekFile { handle, .. }
                | Request::CloseHandle { handle } => Some(*handle),
                _ => None,
            };
            if diagnostic_handle.is_some_and(|h| (0xf5000001..0xf6000000).contains(&h)) {
                return self
                    .diagnostic_pcm
                    .as_ref()
                    .ok_or("Diagnostic PCM namespace not installed")?
                    .lock()
                    .map_err(|_| "Poisoned diagnostic PCM registry")?
                    .invoke(request);
            }
            if let Some(config) = &self.config {
                if let Some(reply) = config
                    .lock()
                    .map_err(|_| "Poisoned local configuration")?
                    .invoke(request)?
                {
                    return Ok(reply);
                }
            }
            if let Some(reply) = crate::calendar::invoke(request) {
                return reply;
            }
            if matches!(
                request,
                Request::CreateEvent { .. }
                    | Request::SetEvent { .. }
                    | Request::WaitForSingle { .. }
                    | Request::WaitForMultiple { .. }
            ) || matches!(request,Request::CloseHandle{handle} if self.events.owns(*handle))
            {
                return self.events.invoke(request);
            }
            match request {
                Request::TickCount => Ok(Reply::value(self.source_clock.ticks(unsafe {
                    windows_sys::Win32::System::SystemInformation::GetTickCount()
                }))),
                Request::UppercaseString { address, bytes } => {
                    if bytes.contains(&0) || bytes.len() >= 4096 {
                        return Err("Invalid CharUpperA string".into());
                    }
                    let mut buffer = bytes.clone();
                    buffer.push(0);
                    // Native ANSI case mapping, including the current Windows code page.
                    let pointer = buffer.as_mut_ptr();
                    let result =
                        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::CharUpperA(pointer) };
                    if !result.is_null() && result != pointer {
                        return Err("CharUpperA returned an unexpected pointer".into());
                    }
                    Ok(Reply::with_bytes(
                        if result.is_null() { 0 } else { *address },
                        *address,
                        buffer,
                    ))
                }
                Request::GetCursorPosition { destination, point } => {
                    let mut native = windows_sys::Win32::Foundation::POINT {
                        x: point[0],
                        y: point[1],
                    };
                    // SAFETY: own aligned POINT initialized from checked guest fields.
                    let result = unsafe {
                        windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut native)
                    };
                    let mut reply = Reply::with_bytes(
                        result as u32,
                        *destination,
                        [native.x, native.y]
                            .into_iter()
                            .flat_map(i32::to_le_bytes)
                            .collect(),
                    );
                    if result == 0 {
                        reply.last_error = Some(unsafe { GetLastError() });
                    }
                    Ok(reply)
                }
                // Approved product exception: no dialog, file read or original UI callback.
                Request::FormatDemoReplay { destination, index } => rbo_runtime::services::format_demo_replay(*destination, *index),
                Request::CopyOpeningPath { bytes } => Ok(Reply::with_bytes(0x26528d0, 0x26528d0, bytes.clone())),
                Request::SkipLegacyNotice { .. } => Ok(Reply::value(1)),
                Request::FormatTitleBackground { destination, index } => {
                    rbo_runtime::services::format_title_background(*destination, *index)
                }
                Request::FormatIntroCaution { destination, index } => {
                    rbo_runtime::services::format_intro_caution(*destination, *index)
                }
                Request::FormatCharacterSkillName { destination, index } => {
                    rbo_runtime::services::format_character_skill_name(*destination,*index)
                }
                Request::FormatCharacterDataPath { destination, index } => {
                    rbo_runtime::services::format_character_data_path(*destination,*index)
                }
                Request::FormatSoundEffectPath { destination, stem } => {
                    rbo_runtime::services::format_sound_effect_path(*destination, stem)
                }
                Request::FormatTwoStrings {
                    destination,
                    first,
                    second,
                } => rbo_runtime::services::format_two_strings(*destination, first, second),
                Request::RenamePathExtension {address,path,extension} => {
                    crate::path_names::rename_extension(*address,path,extension)
                }
                Request::GetCurrentModule => {
                    let module = unsafe { GetModuleHandleA(ptr::null()) };
                    self.token(Kind::Module, module as usize)
                }
                Request::Sleep { milliseconds } => {
                    if *milliseconds > 1000 {
                        return Err("Sleep exceeds bounded startup delay".into());
                    }
                    // SAFETY: native scalar milliseconds. Sleep(0) must yield as Win32
                    // specifies; std::thread::sleep(Duration::ZERO) need not do so.
                    unsafe {
                        windows_sys::Win32::System::Threading::Sleep(*milliseconds);
                    }
                    Ok(Reply::value(0))
                }
                Request::LoadIcon { module, id } => {
                    if *module == 1 && *id != 0x7f00 {
                        if let Some(&token) = self.source_icons.get(id) {
                            return Ok(Reply::value(token));
                        }
                        let asset = self.icon_assets.get(id).ok_or_else(|| {
                            format!(
                                "Source module icon {id} requires local resource reconstruction"
                            )
                        })?;
                        // The original resource can be32x32 while Windows requests
                        // 40/48/64 pixels for desktop scaling. Let Windows resample it.
                        let (width, height) =
                            unsafe { (GetSystemMetrics(SM_CXICON), GetSystemMetrics(SM_CYICON)) };
                        let icon=scaled_source_icon(asset,width,height)?;
                        eprintln!("RBO_WINDOW icon={} source={}x{} system={}x{}",id,asset.width,asset.height,width,height);
                        self.owned_icons.push(icon);
                        let reply = self.token(Kind::Icon, icon)?;
                        self.source_icons.insert(*id, reply.value);
                        return Ok(reply);
                    }
                    let module = self.module(*module)?;
                    // SAFETY: valid borrowed module or NULL and documented MAKEINTRESOURCE id.
                    let icon = unsafe { LoadIconA(module, usize::from(*id) as *const u8) };
                    self.token(Kind::Icon, icon as usize)
                }
                Request::LoadCursor { module, id } => {
                    let module = self.module(*module)?;
                    // SAFETY: valid module/NULL and integer resource id, no guest pointer cast.
                    let cursor = unsafe { LoadCursorA(module, usize::from(*id) as *const u8) };
                    self.token(Kind::Cursor, cursor as usize)
                }
                Request::GetStockObject { index } => {
                    // SAFETY: integer enum argument; returned stock object is borrowed from Windows.
                    let object = unsafe { GetStockObject(*index) };
                    self.token(Kind::StockObject, object as usize)
                }
                Request::PerformanceFrequency { destination }
                | Request::PerformanceCounter { destination } => {
                    let mut value = 0i64;
                    // SAFETY: pointer is to a native i64 of the correct size; guest destination is data only.
                    let ok = unsafe {
                        if matches!(request, Request::PerformanceFrequency { .. }) {
                            QueryPerformanceFrequency(&mut value)
                        } else {
                            QueryPerformanceCounter(&mut value)
                        }
                    };
                    if ok == 0 {
                        return Ok(Reply::failure(0, unsafe { GetLastError() }));
                    }
                    if matches!(request,Request::PerformanceCounter{..}){value=self.source_clock.counter(value);}
                    Ok(Reply::with_bytes(
                        1,
                        *destination,
                        value.to_le_bytes().to_vec(),
                    ))
                }
                Request::TimeGetTime => {
                    // SAFETY: no pointers/arguments; exact DWORD millisecond wrap is preserved.
                    Ok(Reply::value(self.source_clock.media(unsafe { timeGetTime() })))
                }
                Request::GetLastError { value } => Ok(Reply::value(*value)),
                _ => self
                    .files
                    .as_mut()
                    .ok_or("This host has no source data root configured")?
                    .lock()
                    .map_err(|_| "Poisoned read-only file registry")?
                    .invoke(request),
            }
        }
    }
}
#[cfg(windows)]
pub use platform::NativeHost;

#[cfg(all(test, windows))]
mod resource_tests {
    use super::*;
    use rbo_runtime::{Host, Request};

    #[test]
    fn source_sound_path_formatter_matches_native_ansi_and_bounds() {
        use std::ffi::CString;
        for stem in [
            vec![],
            b"sys_decide".to_vec(),
            vec![0x82, 0xa0],
            vec![b'A'; 228],
        ] {
            let input = CString::new(stem.clone()).unwrap();
            let mut native = [0xa5u8; 260];
            let count = unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::wsprintfA(
                    native.as_mut_ptr(),
                    c".\\Data\\Sound\\SE\\GameSystem\\%s.wav".as_ptr().cast(),
                    input.as_ptr(),
                )
            };
            let own = rbo_runtime::services::format_sound_effect_path(0x1000, &stem).unwrap();
            assert_eq!(own.value, count as u32);
            assert_eq!(own.writes[0].bytes, &native[..count as usize + 1]);
        }
        assert!(rbo_runtime::services::format_sound_effect_path(0x1000, &vec![b'A'; 229]).is_err());
    }
    #[test]
    fn title_background_formatter_matches_native_for_every_source_index() {
        for index in 1..=100u32 {
            let mut native = [0xa5u8; 80];
            let count = unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::wsprintfA(
                    native.as_mut_ptr(),
                    c".\\Data\\CG\\Title\\Title_Bg\\title_bg%03d.img"
                        .as_ptr()
                        .cast(),
                    index as i32,
                )
            };
            let own = rbo_runtime::services::format_title_background(0x1000, index).unwrap();
            assert_eq!(own.value, count as u32);
            assert_eq!(own.writes[0].bytes, &native[..count as usize + 1]);
            assert!(native[count as usize + 1..].iter().all(|b| *b == 0xa5));
        }
    }
    #[test]
    fn bounded_two_string_formatter_matches_native_ansi_bytes_and_length() {
        use std::ffi::CString;
        let values = [
            vec![],
            b".\\".to_vec(),
            b"_FCommand.Txt".to_vec(),
            b"%s\\a b".to_vec(),
            vec![0x82, 0xa0, 0x83, 0x41],
            vec![b'X'; 255],
            vec![b'Y'; 512],
        ];
        for first in &values {
            for second in &values {
                if first.len() + second.len() >= 1024 {
                    continue;
                }
                let a = CString::new(first.as_slice()).unwrap();
                let b = CString::new(second.as_slice()).unwrap();
                let mut output = vec![0xa5u8; 1056];
                let count = unsafe {
                    windows_sys::Win32::UI::WindowsAndMessaging::wsprintfA(
                        output.as_mut_ptr(),
                        c"%s%s".as_ptr().cast(),
                        a.as_ptr(),
                        b.as_ptr(),
                    )
                };
                let reply =
                    rbo_runtime::services::format_two_strings(0x1234, first, second).unwrap();
                assert_eq!(reply.value, count as u32);
                assert_eq!(reply.writes[0].bytes, output[..reply.value as usize + 1]);
                assert!(output[1024..].iter().all(|&b| b == 0xa5));
            }
        }
        assert!(rbo_runtime::services::format_two_strings(0, &vec![b'X'; 1024], b"").is_err());
        assert!(rbo_runtime::services::format_two_strings(0, b"a\0b", b"").is_err());
    }
    #[test]
    fn created_icon_cache_and_owned_handle_lifetime_are_explicit() {
        use rbo_runtime::{image::digest, resources::IconResource};
        let mut group = vec![0u8; 20];
        group[2] = 1;
        group[4] = 1;
        group[6] = 32;
        group[7] = 32;
        group[10] = 1;
        group[12] = 8;
        group[14..18].copy_from_slice(&2216u32.to_le_bytes());
        group[18] = 1;
        let mut image = vec![0u8; 2216];
        image[..4].copy_from_slice(&40u32.to_le_bytes());
        image[4..8].copy_from_slice(&32u32.to_le_bytes());
        image[8..12].copy_from_slice(&64u32.to_le_bytes());
        image[12] = 1;
        image[14] = 8;
        // Own solid red palette entry; no original game image in test source.
        image[42] = 255;
        let meta = IconResource {
            id: 77,
            language: 1041,
            group_address: 0,
            group_size: 20,
            group_sha256: digest(&group),
            image_id: 1,
            image_address: 0,
            image_size: 2216,
            image_sha256: digest(&image),
        };
        let icon = meta.authenticate(&group, &image).unwrap();
        // Exercise actual native resizing without changing desktop DPI or opening UI.
        let original=icon.bytes().to_vec();
        for (width,height) in [(16,16),(32,32),(40,40),(48,48),(64,64),(128,128)]{
            let pointer=super::platform::scaled_source_icon(&icon,width,height).unwrap();
            let (w,h,_,_)=super::icon_diagnostics::fingerprint(pointer).unwrap();assert_eq!((w,h),(width as u32,height as u32));
            assert_ne!(unsafe{windows_sys::Win32::UI::WindowsAndMessaging::DestroyIcon(pointer as _)},0);
        }
        assert_eq!(icon.bytes(),original);assert!(super::platform::scaled_source_icon(&icon,0,32).is_err());assert!(super::platform::scaled_source_icon(&icon,513,32).is_err());
        let mut host = NativeHost::with_icons(None, vec![icon]).unwrap();
        let request = Request::LoadIcon { module: 1, id: 77 };
        let token = host.invoke(&request).unwrap().value;
        assert_ne!(token, 0);
        assert_ne!(token, 0x10004); // own window identity must stay distinct
        assert_eq!(host.invoke(&request).unwrap().value, token);
        let snapshot = host.icon_fingerprint(token).unwrap();
        let expected=unsafe{(windows_sys::Win32::UI::WindowsAndMessaging::GetSystemMetrics(windows_sys::Win32::UI::WindowsAndMessaging::SM_CXICON)as u32,windows_sys::Win32::UI::WindowsAndMessaging::GetSystemMetrics(windows_sys::Win32::UI::WindowsAndMessaging::SM_CYICON)as u32)};
        assert_eq!((snapshot.0, snapshot.1), expected);
        let pointer = host.icon_pointer(token).unwrap();
        assert!(host.icon_pointer(0xdeadbeef).is_err());
        drop(host);
        let mut info = windows_sys::Win32::UI::WindowsAndMessaging::ICONINFO::default();
        // No handle-producing API between drop and this stale-handle check.
        assert_eq!(
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::GetIconInfo(pointer as _, &mut info)
            },
            0
        );
    }
    #[test]
    fn source_icon_requires_reconstruction_while_system_icon_is_available() {
        let mut host = NativeHost::new(None).unwrap();
        assert_ne!(
            host.invoke(&Request::LoadIcon {
                module: 0,
                id: 32512
            })
            .unwrap()
            .value,
            0
        );
        assert_eq!(
            host.invoke(&Request::LoadIcon {
                module: 1,
                id: 32512
            })
            .unwrap()
            .value,
            0
        );
        assert!(host
            .invoke(&Request::LoadIcon { module: 1, id: 101 })
            .err()
            .unwrap()
            .contains("resource reconstruction"));
    }
}

#[cfg(not(windows))]
pub struct NativeHost;
#[cfg(not(windows))]
impl NativeHost {
    pub fn new(_: Option<&std::path::Path>) -> rbo_runtime::Result<Self> {
        Err("Windows host requested on another OS".into())
    }
}
#[cfg(not(windows))]
impl rbo_runtime::Host for NativeHost {
    fn invoke(
        &mut self,
        _: &rbo_runtime::Request,
    ) -> rbo_runtime::Result<rbo_runtime::services::Reply> {
        Err("Windows host unavailable".into())
    }
}

#[cfg(all(test, windows))]
mod thread_file_tests {
    use super::NativeHost;
    use rbo_runtime::{Host, Request};
    #[test]
    fn diagnostic_pcm_namespace_keeps_original_registry_and_worker_reads_separate() {
        let root = std::env::temp_dir().join(format!(
            "rbo-pcm-namespace-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let source = root.join("source");
        let fixture = root.join("fixture");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::create_dir(&fixture).unwrap();
        std::fs::write(source.join("silence.pcm"), b"source").unwrap();
        std::fs::write(fixture.join("silence.pcm"), b"fixture").unwrap();
        let mut host = NativeHost::new(Some(&source)).unwrap();
        let original = host
            .invoke(&Request::OpenRead {
                path: "silence.pcm".into(),
                share: 1,
                flags: 0x80,
            })
            .unwrap()
            .value;
        let own = host.open_diagnostic_pcm(&fixture).unwrap();
        assert_eq!(original, 0xf1000001);
        assert_eq!(own, 0xf5000001);
        assert!(host.open_diagnostic_pcm(&fixture).is_err());
        let mut worker = host.experimental_thread_host().unwrap();
        let own_bytes = std::thread::spawn(move || {
            worker
                .invoke(&Request::ReadFile {
                    handle: own,
                    destination: 0x100,
                    count: 7,
                    read_count: 0x200,
                })
                .unwrap()
                .writes
                .into_iter()
                .find(|w| w.address == 0x100)
                .unwrap()
                .bytes
        })
        .join()
        .unwrap();
        assert_eq!(own_bytes, b"fixture");
        let read = host
            .invoke(&Request::ReadFile {
                handle: original,
                destination: 0x100,
                count: 6,
                read_count: 0x200,
            })
            .unwrap();
        assert_eq!(
            read.writes
                .iter()
                .find(|w| w.address == 0x100)
                .unwrap()
                .bytes,
            b"source"
        );
        assert_eq!(
            host.invoke(&Request::CloseHandle { handle: own })
                .unwrap()
                .value,
            1
        );
        assert_eq!(
            host.invoke(&Request::CloseHandle { handle: original })
                .unwrap()
                .value,
            1
        );
        assert_eq!(
            std::fs::read(source.join("silence.pcm")).unwrap(),
            b"source"
        );
        drop(host);
        for dir in [&source, &fixture] {
            std::fs::remove_file(dir.join("silence.pcm")).unwrap();
            std::fs::remove_dir(dir).unwrap();
        }
        std::fs::remove_dir(root).unwrap();
    }
    #[test]
    fn thread_hosts_share_readonly_file_handle_and_cursor_lifetime() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../out/f3-init/shared-file-{unique}"));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("own.bin"), b"abcdef").unwrap();
        let mut main = NativeHost::new(Some(&root)).unwrap();
        let handle = main
            .invoke(&Request::OpenRead {
                path: "own.bin".into(),
                share: 1,
                flags: 128,
            })
            .unwrap()
            .value;
        assert_ne!(handle, u32::MAX);
        let mut worker = main.experimental_thread_host().unwrap();
        let bytes = std::thread::spawn(move || {
            worker
                .invoke(&Request::ReadFile {
                    handle,
                    destination: 0x100,
                    count: 3,
                    read_count: 0x200,
                })
                .unwrap()
                .writes[0]
                .bytes
                .clone()
        })
        .join()
        .unwrap();
        assert_eq!(bytes, b"abc");
        let reply = main
            .invoke(&Request::ReadFile {
                handle,
                destination: 0x100,
                count: 3,
                read_count: 0x200,
            })
            .unwrap();
        assert_eq!(reply.writes[0].bytes, b"def");
        assert_eq!(
            main.invoke(&Request::CloseHandle { handle }).unwrap().value,
            1
        );
        drop(main);
        assert_eq!(std::fs::read(root.join("own.bin")).unwrap(), b"abcdef");
        std::fs::remove_file(root.join("own.bin")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
