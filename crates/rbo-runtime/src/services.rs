//! Group: typed service boundary. Neither a host pointer nor a guest code byte is executed.
use crate::{Machine, Result};
use serde::Serialize;
static SCRIPT_LOOKUP_WARNINGS:std::sync::atomic::AtomicUsize=std::sync::atomic::AtomicUsize::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct GuestMessage {
    pub window: u32,
    pub message: u32,
    pub wparam: u32,
    pub lparam: u32,
    pub time: u32,
    pub x: i32,
    pub y: i32,
}
impl GuestMessage {
    pub fn bytes(&self) -> Vec<u8> {
        [
            self.window,
            self.message,
            self.wparam,
            self.lparam,
            self.time,
            self.x as u32,
            self.y as u32,
        ]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect()
    }
    fn read(machine: &Machine, address: u32) -> Result<Self> {
        machine.memory.read(address, 28)?;
        let field = |offset| machine.memory.read32(address + offset);
        Ok(Self {
            window: field(0)?,
            message: field(4)?,
            wparam: field(8)?,
            lparam: field(12)?,
            time: field(16)?,
            x: field(20)? as i32,
            y: field(24)? as i32,
        })
    }
}

/// x86 WNDCLASS fields are copied individually; this is never cast to a host struct.
#[derive(Debug, Clone, Serialize)]
pub struct WindowClass {
    pub style: u32,
    pub procedure: u32,
    pub class_extra: i32,
    pub window_extra: i32,
    pub module: u32,
    pub icon: u32,
    pub cursor: u32,
    pub brush: u32,
    pub name: Vec<u8>,
}
#[derive(Debug, Clone, Serialize)]
pub struct CreateWindow {
    pub extended_style: u32,
    pub class: Vec<u8>,
    pub title: Vec<u8>,
    pub style: u32,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub parent: u32,
    pub menu: u32,
    pub module: u32,
    pub parameter: u32,
}

/// Logical x86 DIOBJECTDATAFORMAT; addresses are resolved before the host call.
#[derive(Debug, Clone, Serialize)]
pub struct InputObjectFormat {
    pub guid: Option<[u8; 16]>,
    pub offset: u32,
    pub kind: u32,
    pub flags: u32,
}

// Local only. Do not print pixel payloads on errors or serialize them.
#[derive(Clone)]
pub struct TextureSnapshot(Box<[u8]>);

impl std::fmt::Debug for TextureSnapshot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("TextureSnapshot").field(&self.0.len()).finish()
    }
}

impl TextureSnapshot {
    pub fn matches(&self, pixels: &[u8]) -> bool {
        self.0.as_ref() == pixels
    }
}

/// Owned local media bytes carried only by confirmed rollback commands.
#[derive(Clone)]
pub struct MediaPayload(pub std::sync::Arc<[u8]>);
impl std::fmt::Debug for MediaPayload {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("MediaPayload").field(&self.0.len()).finish()
    }
}

#[derive(Debug, Clone, Serialize)]
pub enum Request {
    OnlineProbe { hosting: bool },
    #[serde(skip)]
    OnlineTextureUpload { object: u32, pixels: MediaPayload },
    #[serde(skip)]
    OnlineTextureCreate { parent: u32, object: u32, descriptor: Vec<u8> },
    #[serde(skip)]
    OnlineTextureRelease { object: u32 },
    #[serde(skip)]
    OnlineSurfaceCreate { parent: u32, object: u32, descriptor: Vec<u8> },
    #[serde(skip)]
    OnlineSurfaceRelease { object: u32 },
    #[serde(skip)]
    OnlineSoundCreate { parent: u32, object: u32, flags:u32, pcm:crate::audio::PcmBuffer },
    #[serde(skip)]
    OnlineSoundRelease { object:u32 },
    #[serde(skip)]
    OnlineSoundDuplicate {parent:u32,source:u32,object:u32},
    #[serde(skip)]
    OnlineNotifyCreate { object:u32, sound:u32 },
    #[serde(skip)]
    OnlineNotifyRelease { object:u32 },
    #[serde(skip)]
    OnlineAudioWrite { object: u32, offset: u32, bytes: MediaPayload },
    CreatePrimarySoundBuffer {
        object: u32,
        destination: u32,
    },
    CreateSecondarySoundBuffer {
        object: u32,
        destination: u32,
        flags: u32,
        pcm: crate::audio::PcmBuffer,
    },
    SetSoundPosition {
        object: u32,
        offset: u32,
    },
    SetSoundVolume {
        object: u32,
        volume: i32,
    },
    PlaySoundBuffer {
        object: u32,
    },
    PlaySoundBufferOnce { object: u32 },
    LockSoundBuffer {
        object: u32,
        offset: u32,
        bytes: u32,
        outputs: [u32; 4],
        flags: u32,
    },
    UnlockSoundBuffer {
        object: u32,
        first: u32,
        second: u32,
        first_bytes: Vec<u8>,
        second_bytes: Vec<u8>,
    },
    QuerySoundNotify {
        object: u32,
        destination: u32,
    },
    SoundNotifyRelease {
        object: u32,
    },
    SetSoundNotifications {
        object: u32,
        positions: Vec<[u32; 2]>,
    },
    StopSoundBuffer {
        object: u32,
    },
    SoundBufferStatus {
        object: u32,
        destination: u32,
    },
    SoundBufferRelease {
        object: u32,
    },
    DirectSoundCreate8 {
        destination: u32,
    },
    DirectSoundRelease {
        object: u32,
    },
    DuplicateSoundBuffer {
        object: u32,
        source: u32,
        destination: u32,
    },
    SetSoundCooperativeLevel {
        object: u32,
        window: u32,
        level: u32,
    },
    TickCount,
    OpenKeyConfigWrite,
    OpenCharacterWrite {slot:u8},
    SetCharacterAttributes {slot:u8,attributes:u32},
    DeleteCharacter {slot:u8},
    OpenReplayWrite {name:String},
    OpenAreaRecordWrite,
    OpenGalleryWrite {name:String},
    OpenLocalRanking {
        truncate: bool,
    },
    WriteFile {
        handle: u32,
        #[serde(serialize_with = "serialize_write_bytes")]
        bytes: Vec<u8>,
        written: u32,
    },
    ExitThread {
        code: u32,
    },
    CreateEvent {
        manual_reset: bool,
        initial_state: bool,
        name: Option<Vec<u8>>,
    },
    SetEvent {
        handle: u32,
    },
    WaitForSingle {
        handle: u32,
        milliseconds: u32,
    },
    WaitForMultiple {
        handles: Vec<u32>,
        wait_all: bool,
        milliseconds: u32,
    },
    UppercaseString {
        address: u32,
        bytes: Vec<u8>,
    },
    ReleaseAllocation {
        pointer: u32,
    },
    ImmGetContext {
        window: u32,
    },
    ImmSetOpenStatus {
        context: u32,
        open: bool,
    },
    ImmAssociateContext {
        window: u32,
        context: u32,
    },
    ImmGetDefaultIMEWnd {
        window: u32,
    },
    ImmReleaseContext {
        window: u32,
        context: u32,
    },
    DestroyWindow {
        window: u32,
    },
    GetWindowIcon {
        window: u32,
        kind: u32,
        dpi: u32,
    },
    SetWindowIcon {
        window: u32,
        kind: u32,
        icon: u32,
    },
    FormatSoundEffectPath {
        destination: u32,
        stem: Vec<u8>,
    },
    FormatTwoStrings {
        destination: u32,
        first: Vec<u8>,
        second: Vec<u8>,
    },
    RenamePathExtension {
        address: u32,
        path: Vec<u8>,
        extension: Vec<u8>,
    },
    SkipLegacyNotice {
        window: u32,
        module: u32,
    },
    FormatTitleBackground {
        destination: u32,
        index: u32,
    },
    FormatDemoReplay { destination: u32, index: u32 },
    FormatIntroCaution {
        destination: u32,
        index: u32,
    },
    FormatCharacterSkillName { destination: u32, index: u32 },
    FormatCharacterDataPath { destination: u32, index: u32 },
    DirectDrawCreate7 {
        destination: u32,
    },
    DirectDrawGetDisplayMode {
        object: u32,
        destination: u32,
    },
    DirectDrawGetDeviceIdentifier {
        object: u32,
        destination: u32,
        flags: u32,
    },
    DirectDrawEnumDisplayModes {
        object: u32,
        callback: u32,
        context: u32,
    },
    DirectDrawSetCooperativeLevel {
        object: u32,
        window: u32,
        flags: u32,
    },
    QueryDirect3D7 {
        object: u32,
        destination: u32,
    },
    Direct3DRelease {
        object: u32,
    },
    CreateDirect3DDevice {
        object: u32,
        guid: [u8; 16],
        surface: u32,
        destination: u32,
    },
    Direct3DDeviceRelease {
        object: u32,
    },
    Direct3DEnumTextureFormats {
        object: u32,
        callback: u32,
        context: u32,
    },
    Direct3DDeviceGetCaps {
        object: u32,
        destination: u32,
    },
    Direct3DSetTransform {
        object: u32,
        state: u32,
        matrix: [u32; 16],
    },
    Direct3DSetViewport {
        object: u32,
        viewport: [u32; 6],
    },
    Direct3DDisableStencil {
        object: u32,
    },
    CreateAotThread {
        entry: u32,
        parameter: u32,
        id_address: u32,
    },
    Direct3DRenderState {
        object: u32,
        state: u32,
        value: u32,
    },
    Direct3DTextureState {
        object: u32,
        stage: u32,
        state: u32,
        value: u32,
    },
    Direct3DScene {
        object: u32,
        begin: bool,
    },
    Direct3DClear {
        object: u32,
        flags: u32,
        color: u32,
        stencil: u32,
    },
    Direct3DBindTexture {
        object: u32,
        texture: u32,
    },
    Direct3DIndexedQuad {
        object: u32,
        vertices: Vec<u8>,
    },
    Direct3DIndexedTriangle {object:u32,vertices:Vec<u8>},
    Direct3DBindRenderTarget {
        object: u32,
        surface: u32,
    },
    Direct3DClearTexture {
        object: u32,
    },
    CreateDrawSurface {
        object: u32,
        descriptor: Vec<u8>,
        destination: u32,
    },
    DrawSurfaceLock {
        object: u32,
        destination: u32,
        flags: u32,
    },
    DrawSurfaceUnlock {
        object: u32,
        sha256: String,
    },
    #[serde(skip)]
    DrawSurfaceUnlockLocal {
        object: u32,
        snapshot: TextureSnapshot,
    },
    DrawSurfaceRelease {
        object: u32,
    },
    DrawSurfaceGetDesc {
        object: u32,
        destination: u32,
    },
    DrawSurfaceSetColorKey {
        object: u32,
        flags: u32,
        key: [u32; 2],
    },
    DrawSurfaceClearBlack {
        object: u32,
    },
    /// Reviewed full/subrectangle copy; no scaling or color keys.
    DrawSurfaceCopy {
        object:u32, source:u32, destination:[u32;2], source_rect:[i32;4],
    },
    DrawSurfacePresent {
        object: u32,
        source: u32,
        destination_rect: [i32; 4],
        source_rect: [i32; 4],
    },
    CreateDrawClipper {
        object: u32,
        destination: u32,
    },
    DrawClipperRelease {
        object: u32,
    },
    DrawClipperSetWindow {
        object: u32,
        window: u32,
    },
    DrawSurfaceSetClipper {
        object: u32,
        clipper: u32,
    },
    DrawSurfaceAttach {
        object: u32,
        attachment: u32,
    },
    Direct3DEnumDevices {
        object: u32,
        callback: u32,
        context: u32,
    },
    Direct3DEnumDepthFormats {
        object: u32,
        guid: [u8; 16],
        callback: u32,
        context: u32,
    },
    DirectDrawRelease {
        object: u32,
    },
    GetCurrentModule,
    DirectInputCreate8 {
        module: u32,
        destination: u32,
    },
    DirectInputRelease {
        object: u32,
    },
    GetInputDeviceStatus {
        object: u32,
        guid: [u8; 16],
    },
    EnumInputObjects {
        object: u32,
        callback: u32,
        context: u32,
        flags: u32,
    },
    SetInputAxisRange {
        object: u32,
        object_id: u32,
        minimum: i32,
        maximum: i32,
    },
    EnumInputDevices {
        object: u32,
        device_class: u32,
        callback: u32,
        context: u32,
        flags: u32,
    },
    DirectInputCreateDevice8 {
        object: u32,
        guid: [u8; 16],
        destination: u32,
    },
    DirectInputDeviceRelease {
        object: u32,
    },
    SetInputDataFormat {
        object: u32,
        flags: u32,
        data_size: u32,
        objects: Vec<InputObjectFormat>,
    },
    SetInputCooperativeLevel {
        object: u32,
        window: u32,
        flags: u32,
    },
    SetInputBufferSize {
        object: u32,
        count: u32,
    },
    GetInputJoystickId {
        object: u32,
        destination: u32,
        initial: Vec<u8>,
    },
    AcquireInputDevice {
        object: u32,
    },
    UnacquireInputDevice {
        object: u32,
    },
    PollInputDevice {
        object: u32,
    },
    GetInputDeviceState {
        object: u32,
        destination: u32,
        initial: Vec<u8>,
    },
    GetCursorPosition {
        destination: u32,
        point: [i32; 2],
    },
    ScreenPointToClient {
        window: u32,
        destination: u32,
        point: [i32; 2],
    },
    ClientPointToScreen {
        window: u32,
        destination: u32,
        point: [i32; 2],
    },
    // Own movie platform boundary; scene selection and skip logic remain AOT.
    StartOpening { window: u32, path: String },
    PollOpening,
    StopOpening,
    CopyOpeningPath { bytes: Vec<u8> },
    CoInitialize,
    CoUninitialize,
    PeekMessage {
        destination: u32,
        window: u32,
        min: u32,
        max: u32,
        remove: u32,
    },
    TranslateMessage {
        address: u32,
        message: GuestMessage,
    },
    DispatchMessage {
        address: u32,
        message: GuestMessage,
    },
    GetActiveWindow,
    ForegroundOwnWindow { window: u32 },
    Sleep {
        milliseconds: u32,
    },
    LocalTime {
        destination: u32,
    },
    SystemTime {
        destination: u32,
    },
    TimeZoneInformation {
        destination: u32,
    },
    EnvironmentLookup {
        key: String,
    },
    WideCharToMultiByte {
        codepage: u32,
        flags: u32,
        input: Vec<u16>,
        destination: u32,
        capacity: u32,
        used_default: u32,
    },
    ShowWindow {
        window: u32,
        command: i32,
    },
    UpdateWindow {
        window: u32,
    },
    SetFocus {
        window: u32,
    },
    LoadIcon {
        module: u32,
        id: u16,
    },
    LoadCursor {
        module: u32,
        id: u16,
    },
    GetStockObject {
        index: i32,
    },
    PerformanceFrequency {
        destination: u32,
    },
    PerformanceCounter {
        destination: u32,
    },
    TimeGetTime,
    RegisterClass {
        class: WindowClass,
    },
    CreateWindow {
        window: CreateWindow,
    },
    DefWindowProc {
        window: u32,
        message: u32,
        wparam: u32,
        lparam: u32,
    },
    ShowCursor {
        show: bool,
    },
    SetRectangle {
        destination: u32,
        coordinates: [i32; 4],
    },
    AdjustRectangle {
        destination: u32,
        coordinates: [i32; 4],
        style: u32,
        menu: bool,
    },
    GetDesktopWindow,
    GetWindowRectangle {
        window: u32,
        destination: u32,
    },
    GetClientRectangle {
        window: u32,
        destination: u32,
    },
    SetWindowStyle {
        window: u32,
        style: u32,
    },
    PositionOwnWindow {
        window: u32,
        x: i32,
        y: i32,
        flags: u32,
    },
    MoveOwnWindow {
        window: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        repaint: bool,
    },
    GetScreenMetric {
        index: i32,
    },
    PostQuitMessage {
        code: i32,
    },
    OpenRead {
        path: String,
        share: u32,
        flags: u32,
    },
    ReadFile {
        handle: u32,
        destination: u32,
        count: u32,
        read_count: u32,
    },
    FileSize {
        handle: u32,
        high: u32,
    },
    SeekFile {
        handle: u32,
        distance: i64,
        high: u32,
        method: u32,
    },
    GetAotThreadExitCode {
        handle: u32,
        destination: u32,
    },
    CloseHandle {
        handle: u32,
    },
    GetLastError {
        value: u32,
    },
    GlobalAlloc {
        flags: u32,
        size: u32,
    },
}

// Keep large generated-state traces bounded. The actual request still owns all bytes;
// only its diagnostic serialization uses a length/hash summary.
fn serialize_write_bytes<S: serde::Serializer>(
    bytes: &[u8],
    serializer: S,
) -> std::result::Result<S::Ok, S::Error> {
    if bytes.len() <= 4096 {
        return serde::Serialize::serialize(bytes, serializer);
    }
    use serde::ser::SerializeStruct;
    let mut state = serializer.serialize_struct("WritePayload", 2)?;
    state.serialize_field("length", &bytes.len())?;
    state.serialize_field("sha256", &crate::image::digest(bytes))?;
    state.end()
}

pub struct Write {
    pub address: u32,
    pub bytes: Vec<u8>,
}
pub struct Reply {
    pub value: u32,
    pub writes: Vec<Write>,
    pub last_error: Option<u32>,
}
impl Reply {
    pub fn value(value: u32) -> Self {
        Self {
            value,
            writes: vec![],
            last_error: None,
        }
    }
    pub fn failure(value: u32, error: u32) -> Self {
        Self {
            value,
            writes: vec![],
            last_error: Some(error),
        }
    }
    pub fn with_bytes(value: u32, address: u32, bytes: Vec<u8>) -> Self {
        Self {
            value,
            writes: vec![Write { address, bytes }],
            last_error: None,
        }
    }
}
pub trait Host {
    fn invoke(&mut self, request: &Request) -> Result<Reply>;
    /// Host cleanup on failed worker execution; never called on successful paths.
    fn worker_failed(&mut self, _message:&str) {}
}

/// Stable return values only for independent differential tests, never a gameplay backend.
/// Exact observed %s%s/cdecl subset; raw ANSI bytes, no inferred conversions.
pub fn format_demo_replay(destination: u32, index: u32) -> Result<Reply> {
    if index > 6 { return Err("Demo replay index outside reviewed source search0..6".into()); }
    let text = format!(".\\Data\\SaveData\\DemoReplay{index:02}.rep");
    let length = text.len() as u32;
    Ok(Reply::with_bytes(length, destination, text.bytes().chain(Some(0)).collect()))
}

pub fn format_two_strings(destination: u32, first: &[u8], second: &[u8]) -> Result<Reply> {
    let length = first
        .len()
        .checked_add(second.len())
        .ok_or("Format length overflow")?;
    if length >= 1024 || first.contains(&0) || second.contains(&0) {
        return Err("Two-string format outside verified bounded contract".into());
    }
    let mut bytes = Vec::with_capacity(length + 1);
    bytes.extend_from_slice(first);
    bytes.extend_from_slice(second);
    bytes.push(0);
    Ok(Reply::with_bytes(length as u32, destination, bytes))
}

/// Deterministic ASCII subset of SHLWAPI PathRenameExtensionA. The original
/// API changes the string in place, with a MAX_PATH limit, and does not
/// rename any file. On ASCII the last backslash or space resets the dot
/// search; forward slash is not an extension delimiter in the native API.
pub fn rename_ascii_path_extension(address: u32, path: &[u8], extension: &[u8]) -> Result<Reply> {
    const MAX_PATH: usize = 260;
    if path.len() >= MAX_PATH || extension.len() >= MAX_PATH
        || path.contains(&0) || extension.contains(&0)
        || !path.is_ascii() || !extension.is_ascii()
    {
        return Err("PathRenameExtensionA outside deterministic ASCII MAX_PATH contract".into());
    }
    let mut end = path.len();
    for (index, &byte) in path.iter().enumerate() {
        match byte {
            b'.' => end = index,
            b'\\' | b' ' => end = path.len(),
            _ => {}
        }
    }
    if end + extension.len() >= MAX_PATH {
        return Ok(Reply::value(0));
    }
    let mut bytes = Vec::with_capacity(end + extension.len() + 1);
    bytes.extend_from_slice(&path[..end]);
    bytes.extend_from_slice(extension);
    bytes.push(0);
    Ok(Reply::with_bytes(1, address, bytes))
}

/// Source4356A0 exact wsprintf %s resource path, bytes preserved as ANSI.
pub fn format_sound_effect_path(destination: u32, stem: &[u8]) -> Result<Reply> {
    let mut bytes = b".\\Data\\Sound\\SE\\GameSystem\\".to_vec();
    bytes.extend_from_slice(stem);
    bytes.extend_from_slice(b".wav");
    if bytes.len() + 1 > 260 || stem.contains(&0) {
        return Err("Sound effect path exceeds source260-byte buffer".into());
    }
    let length = bytes.len();
    bytes.push(0);
    Ok(Reply::with_bytes(length as u32, destination, bytes))
}

/// Single observed CRT sprintf contract, not a general varargs formatter.
pub fn format_title_background(destination: u32, index: u32) -> Result<Reply> {
    if !(1..=100).contains(&index) {
        return Err("Title background index outside source enumeration".into());
    }
    let mut bytes = format!(".\\Data\\CG\\Title\\Title_Bg\\title_bg{index:03}.img").into_bytes();
    let length = bytes.len() as u32;
    bytes.push(0);
    Ok(Reply::with_bytes(length, destination, bytes))
}

/// Observed intro caution enumeration; deliberately not a general sprintf.
pub fn format_intro_caution(destination: u32, index: u32) -> Result<Reply> {
    if !(1..=2).contains(&index) {
        return Err("Intro caution index outside observed enumeration".into());
    }
    let mut bytes = format!(".\\Data\\CG\\Title\\Boot\\caution{index:02}.Img").into_bytes();
    let length = bytes.len() as u32;
    bytes.push(0);
    Ok(Reply::with_bytes(length, destination, bytes))
}

/// Source404844..404889 enumerates exactly three character-selection skill sheets.
pub fn format_character_skill_name(destination: u32, index: u32) -> Result<Reply> {
    if !(1..=3).contains(&index) {return Err("Skill sheet index outside source enumeration".into());}
    let mut bytes=format!(".\\Data\\CG\\CharaSel\\skill_name{index:02}.img").into_bytes();
    let length=bytes.len() as u32;bytes.push(0);Ok(Reply::with_bytes(length,destination,bytes))
}
/// Source44EC10/44EC40 enumerate fifteen save slots; no permission to write them.
pub fn format_character_data_path(destination: u32, index: u32) -> Result<Reply> {
    if !(1..=15).contains(&index) {return Err("Character save slot outside source enumeration".into());}
    let mut bytes=format!(".\\Data\\SaveData\\chr_data{index:02}.sav").into_bytes();
    let length=bytes.len() as u32;bytes.push(0);Ok(Reply::with_bytes(length,destination,bytes))
}

#[derive(Default)]
pub struct DeterministicHost;
impl Host for DeterministicHost {
    fn invoke(&mut self, request: &Request) -> Result<Reply> {
        match request {
            Request::LoadIcon {
                module: 1,
                id: 0x7f00,
            } => Ok(Reply::value(0)),
            Request::LoadCursor {
                module: 0,
                id: 0x7f00,
            } => Ok(Reply::value(0x10002)),
            Request::GetStockObject { index: 4 } => Ok(Reply::value(0x10003)),
            Request::GetLastError { value } => Ok(Reply::value(*value)),
            _ => Err(format!(
                "Unproven deterministic service request: {request:?}"
            )),
        }
    }
}

pub fn import_request(
    machine: &Machine,
    library: &str,
    name: Option<&str>,
) -> Result<(Request, u32)> {
    let arg = |i: u32| {
        machine
            .memory
            .read32(machine.regs[4].wrapping_add(4 + i * 4))
    };
    let resource = |v: u32| {
        u16::try_from(v).map_err(|_| "Resource name pointer not supported in this cut".to_string())
    };
    // Most graphics services already carry the canonical RBOCOM name.
    let uppercase;
    let canonical = if library.bytes().any(|c| c.is_ascii_lowercase()) {
        uppercase = library.to_ascii_uppercase();
        uppercase.as_str()
    } else {
        library
    };
    match (canonical, name) {
        ("SHLWAPI.DLL", Some("PathRenameExtensionA")) => {
            // Source46C820 wraps this stdcall API. It edits a MAX_PATH string,
            // never renames a file. Native ANSI/DBCS rules operate on owned bytes.
            let address=arg(0)?;
            let path=machine.memory.c_string(address,260)?;
            let extension_address=arg(1)?;
            let extension=machine.memory.c_string(extension_address,260)?;
            machine.memory.validate_write(address,260)?;
            if u64::from(address)<u64::from(extension_address)+extension.len() as u64+1
                && u64::from(extension_address)<u64::from(address)+260 {
                return Err("Overlapping path/extension outside verified contract".into());
            }
            Ok((Request::RenamePathExtension {address,path,extension},8))
        }
        ("USER32.DLL", Some("SetForegroundWindow")) => {
            let window=arg(0)?;
            if window != 0x10004 {return Err("Foreground window must be the owned main window".into());}
            Ok((Request::ForegroundOwnWindow{window},4))
        }
        ("KERNEL32.DLL", Some("lstrcpyA")) => {
            if arg(0)? != 0x26528d0 { return Err("Unreviewed lstrcpy destination".into()); }
            let mut bytes = machine.memory.c_string(arg(1)?, 260)?;
            let path = String::from_utf8(bytes.clone()).map_err(|_| "Invalid movie path")?;
            if !matches!(path.replace('\\', "/").to_ascii_lowercase().as_str(), "data/movie/opening.mpg" | "./data/movie/opening.mpg") { return Err("Unreviewed lstrcpy source".into()); }
            bytes.push(0);
            machine.memory.validate_write(0x26528d0, bytes.len())?;
            Ok((Request::CopyOpeningPath { bytes }, 8))
        }
        ("RBOMOVIE", Some("Start")) => {
            let path = String::from_utf8(machine.memory.c_string(0x26528d0, 260)?)
                .map_err(|_| "Movie path must be ASCII/UTF8")?;
            if !matches!(path.replace('\\', "/").to_ascii_lowercase().as_str(), "data/movie/opening.mpg" | "./data/movie/opening.mpg") {
                return Err("Only the identified opening movie is supported".into());
            }
            Ok((Request::StartOpening { window: machine.memory.read32(0x26528cc)?, path }, 0))
        }
        ("RBOMOVIE", Some("Poll")) => Ok((Request::PollOpening, 0)),
        ("RBOMOVIE", Some("Stop")) => Ok((Request::StopOpening, 0)),
        ("RBOAPP", Some("SkipLegacyNotice")) => Ok((
            Request::SkipLegacyNotice {
                window: arg(0)?,
                module: arg(1)?,
            },
            0,
        )),
        ("RBOCRT", Some("FormatTitleBackground")) => {
            let format = machine.memory.c_string(arg(1)?, 64)?;
            let destination = arg(0)?;
            // Source43D1D0 formats a literal FOB command name with no varargs.
            // A percent-free format is an exact ANSI copy; do not read arg2.
            if !format.contains(&b'%') {
                let prepared=format_two_strings(destination,&format,b"")?;
                let length=prepared.writes[0].bytes.len();
                machine.memory.validate_write(destination,length)?;
                if u64::from(destination)<u64::from(arg(1)?)+format.len() as u64+1
                    && u64::from(arg(1)?)<u64::from(destination)+length as u64 {
                    return Err("Overlapping literal format input/output".into());
                }
                return Ok((Request::FormatTwoStrings {destination,first:format,second:vec![]},0));
            }
            let index = arg(2)?;
            let (request, reply) = if format == b".\\Data\\CG\\Title\\Title_Bg\\title_bg%03d.img" {
                (
                    Request::FormatTitleBackground { destination, index },
                    format_title_background(destination, index)?,
                )
            } else if format == b".\\Data\\CG\\Title\\Boot\\caution%02d.Img" {
                (
                    Request::FormatIntroCaution { destination, index },
                    format_intro_caution(destination, index)?,
                )
            } else if format == b".\\Data\\CG\\CharaSel\\skill_name%02d.img" {
                (Request::FormatCharacterSkillName {destination,index},format_character_skill_name(destination,index)?)
            } else if format == b".\\Data\\SaveData\\chr_data%02d.sav" {
                (Request::FormatCharacterDataPath {destination,index},format_character_data_path(destination,index)?)
            } else if format == b".\\Data\\CG\\Ending\\ED_Staff%02d.img" {
                if index>99{return Err("Credits staff index outside two-digit subset".into());}
                let first=format!(".\\Data\\CG\\Ending\\ED_Staff{index:02}.img").into_bytes();
                let reply=format_two_strings(destination,&first,b"")?;
                (Request::FormatTwoStrings{destination,first,second:vec![]},reply)
            } else if format == b".\\Data\\CG\\Ending\\EV_Visual\\ED_%s.img" {
                let suffix=machine.memory.c_string(index,64)?;
                if suffix.is_empty()||!suffix.iter().all(|c|c.is_ascii_alphanumeric()||*c==b'_'){return Err("Invalid credits artwork suffix".into());}
                let mut first=b".\\Data\\CG\\Ending\\EV_Visual\\ED_".to_vec();first.extend_from_slice(&suffix);first.extend_from_slice(b".img");
                if u64::from(destination)<u64::from(index)+suffix.len()as u64+1&&u64::from(index)<u64::from(destination)+first.len()as u64+1{return Err("Overlapping credits suffix/output".into());}
                let reply=format_two_strings(destination,&first,b"")?;
                (Request::FormatTwoStrings{destination,first,second:vec![]},reply)
            } else if format == b".\\data\\Script\\Stage%02d.fob" {
                // Source4303F0 obtains the one-based stage number via4302C0.
                // Preserve the exact spelling and two-digit decimal subset;
                // this prepares a path only, never substitutes a missing script.
                if !(1..=99).contains(&index) {return Err("Stage script index outside reviewed two-digit subset".into());}
                let first=format!(".\\data\\Script\\Stage{index:02}.fob").into_bytes();
                let reply=format_two_strings(destination,&first,b"")?;
                (Request::FormatTwoStrings{destination,first,second:vec![]},reply)
            } else if matches!(format.as_slice(),b".\\Data\\SaveData\\Replay%02d.rep"|b".\\Data\\SaveData\\Replay%02d.sim") {
                // Source433540/433560: exact replay-slot path preparation only.
                // Keep cdecl and the existing checked output/overlap guards.
                if index>99{return Err("Replay slot outside reviewed two-digit subset".into());}
                let suffix=if format.ends_with(b".rep"){ "rep" }else{ "sim" };
                let first=format!(".\\Data\\SaveData\\Replay{index:02}.{suffix}").into_bytes();
                let reply=format_two_strings(destination,&first,b"")?;
                (Request::FormatTwoStrings{destination,first,second:vec![]},reply)
            } else if format == b".\\Data\\SaveData\\GameCG%02d_%02d.cg" {
                // Observed434A59 cdecl path: two bounded unsigned decimal fields.
                // This only prepares the name; file policy still decides access.
                let second_index=arg(3)?;
                if index>99||second_index>99{return Err("GameCG indices outside two-digit subset".into());}
                let first=format!(".\\Data\\SaveData\\GameCG{index:02}_{second_index:02}.cg").into_bytes();
                let reply=format_two_strings(destination,&first,b"")?;
                (Request::FormatTwoStrings{destination,first,second:vec![]},reply)
            } else if format == b".\\Data\\CG\\StageSelect\\st_sel_chip%02d.img" {
                // Source45CD80 supplies selection+1. Bound this exact two-digit
                // asset-name subset; wider/signed formats remain unsupported.
                if !(1..=99).contains(&index) {return Err("Stage selection chip index outside reviewed two-digit subset".into());}
                let first=format!(".\\Data\\CG\\StageSelect\\st_sel_chip{index:02}.img").into_bytes();
                let reply=format_two_strings(destination,&first,b"")?;
                (Request::FormatTwoStrings{destination,first,second:vec![]},reply)
            } else {
                return Err(format!("CRT formatting outside verified scene formats: {format:?}"));
            };
            let length = reply.writes[0].bytes.len();
            machine.memory.validate_write(destination, length)?;
            if u64::from(destination) < u64::from(arg(1)?) + format.len() as u64 + 1
                && u64::from(arg(1)?) < u64::from(destination) + length as u64
            {
                return Err("Overlapping title format input/output".into());
            }
            Ok((request, 0))
        }
        ("RBOCOM", Some("IDirectSound8::DuplicateSoundBuffer")) => {
            let object=arg(0)?;
            let source=arg(1)?;
            crate::com32::object_index(object)?;
            crate::com32::object_index(source)?;
            let destination=arg(2)?;
            machine.memory.validate_write(destination,4)?;
            Ok((Request::DuplicateSoundBuffer{object,source,destination},12))
        }
        ("RBOCOM", Some("IDirectSound8::CreateSoundBuffer")) => {
            let descriptor = machine.memory.read(arg(1)?, 36)?;
            let word = |i| u32::from_le_bytes(descriptor[i..i + 4].try_into().unwrap());
            if word(0) != 36 || word(12) != 0 || descriptor[20..] != [0; 16] || arg(3)? != 0 {
                return Err("Unverified sound descriptor ABI or aggregation".into());
            }
            let destination = arg(2)?;
            machine.memory.validate_write(destination, 4)?;
            let request = if word(4) == 1 && word(8) == 0 && word(16) == 0 {
                Request::CreatePrimarySoundBuffer {
                    object: arg(0)?,
                    destination,
                }
            } else if [0x101e8, 0x180e0].contains(&word(4)) {
                // PCM cbSize is implicitly zero; do not consume adjacent guest bytes.
                let header = machine.memory.read(word(16), 16)?.try_into().unwrap();
                let pcm = crate::audio::PcmBuffer::from_pcm_header(word(8), header)?;
                Request::CreateSecondarySoundBuffer {
                    object: arg(0)?,
                    destination,
                    pcm,
                    flags: word(4),
                }
            } else {
                return Err("Unverified sound buffer flags/format".into());
            };
            Ok((request, 16))
        }
        ("RBOCOM", Some("IDirectSoundBuffer::SetCurrentPosition")) => Ok((
            Request::SetSoundPosition {
                object: arg(0)?,
                offset: arg(1)?,
            },
            8,
        )),
        ("RBOCOM", Some("IDirectSoundBuffer::SetVolume")) => {
            let volume = arg(1)? as i32;
            if !(-10000..=0).contains(&volume) {
                return Err("Unverified sound volume".into());
            }
            Ok((
                Request::SetSoundVolume {
                    object: arg(0)?,
                    volume,
                },
                8,
            ))
        }
        ("RBOCOM", Some("IDirectSoundBuffer::Play")) => {
            if arg(1)? != 0 || arg(2)? != 0 || !matches!(arg(3)?,0|1) {
                return Err("Unverified sound Play flags".into());
            }
            let object=arg(0)?;
            Ok((if arg(3)?==0 {Request::PlaySoundBufferOnce{object}} else {Request::PlaySoundBuffer{object}},16))
        }
        ("RBOCOM", Some("IDirectSoundBuffer::Lock")) => {
            let outputs = [arg(3)?, arg(4)?, arg(5)?, arg(6)?];
            for (i, a) in outputs.iter().enumerate() {
                machine.memory.validate_write(*a, 4)?;
                if outputs[..i]
                    .iter()
                    .any(|b| u64::from(*a) < u64::from(*b) + 4 && u64::from(*b) < u64::from(*a) + 4)
                {
                    return Err("Aliased audio Lock outputs are unverified".into());
                }
            }
            let (offset, bytes, flags) = (arg(1)?, arg(2)?, arg(7)?);
            if ![0, 2].contains(&flags) || bytes > crate::audio::MAX_BUFFER_BYTES {
                return Err("Unverified audio Lock flags/length".into());
            }
            Ok((
                Request::LockSoundBuffer {
                    object: arg(0)?,
                    offset,
                    bytes,
                    outputs,
                    flags,
                },
                32,
            ))
        }
        ("RBOCOM", Some("IDirectSoundBuffer::Unlock")) => {
            let (first, n1, second, n2) = (arg(1)?, arg(2)?, arg(3)?, arg(4)?);
            if u64::from(n1) + u64::from(n2) > u64::from(crate::audio::MAX_BUFFER_BYTES) {
                return Err("Audio Unlock exceeds buffer budget".into());
            }
            let first_bytes = if n1 == 0 {
                vec![]
            } else {
                machine.memory.read(first, n1 as usize)?.to_vec()
            };
            let second_bytes = if n2 == 0 {
                vec![]
            } else {
                machine.memory.read(second, n2 as usize)?.to_vec()
            };
            Ok((
                Request::UnlockSoundBuffer {
                    object: arg(0)?,
                    first,
                    second,
                    first_bytes,
                    second_bytes,
                },
                20,
            ))
        }
        ("RBOCOM", Some("IDirectSoundBuffer::QueryInterface")) => {
            if machine.memory.read(arg(1)?, 16)? != crate::com32::IID_SOUND_NOTIFY {
                return Err("Unverified sound buffer interface".into());
            }
            let destination = arg(2)?;
            machine.memory.validate_write(destination, 4)?;
            Ok((
                Request::QuerySoundNotify {
                    object: arg(0)?,
                    destination,
                },
                12,
            ))
        }
        ("RBOCOM", Some("IDirectSoundNotify::Release")) => {
            Ok((Request::SoundNotifyRelease { object: arg(0)? }, 4))
        }
        ("RBOCOM", Some("IDirectSoundNotify::SetNotificationPositions")) => {
            let count = arg(1)?;
            if !(1..=3).contains(&count) {
                return Err("Unverified sound notification count".into());
            }
            let data = machine.memory.read(arg(2)?, count as usize * 8)?;
            let positions = data
                .chunks_exact(8)
                .map(|v| {
                    [
                        u32::from_le_bytes(v[..4].try_into().unwrap()),
                        u32::from_le_bytes(v[4..].try_into().unwrap()),
                    ]
                })
                .collect();
            Ok((
                Request::SetSoundNotifications {
                    object: arg(0)?,
                    positions,
                },
                12,
            ))
        }
        ("RBOCOM", Some("IDirectSoundBuffer::Stop")) => {
            Ok((Request::StopSoundBuffer { object: arg(0)? }, 4))
        }
        ("RBOCOM", Some("IDirectSoundBuffer::GetStatus")) => {
            let destination = arg(1)?;
            machine.memory.validate_write(destination, 4)?;
            Ok((
                Request::SoundBufferStatus {
                    object: arg(0)?,
                    destination,
                },
                8,
            ))
        }
        ("RBOCOM", Some("IDirectSoundBuffer::Release")) => {
            Ok((Request::SoundBufferRelease { object: arg(0)? }, 4))
        }

        ("DSOUND.DLL", Some("DirectSoundCreate8")) => {
            if arg(0)? != 0 || arg(2)? != 0 {
                return Err("Only default unaggregated DirectSound creation is implemented".into());
            }
            let destination = arg(1)?;
            machine.memory.validate_write(destination, 4)?;
            Ok((Request::DirectSoundCreate8 { destination }, 12))
        }
        ("RBOCOM", Some("IDirectSound8::Release")) => {
            Ok((Request::DirectSoundRelease { object: arg(0)? }, 4))
        }
        ("RBOCOM", Some("IDirectSound8::SetCooperativeLevel")) => Ok((
            Request::SetSoundCooperativeLevel {
                object: arg(0)?,
                window: arg(1)?,
                level: arg(2)?,
            },
            12,
        )),

        ("KERNEL32.DLL", Some("GetTickCount")) => Ok((Request::TickCount, 0)),
        ("KERNEL32.DLL", Some("ExitThread")) => Ok((Request::ExitThread { code: arg(0)? }, 4)),
        ("KERNEL32.DLL", Some("CreateEventA")) => {
            if arg(0)? != 0 {
                return Err("Event security attributes need explicit marshalling".into());
            }
            let pointer = arg(3)?;
            let name = if pointer == 0 {
                None
            } else {
                Some(machine.memory.c_string(pointer, 4096)?)
            };
            Ok((
                Request::CreateEvent {
                    manual_reset: arg(1)? != 0,
                    initial_state: arg(2)? != 0,
                    name,
                },
                16,
            ))
        }
        ("KERNEL32.DLL", Some("SetEvent")) => Ok((Request::SetEvent { handle: arg(0)? }, 4)),
        ("KERNEL32.DLL", Some("WaitForSingleObject")) => Ok((
            Request::WaitForSingle {
                handle: arg(0)?,
                milliseconds: arg(1)?,
            },
            8,
        )),
        ("KERNEL32.DLL", Some("WaitForMultipleObjects")) => {
            let count = arg(0)?;
            if count > 64 {
                return Err("Wait list exceeds Windows maximum".into());
            }
            let pointer = arg(1)?;
            let handles = (0..count)
                .map(|i| {
                    machine.memory.read32(
                        pointer
                            .checked_add(4 * i)
                            .ok_or("Wait list address overflow")?,
                    )
                })
                .collect::<Result<Vec<_>>>()?;
            Ok((
                Request::WaitForMultiple {
                    handles,
                    wait_all: arg(2)? != 0,
                    milliseconds: arg(3)?,
                },
                16,
            ))
        }
        ("USER32.DLL", Some("CharUpperA")) => {
            let address = arg(0)?;
            if address <= 0xffff {
                return Err("CharUpperA character form is not implemented".into());
            }
            let bytes = machine.memory.c_string(address, 4096)?;
            machine.memory.validate_write(address, bytes.len() + 1)?;
            Ok((Request::UppercaseString { address, bytes }, 4))
        }
        ("USER32.DLL", Some("GetCursorPos"))
        | ("USER32.DLL", Some("ScreenToClient"))
        | ("USER32.DLL", Some("ClientToScreen")) => {
            let destination = arg(if name == Some("GetCursorPos") { 0 } else { 1 })?;
            machine.memory.validate_write(destination, 8)?;
            let point = [
                machine.memory.read32(destination)? as i32,
                machine.memory.read32(destination + 4)? as i32,
            ];
            if name == Some("GetCursorPos") {
                Ok((Request::GetCursorPosition { destination, point }, 4))
            } else if name == Some("ClientToScreen") {
                Ok((
                    Request::ClientPointToScreen {
                        window: arg(0)?,
                        destination,
                        point,
                    },
                    8,
                ))
            } else {
                Ok((
                    Request::ScreenPointToClient {
                        window: arg(0)?,
                        destination,
                        point,
                    },
                    8,
                ))
            }
        }
        ("IMM32.DLL", Some("ImmGetContext")) => Ok((Request::ImmGetContext { window: arg(0)? }, 4)),
        ("IMM32.DLL", Some("ImmSetOpenStatus")) => Ok((
            Request::ImmSetOpenStatus {
                context: arg(0)?,
                open: arg(1)? != 0,
            },
            8,
        )),
        ("IMM32.DLL", Some("ImmAssociateContext")) => Ok((
            Request::ImmAssociateContext {
                window: arg(0)?,
                context: arg(1)?,
            },
            8,
        )),
        ("IMM32.DLL", Some("ImmGetDefaultIMEWnd")) => {
            Ok((Request::ImmGetDefaultIMEWnd { window: arg(0)? }, 4))
        }
        ("IMM32.DLL", Some("ImmReleaseContext")) => Ok((
            Request::ImmReleaseContext {
                window: arg(0)?,
                context: arg(1)?,
            },
            8,
        )),
        ("USER32.DLL", Some("DestroyWindow")) => {
            Ok((Request::DestroyWindow { window: arg(0)? }, 4))
        }
        ("USER32.DLL", Some("SendMessageA")) => {
            if arg(1)? == 0x7f && arg(2)? <= 2 {
                return Ok((
                    Request::GetWindowIcon {
                        window: arg(0)?,
                        kind: arg(2)?,
                        dpi: arg(3)?,
                    },
                    16,
                ));
            }
            if arg(1)? != 0x80 || arg(2)? > 1 {
                return Err("SendMessageA requires a verified message-specific schema".into());
            }
            Ok((
                Request::SetWindowIcon {
                    window: arg(0)?,
                    kind: arg(2)?,
                    icon: arg(3)?,
                },
                16,
            ))
        }
        ("USER32.DLL", Some("wsprintfA")) => {
            let format = machine.memory.c_string(arg(1)?, 64)?;
            if matches!(format.as_slice(),b".\\Data\\CG\\Ending\\EV_Visual\\ED_%s.img"|b".\\Data\\CG\\Ending\\ED_Staff%02d.img") {
                return import_request(machine,"RBOCRT",Some("FormatTitleBackground"));
            }
            // Character Stats: 0044EE64 formats a portrait from the 64-byte
            // records at 0048BCF8. The local output at esp+8 holds 260 bytes.
            if format == br".\Data\CG\Result\Result_bustup\result_%s.img" {
                let destination = arg(0)?;
                let source = arg(2)?;
                let name = machine.memory.c_string(source, 64)?;
                if !matches!(name.as_slice(),
                    b"novice_m" | b"novice_f" | b"swordman_m" | b"swordman_f" |
                    b"archer_m" | b"archer_f" | b"magician_m" | b"magician_f" |
                    b"merchant_m" | b"merchant_f" | b"acolyte_m" | b"acolyte_f" |
                    b"thief_m" | b"thief_f")
                {
                    return Err("Unknown Character Stats portrait".into());
                }
                let mut first = br".\Data\CG\Result\Result_bustup\result_".to_vec();
                first.extend_from_slice(&name);
                let second = b".img".to_vec();
                let size = first.len() + second.len() + 1;
                machine.memory.validate_write(destination, size)?;
                for (address, length) in [(arg(1)?, format.len() + 1), (source, name.len() + 1)] {
                    if u64::from(destination) < u64::from(address) + length as u64
                        && u64::from(address) < u64::from(destination) + size as u64
                    {
                        return Err("Overlapping Character Stats portrait input/output".into());
                    }
                }
                return Ok((Request::FormatTwoStrings { destination, first, second }, 0));
            }
            // Source43D480 builds paired .dat/.fob names in a 260-byte local
            // buffer (calls43D4B7/43D4F8). Preserve raw ANSI bytes, including
            // percent signs in the stem; this is not a general varargs parser.
            if format == b"%s.dat" || format == b"%s.fob" {
                let destination = arg(0)?;
                let stem = machine.memory.c_string(arg(2)?, 256)?;
                let suffix = format[2..].to_vec();
                let prepared = format_two_strings(destination, &stem, &suffix)?;
                let size = prepared.writes[0].bytes.len();
                if size > 260 {
                    return Err("Resource filename exceeds source260-byte buffer".into());
                }
                machine.memory.validate_write(destination, size)?;
                for (address, length) in [(arg(1)?, format.len() + 1), (arg(2)?, stem.len() + 1)] {
                    if u64::from(destination) < u64::from(address) + length as u64
                        && u64::from(address) < u64::from(destination) + size as u64
                    {
                        return Err("Overlapping resource filename input/output".into());
                    }
                }
                return Ok((Request::FormatTwoStrings { destination, first: stem, second: suffix }, 0));
            }
            //425165/425211 print the original sparse script-lookup diagnostic.
            // Decimal arguments are signed32-bit; "\\r" is THREE literal bytes,
            // not a carriage return. Keep cdecl cleanup and source -1 fallback.
            if format==br"%d\\r" || format==br"%d,%d\\r" {
                let destination=arg(0)?;let first=arg(2)? as i32;
                let second=if format==br"%d,%d\\r" {Some(arg(3)? as i32)}else{None};
                let mut text=if let Some(second)=second{format!("{first},{second}").into_bytes()}else{first.to_string().into_bytes()};
                text.extend_from_slice(br"\\r");
                let size=text.len()+1;machine.memory.validate_write(destination,size)?;
                if u64::from(destination)<u64::from(arg(1)?)+format.len()as u64+1
                    &&u64::from(arg(1)?)<u64::from(destination)+size as u64 {
                    return Err("Overlapping script diagnostic format/output".into());
                }
                let caller=machine.memory.read32(machine.regs[4]).ok();
                if matches!(caller,Some(0x42516b|0x425217))
                    &&SCRIPT_LOOKUP_WARNINGS.fetch_add(1,std::sync::atomic::Ordering::Relaxed)<16 {
                    let offset=machine.regs[6];
                    let module=if offset%0x120==0 &&offset<64*0x120 {machine.memory.c_string(0xab2250+offset,256).ok()}else{None};
                    eprintln!("RBO_SCRIPT original_lookup_warning caller={caller:08x?} module={:?} values={first},{second:?}",module.as_ref().map(|b|String::from_utf8_lossy(b)));
                }
                return Ok((Request::FormatTwoStrings{destination,first:text,second:vec![]},0));
            }
            // Source46B6D0/46B740 build the seven demo replay paths before title.
            if format == b".\\Data\\SaveData\\DemoReplay%02d.rep" {
                let destination = arg(0)?;
                let index = arg(2)?;
                let reply = format_demo_replay(destination, index)?;
                let length = reply.writes[0].bytes.len();
                machine.memory.validate_write(destination, length)?;
                if u64::from(destination) < u64::from(arg(1)?) + format.len() as u64 + 1
                    && u64::from(arg(1)?) < u64::from(destination) + length as u64 {
                    return Err("Overlapping demo replay format/output".into());
                }
                return Ok((Request::FormatDemoReplay { destination, index }, 0));
            }
            if format == b".\\Data\\Sound\\SE\\GameSystem\\%s.wav" {
                let destination = arg(0)?;
                let stem = machine.memory.c_string(arg(2)?, 240)?;
                let prepared = format_sound_effect_path(destination, &stem)?;
                let size = prepared.writes[0].bytes.len();
                machine.memory.validate_write(destination, size)?;
                for (address, length) in [(arg(1)?, format.len() + 1), (arg(2)?, stem.len() + 1)] {
                    if u64::from(destination) < u64::from(address) + length as u64
                        && u64::from(address) < u64::from(destination) + size as u64
                    {
                        return Err("Overlapping sound path input/output".into());
                    }
                }
                return Ok((Request::FormatSoundEffectPath { destination, stem }, 0));
            }
            if format != b"%s%s" {
                return Err(format!("wsprintfA format outside verified contracts: {format:?}"));
            }
            let destination = arg(0)?;
            let first = machine.memory.c_string(arg(2)?, 1024)?;
            let second = machine.memory.c_string(arg(3)?, 1024)?;
            let size = first
                .len()
                .checked_add(second.len())
                .and_then(|n| n.checked_add(1))
                .ok_or("Formatted length overflow")?;
            if size > 1024 {
                return Err("wsprintfA output outside verified 1024-byte contract".into());
            }
            machine.memory.validate_write(destination, size)?;
            for (address, length) in [
                (arg(1)?, 5),
                (arg(2)?, first.len() + 1),
                (arg(3)?, second.len() + 1),
            ] {
                if u64::from(destination) < u64::from(address) + length as u64
                    && u64::from(address) < u64::from(destination) + size as u64
                {
                    return Err(
                        "Overlapping wsprintfA inputs/output outside verified contract".into(),
                    );
                }
            }
            Ok((
                Request::FormatTwoStrings {
                    destination,
                    first,
                    second,
                },
                0,
            ))
        }
        ("DDRAW.DLL", Some("DirectDrawCreateEx")) => {
            if arg(0)? != 0
                || arg(3)? != 0
                || machine.memory.read(arg(2)?, 16)? != crate::com32::IID_DDRAW7
            {
                return Err("DirectDrawCreateEx only supports NULL driver/no aggregation and IID_IDirectDraw7".into());
            }
            let destination = arg(1)?;
            machine.memory.validate_write(destination, 4)?;
            Ok((Request::DirectDrawCreate7 { destination }, 16))
        }
        ("RBOCOM", Some("IDirectDraw7::GetDisplayMode")) => {
            let destination = arg(1)?;
            machine.memory.validate_write(destination, 124)?;
            let descriptor = machine.memory.read(destination, 124)?;
            if descriptor[..4] != 124u32.to_le_bytes() || descriptor[4..].iter().any(|&b| b != 0) {
                return Err(
                    "GetDisplayMode requires source initialized 124-byte descriptor".into(),
                );
            }
            Ok((
                Request::DirectDrawGetDisplayMode {
                    object: arg(0)?,
                    destination,
                },
                8,
            ))
        }
        ("RBOCOM", Some("IDirectDraw7::Release")) => {
            Ok((Request::DirectDrawRelease { object: arg(0)? }, 4))
        }
        ("RBOCOM", Some("IDirectDraw7::QueryDirect3D7")) => {
            if machine.memory.read(arg(1)?, 16)? != crate::com32::IID_D3D7 {
                return Err("Only IID_IDirect3D7 query verified".into());
            }
            let destination = arg(2)?;
            machine.memory.validate_write(destination, 4)?;
            Ok((
                Request::QueryDirect3D7 {
                    object: arg(0)?,
                    destination,
                },
                12,
            ))
        }
        ("RBOCOM", Some("IDirect3D7::Release")) => {
            Ok((Request::Direct3DRelease { object: arg(0)? }, 4))
        }
        ("RBOCOM", Some("IDirectDraw7::CreateSurface")) => {
            if arg(3)? != 0 {
                return Err("Surface aggregation unsupported".into());
            }
            let descriptor = machine.memory.read(arg(1)?, 124)?.to_vec();
            crate::com32::native_surface_descriptor(&descriptor)?;
            let destination = arg(2)?;
            machine.memory.validate_write(destination, 4)?;
            Ok((
                Request::CreateDrawSurface {
                    object: arg(0)?,
                    descriptor,
                    destination,
                },
                16,
            ))
        }
        ("RBOCOM", Some("IDirect3DDevice7::BeginScene")) => Ok((
            Request::Direct3DScene {
                object: arg(0)?,
                begin: true,
            },
            4,
        )),
        ("RBOCOM", Some("IDirect3DDevice7::EndScene")) => Ok((
            Request::Direct3DScene {
                object: arg(0)?,
                begin: false,
            },
            4,
        )),
        ("RBOCOM", Some("IDirect3DDevice7::Clear")) => {
            if arg(1)? != 0
                || arg(2)? != 0
                || !matches!((arg(3)?,arg(6)?),(1..=3,0)|(4,0xff))
                || arg(5)? != 0x3f800000
            {
                return Err("Unreviewed full target/depth clear".into());
            }
            Ok((
                Request::Direct3DClear {
                    object: arg(0)?,
                    flags: arg(3)?,
                    color: arg(4)?,
                    // Source40F1B0 clears stencil to FF independently of Z or
                    // color. Do not replace it by a color/depth clear or zero.
                    stencil: arg(6)?,
                },
                28,
            ))
        }
        ("RBOCOM", Some("IDirect3DDevice7::DrawIndexedPrimitive")) => {
            // Validate the contiguous argument packet once. If it spans
            // mappings, fall back to the original individual checked loads.
            let packet = machine.memory.read(machine.regs[4].wrapping_add(4), 32).ok();
            let arg = |i: u32| match packet {
                Some(bytes) => {
                    let start = i as usize * 4;
                    Ok(u32::from_le_bytes(bytes[start..start+4].try_into().unwrap()))
                }
                None => arg(i),
            };
            let layout = (arg(1)?, arg(2)?, arg(4)?, arg(6)?, arg(7)?);
            if layout==(4,0x1c4,3,3,0) {
                if machine.memory.read(arg(5)?,6)?!=[0,0,1,0,2,0] {return Err("Unreviewed triangle indices".into());}
                return Ok((Request::Direct3DIndexedTriangle{object:arg(0)?,vertices:machine.memory.read(arg(3)?,96)?.to_vec()},32));
            }
            if layout != (5, 0x1c4, 4, 4, 0)
                || machine.memory.read(arg(5)?, 8)? != [0, 0, 1, 0, 2, 0, 3, 0]
            {
                return Err("Only source indexed transformed quad supported".into());
            }
            Ok((
                Request::Direct3DIndexedQuad {
                    object: arg(0)?,
                    vertices: machine.memory.read(arg(3)?, 128)?.to_vec(),
                },
                32,
            ))
        }
        ("RBOCOM", Some("IDirect3DDevice7::SetRenderTarget")) => {
            if arg(2)? != 0 {
                return Err("Only render target flags0 supported".into());
            }
            Ok((
                Request::Direct3DBindRenderTarget {
                    object: arg(0)?,
                    surface: arg(1)?,
                },
                12,
            ))
        }
        ("RBOCOM", Some("IDirectDrawSurface7::Lock")) => {
            let destination = arg(2)?;
            machine.memory.validate_write(destination, 124)?;
            if arg(1)? != 0
                || arg(3)? != 0x4800
                || arg(4)? != 0
                || machine.memory.read32(destination)? != 124
            {
                return Err("Unverified full surface Lock contract".into());
            }
            Ok((
                Request::DrawSurfaceLock {
                    object: arg(0)?,
                    destination,
                    flags: arg(3)?,
                },
                20,
            ))
        }
        ("RBOCOM", Some("IDirectDrawSurface7::Unlock")) => {
            if arg(1)? != 0 {
                return Err("Only full surface Unlock supported".into());
            }
            let object = arg(0)?;
            let request = if machine.memory.is_local_texture(object) {
                Request::DrawSurfaceUnlockLocal {
                    object,
                    snapshot: TextureSnapshot(machine.memory.snapshot_texture()?),
                }
            } else {
                Request::DrawSurfaceUnlock {
                    object,
                    sha256: machine.memory.texture_lock_digest()?.to_owned(),
                }
            };
            Ok((request, 8))
        }
        ("RBOCOM", Some("IDirectDrawSurface7::Release")) => {
            Ok((Request::DrawSurfaceRelease { object: arg(0)? }, 4))
        }
        ("RBOCOM", Some("IDirectDrawSurface7::GetSurfaceDesc")) => {
            let destination = arg(1)?;
            machine.memory.validate_write(destination, 124)?;
            if machine.memory.read32(destination)? != 124 {
                return Err("Invalid guest surface descriptor size".into());
            }
            Ok((
                Request::DrawSurfaceGetDesc {
                    object: arg(0)?,
                    destination,
                },
                8,
            ))
        }
        ("RBOCOM", Some("IDirectDrawSurface7::SetColorKey")) => {
            if arg(1)? != 8 {
                return Err("Only DDCKEY_SRCBLT verified".into());
            }
            let key = arg(2)?;
            Ok((
                Request::DrawSurfaceSetColorKey {
                    object: arg(0)?,
                    flags: arg(1)?,
                    key: [
                        machine.memory.read32(key)?,
                        machine.memory.read32(key.wrapping_add(4))?,
                    ],
                },
                12,
            ))
        }
        ("RBOCOM", Some("IDirectDrawSurface7::BltFast")) => {
            // Source434EA6 and434A2D use DDBLTFAST_WAIT, explicit source RECT.
            if arg(5)? != 0x10 || arg(4)? == 0 || arg(3)? == 0 {
                return Err("Unreviewed BltFast flags/null source/rectangle".into());
            }
            let b=machine.memory.read(arg(4)?,16)?;
            let rect:[i32;4]=std::array::from_fn(|i|i32::from_le_bytes(b[i*4..i*4+4].try_into().unwrap()));
            if rect[0]<0 || rect[1]<0 || rect[2]<=rect[0] || rect[3]<=rect[1] {
                return Err("Invalid BltFast source rectangle".into());
            }
            Ok((Request::DrawSurfaceCopy{object:arg(0)?,source:arg(3)?,destination:[arg(1)?,arg(2)?],source_rect:rect},24))
        }
        ("RBOCOM", Some("IDirectDrawSurface7::Blt")) => {
            if arg(1)? != 0 && arg(2)? != 0 && arg(3)? != 0 && arg(4)? == 0 && arg(5)? == 0 {
                let rect = |p: u32| -> Result<[i32; 4]> {
                    let b = machine.memory.read(p, 16)?;
                    Ok(std::array::from_fn(|i| {
                        i32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap())
                    }))
                };
                return Ok((
                    Request::DrawSurfacePresent {
                        object: arg(0)?,
                        source: arg(2)?,
                        destination_rect: rect(arg(1)?)?,
                        source_rect: rect(arg(3)?)?,
                    },
                    24,
                ));
            }
            if [arg(1)?, arg(2)?, arg(3)?] != [0, 0, 0] || arg(4)? != 0x400 {
                return Err("Only full offscreen black color fill supported".into());
            }
            let fx = machine.memory.read(arg(5)?, 100)?;
            if fx[..4] != 100u32.to_le_bytes() || fx[4..].iter().any(|b| *b != 0) {
                return Err("Unverified color-fill effect data".into());
            }
            Ok((Request::DrawSurfaceClearBlack { object: arg(0)? }, 24))
        }
        ("RBOCOM", Some("IDirectDraw7::CreateClipper")) => {
            if arg(1)? != 0 || arg(3)? != 0 {
                return Err("Clipper flags/aggregation unsupported".into());
            }
            let destination = arg(2)?;
            machine.memory.validate_write(destination, 4)?;
            Ok((
                Request::CreateDrawClipper {
                    object: arg(0)?,
                    destination,
                },
                16,
            ))
        }
        ("RBOCOM", Some("IDirectDrawClipper::Release")) => {
            Ok((Request::DrawClipperRelease { object: arg(0)? }, 4))
        }
        ("RBOCOM", Some("IDirectDrawClipper::SetHWnd")) => {
            if arg(1)? != 0 || arg(2)? != 0x10004 {
                return Err("Only own clipper window with flags0 supported".into());
            }
            Ok((
                Request::DrawClipperSetWindow {
                    object: arg(0)?,
                    window: arg(2)?,
                },
                12,
            ))
        }
        ("RBOCOM", Some("IDirectDrawSurface7::SetClipper")) => Ok((
            Request::DrawSurfaceSetClipper {
                object: arg(0)?,
                clipper: arg(1)?,
            },
            8,
        )),
        ("RBOCOM", Some("IDirectDrawSurface7::AddAttachedSurface")) => Ok((
            Request::DrawSurfaceAttach {
                object: arg(0)?,
                attachment: arg(1)?,
            },
            8,
        )),
        ("RBOCOM", Some("IDirect3D7::EnumZBufferFormats")) => {
            if arg(2)? != 0x40ee00 {
                return Err("Unverified depth-format callback".into());
            }
            let guid = machine
                .memory
                .read(arg(1)?, 16)?
                .try_into()
                .map_err(|_| "Invalid device GUID")?;
            Ok((
                Request::Direct3DEnumDepthFormats {
                    object: arg(0)?,
                    guid,
                    callback: arg(2)?,
                    context: arg(3)?,
                },
                16,
            ))
        }
        ("RBOCOM", Some("IDirect3D7::CreateDevice")) => {
            let guid = machine
                .memory
                .read(arg(1)?, 16)?
                .try_into()
                .map_err(|_| "Invalid device GUID")?;
            let destination = arg(3)?;
            machine.memory.validate_write(destination, 4)?;
            Ok((
                Request::CreateDirect3DDevice {
                    object: arg(0)?,
                    guid,
                    surface: arg(2)?,
                    destination,
                },
                16,
            ))
        }
        ("RBOCOM", Some("IDirect3DDevice7::EnumTextureFormats")) => {
            if arg(1)? != 0x40efd0 || arg(2)? != 0x80a390 {
                return Err("Unverified texture format callback/context".into());
            }
            Ok((
                Request::Direct3DEnumTextureFormats {
                    object: arg(0)?,
                    callback: arg(1)?,
                    context: arg(2)?,
                },
                12,
            ))
        }
        ("RBOCOM", Some("IDirect3DDevice7::GetCaps")) => {
            let destination = arg(1)?;
            machine.memory.validate_write(destination, 236)?;
            Ok((
                Request::Direct3DDeviceGetCaps {
                    object: arg(0)?,
                    destination,
                },
                8,
            ))
        }
        ("RBOCOM", Some("IDirect3DDevice7::Release")) => {
            Ok((Request::Direct3DDeviceRelease { object: arg(0)? }, 4))
        }
        ("RBOCOM", Some("IDirect3DDevice7::SetTransform")) => {
            let state = arg(1)?;
            if !matches!(state, 1..=3) {
                return Err("Unverified legacy transform selector".into());
            }
            let mut matrix = [0u32; 16];
            for (i, v) in matrix.iter_mut().enumerate() {
                *v = machine.memory.read32(
                    arg(2)?
                        .checked_add(i as u32 * 4)
                        .ok_or("Matrix address wraps")?,
                )?;
            }
            if matrix.iter().any(|&v| !f32::from_bits(v).is_finite()) {
                return Err("Non-finite transform outside bounded graphics contract".into());
            }
            Ok((
                Request::Direct3DSetTransform {
                    object: arg(0)?,
                    state,
                    matrix,
                },
                12,
            ))
        }
        ("RBOCOM", Some("IDirect3DDevice7::SetViewport")) => {
            let mut viewport = [0u32; 6];
            for (i, v) in viewport.iter_mut().enumerate() {
                *v = machine.memory.read32(
                    arg(1)?
                        .checked_add(i as u32 * 4)
                        .ok_or("Viewport address wraps")?,
                )?;
            }
            let near = f32::from_bits(viewport[4]);
            let far = f32::from_bits(viewport[5]);
            if !near.is_finite() || !far.is_finite() || near < 0.0 || far > 1.0 || near > far {
                return Err("Viewport depth range outside bounded contract".into());
            }
            Ok((
                Request::Direct3DSetViewport {
                    object: arg(0)?,
                    viewport,
                },
                8,
            ))
        }
        ("RBOCOM", Some("IDirect3DDevice7::SetRenderState")) => {
            if arg(1)? == 52 && arg(2)? == 0 {
                return Ok((Request::Direct3DDisableStencil { object: arg(0)? }, 12));
            }
            crate::graphics::render_state(arg(1)?, arg(2)?)?;
            Ok((
                Request::Direct3DRenderState {
                    object: arg(0)?,
                    state: arg(1)?,
                    value: arg(2)?,
                },
                12,
            ))
        }
        ("RBOCOM", Some("IDirect3DDevice7::SetTextureStageState")) => {
            crate::graphics::texture_state(arg(1)?, arg(2)?, arg(3)?)?;
            Ok((
                Request::Direct3DTextureState {
                    object: arg(0)?,
                    stage: arg(1)?,
                    state: arg(2)?,
                    value: arg(3)?,
                },
                16,
            ))
        }
        ("RBOCOM", Some("IDirect3DDevice7::SetTexture")) => {
            if arg(1)? != 0 {
                return Err("Only texture stage0 supported".into());
            }
            let texture = arg(2)?;
            if texture == 0 {
                return Ok((Request::Direct3DClearTexture { object: arg(0)? }, 12));
            }
            if machine.memory.read32(texture)? != crate::com32::SURFACE_VTABLE {
                return Err("Texture binding must use an owned surface identity".into());
            }
            Ok((
                Request::Direct3DBindTexture {
                    object: arg(0)?,
                    texture,
                },
                12,
            ))
        }
        ("KERNEL32.DLL", Some("CreateThread")) => {
            if arg(0)? != 0 || arg(1)? != 0 || arg(2)? != 0x417f20 || arg(4)? != 0 {
                return Err(
                    "Only registered immediate audio worker/default stack supported".into(),
                );
            }
            machine.memory.read(arg(3)?, 0x230)?;
            for offset in [0x1f0u32, 0x210] {
                machine.memory.validate_write(
                    arg(3)?
                        .checked_add(offset)
                        .ok_or("Thread class address wraps")?,
                    4,
                )?;
            }
            let id_address = arg(5)?;
            if id_address != 0 {
                machine.memory.validate_write(id_address, 4)?;
            }
            Ok((
                Request::CreateAotThread {
                    entry: arg(2)?,
                    parameter: arg(3)?,
                    id_address,
                },
                24,
            ))
        }
        ("RBOCOM", Some("IDirect3D7::EnumDevices")) => {
            if arg(1)? != 0x40ee70 || arg(2)? != 0xa0cf98 {
                return Err("Unverified Direct3D enumeration callback/context".into());
            }
            Ok((
                Request::Direct3DEnumDevices {
                    object: arg(0)?,
                    callback: arg(1)?,
                    context: arg(2)?,
                },
                12,
            ))
        }
        ("RBOCOM", Some("IDirectDraw7::GetDeviceIdentifier")) => {
            let destination = arg(1)?;
            let flags = arg(2)?;
            if flags & !1 != 0 {
                return Err("Unsupported DirectDraw identifier flags".into());
            }
            machine.memory.validate_write(destination, 1072)?;
            Ok((
                Request::DirectDrawGetDeviceIdentifier {
                    object: arg(0)?,
                    destination,
                    flags,
                },
                12,
            ))
        }
        ("RBOCOM", Some("IDirectDraw7::EnumDisplayModes")) => {
            if arg(1)? != 0 || arg(2)? != 0 || arg(3)? != 0 || arg(4)? != 0x4151b0 {
                return Err("Unverified DirectDraw mode enumeration arguments".into());
            }
            Ok((
                Request::DirectDrawEnumDisplayModes {
                    object: arg(0)?,
                    callback: arg(4)?,
                    context: arg(3)?,
                },
                20,
            ))
        }
        ("RBOCOM", Some("IDirectDraw7::SetCooperativeLevel")) => {
            if arg(1)? != 0x10004 || arg(2)? != 8 {
                return Err("Only own-window DDSCL_NORMAL verified; use explicit windowed local configuration".into());
            }
            Ok((
                Request::DirectDrawSetCooperativeLevel {
                    object: arg(0)?,
                    window: arg(1)?,
                    flags: arg(2)?,
                },
                12,
            ))
        }
        ("KERNEL32.DLL", Some("GetModuleHandleA")) => {
            if arg(0)? != 0 {
                return Err("Only GetModuleHandleA(NULL) is implemented".into());
            }
            Ok((Request::GetCurrentModule, 4))
        }
        ("DINPUT8.DLL", Some("DirectInput8Create")) => {
            if arg(1)? != 0x800
                || arg(4)? != 0
                || machine.memory.read(arg(2)?, 16)? != crate::com32::IID_INPUT8
            {
                return Err(
                    "DirectInput8Create requires version 0x800/IID_IDirectInput8A/no aggregation"
                        .into(),
                );
            }
            let destination = arg(3)?;
            machine.memory.validate_write(destination, 4)?;
            Ok((
                Request::DirectInputCreate8 {
                    module: arg(0)?,
                    destination,
                },
                20,
            ))
        }
        ("RBOCOM", Some("IDirectInput8A::GetDeviceStatus")) => Ok((
            Request::GetInputDeviceStatus {
                object: arg(0)?,
                guid: machine
                    .memory
                    .read(arg(1)?, 16)?
                    .try_into()
                    .map_err(|_| "Invalid input GUID")?,
            },
            8,
        )),
        ("RBOCOM", Some("IDirectInputDevice8A::EnumObjects")) => {
            if arg(3)? != 3 {
                return Err("Only axis object enumeration is supported".into());
            }
            Ok((
                Request::EnumInputObjects {
                    object: arg(0)?,
                    callback: arg(1)?,
                    context: arg(2)?,
                    flags: arg(3)?,
                },
                16,
            ))
        }
        ("RBOCOM", Some("IDirectInput8A::Release")) => {
            Ok((Request::DirectInputRelease { object: arg(0)? }, 4))
        }
        ("RBOCOM", Some("IDirectInput8A::EnumDevices")) => {
            if arg(1)? != 4 || arg(4)? != 1 {
                return Err("Only attached game-controller enumeration is supported".into());
            }
            Ok((
                Request::EnumInputDevices {
                    object: arg(0)?,
                    device_class: arg(1)?,
                    callback: arg(2)?,
                    context: arg(3)?,
                    flags: arg(4)?,
                },
                20,
            ))
        }
        ("RBOCOM", Some("IDirectInput8A::CreateDevice")) => {
            let guid: [u8; 16] = machine
                .memory
                .read(arg(1)?, 16)?
                .try_into()
                .map_err(|_| "Invalid device GUID")?;
            if arg(3)? != 0 {
                return Err("Aggregated DirectInput devices are not supported".into());
            }
            let destination = arg(2)?;
            machine.memory.validate_write(destination, 4)?;
            Ok((
                Request::DirectInputCreateDevice8 {
                    object: arg(0)?,
                    guid,
                    destination,
                },
                16,
            ))
        }
        ("RBOCOM", Some("IDirectInputDevice8A::Release")) => {
            Ok((Request::DirectInputDeviceRelease { object: arg(0)? }, 4))
        }
        ("RBOCOM", Some("IDirectInputDevice8A::Acquire")) => {
            Ok((Request::AcquireInputDevice { object: arg(0)? }, 4))
        }
        ("RBOCOM", Some("IDirectInputDevice8A::Unacquire")) => {
            Ok((Request::UnacquireInputDevice { object: arg(0)? }, 4))
        }
        ("RBOCOM", Some("IDirectInputDevice8A::Poll")) => {
            Ok((Request::PollInputDevice { object: arg(0)? }, 4))
        }
        ("RBOCOM", Some("IDirectInputDevice8A::GetDeviceState")) => {
            let size = arg(1)? as usize;
            let destination = arg(2)?;
            if size == 0 || size > 65536 || size % 4 != 0 {
                return Err("Unverified input state size/alignment".into());
            }
            machine.memory.validate_write(destination, size)?;
            let initial = machine.memory.read(destination, size)?.to_vec();
            Ok((
                Request::GetInputDeviceState {
                    object: arg(0)?,
                    destination,
                    initial,
                },
                12,
            ))
        }
        ("RBOCOM", Some("IDirectInputDevice8A::SetCooperativeLevel")) => Ok((
            Request::SetInputCooperativeLevel {
                object: arg(0)?,
                window: arg(1)?,
                flags: arg(2)?,
            },
            12,
        )),
        ("RBOCOM", Some("IDirectInputDevice8A::SetProperty")) => {
            let address = arg(2)?;
            if arg(1)? == 4 {
                machine.memory.read(address, 24)?;
                if machine.memory.read32(address)? != 24
                    || machine.memory.read32(address + 4)? != 16
                    || machine.memory.read32(address + 12)? != 2
                {
                    return Err("Unverified DIPROPRANGE layout/selection".into());
                }
                return Ok((
                    Request::SetInputAxisRange {
                        object: arg(0)?,
                        object_id: machine.memory.read32(address + 8)?,
                        minimum: machine.memory.read32(address + 16)? as i32,
                        maximum: machine.memory.read32(address + 20)? as i32,
                    },
                    12,
                ));
            }
            machine.memory.read(address, 20)?;
            if arg(1)? != 1
                || machine.memory.read32(address)? != 20
                || machine.memory.read32(address + 4)? != 16
                || machine.memory.read32(address + 8)? != 0
                || machine.memory.read32(address + 12)? != 0
            {
                return Err("Only device-wide DIPROP_BUFFERSIZE/DIPROPDWORD is verified".into());
            }
            let count = machine.memory.read32(address + 16)?;
            if count > 65536 {
                return Err("Input buffer count exceeds bounded contract".into());
            }
            Ok((
                Request::SetInputBufferSize {
                    object: arg(0)?,
                    count,
                },
                12,
            ))
        }
        ("RBOCOM", Some("IDirectInputDevice8A::GetProperty")) => {
            let destination = arg(2)?;
            machine.memory.validate_write(destination, 20)?;
            let initial = machine.memory.read(destination, 20)?.to_vec();
            if arg(1)? != 15
                || initial[..16]
                    != [20u32, 16, 0, 0]
                        .into_iter()
                        .flat_map(u32::to_le_bytes)
                        .collect::<Vec<_>>()
            {
                return Err("Only device-wide DIPROP_JOYSTICKID is supported".into());
            }
            Ok((
                Request::GetInputJoystickId {
                    object: arg(0)?,
                    destination,
                    initial,
                },
                12,
            ))
        }
        ("RBOCOM", Some("IDirectInputDevice8A::SetDataFormat")) => {
            // Source 0x416651: x86 header 24 bytes and object records 16 bytes.
            // Checked field copies, never a cast of guest pointers to native data.
            let address = arg(1)?;
            machine.memory.read(address, 24)?;
            let field = |offset| machine.memory.read32(address + offset);
            if field(0)? != 24 || field(4)? != 16 {
                return Err("Unverified input format layout".into());
            }
            let flags = field(8)?;
            let data_size = field(12)?;
            let count = field(16)?;
            let records = field(20)?;
            if count > 1024 || data_size > 65536 {
                return Err("Input format exceeds bounded contract".into());
            }
            machine.memory.read(records, count as usize * 16)?;
            let mut objects = Vec::with_capacity(count as usize);
            for index in 0..count {
                let record = records
                    .checked_add(index * 16)
                    .ok_or("Input record address overflow")?;
                let pointer = machine.memory.read32(record)?;
                let guid = if pointer == 0 {
                    None
                } else {
                    Some(
                        machine
                            .memory
                            .read(pointer, 16)?
                            .try_into()
                            .map_err(|_| "Invalid object GUID")?,
                    )
                };
                objects.push(InputObjectFormat {
                    guid,
                    offset: machine.memory.read32(record + 4)?,
                    kind: machine.memory.read32(record + 8)?,
                    flags: machine.memory.read32(record + 12)?,
                });
            }
            Ok((
                Request::SetInputDataFormat {
                    object: arg(0)?,
                    flags,
                    data_size,
                    objects,
                },
                8,
            ))
        }
        ("OLE32.DLL", Some("CoInitialize")) => {
            if arg(0)? != 0 {
                return Err("CoInitialize reserved argument must be NULL".into());
            }
            Ok((Request::CoInitialize, 4))
        }
        ("OLE32.DLL", Some("CoUninitialize")) => Ok((Request::CoUninitialize, 0)),
        ("USER32.DLL", Some("PeekMessageA")) => {
            let destination = arg(0)?;
            machine.memory.validate_write(destination, 28)?;
            Ok((
                Request::PeekMessage {
                    destination,
                    window: arg(1)?,
                    min: arg(2)?,
                    max: arg(3)?,
                    remove: arg(4)?,
                },
                20,
            ))
        }
        ("USER32.DLL", Some("TranslateMessage")) | ("USER32.DLL", Some("DispatchMessageA")) => {
            let address = arg(0)?;
            let message = GuestMessage::read(machine, address)?;
            Ok((
                if name == Some("TranslateMessage") {
                    Request::TranslateMessage { address, message }
                } else {
                    Request::DispatchMessage { address, message }
                },
                4,
            ))
        }
        ("USER32.DLL", Some("GetActiveWindow")) => Ok((Request::GetActiveWindow, 0)),
        ("KERNEL32.DLL", Some("Sleep")) => Ok((
            Request::Sleep {
                milliseconds: arg(0)?,
            },
            4,
        )),
        ("KERNEL32.DLL", Some("GetLocalTime")) | ("KERNEL32.DLL", Some("GetSystemTime")) => {
            let destination = arg(0)?;
            machine.memory.validate_write(destination, 16)?;
            Ok((
                if name == Some("GetLocalTime") {
                    Request::LocalTime { destination }
                } else {
                    Request::SystemTime { destination }
                },
                4,
            ))
        }
        ("KERNEL32.DLL", Some("GetTimeZoneInformation")) => {
            let destination = arg(0)?;
            machine.memory.validate_write(destination, 172)?;
            Ok((Request::TimeZoneInformation { destination }, 4))
        }
        ("RBOCRT", Some("EnvironmentLookup")) => {
            let key = String::from_utf8(machine.memory.c_string(arg(0)?, 256)?)
                .map_err(|_| "Environment key not ASCII/UTF8")?;
            Ok((Request::EnvironmentLookup { key }, 0))
        }
        ("KERNEL32.DLL", Some("WideCharToMultiByte")) => {
            if arg(3)? != u32::MAX || arg(6)? != 0 {
                return Err("Only terminated UTF16/default NULL conversion implemented".into());
            }
            let mut input = vec![];
            let pointer = arg(2)?;
            for i in 0..4096 {
                let unit = machine
                    .memory
                    .read16(pointer.checked_add(i * 2).ok_or("Wide string wraps")?)?;
                input.push(unit);
                if unit == 0 {
                    break;
                }
            }
            if input.last() != Some(&0) {
                return Err("Unterminated UTF16 input".into());
            }
            let destination = arg(4)?;
            let capacity = arg(5)?;
            let used_default = arg(7)?;
            if capacity > 4096 {
                return Err("Wide conversion capacity exceeds cut limit".into());
            }
            if capacity != 0 {
                machine
                    .memory
                    .validate_write(destination, capacity as usize)?;
            }
            if used_default != 0 {
                machine.memory.validate_write(used_default, 4)?;
            }
            Ok((
                Request::WideCharToMultiByte {
                    codepage: arg(0)?,
                    flags: arg(1)?,
                    input,
                    destination,
                    capacity,
                    used_default,
                },
                32,
            ))
        }
        ("USER32.DLL", Some("ShowWindow")) => Ok((
            Request::ShowWindow {
                window: arg(0)?,
                command: arg(1)? as i32,
            },
            8,
        )),
        ("USER32.DLL", Some("UpdateWindow")) => Ok((Request::UpdateWindow { window: arg(0)? }, 4)),
        ("USER32.DLL", Some("SetFocus")) => Ok((Request::SetFocus { window: arg(0)? }, 4)),
        ("USER32.DLL", Some("RegisterClassA")) => {
            let p = arg(0)?;
            machine.memory.read(p, 40)?;
            let field = |offset| machine.memory.read32(p + offset);
            if field(32)? != 0 {
                return Err("WNDCLASS menu resource not implemented".into());
            }
            let class = WindowClass {
                style: field(0)?,
                procedure: field(4)?,
                class_extra: field(8)? as i32,
                window_extra: field(12)? as i32,
                module: field(16)?,
                icon: field(20)?,
                cursor: field(24)?,
                brush: field(28)?,
                name: machine.memory.c_string(field(36)?, 256)?,
            };
            Ok((Request::RegisterClass { class }, 4))
        }
        ("USER32.DLL", Some("CreateWindowExA")) => {
            if arg(1)? <= 0xffff {
                return Err("Class atom lookup not implemented".into());
            }
            let window = CreateWindow {
                extended_style: arg(0)?,
                class: machine.memory.c_string(arg(1)?, 256)?,
                title: machine.memory.c_string(arg(2)?, 4096)?,
                style: arg(3)?,
                x: arg(4)? as i32,
                y: arg(5)? as i32,
                width: arg(6)? as i32,
                height: arg(7)? as i32,
                parent: arg(8)?,
                menu: arg(9)?,
                module: arg(10)?,
                parameter: arg(11)?,
            };
            Ok((Request::CreateWindow { window }, 48))
        }
        ("USER32.DLL", Some("LoadIconA")) => Ok((
            Request::LoadIcon {
                module: arg(0)?,
                id: resource(arg(1)?)?,
            },
            8,
        )),
        ("USER32.DLL", Some("LoadCursorA")) => Ok((
            Request::LoadCursor {
                module: arg(0)?,
                id: resource(arg(1)?)?,
            },
            8,
        )),
        ("GDI32.DLL", Some("GetStockObject")) => Ok((
            Request::GetStockObject {
                index: arg(0)? as i32,
            },
            4,
        )),
        ("KERNEL32.DLL", Some("QueryPerformanceFrequency")) => {
            let destination = arg(0)?;
            machine.memory.validate_write(destination, 8)?;
            Ok((Request::PerformanceFrequency { destination }, 4))
        }
        ("KERNEL32.DLL", Some("QueryPerformanceCounter")) => {
            let destination = arg(0)?;
            machine.memory.validate_write(destination, 8)?;
            Ok((Request::PerformanceCounter { destination }, 4))
        }
        ("WINMM.DLL", Some("timeGetTime")) => Ok((Request::TimeGetTime, 0)),
        ("USER32.DLL", Some("DefWindowProcA")) => Ok((
            Request::DefWindowProc {
                window: arg(0)?,
                message: arg(1)?,
                wparam: arg(2)?,
                lparam: arg(3)?,
            },
            16,
        )),
        ("USER32.DLL", Some("ShowCursor")) => Ok((Request::ShowCursor { show: arg(0)? != 0 }, 4)),
        ("USER32.DLL", Some("SetRect")) => {
            let destination = arg(0)?;
            machine.memory.validate_write(destination, 16)?;
            Ok((
                Request::SetRectangle {
                    destination,
                    coordinates: [
                        arg(1)? as i32,
                        arg(2)? as i32,
                        arg(3)? as i32,
                        arg(4)? as i32,
                    ],
                },
                20,
            ))
        }
        ("USER32.DLL", Some("AdjustWindowRect")) => {
            let destination = arg(0)?;
            machine.memory.validate_write(destination, 16)?;
            let mut coordinates = [0; 4];
            for (i, v) in coordinates.iter_mut().enumerate() {
                *v = machine.memory.read32(destination + i as u32 * 4)? as i32;
            }
            Ok((
                Request::AdjustRectangle {
                    destination,
                    coordinates,
                    style: arg(1)?,
                    menu: arg(2)? != 0,
                },
                12,
            ))
        }
        ("USER32.DLL", Some("GetDesktopWindow")) => Ok((Request::GetDesktopWindow, 0)),
        ("USER32.DLL", Some("GetWindowRect")) => {
            let destination = arg(1)?;
            machine.memory.validate_write(destination, 16)?;
            Ok((
                Request::GetWindowRectangle {
                    window: arg(0)?,
                    destination,
                },
                8,
            ))
        }
        ("USER32.DLL", Some("GetClientRect")) => {
            let destination = arg(1)?;
            machine.memory.validate_write(destination, 16)?;
            Ok((
                Request::GetClientRectangle {
                    window: arg(0)?,
                    destination,
                },
                8,
            ))
        }
        ("USER32.DLL", Some("SetWindowLongA")) => {
            if arg(1)? != (-16i32 as u32) {
                return Err("Only scalar GWL_STYLE changes supported".into());
            }
            Ok((
                Request::SetWindowStyle {
                    window: arg(0)?,
                    style: arg(2)?,
                },
                12,
            ))
        }
        ("USER32.DLL", Some("SetWindowPos")) => {
            if arg(1)? != 0 || arg(4)? != 0 || arg(5)? != 0 || ![5, 0x201].contains(&arg(6)?) {
                return Err("Unverified startup SetWindowPos arguments".into());
            }
            Ok((
                Request::PositionOwnWindow {
                    window: arg(0)?,
                    x: arg(2)? as i32,
                    y: arg(3)? as i32,
                    flags: arg(6)?,
                },
                28,
            ))
        }
        ("USER32.DLL", Some("MoveWindow")) => Ok((
            Request::MoveOwnWindow {
                window: arg(0)?,
                x: arg(1)? as i32,
                y: arg(2)? as i32,
                width: arg(3)? as i32,
                height: arg(4)? as i32,
                repaint: arg(5)? != 0,
            },
            24,
        )),
        ("USER32.DLL", Some("GetSystemMetrics")) => {
            let index = arg(0)? as i32;
            if index != 0 && index != 1 {
                return Err("Unverified screen metric index".into());
            }
            Ok((Request::GetScreenMetric { index }, 4))
        }
        ("USER32.DLL", Some("PostQuitMessage")) => Ok((
            Request::PostQuitMessage {
                code: arg(0)? as i32,
            },
            4,
        )),
        ("KERNEL32.DLL", Some("GetLastError")) => Ok((
            Request::GetLastError {
                value: machine.memory.read32(machine.fs_base + 0x34)?,
            },
            0,
        )),
        ("KERNEL32.DLL", Some(operation @ ("SetFileAttributesA" | "DeleteFileA"))) => {
            let bytes=machine.memory.c_string(arg(0)?,4096)?;
            let text=std::str::from_utf8(&bytes).map_err(|_|"Character path must be ASCII")?;
            let slot=crate::character_saves::slot(text).ok_or("File mutation outside isolated character slots")?;
            if operation=="SetFileAttributesA" {
                let attributes=arg(1)?;
                if attributes!=0x80{return Err("Unreviewed character file attributes".into());}
                Ok((Request::SetCharacterAttributes{slot,attributes},8))
            }else{Ok((Request::DeleteCharacter{slot},4))}
        }
        ("KERNEL32.DLL", Some("CreateFileA")) => {
            if arg(1)? == 0xc0000000
                && arg(2)? == 0
                && arg(3)? == 0
                && matches!(arg(4)?, 2 | 4)
                && arg(5)? == 0x10000080
                && arg(6)? == 0
            {
                if machine
                    .memory
                    .c_string(arg(0)?, 4096)?
                    .eq_ignore_ascii_case(b".\\Data\\SaveData\\TARanking.sav")
                {
                    return Ok((
                        Request::OpenLocalRanking {
                            truncate: arg(4)? == 2,
                        },
                        28,
                    ));
                }
                return Err("Read/write target outside local ranking contract".into());
            }

            if arg(1)? == 0x40000000
                && arg(2)? == 2
                && arg(3)? == 0
                && arg(4)? == 2
                && arg(5)? == 0x10000080
                && arg(6)? == 0
            {
                let path = machine.memory.c_string(arg(0)?, 4096)?;
                if let Ok(text)=std::str::from_utf8(&path) {
                    if let Some(slot)=crate::character_saves::slot(text) {return Ok((Request::OpenCharacterWrite{slot},28));}
                    if let Some(name)=crate::replay_saves::name(text){return Ok((Request::OpenReplayWrite{name},28));}
                    if let Some(name)=crate::gallery_saves::name(text){return Ok((Request::OpenGalleryWrite{name},28));}
                }
                if crate::replay_saves::is_area_record_path(&path) {
                    return Ok((Request::OpenAreaRecordWrite, 28));
                }
                if path.eq_ignore_ascii_case(b".\\Data\\SaveData\\KeyConfig.cdt") {
                    return Ok((Request::OpenKeyConfigWrite, 28));
                }
                return Err(format!("Write target outside local KeyConfig contract: {}",String::from_utf8_lossy(&path)));
            }
            if arg(1)? != 0x80000000 || arg(3)? != 0 || arg(4)? != 3 || arg(6)? != 0 {
                return Err("Only synchronous, read-only OPEN_EXISTING is implemented; original source writes are forbidden".into());
            }
            let path = String::from_utf8(machine.memory.c_string(arg(0)?, 4096)?)
                .map_err(|_| "Non-UTF8/CP932 filename requires explicit conversion")?;
            if !path.is_ascii() {
                return Err("Non-ASCII filename not yet supported".into());
            }
            Ok((
                Request::OpenRead {
                    path,
                    share: arg(2)?,
                    flags: arg(5)?,
                },
                28,
            ))
        }
        ("KERNEL32.DLL", Some("WriteFile")) => {
            let count = arg(2)? as usize;
            let limit = if (0xf6000001..0xf7000000).contains(&arg(0)?) {
                1024*1024
            } else if (0xf7000001..0xf8000000).contains(&arg(0)?) {
                2*1024*1024
            } else if (0xf4000001..0xf5000000).contains(&arg(0)?) {
                8 * 1024 * 1024
            } else {
                328
            };
            if arg(4)? != 0 || count > limit {
                return Err("WriteFile outside bounded configuration contract".into());
            }
            let written = arg(3)?;
            machine.memory.validate_write(written, 4)?;
            Ok((
                Request::WriteFile {
                    handle: arg(0)?,
                    bytes: machine.memory.read(arg(1)?, count)?.to_vec(),
                    written,
                },
                20,
            ))
        }
        ("KERNEL32.DLL", Some("ReadFile")) => {
            let (handle, destination, count, read_count, overlapped) =
                (arg(0)?, arg(1)?, arg(2)?, arg(3)?, arg(4)?);
            if overlapped != 0 || count > crate::files::MAX_READ_BYTES {
                return Err(format!("Overlapped or oversized ReadFile not yet supported: count={count} limit={} overlapped={overlapped:08x}",crate::files::MAX_READ_BYTES));
            }
            if count != 0 {
                machine.memory.validate_write(destination, count as usize)?;
            }
            machine.memory.validate_write(read_count, 4)?;
            Ok((
                Request::ReadFile {
                    handle,
                    destination,
                    count,
                    read_count,
                },
                20,
            ))
        }
        ("KERNEL32.DLL", Some("GetFileSize")) => {
            let high = arg(1)?;
            if high != 0 {
                machine.memory.validate_write(high, 4)?;
            }
            Ok((
                Request::FileSize {
                    handle: arg(0)?,
                    high,
                },
                8,
            ))
        }
        ("KERNEL32.DLL", Some("SetFilePointer")) => {
            let high = arg(2)?;
            let low = arg(1)?;
            let distance = if high == 0 {
                i64::from(low as i32)
            } else {
                machine.memory.validate_write(high, 4)?;
                (i64::from(machine.memory.read32(high)? as i32) << 32) | i64::from(low)
            };
            Ok((
                Request::SeekFile {
                    handle: arg(0)?,
                    distance,
                    high,
                    method: arg(3)?,
                },
                16,
            ))
        }
        ("KERNEL32.DLL", Some("GetExitCodeThread")) => {
            let destination = arg(1)?;
            machine.memory.validate_write(destination, 4)?;
            Ok((
                Request::GetAotThreadExitCode {
                    handle: arg(0)?,
                    destination,
                },
                8,
            ))
        }
        ("KERNEL32.DLL", Some("CloseHandle")) => Ok((Request::CloseHandle { handle: arg(0)? }, 4)),
        _ => Err(format!(
            "Import not implemented: {library}!{}",
            name.unwrap_or("<ordinal>")
        )),
    }
}

#[cfg(test)]
mod input_format_tests {
    use super::*;
    use crate::{Memory, Permission};
    const HEADER: u32 = 0x500000;
    const RECORD: u32 = HEADER + 0x40;
    const GUID: u32 = HEADER + 0x80;
    #[test]
    fn triangle_submission_preserves_vertices_and_rejects_other_index_layouts() {
        let mut m=fixture();let vertices=HEADER;let indices=HEADER+0x80;
        let bytes:Vec<u8>=(0..96).collect();m.memory.write(vertices,&bytes).unwrap();
        m.memory.write(indices,&[0,0,1,0,2,0]).unwrap();
        let args=[0x76000000,4,0x1c4,vertices,3,indices,3,0];
        for (i,v) in args.iter().enumerate(){m.memory.write32(m.regs[4]+4+i as u32*4,*v).unwrap();}
        let decode=|m:&Machine|import_request(m,"RBOCOM",Some("IDirect3DDevice7::DrawIndexedPrimitive"));
        assert!(matches!(decode(&m).unwrap(),(Request::Direct3DIndexedTriangle{object:0x76000000,vertices:v},32) if v==bytes));
        m.memory.write16(indices+4,3).unwrap();assert!(decode(&m).is_err());m.memory.write16(indices+4,2).unwrap();
        for (i,v) in [(1,5),(2,0),(3,u32::MAX-32),(4,4),(5,u32::MAX-2),(6,4),(7,1)] {
            m.memory.write32(m.regs[4]+4+i*4,v).unwrap();assert!(decode(&m).is_err());m.memory.write32(m.regs[4]+4+i*4,args[i as usize]).unwrap();
        }
    }
    #[test]
    fn sound_duplicate_marshals_owned_identities_and_requires_writable_output() {
        let mut m=fixture();
        let parent=crate::com32::object_slot(0).unwrap();
        let source=crate::com32::object_slot(65).unwrap();
        for (i,value) in [parent,source,HEADER].into_iter().enumerate() {
            m.memory.write32(m.regs[4]+4+i as u32*4,value).unwrap();
        }
        let decode=|m:&Machine|import_request(m,"RBOCOM",Some("IDirectSound8::DuplicateSoundBuffer"));
        assert!(matches!(decode(&m).unwrap(),(Request::DuplicateSoundBuffer{object,source:s,destination:HEADER},12) if object==parent && s==source));
        for (i,bad) in [(0,0),(0,crate::com32::SOUND_VTABLE),(1,source+1),(1,0xdeadbeef),(2,crate::machine::INPUT_BASE),(2,u32::MAX-1)] {
            let address=m.regs[4]+4+i*4;let old=m.memory.read32(address).unwrap();
            m.memory.write32(address,bad).unwrap();assert!(decode(&m).is_err());m.memory.write32(address,old).unwrap();
        }
        assert!(crate::com32::sound_imports().iter().any(|i|i.stub==crate::com32::SOUND_STUB_BASE+5*16 && i.name.as_deref()==Some("IDirectSound8::DuplicateSoundBuffer")));
    }
    #[test]
    fn full_viewport_clear_accepts_depth_only_and_rejects_unreviewed_arguments() {
        let mut m = fixture();
        let good = [0x76000000, 0, 0, 2, 0x12345678, 0x3f800000, 0];
        for (i, value) in good.iter().enumerate() {
            m.memory.write32(m.regs[4] + 4 + i as u32 * 4, *value).unwrap();
        }
        let decode = |m: &Machine| import_request(m, "RBOCOM", Some("IDirect3DDevice7::Clear"));
        for flags in [1, 2, 3] {
            m.memory.write32(m.regs[4] + 16, flags).unwrap();
            assert!(matches!(decode(&m).unwrap(),
                (Request::Direct3DClear { object:0x76000000, flags:f, color:0x12345678, stencil:0 },28) if f==flags));
        }
        m.memory.write32(m.regs[4] + 16, 2).unwrap();
        for (index, value) in [(1,1), (2,HEADER), (3,0), (3,4), (3,5), (3,6), (3,7), (3,u32::MAX), (5,0), (5,0x7fc00000), (6,1)] {
            m.memory.write32(m.regs[4] + 4 + index * 4, value).unwrap();
            assert!(decode(&m).is_err());
            m.memory.write32(m.regs[4] + 4 + index * 4, good[index as usize]).unwrap();
        }
    }
    #[test]
    fn full_viewport_stencil_clear_preserves_source_ff_and_checks_abi() {
        let mut m=fixture();
        let args=[0x76000000,0,0,4,0,0x3f800000,0xff];
        for (index,value) in args.into_iter().enumerate() {m.memory.write32(m.regs[4]+4+index as u32*4,value).unwrap();}
        let decode=|m:&Machine|import_request(m,"RBOCOM",Some("IDirect3DDevice7::Clear"));
        assert!(matches!(decode(&m).unwrap(),(Request::Direct3DClear{object:0x76000000,flags:4,color:0,stencil:0xff},28)));
        for (index,value) in [(1,1),(2,HEADER),(3,0),(3,5),(3,6),(3,7),(3,8),(5,0),(5,0x7fc00000),(6,0),(6,0x100),(6,u32::MAX)] {
            m.memory.write32(m.regs[4]+4+index*4,value).unwrap();assert!(decode(&m).is_err());
            m.memory.write32(m.regs[4]+4+index*4,args[index as usize]).unwrap();
        }
    }
    #[test]
    fn blt_fast_validates_flags_source_rectangle_and_stdcall_cleanup(){
        let mut m=fixture();let args=[0x76010000,3,7,0x76010010,HEADER,0x10];
        for(i,v)in args.iter().enumerate(){m.memory.write32(m.regs[4]+4+i as u32*4,*v).unwrap();}
        for(i,v)in [1u32,2,640,480].into_iter().enumerate(){m.memory.write32(HEADER+i as u32*4,v).unwrap();}
        let decode=|m:&Machine|import_request(m,"RBOCOM",Some("IDirectDrawSurface7::BltFast"));
        assert!(matches!(decode(&m).unwrap(),(Request::DrawSurfaceCopy{object:0x76010000,source:0x76010010,destination:[3,7],source_rect:[1,2,640,480]},24)));
        for(index,value)in [(3,0),(4,0),(4,0xfffffff8),(5,0),(5,0x11),(5,0x12)]{
            m.memory.write32(m.regs[4]+4+index*4,value).unwrap();assert!(decode(&m).is_err());m.memory.write32(m.regs[4]+4+index*4,args[index as usize]).unwrap();
        }
        for rect in [[-1,0,640,480],[0,-1,640,480],[1,0,1,480],[0,2,640,1]]{
            for(i,v)in rect.into_iter().enumerate(){m.memory.write32(HEADER+i as u32*4,v as u32).unwrap();}
            assert!(decode(&m).is_err());
        }
    }
    #[test]
    fn presentation_rejects_unsupported_flags_effects_and_unmapped_rectangles() {
        let mut m = fixture();
        let good = [0x10010, HEADER, 0x10020, HEADER + 32, 0, 0];
        for (i, v) in good.iter().enumerate() {
            m.memory.write32(m.regs[4] + 4 + i as u32 * 4, *v).unwrap();
        }
        let dst = [-100i32, 20, 540, 500];
        let src = [0i32, 0, 640, 480];
        for (p, r) in [(HEADER, dst), (HEADER + 32, src)] {
            for (i, v) in r.iter().enumerate() {
                m.memory.write32(p + i as u32 * 4, *v as u32).unwrap();
            }
        }
        let decode = |m: &Machine| import_request(m, "RBOCOM", Some("IDirectDrawSurface7::Blt"));
        assert!(matches!(decode(&m).unwrap(),
            (Request::DrawSurfacePresent { destination_rect, source_rect, .. }, 24)
            if destination_rect == dst && source_rect == src));
        for (index, value) in [(1, 0), (2, 0), (3, 0), (4, 1), (5, HEADER),
                                (1, 0xfffffff8), (3, 0xfffffff8)] {
            m.memory.write32(m.regs[4] + 4 + index * 4, value).unwrap();
            assert!(decode(&m).is_err());
            m.memory.write32(m.regs[4] + 4 + index * 4, good[index as usize]).unwrap();
        }
    }
    #[test]
    fn client_geometry_requires_writable_full_destination_and_keeps_signed_coordinates() {
        let mut m = fixture();
        m.memory.write32(m.regs[4] + 4, 0x10004).unwrap();
        m.memory.write32(m.regs[4] + 8, HEADER).unwrap();
        m.memory.write32(HEADER, (-20i32) as u32).unwrap();
        m.memory.write32(HEADER + 4, 30).unwrap();
        assert!(matches!(import_request(&m,"USER32.DLL",Some("ClientToScreen")).unwrap(),
            (Request::ClientPointToScreen { point: [-20, 30], .. },8)));
        for name in ["ClientToScreen", "GetClientRect"] {
            for dest in [crate::machine::INPUT_BASE, 0xfffffff8] {
                m.memory.write32(m.regs[4] + 8, dest).unwrap();
                assert!(import_request(&m,"USER32.DLL",Some(name)).is_err());
            }
        }
    }
    #[test]
    fn source_thread_creation_validates_registered_target_flags_stack_and_id_destination() {
        let mut memory = Memory::default();
        memory
            .map(0x500000, 0x1000, Permission::ReadWrite, "own class", &[])
            .unwrap();
        let mut m = Machine::from_image(memory, vec![], b"", false).unwrap();
        let good = [0u32, 0, 0x417f20, 0x500000, 0, 0x500300];
        for (i, v) in good.iter().enumerate() {
            m.memory.write32(m.regs[4] + 4 + i as u32 * 4, *v).unwrap();
        }
        assert!(matches!(
            import_request(&m, "KERNEL32.dll", Some("CreateThread")),
            Ok((
                Request::CreateAotThread {
                    entry: 0x417f20,
                    ..
                },
                24
            ))
        ));
        for (index, value) in [
            (0, 0x500000),
            (1, 4096),
            (2, 0x417f21),
            (3, 0),
            (3, crate::machine::INPUT_BASE),
            (4, 4),
            (5, crate::machine::INPUT_BASE),
        ] {
            m.memory.write32(m.regs[4] + 4 + index * 4, value).unwrap();
            assert!(import_request(&m, "KERNEL32.dll", Some("CreateThread")).is_err());
            m.memory
                .write32(m.regs[4] + 4 + index * 4, good[index as usize])
                .unwrap();
        }
    }
    #[test]
    fn initial_render_reset_rejects_other_states_stages_and_nonnull_textures() {
        let mut m = fixture();
        m.memory.write32(m.regs[4] + 8, 52).unwrap();
        m.memory.write32(m.regs[4] + 12, 0).unwrap();
        assert!(matches!(
            import_request(&m, "RBOCOM", Some("IDirect3DDevice7::SetRenderState")),
            Ok((Request::Direct3DDisableStencil { .. }, 12))
        ));
        for (state, value) in [(52, 2), (4, 0), (53, 0)] {
            m.memory.write32(m.regs[4] + 8, state).unwrap();
            m.memory.write32(m.regs[4] + 12, value).unwrap();
            assert!(
                import_request(&m, "RBOCOM", Some("IDirect3DDevice7::SetRenderState")).is_err()
            );
        }
        m.memory.write32(m.regs[4] + 8, 0).unwrap();
        m.memory.write32(m.regs[4] + 12, 0).unwrap();
        assert!(matches!(
            import_request(&m, "RBOCOM", Some("IDirect3DDevice7::SetTexture")),
            Ok((Request::Direct3DClearTexture { .. }, 12))
        ));
        for (stage, texture) in [(1, 0), (0, HEADER)] {
            m.memory.write32(m.regs[4] + 8, stage).unwrap();
            m.memory.write32(m.regs[4] + 12, texture).unwrap();
            assert!(import_request(&m, "RBOCOM", Some("IDirect3DDevice7::SetTexture")).is_err());
        }
    }
    #[test]
    fn transform_and_viewport_own_values_reject_bad_ranges_pointers_and_selectors() {
        let mut m = fixture();
        m.memory.write(HEADER, &[0; 64]).unwrap();
        m.memory.write32(m.regs[4] + 8, 1).unwrap();
        m.memory.write32(m.regs[4] + 12, HEADER).unwrap();
        assert!(matches!(
            import_request(&m, "RBOCOM", Some("IDirect3DDevice7::SetTransform")),
            Ok((Request::Direct3DSetTransform { state: 1, .. }, 12))
        ));
        m.memory.write32(HEADER + 4, 0x7fc00000).unwrap();
        assert!(import_request(&m, "RBOCOM", Some("IDirect3DDevice7::SetTransform")).is_err());
        m.memory.write32(HEADER + 4, 0).unwrap();
        m.memory.write32(m.regs[4] + 8, 256).unwrap();
        assert!(import_request(&m, "RBOCOM", Some("IDirect3DDevice7::SetTransform")).is_err());
        m.memory.write32(m.regs[4] + 8, 1).unwrap();
        m.memory.write32(m.regs[4] + 12, 0xfffffff0).unwrap();
        assert!(import_request(&m, "RBOCOM", Some("IDirect3DDevice7::SetTransform")).is_err());
        m.memory.write32(m.regs[4] + 8, HEADER).unwrap();
        m.memory.write32(HEADER + 20, 1f32.to_bits()).unwrap();
        assert!(matches!(
            import_request(&m, "RBOCOM", Some("IDirect3DDevice7::SetViewport")),
            Ok((Request::Direct3DSetViewport { .. }, 8))
        ));
        for (near, far) in [
            (0x7fc00000, 1f32.to_bits()),
            (1f32.to_bits(), 0),
            ((-1f32).to_bits(), 1f32.to_bits()),
        ] {
            m.memory.write32(HEADER + 16, near).unwrap();
            m.memory.write32(HEADER + 20, far).unwrap();
            assert!(import_request(&m, "RBOCOM", Some("IDirect3DDevice7::SetViewport")).is_err());
        }
    }
    #[test]
    fn surface_creation_validates_descriptor_aggregation_and_guest_destination() {
        let mut m = fixture();
        m.memory.write(HEADER, &[0; 124]).unwrap();
        m.memory.write32(HEADER, 124).unwrap();
        m.memory
            .write32(m.regs[4] + 12, crate::machine::STACK_BASE)
            .unwrap();
        m.memory.write32(m.regs[4] + 16, 0).unwrap();
        assert!(matches!(
            import_request(&m, "RBOCOM", Some("IDirectDraw7::CreateSurface")),
            Ok((Request::CreateDrawSurface { .. }, 16))
        ));
        m.memory.write32(HEADER + 36, 1).unwrap();
        assert!(import_request(&m, "RBOCOM", Some("IDirectDraw7::CreateSurface")).is_err());
        m.memory.write32(HEADER + 36, 0).unwrap();
        m.memory.write32(m.regs[4] + 16, 1).unwrap();
        assert!(import_request(&m, "RBOCOM", Some("IDirectDraw7::CreateSurface")).is_err());
        m.memory.write32(m.regs[4] + 16, 0).unwrap();
        m.memory.write32(m.regs[4] + 12, 0).unwrap();
        assert!(import_request(&m, "RBOCOM", Some("IDirectDraw7::CreateSurface")).is_err());
    }
    #[test]
    fn opening_boundary_accepts_source_path_and_preserves_cdecl_and_stdcall() {
        let mut m = fixture();
        m.memory.map(0x2652800, 0x300, Permission::ReadWrite, "own movie fixture", &[]).unwrap();
        m.memory.write(HEADER, b".\\Data\\Movie\\opening.mpg\0").unwrap();
        m.memory.write32(m.regs[4] + 4, 0x26528d0).unwrap();
        m.memory.write32(m.regs[4] + 8, HEADER).unwrap();
        let (request, pop) = import_request(&m, "KERNEL32.dll", Some("lstrcpyA")).unwrap();
        assert_eq!(pop, 8);
        let Request::CopyOpeningPath { bytes } = request else { panic!("Wrong path-copy boundary") };
        m.memory.write(0x26528d0, &bytes).unwrap();
        m.memory.write32(0x26528cc, 0x10004).unwrap();
        assert!(matches!(import_request(&m, "RBOMOVIE", Some("Start")).unwrap(), (Request::StartOpening { window: 0x10004, .. }, 0)));
        assert!(matches!(import_request(&m, "RBOMOVIE", Some("Poll")).unwrap(), (Request::PollOpening, 0)));
        assert!(matches!(import_request(&m, "RBOMOVIE", Some("Stop")).unwrap(), (Request::StopOpening, 0)));
        for invalid in [b"../opening.mpg\0".as_slice(), b"C:\\opening.mpg\0", b"DATA/Movie/other.mpg\0"] {
            m.memory.write(0x26528d0, invalid).unwrap();
            assert!(import_request(&m, "RBOMOVIE", Some("Start")).is_err());
        }
        m.memory.write32(m.regs[4] + 4, HEADER).unwrap();
        assert!(import_request(&m, "KERNEL32.dll", Some("lstrcpyA")).is_err());
    }

    #[test]
    fn demo_replay_formatter_preserves_cdecl_return_and_rejects_unsafe_output() {
        let mut m = fixture();
        let format = HEADER + 0x40;
        m.memory.write(format, b".\\Data\\SaveData\\DemoReplay%02d.rep\0").unwrap();
        m.memory.write32(m.regs[4] + 4, HEADER).unwrap();
        m.memory.write32(m.regs[4] + 8, format).unwrap();
        for index in 0..=6 {
            m.memory.write32(m.regs[4] + 12, index).unwrap();
            let (request, pop) = import_request(&m, "USER32.dll", Some("wsprintfA")).unwrap();
            assert_eq!(pop, 0);
            assert!(matches!(request, Request::FormatDemoReplay { destination: HEADER, index: i } if i==index));
            let reply = format_demo_replay(HEADER, index).unwrap();
            let expected = format!(".\\Data\\SaveData\\DemoReplay{index:02}.rep\0");
            assert_eq!(reply.value, expected.len() as u32 - 1);
            assert_eq!(reply.writes[0].bytes, expected.as_bytes());
        }
        for invalid in [7, u32::MAX] {
            m.memory.write32(m.regs[4] + 12, invalid).unwrap();
            assert!(import_request(&m, "USER32.dll", Some("wsprintfA")).is_err());
        }
        m.memory.write32(m.regs[4] + 12, 0).unwrap();
        for bad_destination in [format, HEADER+0xF8, 0xBAD00000] {
            m.memory.write32(m.regs[4] + 4, bad_destination).unwrap();
            assert!(import_request(&m, "USER32.dll", Some("wsprintfA")).is_err());
        }
    }

    #[test]
    fn sound_play_distinguishes_menu_one_shot_and_looping_without_accepting_other_flags() {
        let mut m=fixture();
        for (i,v) in [crate::com32::OBJECT_BASE,0,0,0].iter().enumerate(){m.memory.write32(m.regs[4]+4+i as u32*4,*v).unwrap();}
        let decode=|m:&Machine|import_request(m,"RBOCOM",Some("IDirectSoundBuffer::Play"));
        assert!(matches!(decode(&m).unwrap(),(Request::PlaySoundBufferOnce{..},16)));
        m.memory.write32(m.regs[4]+16,1).unwrap();
        assert!(matches!(decode(&m).unwrap(),(Request::PlaySoundBuffer{..},16)));
        for flags in [2,4,0xffffffff]{m.memory.write32(m.regs[4]+16,flags).unwrap();assert!(decode(&m).is_err());}
        m.memory.write32(m.regs[4]+16,0).unwrap();
        m.memory.write32(m.regs[4]+8,1).unwrap();assert!(decode(&m).is_err());
        m.memory.write32(m.regs[4]+8,0).unwrap();m.memory.write32(m.regs[4]+12,1).unwrap();assert!(decode(&m).is_err());
    }
    #[test]
    fn resource_filename_formats_preserve_ansi_cdecl_and_buffer_boundaries() {
        let mut m = fixture();
        const INPUT: u32 = 0x72000000;
        m.memory.map(INPUT, 0x2000, Permission::ReadWrite, "own resource filename inputs", &[]).unwrap();
        let destination = INPUT + 0x400;
        let stem_address = INPUT + 0x100;
        m.memory.write32(m.regs[4]+4,destination).unwrap();
        m.memory.write32(m.regs[4]+8,INPUT).unwrap();
        m.memory.write32(m.regs[4]+12,stem_address).unwrap();
        let initial_sp = m.regs[4];
        for format in [b"%s.dat\0", b"%s.fob\0"] {
            m.memory.write(INPUT,format).unwrap();
            for stem in [b"".to_vec(),b"Data\\Chara\\synthetic".to_vec(),vec![0x82,0xa0,b'%',b's'],vec![b'x';255]] {
                m.memory.write(stem_address,&[stem.as_slice(),b"\0"].concat()).unwrap();
                let (request,pop)=import_request(&m,"USER32.dll",Some("wsprintfA")).unwrap();
                assert_eq!(pop,0);assert_eq!(m.regs[4],initial_sp);
                let Request::FormatTwoStrings{destination:out,first,second}=request else {panic!("Wrong resource request")};
                assert_eq!(out,destination);assert_eq!(first,stem);assert_eq!(second,&format[2..6]);
                let reply=format_two_strings(out,&first,&second).unwrap();
                assert_eq!(reply.value,stem.len() as u32+4);
                assert_eq!(reply.writes[0].bytes,[stem.as_slice(),&format[2..6],b"\0"].concat());
                assert_eq!(reply.writes[0].address,destination);
            }
            m.memory.write(stem_address,&vec![b'x';256]).unwrap();
            assert!(import_request(&m,"USER32.dll",Some("wsprintfA")).is_err());
            m.memory.write(stem_address,b"safe\0").unwrap();
            for bad_destination in [INPUT,stem_address,INPUT+0x1fff,0] {
                m.memory.write32(m.regs[4]+4,bad_destination).unwrap();
                assert!(import_request(&m,"USER32.dll",Some("wsprintfA")).is_err());
            }
            m.memory.write32(m.regs[4]+4,destination).unwrap();
        }
        m.memory.write(INPUT,b"%s.exe\0").unwrap();
        assert!(import_request(&m,"USER32.dll",Some("wsprintfA")).is_err());
        assert!(m.services.is_empty());
    }

    #[test]
    fn path_extension_request_checks_stdcall_storage_and_separate_inputs() {
        let mut m=fixture();
        const INPUT:u32=0x72000000;
        const EXT:u32=INPUT+0x400;
        m.memory.map(INPUT,0x1000,Permission::ReadWrite,"own path-extension fixture",&[]).unwrap();
        m.memory.write(INPUT,b"Data\\synthetic.dat\0").unwrap();
        m.memory.write(EXT,b".fob\0").unwrap();
        m.memory.write32(m.regs[4]+4,INPUT).unwrap();
        m.memory.write32(m.regs[4]+8,EXT).unwrap();
        let before=m.memory.read(INPUT,260).unwrap().to_vec();
        let sp=m.regs[4];
        let decode=|m:&Machine|import_request(m,"Shlwapi.dll",Some("PathRenameExtensionA"));
        let (request,pop)=decode(&m).unwrap();
        assert_eq!(pop,8);assert_eq!(m.regs[4],sp);
        assert!(matches!(request,Request::RenamePathExtension{address:INPUT,ref path,ref extension} if path==b"Data\\synthetic.dat" && extension==b".fob"));
        assert_eq!(m.memory.read(INPUT,260).unwrap(),before);
        m.memory.write32(sp+8,INPUT).unwrap();assert!(decode(&m).is_err());
        m.memory.write32(sp+8,EXT).unwrap();
        m.memory.write(INPUT,&vec![b'x';260]).unwrap();assert!(decode(&m).is_err());
        m.memory.write(INPUT,b"a.dat\0").unwrap();
        m.memory.write(EXT,&vec![b'x';260]).unwrap();assert!(decode(&m).is_err());
        m.memory.write(EXT,b".fob\0").unwrap();
        m.memory.map(0x73000000,260,Permission::ReadOnly,"own readonly filename",b"a.dat\0").unwrap();
        for invalid in [0,0x73000000,INPUT+0xf10] {
            m.memory.write32(sp+4,invalid).unwrap();assert!(decode(&m).is_err());
        }
        assert!(m.services.is_empty());
    }

    #[test]
    fn literal_crt_format_needs_no_variadic_argument_and_preserves_ansi() {
        let mut m=fixture();
        const INPUT:u32=0x72000000;
        const OUTPUT:u32=INPUT+0x100;
        const SP:u32=0x73000000;
        m.memory.map(INPUT,0x1000,Permission::ReadWrite,"own literal command fixture",&[]).unwrap();
        // Exactly return address + two arguments: an arg2 read is unmapped.
        m.memory.map(SP,12,Permission::ReadWrite,"own two-argument stack",&[]).unwrap();
        m.regs[4]=SP;
        m.memory.write32(SP+4,OUTPUT).unwrap();m.memory.write32(SP+8,INPUT).unwrap();
        for literal in [b"set_command_check_data".to_vec(),vec![],vec![0x82,0xa0],vec![b'x';63]] {
            m.memory.write(INPUT,&[literal.as_slice(),b"\0"].concat()).unwrap();
            let (request,pop)=import_request(&m,"RBOCRT",Some("FormatTitleBackground")).unwrap();
            assert_eq!(pop,0);assert_eq!(m.regs[4],SP);
            let Request::FormatTwoStrings{destination,first,second}=request else {panic!("Wrong literal request")};
            assert_eq!(destination,OUTPUT);assert_eq!(first,literal);assert!(second.is_empty());
            let reply=format_two_strings(destination,&first,&second).unwrap();
            assert_eq!(reply.value,literal.len() as u32);
            assert_eq!(reply.writes[0].bytes,[literal.as_slice(),b"\0"].concat());
        }
        m.memory.write(INPUT,&vec![b'x';64]).unwrap();
        assert!(import_request(&m,"RBOCRT",Some("FormatTitleBackground")).is_err());
        m.memory.write(INPUT,b"literal\0").unwrap();
        for bad in [INPUT,INPUT+2,INPUT+0xfff,0] {
            m.memory.write32(SP+4,bad).unwrap();
            assert!(import_request(&m,"RBOCRT",Some("FormatTitleBackground")).is_err());
        }
        assert!(m.services.is_empty());
    }

    #[test]
    fn large_resource_read_request_uses_shared_cap_and_requires_valid_storage() {
        let mut m=fixture();
        const DATA:u32=0x72000000;
        m.memory.map(DATA,crate::files::MAX_READ_BYTES,Permission::ReadWrite,"own large read destination",&[]).unwrap();
        let sp=m.regs[4];
        for (index,value) in [0xf1000001,DATA,18_914_440,HEADER,0].into_iter().enumerate() {
            m.memory.write32(sp+4+index as u32*4,value).unwrap();
        }
        let decode=|m:&Machine|import_request(m,"KERNEL32.dll",Some("ReadFile"));
        for count in [0,8*1024*1024+1,18_914_440,crate::files::MAX_READ_BYTES] {
            m.memory.write32(sp+12,count).unwrap();
            assert!(matches!(decode(&m).unwrap(),(Request::ReadFile{count:n,..},20) if n==count));
        }
        m.memory.write32(sp+12,crate::files::MAX_READ_BYTES+1).unwrap();assert!(decode(&m).is_err());
        m.memory.write32(sp+12,18_914_440).unwrap();
        m.memory.write32(sp+20,1).unwrap();assert!(decode(&m).is_err());
        m.memory.write32(sp+20,0).unwrap();
        m.memory.write32(sp+8,DATA+1).unwrap();
        m.memory.write32(sp+12,crate::files::MAX_READ_BYTES).unwrap();assert!(decode(&m).is_err());
        m.memory.write32(sp+8,0).unwrap();assert!(decode(&m).is_err());
        assert_eq!(m.regs[4],sp);assert!(m.services.is_empty());
    }

    fn fixture() -> Machine {
        let mut memory = Memory::default();
        memory
            .map(
                HEADER,
                0x100,
                Permission::ReadWrite,
                "own format fixture",
                &[],
            )
            .unwrap();
        let mut m = Machine::from_image(memory, vec![], b"", false).unwrap();
        m.memory
            .write32(m.regs[4] + 4, crate::com32::OBJECT_BASE)
            .unwrap();
        m.memory.write32(m.regs[4] + 8, HEADER).unwrap();
        for (i, value) in [24, 16, 2, 256, 1, RECORD].iter().enumerate() {
            m.memory.write32(HEADER + 4 * i as u32, *value).unwrap();
        }
        for (i, value) in [GUID, 7, 0x8000000c, 0].iter().enumerate() {
            m.memory.write32(RECORD + 4 * i as u32, *value).unwrap();
        }
        m.memory.write(GUID, &crate::com32::GUID_KEYBOARD).unwrap();
        m
    }
    fn decode(m: &Machine) -> Result<(Request, u32)> {
        import_request(m, "RBOCOM", Some("IDirectInputDevice8A::SetDataFormat"))
    }
    #[test]
    fn input_format_is_owned_and_guid_null_is_preserved() {
        let mut m = fixture();
        let (request, cleanup) = decode(&m).unwrap();
        m.memory.write(GUID, &[0; 16]).unwrap();
        match request {
            Request::SetInputDataFormat {
                objects, data_size, ..
            } => {
                assert_eq!(cleanup, 8);
                assert_eq!(data_size, 256);
                assert_eq!(objects[0].guid, Some(crate::com32::GUID_KEYBOARD));
                assert_eq!(objects[0].offset, 7);
            }
            _ => panic!("Wrong request"),
        }
        m.memory.write32(RECORD, 0).unwrap();
        match decode(&m).unwrap().0 {
            Request::SetInputDataFormat { objects, .. } => assert!(objects[0].guid.is_none()),
            _ => panic!("Wrong request"),
        }
    }
    #[test]
    fn buffer_property_layout_and_bounds_are_checked() {
        let mut m = fixture();
        m.memory.write32(m.regs[4] + 8, 1).unwrap();
        m.memory.write32(m.regs[4] + 12, HEADER).unwrap();
        for (index, value) in [20, 16, 0, 0, 100].iter().enumerate() {
            m.memory.write32(HEADER + 4 * index as u32, *value).unwrap();
        }
        let decode =
            |m: &Machine| import_request(m, "RBOCOM", Some("IDirectInputDevice8A::SetProperty"));
        assert!(matches!(
            decode(&m).unwrap(),
            (Request::SetInputBufferSize { count: 100, .. }, 12)
        ));
        for (address, value) in [
            (HEADER, 24),
            (HEADER + 4, 20),
            (HEADER + 8, 1),
            (HEADER + 12, 1),
            (HEADER + 16, 65537),
        ] {
            let old = m.memory.read32(address).unwrap();
            m.memory.write32(address, value).unwrap();
            assert!(decode(&m).is_err());
            m.memory.write32(address, old).unwrap();
        }
        m.memory.write32(m.regs[4] + 8, 2).unwrap();
        assert!(decode(&m).is_err());
    }
    #[test]
    fn malformed_input_format_fails_before_native_effects() {
        for (address, value) in [
            (HEADER, 32),
            (HEADER + 4, 24),
            (HEADER + 16, 1025),
            (HEADER + 12, 65537),
            (HEADER + 20, 0xfffffff8),
            (RECORD, 0xdeadbeef),
        ] {
            let mut m = fixture();
            m.memory.write32(address, value).unwrap();
            assert!(decode(&m).is_err(), "Address {address:x}");
        }
    }
    #[test]
    fn write_open_is_limited_to_source_keyconfig_abi() {
        let mut m = fixture();
        let pointer = HEADER + 0x80;
        m.memory
            .write(pointer, b".\\Data\\SaveData\\KeyConfig.cdt\0")
            .unwrap();
        for (i, value) in [pointer, 0x40000000, 2, 0, 2, 0x10000080, 0]
            .iter()
            .enumerate()
        {
            m.memory
                .write32(m.regs[4] + 4 + i as u32 * 4, *value)
                .unwrap();
        }
        let decode = |m: &Machine| import_request(m, "KERNEL32.dll", Some("CreateFileA"));
        assert!(matches!(
            decode(&m).unwrap(),
            (Request::OpenKeyConfigWrite, 28)
        ));
        m.memory
            .write(pointer, b".\\Data\\SaveData\\OtherFile.cdt\0")
            .unwrap();
        assert!(decode(&m).is_err());
    }
    #[test]
    fn configuration_write_validates_guest_buffer_and_count_pointer_before_effects() {
        let mut m = fixture();
        for (i, value) in [0xf2000001, HEADER, 4, HEADER + 0x40, 0].iter().enumerate() {
            m.memory
                .write32(m.regs[4] + 4 + i as u32 * 4, *value)
                .unwrap();
        }
        let decode = |m: &Machine| import_request(m, "KERNEL32.dll", Some("WriteFile"));
        assert!(matches!(
            decode(&m).unwrap(),
            (Request::WriteFile { .. }, 20)
        ));
        m.memory
            .write32(m.regs[4] + 16, crate::machine::INPUT_BASE)
            .unwrap();
        assert!(decode(&m).is_err());
        m.memory.write32(m.regs[4] + 16, HEADER + 0x40).unwrap();
        m.memory.write32(m.regs[4] + 12, 329).unwrap();
        assert!(decode(&m).is_err());
    }
    #[test]
    fn audio_lock_output_aliases_and_unlock_copy_are_checked() {
        let mut m = fixture();
        let set = |m: &mut Machine, args: &[u32]| {
            for (i, v) in args.iter().enumerate() {
                m.memory.write32(m.regs[4] + 4 + 4 * i as u32, *v).unwrap();
            }
        };
        let args = [
            crate::com32::OBJECT_BASE,
            0,
            100,
            HEADER,
            HEADER + 4,
            HEADER + 8,
            HEADER + 12,
            0,
        ];
        set(&mut m, &args);
        assert!(matches!(
            import_request(&m, "RBOCOM", Some("IDirectSoundBuffer::Lock")).unwrap(),
            (Request::LockSoundBuffer { .. }, 32)
        ));
        for (index, value) in [
            (3, crate::machine::INPUT_BASE),
            (4, HEADER + 2),
            (7, 1),
            (2, u32::MAX),
        ] {
            let mut invalid = args;
            invalid[index] = value;
            set(&mut m, &invalid);
            assert!(import_request(&m, "RBOCOM", Some("IDirectSoundBuffer::Lock")).is_err());
        }
        m.memory.map_audio_lock(&[1, 2, 3, 4, 5, 6]).unwrap();
        set(
            &mut m,
            &[
                crate::com32::OBJECT_BASE,
                crate::audio::LOCK_SHADOW,
                4,
                crate::audio::LOCK_SHADOW + 4,
                2,
            ],
        );
        let (request, cleanup) =
            import_request(&m, "RBOCOM", Some("IDirectSoundBuffer::Unlock")).unwrap();
        assert_eq!(cleanup, 20);
        m.memory.write(crate::audio::LOCK_SHADOW, &[0; 6]).unwrap();
        assert!(
            matches!(request,Request::UnlockSoundBuffer {first_bytes,second_bytes,..}
            if first_bytes==[1,2,3,4] && second_bytes==[5,6])
        );
        set(
            &mut m,
            &[
                crate::com32::OBJECT_BASE,
                crate::audio::LOCK_SHADOW,
                4,
                0xfffffff0,
                32,
            ],
        );
        assert!(import_request(&m, "RBOCOM", Some("IDirectSoundBuffer::Unlock")).is_err());
    }
    #[test]
    fn thread_query_and_sound_notification_pointer_contracts() {
        let mut m = fixture();
        let args = |m: &mut Machine, values: &[u32]| {
            for (i, v) in values.iter().enumerate() {
                m.memory.write32(m.regs[4] + 4 + i as u32 * 4, *v).unwrap();
            }
        };
        args(&mut m, &[0x19000000, HEADER]);
        assert!(matches!(
            import_request(&m, "KERNEL32.dll", Some("GetExitCodeThread")).unwrap(),
            (Request::GetAotThreadExitCode { .. }, 8)
        ));
        args(&mut m, &[0x19000000, crate::machine::INPUT_BASE]);
        assert!(import_request(&m, "KERNEL32.dll", Some("GetExitCodeThread")).is_err());
        m.memory
            .write(HEADER, &crate::com32::IID_SOUND_NOTIFY)
            .unwrap();
        args(&mut m, &[crate::com32::OBJECT_BASE, HEADER, HEADER + 0x40]);
        assert!(matches!(
            import_request(&m, "RBOCOM", Some("IDirectSoundBuffer::QueryInterface")).unwrap(),
            (Request::QuerySoundNotify { .. }, 12)
        ));
        m.memory.write32(HEADER, 0).unwrap();
        assert!(import_request(&m, "RBOCOM", Some("IDirectSoundBuffer::QueryInterface")).is_err());
        m.memory.write(HEADER, &[0xff; 24]).unwrap();
        args(&mut m, &[crate::com32::OBJECT_BASE, 3, HEADER]);
        let (owned, cleanup) = import_request(
            &m,
            "RBOCOM",
            Some("IDirectSoundNotify::SetNotificationPositions"),
        )
        .unwrap();
        assert_eq!(cleanup, 12);
        m.memory.write(HEADER, &[0; 24]).unwrap();
        assert!(
            matches!(owned,Request::SetSoundNotifications { positions,.. } if positions==vec![[u32::MAX,u32::MAX];3])
        );
        for count in [0, 4, u32::MAX] {
            args(&mut m, &[crate::com32::OBJECT_BASE, count, HEADER]);
            assert!(import_request(
                &m,
                "RBOCOM",
                Some("IDirectSoundNotify::SetNotificationPositions")
            )
            .is_err());
        }
        args(&mut m, &[crate::com32::OBJECT_BASE, 3, 0xfffffff8]);
        assert!(import_request(
            &m,
            "RBOCOM",
            Some("IDirectSoundNotify::SetNotificationPositions")
        )
        .is_err());
    }
    #[test]
    fn secondary_sound_copies_pcm_and_checks_both_pointer_boundaries() {
        let mut m = fixture();
        m.memory.write(HEADER, &[0; 36]).unwrap();
        for (offset, value) in [(0, 36), (4, 0x101e8), (8, 58800), (16, HEADER + 0x80)] {
            m.memory.write32(HEADER + offset, value).unwrap();
        }
        let pcm = [
            1, 0, 2, 0, 0x44, 0xac, 0, 0, 0x10, 0xb1, 2, 0, 4, 0, 16, 0, 0, 0,
        ];
        m.memory.write(HEADER + 0x80, &pcm).unwrap();
        for (i, value) in [crate::com32::OBJECT_BASE, HEADER, HEADER + 0x40, 0]
            .iter()
            .enumerate()
        {
            m.memory
                .write32(m.regs[4] + 4 + i as u32 * 4, *value)
                .unwrap();
        }
        let decode =
            |m: &Machine| import_request(m, "RBOCOM", Some("IDirectSound8::CreateSoundBuffer"));
        let (request, cleanup) = decode(&m).unwrap();
        assert_eq!(cleanup, 16);
        m.memory.write(HEADER + 0x80, &[0; 18]).unwrap();
        match request {
            Request::CreateSecondarySoundBuffer { pcm: copied, .. } => {
                assert_eq!(copied.format, pcm);
                assert_eq!(copied.bytes, 58800);
            }
            _ => panic!("Expected secondary buffer"),
        }
        assert!(decode(&m).is_err());
        m.memory.write(HEADER + 0x80, &pcm).unwrap();
        for (address, value) in [
            (HEADER + 16, 0xfffffff8),
            (HEADER + 4, 0x101e9),
            (HEADER + 12, 1),
            (HEADER + 20, 1),
            (m.regs[4] + 12, crate::machine::INPUT_BASE),
            (m.regs[4] + 16, 1),
        ] {
            let old = m.memory.read32(address).unwrap();
            m.memory.write32(address, value).unwrap();
            assert!(decode(&m).is_err());
            m.memory.write32(address, old).unwrap();
        }
    }
    #[test]
    fn primary_sound_descriptor_and_destination_reject_unverified_native_inputs() {
        let mut m = fixture();
        m.memory.write(HEADER, &[0; 36]).unwrap();
        m.memory.write32(HEADER, 36).unwrap();
        m.memory.write32(HEADER + 4, 1).unwrap();
        for (i, value) in [crate::com32::OBJECT_BASE, HEADER, HEADER + 0x40, 0]
            .iter()
            .enumerate()
        {
            m.memory
                .write32(m.regs[4] + 4 + i as u32 * 4, *value)
                .unwrap();
        }
        let decode =
            |m: &Machine| import_request(m, "RBOCOM", Some("IDirectSound8::CreateSoundBuffer"));
        assert!(matches!(
            decode(&m).unwrap(),
            (Request::CreatePrimarySoundBuffer { .. }, 16)
        ));
        // Each descriptor word is part of the verified ABI, including unused GUID.
        for offset in (0..36).step_by(4) {
            let old = m.memory.read32(HEADER + offset).unwrap();
            m.memory.write32(HEADER + offset, old ^ 2).unwrap();
            assert!(decode(&m).is_err());
            m.memory.write32(HEADER + offset, old).unwrap();
        }
        for (address, value) in [
            (m.regs[4] + 16, 1),
            (m.regs[4] + 12, crate::machine::INPUT_BASE),
            (m.regs[4] + 8, 0xfffffff0),
        ] {
            let old = m.memory.read32(address).unwrap();
            m.memory.write32(address, value).unwrap();
            assert!(decode(&m).is_err());
            m.memory.write32(address, old).unwrap();
        }
    }
    #[test]
    fn stage_chip_format_checks_exact_name_bounds_and_destination() {
        let mut m=fixture();
        m.memory.write(HEADER,b".\\Data\\CG\\StageSelect\\st_sel_chip%02d.img\0").unwrap();
        for (i,value) in [HEADER+128,HEADER,1].into_iter().enumerate() {
            m.memory.write32(m.regs[4]+4+i as u32*4,value).unwrap();
        }
        for index in [1,9,10,99] {
            m.memory.write32(m.regs[4]+12,index).unwrap();
            let (request,cleanup)=import_request(&m,"RBOCRT",Some("FormatTitleBackground")).unwrap();
            assert_eq!(cleanup,0);
            let Request::FormatTwoStrings{destination,first,second}=request else {panic!("Expected exact stage chip formatting request")};
            let reply=format_two_strings(destination,&first,&second).unwrap();
            let mut expected=format!(".\\Data\\CG\\StageSelect\\st_sel_chip{index:02}.img").into_bytes();
            let length=expected.len() as u32;expected.push(0);
            assert_eq!(reply.value,length);assert_eq!(reply.writes.len(),1);
            assert_eq!(reply.writes[0].address,HEADER+128);assert_eq!(reply.writes[0].bytes,expected);
        }
        for index in [0,100,u32::MAX] {
            m.memory.write32(m.regs[4]+12,index).unwrap();
            assert!(import_request(&m,"RBOCRT",Some("FormatTitleBackground")).is_err());
        }
        m.memory.write32(m.regs[4]+12,1).unwrap();
        for destination in [HEADER,crate::machine::INPUT_BASE,0xfffffff0] {
            m.memory.write32(m.regs[4]+4,destination).unwrap();
            assert!(import_request(&m,"RBOCRT",Some("FormatTitleBackground")).is_err());
        }
    }
    #[test]
    fn stage_script_format_checks_name_bounds_and_memory_before_effects() {
        let mut m=fixture();
        let format=b".\\data\\Script\\Stage%02d.fob\0";
        m.memory.write(HEADER,format).unwrap();
        for (i,value) in [HEADER+128,HEADER,1].into_iter().enumerate() {
            m.memory.write32(m.regs[4]+4+i as u32*4,value).unwrap();
        }
        for index in [1,9,10,99] {
            m.memory.write32(m.regs[4]+12,index).unwrap();
            let (request,cleanup)=import_request(&m,"RBOCRT",Some("FormatTitleBackground")).unwrap();
            assert_eq!(cleanup,0); // sprintf is cdecl: source cleans the stack.
            let Request::FormatTwoStrings{destination,first,second}=request else {panic!("Expected stage path")};
            let reply=format_two_strings(destination,&first,&second).unwrap();
            let expected=format!(".\\data\\Script\\Stage{index:02}.fob\0").into_bytes();
            assert_eq!(reply.value,expected.len() as u32-1);
            assert_eq!(reply.writes.len(),1);
            assert_eq!(reply.writes[0].address,HEADER+128);
            assert_eq!(reply.writes[0].bytes,expected);
        }
        for index in [0,100,u32::MAX] {
            m.memory.write32(m.regs[4]+12,index).unwrap();
            assert!(import_request(&m,"RBOCRT",Some("FormatTitleBackground")).is_err());
        }
        m.memory.write32(m.regs[4]+12,1).unwrap();
        for destination in [HEADER,HEADER+1,crate::machine::INPUT_BASE,0xfffffff0] {
            m.memory.write32(m.regs[4]+4,destination).unwrap();
            assert!(import_request(&m,"RBOCRT",Some("FormatTitleBackground")).is_err());
            assert_eq!(m.memory.c_string(HEADER,64).unwrap(),&format[..format.len()-1]);
        }
        m.memory.write32(m.regs[4]+4,HEADER+128).unwrap();
        for unknown in [b".\\data\\Script\\Stage%03d.fob\0".as_slice(),b".\\data\\Script\\Stage%02u.fob\0"] {
            m.memory.write(HEADER,unknown).unwrap();
            assert!(import_request(&m,"RBOCRT",Some("FormatTitleBackground")).is_err());
        }
    }
    #[test]
    fn title_format_rejects_unknown_formats_indices_and_unsafe_destinations() {
        let mut m = fixture();
        m.memory
            .write(HEADER, b".\\Data\\CG\\Title\\Title_Bg\\title_bg%03d.img\0")
            .unwrap();
        for (i, value) in [HEADER + 128, HEADER, 1].iter().enumerate() {
            m.memory
                .write32(m.regs[4] + 4 + i as u32 * 4, *value)
                .unwrap();
        }
        let decode = |m: &Machine| import_request(m, "RBOCRT", Some("FormatTitleBackground"));
        assert!(matches!(
            decode(&m).unwrap(),
            (Request::FormatTitleBackground { index: 1, .. }, 0)
        ));
        for index in [0, 101, u32::MAX] {
            m.memory.write32(m.regs[4] + 12, index).unwrap();
            assert!(decode(&m).is_err());
        }
        m.memory.write32(m.regs[4] + 12, 1).unwrap();
        for destination in [HEADER, crate::machine::INPUT_BASE, 0xfffffff0] {
            m.memory.write32(m.regs[4] + 4, destination).unwrap();
            assert!(decode(&m).is_err());
        }
        m.memory.write32(m.regs[4] + 4, HEADER + 128).unwrap();
        m.memory.write(HEADER, b"%n\0").unwrap();
        assert!(decode(&m).is_err());
    }
    #[test]fn character_mutations_decode_only_exact_slots_and_reviewed_attributes(){
        let mut m=fixture();let sp=m.regs[4];m.memory.write(HEADER,b".\\Data\\SaveData\\chr_data02.sav\0").unwrap();
        m.memory.write32(sp+4,HEADER).unwrap();m.memory.write32(sp+8,0x80).unwrap();
        assert!(matches!(import_request(&m,"KERNEL32.dll",Some("SetFileAttributesA")).unwrap(),(Request::SetCharacterAttributes{slot:2,attributes:0x80},8)));
        assert!(matches!(import_request(&m,"KERNEL32.dll",Some("DeleteFileA")).unwrap(),(Request::DeleteCharacter{slot:2},4)));
        m.memory.write32(sp+8,1).unwrap();assert!(import_request(&m,"KERNEL32.dll",Some("SetFileAttributesA")).is_err());
        for path in [b".\\Data\\SaveData\\..\\chr_data02.sav\0".as_slice(),b"C:\\Data\\SaveData\\chr_data02.sav\0",b".\\Data\\SaveData\\TARanking.sav\0"]{
            m.memory.write(HEADER,path).unwrap();assert!(import_request(&m,"KERNEL32.dll",Some("DeleteFileA")).is_err());
        }
    }
    #[test]
    fn ranking_top_exports_use_only_the_two_local_replay_names() {
        let mut m = fixture();
        let sp = m.regs[4];
        for (i, value) in [HEADER, 0x40000000, 2, 0, 2, 0x10000080, 0].into_iter().enumerate() {
            m.memory.write32(sp + 4 + i as u32 * 4, value).unwrap();
        }
        for ext in ["sav", "sim"] {
            let path = format!(".\\Data\\SaveData\\TARankingTop.{ext}\0");
            m.memory.write(HEADER, path.as_bytes()).unwrap();
            let (request, pop) = import_request(&m, "KERNEL32.dll", Some("CreateFileA")).unwrap();
            assert_eq!(pop, 28);
            assert!(matches!(request, Request::OpenReplayWrite { name }
                if name == format!("TARankingTop.{ext}")));
        }
        for file in ["TARanking.sav", "TARankingTop.rep", "TARankingTop.sav:stream",
                     "..\\TARankingTop.sav", "TARankingTop01.sim"] {
            let path = format!(".\\Data\\SaveData\\{file}\0");
            m.memory.write(HEADER, path.as_bytes()).unwrap();
            assert!(import_request(&m, "KERNEL32.dll", Some("CreateFileA")).is_err());
        }
    }
    #[test]fn replay_write_open_keeps_exact_create_flags_and_only_its_own_write_size_cap(){
        let mut m=fixture();m.memory.write(HEADER,b".\\Data\\SaveData\\Replay.rep\0").unwrap();let sp=m.regs[4];
        for(i,v)in[HEADER,0x40000000,2,0,2,0x10000080,0].into_iter().enumerate(){m.memory.write32(sp+4+i as u32*4,v).unwrap();}
        let(r,pop)=import_request(&m,"KERNEL32.dll",Some("CreateFileA")).unwrap();assert!(matches!(r,Request::OpenReplayWrite{name}if name=="Replay.rep"));assert_eq!(pop,28);
        m.memory.write32(sp+12,1).unwrap();assert!(import_request(&m,"KERNEL32.dll",Some("CreateFileA")).is_err());
        m.memory.map(0x72000000,2*1024*1024,crate::Permission::ReadWrite,"own replay bytes",&[]).unwrap();
        for(i,v)in[0xf7000001,0x72000000,1_300_388,HEADER+128,0].into_iter().enumerate(){m.memory.write32(sp+4+i as u32*4,v).unwrap();}
        let(r,pop)=import_request(&m,"KERNEL32.dll",Some("WriteFile")).unwrap();assert_eq!(pop,20);assert!(matches!(r,Request::WriteFile{bytes,..}if bytes.len()==1_300_388));
        m.memory.write32(sp+4,0xf6000001).unwrap();assert!(import_request(&m,"KERNEL32.dll",Some("WriteFile")).is_err());m.memory.write32(sp+4,0xf7000001).unwrap();m.memory.write32(sp+20,1).unwrap();assert!(import_request(&m,"KERNEL32.dll",Some("WriteFile")).is_err());
    }
    #[test]
    fn replay_slot_formats_keep_cdecl_exact_paths_bounds_and_memory_guards(){
        let mut m=fixture();let input=0x72000000;
        m.memory.map(input,1024,crate::Permission::ReadWrite,"own replay format fixture",&[]).unwrap();
        let sp=m.regs[4];
        for suffix in["rep","sim"]{
            let format=format!(".\\Data\\SaveData\\Replay%02d.{suffix}\0");m.memory.write(input,format.as_bytes()).unwrap();
            for index in 0..=99{
                for(i,v)in[input+256,input,index].into_iter().enumerate(){m.memory.write32(sp+4+i as u32*4,v).unwrap();}
                let(request,cleanup)=import_request(&m,"RBOCRT",Some("FormatTitleBackground")).unwrap();
                let Request::FormatTwoStrings{destination,first,second}=request else{panic!("Wrong request")};
                assert_eq!(cleanup,0);assert_eq!(destination,input+256);assert!(second.is_empty());
                assert_eq!(first,format!(".\\Data\\SaveData\\Replay{index:02}.{suffix}").as_bytes());
                let reply=format_two_strings(destination,&first,&second).unwrap();assert_eq!(reply.writes[0].bytes.last(),Some(&0));assert_eq!(reply.value,first.len()as u32);assert_eq!(m.regs[4],sp);
            }
            for index in[100,u32::MAX]{m.memory.write32(sp+12,index).unwrap();assert!(import_request(&m,"RBOCRT",Some("FormatTitleBackground")).is_err());}
            m.memory.write32(sp+12,0).unwrap();
            for destination in[input,input+4,crate::machine::INPUT_BASE,u32::MAX-8]{m.memory.write32(sp+4,destination).unwrap();assert!(import_request(&m,"RBOCRT",Some("FormatTitleBackground")).is_err());}
        }
        m.memory.write32(sp+4,input+256).unwrap();m.memory.write(input,b".\\Data\\SaveData\\Replay%03d.rep\0").unwrap();assert!(import_request(&m,"RBOCRT",Some("FormatTitleBackground")).is_err());assert!(m.services.is_empty());
    }
    #[test]
    fn game_cg_format_keeps_two_arguments_cdecl_and_checked_destination() {
        let mut m=fixture();let input=0x72000000;
        m.memory.map(input,1024,crate::Permission::ReadWrite,"own format fixture",&[]).unwrap();
        m.memory.write(input,b".\\Data\\SaveData\\GameCG%02d_%02d.cg\0").unwrap();
        let sp=m.regs[4];
        for (a,b,valid) in [(0,2,true),(99,99,true),(100,1,false),(0,u32::MAX,false)] {
            for(i,v)in [input+256,input,a,b].into_iter().enumerate(){m.memory.write32(sp+4+i as u32*4,v).unwrap();}
            let result=import_request(&m,"RBOCRT",Some("FormatTitleBackground"));assert_eq!(result.is_ok(),valid);
            if valid {let(Request::FormatTwoStrings{destination,first,second},pop)=result.unwrap()else{panic!("Wrong request")};assert_eq!(pop,0);assert_eq!(destination,input+256);assert!(second.is_empty());assert_eq!(first,format!(".\\Data\\SaveData\\GameCG{a:02}_{b:02}.cg").as_bytes());}
            assert_eq!(m.regs[4],sp);
        }
        m.memory.write32(sp+4,input).unwrap();m.memory.write32(sp+12,0).unwrap();m.memory.write32(sp+16,2).unwrap();
        assert!(import_request(&m,"RBOCRT",Some("FormatTitleBackground")).is_err());assert!(m.services.is_empty());
    }
    #[test]
    fn start_scene_paths_keep_cdecl_bounds_nul_and_memory_guards() {
        let mut m=fixture();
        for (format,limit,skill) in [
            (&b".\\Data\\CG\\CharaSel\\skill_name%02d.img\0"[..],3,true),
            (&b".\\Data\\SaveData\\chr_data%02d.sav\0"[..],15,false),
        ] {
            m.memory.write(HEADER,format).unwrap();
            for index in 1..=limit {
                for (n,value) in [HEADER+128,HEADER,index].into_iter().enumerate() {
                    m.memory.write32(m.regs[4]+4+n as u32*4,value).unwrap();
                }
                let (request,cleanup)=import_request(&m,"RBOCRT",Some("FormatTitleBackground")).unwrap();
                assert_eq!(cleanup,0);
                let reply=match request {
                    Request::FormatCharacterSkillName {destination,index} if skill=>format_character_skill_name(destination,index).unwrap(),
                    Request::FormatCharacterDataPath {destination,index} if !skill=>format_character_data_path(destination,index).unwrap(),
                    _=>panic!("Wrong scene format request"),
                };
                let expected=if skill {format!(".\\Data\\CG\\CharaSel\\skill_name{index:02}.img\0")}
                    else {format!(".\\Data\\SaveData\\chr_data{index:02}.sav\0")};
                assert_eq!(reply.writes[0].bytes,expected.as_bytes());assert_eq!(reply.value as usize,expected.len()-1);
            }
            for index in [0,limit+1,u32::MAX] {
                m.memory.write32(m.regs[4]+12,index).unwrap();
                assert!(import_request(&m,"RBOCRT",Some("FormatTitleBackground")).is_err());
            }
            m.memory.write32(m.regs[4]+12,1).unwrap();
            for destination in [HEADER,crate::machine::INPUT_BASE,0xfffffff0] {
                m.memory.write32(m.regs[4]+4,destination).unwrap();
                assert!(import_request(&m,"RBOCRT",Some("FormatTitleBackground")).is_err());
            }
        }
    }
    #[test]
    fn intro_formatter_checks_its_own_indices_and_output_boundary() {
        fn args(m: &mut Machine, values: &[u32]) {
            for (i, value) in values.iter().enumerate() {
                m.memory
                    .write32(m.regs[4] + 4 + i as u32 * 4, *value)
                    .unwrap();
            }
        }
        let mut m = fixture();
        m.memory
            .write(HEADER, b".\\Data\\CG\\Title\\Boot\\caution%02d.Img\0")
            .unwrap();
        let decode = |m: &Machine| import_request(m, "RBOCRT", Some("FormatTitleBackground"));
        for index in [1, 2] {
            args(&mut m, &[HEADER + 128, HEADER, index]);
            assert!(
                matches!(decode(&m).unwrap().0,Request::FormatIntroCaution{index:i,..} if i==index)
            );
        }
        for index in [0, 3, u32::MAX] {
            args(&mut m, &[HEADER + 128, HEADER, index]);
            assert!(decode(&m).is_err());
        }
        for target in [HEADER, crate::machine::INPUT_BASE, u32::MAX - 8] {
            args(&mut m, &[target, HEADER, 1]);
            assert!(decode(&m).is_err());
        }
    }
    #[test]
    fn ranking_open_only_accepts_verified_path_and_source_readwrite_abi() {
        let mut m = fixture();
        m.memory
            .write(HEADER, b".\\Data\\SaveData\\TARanking.sav\0")
            .unwrap();
        for (i, value) in [HEADER, 0xc0000000, 0, 0, 4, 0x10000080, 0]
            .iter()
            .enumerate()
        {
            m.memory
                .write32(m.regs[4] + 4 + i as u32 * 4, *value)
                .unwrap();
        }
        let decode = |m: &Machine| import_request(m, "KERNEL32.dll", Some("CreateFileA"));
        assert!(matches!(
            decode(&m).unwrap(),
            (Request::OpenLocalRanking { truncate: false }, 28)
        ));
        m.memory.write32(m.regs[4] + 20, 2).unwrap();
        assert!(matches!(
            decode(&m).unwrap(),
            (Request::OpenLocalRanking { truncate: true }, 28)
        ));
        m.memory.write32(m.regs[4] + 12, 2).unwrap();
        assert!(decode(&m).is_err());
        m.memory.write32(m.regs[4] + 12, 0).unwrap();
        m.memory
            .write(HEADER, b".\\Data\\SaveData\\OtherFile.sav\0")
            .unwrap();
        assert!(decode(&m).is_err());
    }
}

#[cfg(test)]mod script_lookup_diagnostic_tests{
 use super::*;
 #[test]fn signed_script_diagnostics_keep_literal_markup_cdecl_and_memory_guards(){
  let mut m=Machine::from_image(crate::Memory::default(),vec![],b"",false).unwrap();let input=0x72000000;let out=input+128;
  m.memory.map(input,256,crate::Permission::ReadWrite,"own diagnostic strings",&[]).unwrap();let sp=m.regs[4];
  for format in [br"%d\\r".as_slice(),br"%d,%d\\r".as_slice()]{
   let mut bytes=format.to_vec();bytes.push(0);m.memory.write(input,&bytes).unwrap();
   for first in [i32::MIN,-1,0,255,i32::MAX]{for second in [i32::MIN,-1,0,255,i32::MAX]{
    for(i,v)in[out,input,first as u32,second as u32].into_iter().enumerate(){m.memory.write32(sp+4+i as u32*4,v).unwrap();}
    let (request,pop)=import_request(&m,"USER32.dll",Some("wsprintfA")).unwrap();
    let Request::FormatTwoStrings{destination,first:actual,second:tail}=request else{panic!("Wrong diagnostic request")};
    let mut expected=if format==br"%d,%d\\r"{format!("{first},{second}").into_bytes()}else{first.to_string().into_bytes()};expected.extend_from_slice(br"\\r");
    assert_eq!(pop,0);assert_eq!(destination,out);assert_eq!(actual,expected);assert!(tail.is_empty());assert_eq!(m.regs[4],sp);
    let reply=format_two_strings(destination,&actual,&tail).unwrap();assert_eq!(reply.value,expected.len()as u32);expected.push(0);assert_eq!(reply.writes[0].bytes,expected);
   }}
   for destination in [input,input+1,crate::machine::INPUT_BASE,0xfffffff8]{
    m.memory.write32(sp+4,destination).unwrap();assert!(import_request(&m,"USER32.dll",Some("wsprintfA")).is_err());
   }
  }
  m.memory.write32(sp+4,out).unwrap();
  for bad in [b"%n\0".as_slice(),br"%d,%d\r".as_slice(),b"%d,%d\n\0".as_slice()]{
   let mut bytes=bad.to_vec();bytes.push(0);m.memory.write(input,&bytes).unwrap();assert!(import_request(&m,"USER32.dll",Some("wsprintfA")).is_err());
  }
 }
}

#[cfg(test)]
mod character_stats_tests {
    use super::*;

    #[test]
    fn portrait_paths_preserve_original_spelling_and_cdecl() {
        let mut m = Machine::from_image(crate::Memory::default(), vec![], b"", false).unwrap();
        let fmt = 0x72000000;
        let name = fmt + 64;
        let out = fmt + 128;
        m.memory.map(fmt, 512, crate::Permission::ReadWrite, "portrait fixture", &[]).unwrap();
        m.memory.write(fmt, b".\\Data\\CG\\Result\\Result_bustup\\result_%s.img\0").unwrap();
        let sp = m.regs[4];
        m.memory.write32(sp + 4, out).unwrap();
        m.memory.write32(sp + 8, fmt).unwrap();
        m.memory.write32(sp + 12, name).unwrap();
        let decode = |m: &Machine| import_request(m, "USER32.dll", Some("wsprintfA"));
        for job in ["novice", "swordman", "archer", "magician", "merchant", "acolyte", "thief"] {
            for sex in ["m", "f"] {
                m.memory.write(name, format!("{job}_{sex}\0").as_bytes()).unwrap();
                let (request, pop) = decode(&m).unwrap();
                let Request::FormatTwoStrings { destination, first, second } = request else {
                    panic!("Unexpected portrait formatter")
                };
                assert_eq!((pop, destination), (0, out));
                let expected = format!(".\\Data\\CG\\Result\\Result_bustup\\result_{job}_{sex}.img\0");
                let reply = format_two_strings(destination, &first, &second).unwrap();
                assert_eq!(reply.value as usize, expected.len() - 1);
                assert_eq!(reply.writes[0].bytes, expected.as_bytes());
            }
        }
        for dest in [fmt, name, u32::MAX - 1] {
            m.memory.write32(sp + 4, dest).unwrap();
            assert!(decode(&m).is_err());
        }
        m.memory.write32(sp + 4, out).unwrap();
        m.memory.write(name, b"..\\other\0").unwrap();
        assert!(decode(&m).is_err());
    }
}
