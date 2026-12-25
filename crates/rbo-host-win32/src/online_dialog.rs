//! Owned Online setup dialog. The probe worker never touches guest state or UI.
use rbo_runtime::online::{
    connection::{resolve_join_address, GameLobby, ProbeMode, TavernStartPermit},
    RollbackTiming,
};
use std::{
    cell::RefCell,
    net::{Ipv4Addr, SocketAddrV4},
    panic::{catch_unwind, AssertUnwindSafe},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread::JoinHandle,
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    UI::{Input::KeyboardAndMouse::EnableWindow, WindowsAndMessaging::*},
};

const ADDRESS: i32 = 100;
const PORT: i32 = 101;
const TIMING: i32 = 102;
const STATUS: i32 = 103;
const START: i32 = 104;
const TIMER: usize = 1;

enum Event {
    Status(String),
    WaitingForHost { players: usize, slot: usize },
    Finished(rbo_runtime::Result<(GameLobby, TavernStartPermit)>),
}

struct State {
    hosting: bool,
    fingerprint: [u8; 32],
    ready: Option<(GameLobby, TavernStartPermit)>,
    cancelled: Arc<AtomicBool>,
    start_requested: Arc<AtomicBool>,
    listening: bool,
    worker: Option<JoinHandle<()>>,
    receiver: Option<mpsc::Receiver<Event>>,
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

fn text(hwnd: HWND, control: i32, value: &str) {
    let value = wide(value);
    // SAFETY: only called on the dialog thread with the live dialog handle.
    unsafe {
        SetDlgItemTextW(hwnd, control, value.as_ptr());
    }
}

fn read(hwnd: HWND, control: i32) -> String {
    let mut buffer = [0u16; 160];
    // SAFETY: the buffer is writable for its full declared capacity.
    let count = unsafe { GetDlgItemTextW(hwnd, control, buffer.as_mut_ptr(), buffer.len() as i32) };
    String::from_utf16_lossy(&buffer[..count as usize])
        .trim()
        .to_owned()
}

impl State {
    fn start(&mut self, hwnd: HWND) {
        if self.worker.is_some() {
            if self.hosting && self.listening {
                self.start_requested.store(true, Ordering::Relaxed);
                text(hwnd, STATUS, "Finalizing lobby...");
                unsafe { EnableWindow(GetDlgItem(hwnd, START), 0); }
            }
            return;
        }
        let port = match read(hwnd, PORT).parse::<u16>() {
            Ok(port) if port != 0 => port,
            _ => { text(hwnd, STATUS, "Enter a port from 1 to 65535."); return; }
        };
        let address = read(hwnd, ADDRESS);
        let bind = if self.hosting {
            match address.parse::<Ipv4Addr>() {
                Ok(ip) => Some(SocketAddrV4::new(ip, port)),
                Err(_) => { text(hwnd, STATUS, "Enter a local bind address, or 0.0.0.0 for all interfaces."); return; }
            }
        } else { None };
        let timing = if self.hosting {
            match read(hwnd, TIMING).as_str() {
                "0" => RollbackTiming::STANDARD,
                "1" => RollbackTiming::HIGH_LATENCY,
                "2" => RollbackTiming::HEAVY_LOAD,
                _ => { text(hwnd, STATUS, "Timing must be 0, 1 or 2."); return; }
            }
        } else { RollbackTiming::STANDARD };
        let catalog = match super::callback_probe::online_character_catalog() {
            Ok(files) => files,
            Err(error) => { text(hwnd, STATUS, &error); return; }
        };
        let fingerprint = self.fingerprint;
        let product_version = match std::env::var("RBO_PRODUCT_VERSION") {
            Ok(version) => version,
            Err(_) => {
                rbo_diagnostics::line(format_args!("RBO_ONLINE lobby_error reason=product_version_unavailable"));
                text(hwnd, STATUS, "Product version unavailable. Start the game from its launcher.");
                return;
            }
        };
        let hosting = self.hosting;
        let role = if hosting { "host" } else { "guest" };
        rbo_diagnostics::line(format_args!("RBO_ONLINE lobby_attempt role={role} local_characters={} port={port}", catalog.len()));
        self.cancelled = Arc::new(AtomicBool::new(false));
        let cancelled = self.cancelled.clone();
        self.start_requested = Arc::new(AtomicBool::new(false));
        self.listening = false;
        let start_requested = self.start_requested.clone();
        let (tx, rx) = mpsc::channel();
        self.receiver = Some(rx);
        text(hwnd, STATUS, "Connecting to the game lobby...");
        unsafe {
            EnableWindow(GetDlgItem(hwnd, START), 0);
            for control in [ADDRESS, PORT, TIMING] {
                EnableWindow(GetDlgItem(hwnd, control), 0);
            }
        }
        match std::thread::Builder::new()
            .name("rbo-online-lobby".into())
            .spawn(move || {
                let result = catch_unwind(AssertUnwindSafe(|| {
                    let status = |message: String| {
                        rbo_diagnostics::line(format_args!("RBO_ONLINE lobby_status role={role} {message}"));
                        let _ = tx.send(Event::Status(message));
                    };
                    let mut lobby = if let Some(bind) = bind {
                        GameLobby::connect_open_host_versioned(bind, timing, fingerprint, &product_version, &cancelled, &start_requested, status)?
                    } else {
                        let host = resolve_join_address(&address, port)?;
                        GameLobby::connect_versioned(ProbeMode::Join { host }, fingerprint, &product_version, &cancelled, status)?
                    };
                    // First agree the source transition contract. The actual
                    // execution checkpoint is compared again before simulation.
                    let permit = lobby.ready_for_tavern(fingerprint, &cancelled)?;
                    lobby.prepare_character_catalogs(catalog, &cancelled)?;
                    if !hosting {
                        let _ = tx.send(Event::WaitingForHost {
                            players: lobby.roster().player_count(),
                            slot: lobby.roster().local_slot() + 1,
                        });
                        lobby.wait_for_host_start(&cancelled)?;
                    }
                    Ok((lobby, permit))
                }))
                .unwrap_or_else(|_| Err("The connection worker stopped unexpectedly".into()));
                if let Err(error) = &result {
                    rbo_diagnostics::line(format_args!("RBO_ONLINE lobby_error role={role} error={error}"));
                }
                let _ = tx.send(Event::Finished(result));
            }) {
            Ok(worker) => self.worker = Some(worker),
            Err(error) => {
                self.receiver = None;
                text(
                    hwnd,
                    STATUS,
                    &format!("Cannot start connection worker: {error}"),
                );
                unsafe {
                    EnableWindow(GetDlgItem(hwnd, START), 1);
                    for control in [ADDRESS, PORT, TIMING] {
                        EnableWindow(GetDlgItem(hwnd, control), 1);
                    }
                }
            }
        }
    }

    fn poll(&mut self, hwnd: HWND) {
        let Some(receiver) = &self.receiver else {
            return;
        };
        let mut finished = false;
        while let Ok(event) = receiver.try_recv() {
            match event {
                Event::Status(message) => {
                    if self.hosting && message.starts_with("Version mismatch:") {
                        self.listening = false;
                        self.start_requested.store(false, Ordering::Relaxed);
                        unsafe { EnableWindow(GetDlgItem(hwnd, START), 0); }
                    } else if self.hosting && message.starts_with("Lobby open (") {
                        self.listening = true;
                        if !self.start_requested.load(Ordering::Relaxed) {
                            text(hwnd, START, "Start Game");
                            unsafe { EnableWindow(GetDlgItem(hwnd, START), 1); }
                        } else { continue; }
                    }
                    text(hwnd, STATUS, &message);
                }
                Event::WaitingForHost { players, slot } => {
                    text(hwnd, STATUS, &format!("{players} players connected. You control player {slot}. Waiting for the host to start."));
                    unsafe { ShowWindow(GetDlgItem(hwnd, START), SW_HIDE); }
                }
                Event::Finished(result) => {
                    let message = match result {
                        Ok((lobby, permit)) => {
                            let players = lobby.roster().player_count();
                            let slot = lobby.roster().local_slot() + 1;
                            self.ready = Some((lobby, permit));
                            format!("Starting session with {players} player(s), local slot {slot}...")
                        }
                        Err(error) => format!("Connection failed: {error}"),
                    };
                    text(hwnd, STATUS, &message);
                    finished = true;
                }
            }
        }
        if finished {
            self.receiver = None;
            if let Some(worker) = self.worker.take() {
                let _ = worker.join();
            }
            if self.ready.is_some() {
                unsafe { KillTimer(hwnd, TIMER); EndDialog(hwnd, 1); }
                return;
            }
            self.listening = false;
            text(hwnd, START, if self.hosting { "Host Game" } else { "Join Game" });
            unsafe {
                ShowWindow(GetDlgItem(hwnd, START), SW_SHOW);
                EnableWindow(GetDlgItem(hwnd, START), 1);
                if self.ready.is_none() {
                    for control in [ADDRESS, PORT, TIMING] {
                        EnableWindow(GetDlgItem(hwnd, control), 1);
                    }
                }
            }
        }
    }
}

unsafe extern "system" fn dialog_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> isize {
    // The stack-owned State outlives DialogBoxIndirectParamW and is accessed
    // only by this dialog's original UI thread.
    if message == WM_INITDIALOG {
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, lparam);
        }
        text(hwnd, PORT, "27888");
        let state = unsafe { &*(lparam as *const RefCell<State>) }.borrow();
        text(hwnd, ADDRESS, if state.hosting { "0.0.0.0" } else { "127.0.0.1" });
        if state.hosting {
            text(hwnd, TIMING, "0");
        }
        if unsafe { SetTimer(hwnd, TIMER, 100, None) } == 0 {
            text(hwnd, STATUS, "Cannot initialize the connection dialog timer.");
            unsafe { EnableWindow(GetDlgItem(hwnd, START), 0); }
        }
        return 1;
    }
    if !matches!(message, WM_COMMAND | WM_TIMER | WM_CLOSE) {
        return 0;
    }
    let pointer = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const RefCell<State>;
    let Some(state) = (unsafe { pointer.as_ref() }) else {
        return 0;
    };
    // Synchronous window messages may re-enter this procedure. The dialog
    // is single-threaded, but its state cannot be mutably borrowed twice.
    let Ok(mut state) = state.try_borrow_mut() else {
        return 0;
    };
    match message {
        WM_COMMAND if wparam as u16 as i32 == START => {
            state.start(hwnd);
            1
        }
        WM_TIMER if wparam == TIMER => {
            state.poll(hwnd);
            1
        }
        WM_CLOSE | WM_COMMAND if message == WM_CLOSE || wparam as u16 as i32 == IDCANCEL => {
            state.cancelled.store(true, Ordering::Relaxed);
            unsafe {
                KillTimer(hwnd, TIMER);
                EndDialog(hwnd, 0);
            }
            1
        }
        _ => 0,
    }
}

// Standard (non-extended) Win32 dialog template. The template and each item
// are DWORD aligned. Strings are ordinary UTF-16, with no game assets.
struct Template {
    words: Vec<u16>,
    count: u16,
}

impl Template {
    fn word(&mut self, value: u16) {
        self.words.push(value);
    }
    fn dword(&mut self, value: u32) {
        self.word(value as u16);
        self.word((value >> 16) as u16);
    }
    fn string(&mut self, value: &str) {
        self.words.extend(wide(value));
    }
    fn item(&mut self, class: u16, id: i32, bounds: [u16; 4], style: u32, label: &str) {
        if self.words.len() % 2 != 0 {
            self.word(0);
        }
        self.dword(WS_CHILD | WS_VISIBLE | style);
        self.dword(0);
        self.words.extend(bounds);
        self.word(id as u16);
        self.word(0xffff);
        self.word(class);
        self.string(label);
        self.word(0);
        self.count += 1;
    }
}

fn template(hosting: bool) -> Vec<u32> {
    let mut dialog = Template {
        words: Vec::new(),
        count: 0,
    };
    dialog.dword(WS_POPUP | WS_CAPTION | WS_SYSMENU | DS_MODALFRAME as u32 | DS_SETFONT as u32);
    dialog.dword(0);
    dialog.word(0); // item count patched below
    dialog.words.extend([0, 0, 290, 180]);
    dialog.word(0); // no menu
    dialog.word(0); // default dialog class
    dialog.string(if hosting {
        "RBO-Rebuilt | Host Game"
    } else {
        "RBO-Rebuilt | Join Game"
    });
    dialog.word(9);
    dialog.string("Segoe UI");
    dialog.item(
        0x82,
        -1,
        [8, 8, 212, 10],
        0,
        if hosting {
            "Bind address (0.0.0.0 = all interfaces)"
        } else {
            "Host IP or DNS name"
        },
    );
    dialog.item(
        0x81,
        ADDRESS,
        [8, 20, 212, 14],
        WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL as u32,
        "",
    );
    dialog.item(0x82, -1, [230, 8, 52, 10], 0, "Port");
    dialog.item(0x81, PORT, [230, 20, 52, 14], WS_BORDER | WS_TABSTOP | ES_NUMBER as u32, "");
    if hosting {
        dialog.item(
            0x82,
            -1,
            [8, 58, 218, 10],
            0,
            "Timing: 0 Standard, 1 High latency, 2 Heavy load",
        );
        dialog.item(
            0x81,
            TIMING,
            [240, 56, 42, 14],
            WS_BORDER | WS_TABSTOP | ES_NUMBER as u32,
            "",
        );
    }
    dialog.item(
        0x82,
        STATUS,
        [8, 94, 274, 52],
        0,
        "Choose or create a character in your own 15 slots. Other players use temporary session slots.",
    );
    dialog.item(
        0x80,
        START,
        [8, 155, 90, 17],
        WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
        if hosting { "Host Game" } else { "Join Game" },
    );
    dialog.item(
        0x80,
        IDCANCEL,
        [192, 155, 90, 17],
        WS_TABSTOP | BS_PUSHBUTTON as u32,
        "Back / Cancel",
    );
    dialog.words[4] = dialog.count;
    if dialog.words.len() % 2 != 0 {
        dialog.word(0);
    }
    dialog
        .words
        .chunks_exact(2)
        .map(|words| u32::from(words[0]) | (u32::from(words[1]) << 16))
        .collect()
}

pub(crate) fn show(parent: HWND, hosting: bool, fingerprint: [u8; 32]) -> Option<(GameLobby, TavernStartPermit)> {
    let template = template(hosting);
    let state = RefCell::new(State {
        hosting,
        fingerprint,
        ready: None,
        cancelled: Arc::new(AtomicBool::new(false)),
        start_requested: Arc::new(AtomicBool::new(false)),
        listening: false,
        worker: None,
        receiver: None,
    });
    // SAFETY: the aligned template and state remain alive for the entire
    // modal call. The dialog message procedure is on the caller's thread.
    let result = unsafe {
        DialogBoxIndirectParamW(
            GetModuleHandleW(std::ptr::null()),
            template.as_ptr().cast(),
            parent,
            Some(dialog_proc),
            (&state as *const RefCell<State>) as LPARAM,
        )
    };
    let mut state = state.into_inner();
    state.cancelled.store(true, Ordering::Relaxed);
    if let Some(worker) = state.worker.take() {
        let _ = worker.join();
    }
    if result == 1 {
        return state.ready.take();
    }
    if result == -1 {
        let message = wide("Unable to open the Online connection dialog.");
        let title = wide("RBO-Rebuilt");
        unsafe {
            MessageBoxW(
                parent,
                message.as_ptr(),
                title.as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }
    None
}
