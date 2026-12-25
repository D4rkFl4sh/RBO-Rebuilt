//! Bounded DirectInput8A setup/state services; guest buffers never become pointers.
use super::{Reply, Request, Result, Session};
use rbo_runtime::com32;
use std::{collections::BTreeMap, ffi::c_void, ptr};
use windows_sys::Win32::{
    Foundation::FreeLibrary,
    System::LibraryLoader::{GetProcAddress, LoadLibraryExA, LOAD_LIBRARY_SEARCH_SYSTEM32},
};
// Launcher bindings use Windows joystick slots 0..15 and XInput slots 16..19.
// Mirror RboKeyCapture.Poll. Only poll slots actually assigned by the player.
#[link(name = "winmm")]
unsafe extern "system" {
    fn joyGetPosEx(id: u32, info: *mut u32) -> u32;
}

fn pad_bits(slot: usize) -> u64 {
    if slot >= 16 {
        type Read = unsafe extern "system" fn(u32, *mut u32) -> u32;
        static READ: std::sync::OnceLock<Option<Read>> = std::sync::OnceLock::new();
        // SAFETY: resolve the system DLL only and retain it for process lifetime.
        let Some(read) = READ.get_or_init(|| unsafe {
            let module = LoadLibraryExA(c"xinput1_4.dll".as_ptr().cast(), ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
            if module.is_null() { return None; }
            GetProcAddress(module, c"XInputGetState".as_ptr().cast())
                .map(|f| std::mem::transmute::<_, Read>(f))
        }) else { return 0 };
        let mut x = [0u32; 4];
        // SAFETY: XINPUT_STATE is 16 bytes, DWORD aligned.
        if unsafe { read((slot - 16) as u32, x.as_mut_ptr()) } != 0 { return 0; }
        let mut bits = u64::from(x[1] & 0xffff);
        for i in 0..2 {
            if (x[1] >> (16 + 8*i)) & 255 > 100 { bits |= 1 << (16+i); }
        }
        for i in 0..4 {
            let v = (x[2+i/2] >> (16*(i%2))) as i16;
            if v.unsigned_abs() > 18000 { bits |= 1 << (32+2*i+usize::from(v>0)); }
        }
        return bits;
    }
    let mut j = [0u32; 13];
    j[0] = 52;
    j[1] = 255;
    // SAFETY: JOYINFOEX consists of 13 DWORDs with size and flags initialized.
    if unsafe { joyGetPosEx(slot as u32, j.as_mut_ptr()) } != 0 { return 0; }
    let mut bits = u64::from(j[8]);
    for (i, &v) in j[2..8].iter().enumerate() {
        if !(14768..=50768).contains(&v) { bits |= 1 << (32+2*i+usize::from(v>32768)); }
    }
    if j[10] < 36000 {
        let d = ((j[10]+2250)/4500)%8;
        bits |= 1 << (44+d/2);
        if d%2 != 0 { bits |= 1 << (44+(d/2+1)%4); }
    }
    bits
}

// A controller API exposes state, not a physical switch timestamp. Measure
// the host read and delivery cost, and report the preceding poll interval
// as the observation window for newly pressed mapped controls.
#[derive(Clone, Copy, Default)]
struct PadObservation {
    mapped: u64,
    sampled: Option<std::time::Instant>,
}

thread_local! {
    static PAD_OBSERVATIONS: std::cell::RefCell<[PadObservation; 20]> =
        std::cell::RefCell::new([PadObservation::default(); 20]);
}

fn apply_pads(keys: &mut [u8]) {
    static MAP: std::sync::OnceLock<Vec<(usize, usize, u32)>> = std::sync::OnceLock::new();
    let bindings = MAP.get_or_init(|| {
        std::env::var("RBO_PAD_MAP").unwrap_or_default().split(',').take(24).filter_map(|s| {
            let mut fields = s.split(':');
            let scan: usize = fields.next()?.parse().ok()?;
            let slot: usize = fields.next()?.parse().ok()?;
            let bit: u32 = fields.next()?.parse().ok()?;
            ((232..256).contains(&scan) && slot < 20 && bit < 48 && fields.next().is_none())
                .then_some((scan, slot, bit))
        }).collect()
    });
    static DIAGNOSTICS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let diagnostics = *DIAGNOSTICS.get_or_init(|| {
        let enabled = std::env::var_os("RBO_INPUT_DIAGNOSTICS").as_deref()
            == Some(std::ffi::OsStr::new("1"));
        if enabled {
            rbo_diagnostics::line(format_args!(
                "RBO_INPUT controller_latency={} measurement=host_poll_to_guest_reply physical_timestamp=unavailable",
                if bindings.is_empty() { "no_mapped_controller" } else { "enabled" }
            ));
        }
        enabled
    });
    if bindings.is_empty() { return; }
    let mut states = [None; 20];
    let mut observations = [None; 20];
    let mut mapped = [0u64; 20];
    for &(scan, slot, bit) in bindings {
        let bits = *states[slot].get_or_insert_with(|| {
            if !diagnostics { return pad_bits(slot); }
            let started = std::time::Instant::now();
            let state = pad_bits(slot);
            observations[slot] = Some((started, std::time::Instant::now()));
            state
        });
        if bits & (1 << bit) != 0 {
            keys[scan] |= 0x80;
            mapped[slot] |= 1 << bit;
        }
    }
    if diagnostics {
        let ready = std::time::Instant::now();
        PAD_OBSERVATIONS.with(|previous| {
            let mut previous = previous.borrow_mut();
            for (slot, observation) in observations.iter().enumerate() {
                let Some((started, sampled)) = *observation else { continue };
                let prior = &mut previous[slot];
                let pressed = mapped[slot] & !prior.mapped;
                if let Some(last) = prior.sampled {
                    if pressed != 0 {
                        rbo_diagnostics::line(format_args!(
                            "RBO_INPUT controller_press_count={} api_read_ms={:.3} observed_to_guest_reply_ms={:.3} poll_window_ms={:.3}",
                            pressed.count_ones(),
                            sampled.duration_since(started).as_secs_f64() * 1000.0,
                            ready.duration_since(sampled).as_secs_f64() * 1000.0,
                            sampled.duration_since(last).as_secs_f64() * 1000.0
                        ));
                    }
                }
                *prior = PadObservation { mapped: mapped[slot], sampled: Some(sampled) };
            }
        });
    }
}

#[repr(C)]
struct Guid {
    first: u32,
    second: u16,
    third: u16,
    last: [u8; 8],
}
const IID: Guid = Guid {
    first: 0xbf798030,
    second: 0x483a,
    third: 0x4da2,
    last: [0xaa, 0x99, 0x5d, 0x64, 0xed, 0x36, 0x97, 0],
};
type CreateDevice =
    unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void, *mut c_void) -> i32;
type Create =
    unsafe extern "system" fn(*mut c_void, u32, *const Guid, *mut *mut c_void, *mut c_void) -> i32;
#[repr(C)]
struct NativeObjectFormat {
    guid: *const Guid,
    offset: u32,
    kind: u32,
    flags: u32,
}
#[repr(C)]
struct NativeFormat {
    size: u32,
    object_size: u32,
    flags: u32,
    data_size: u32,
    count: u32,
    objects: *const NativeObjectFormat,
}
#[repr(C)]
struct DwordProperty {
    size: u32,
    header_size: u32,
    object: u32,
    how: u32,
    value: u32,
}
// Stable owned storage survives SetDataFormat and remains until device Release.
// The source 0x47B4E4 format is resolved field by field, not replaced by an SDK default.
struct PreparedFormat {
    _guids: Vec<Option<Box<Guid>>>,
    _objects: Vec<NativeObjectFormat>,
    header: Box<NativeFormat>,
}
impl PreparedFormat {
    fn new(
        flags: u32,
        data_size: u32,
        records: &[rbo_runtime::services::InputObjectFormat],
    ) -> Self {
        let guids = records
            .iter()
            .map(|record| {
                record.guid.map(|bytes| {
                    Box::new(Guid {
                        first: u32::from_le_bytes(bytes[0..4].try_into().unwrap()),
                        second: u16::from_le_bytes(bytes[4..6].try_into().unwrap()),
                        third: u16::from_le_bytes(bytes[6..8].try_into().unwrap()),
                        last: bytes[8..16].try_into().unwrap(),
                    })
                })
            })
            .collect::<Vec<_>>();
        let objects = records
            .iter()
            .zip(&guids)
            .map(|(record, guid)| NativeObjectFormat {
                guid: guid.as_ref().map_or(ptr::null(), |g| &**g),
                offset: record.offset,
                kind: record.kind,
                flags: record.flags,
            })
            .collect::<Vec<_>>();
        let header = Box::new(NativeFormat {
            size: std::mem::size_of::<NativeFormat>() as u32,
            object_size: std::mem::size_of::<NativeObjectFormat>() as u32,
            flags,
            data_size,
            count: records.len() as u32,
            objects: if objects.is_empty() {
                ptr::null()
            } else {
                objects.as_ptr()
            },
        });
        Self {
            _guids: guids,
            _objects: objects,
            header,
        }
    }
}
struct Device {
    keyboard: bool,
    pointer: usize,
    formats: Vec<PreparedFormat>,
    acquired: bool,
    data_size: Option<u32>,
}
impl Device {
    fn release(self) -> u32 {
        if self.acquired {
            // Drop only our acquisition before relinquishing the owned reference.
            let table = unsafe { *(self.pointer as *const *const *const c_void) };
            let unacquire: unsafe extern "system" fn(*mut c_void) -> i32 =
                unsafe { std::mem::transmute(*table.add(8)) };
            unsafe {
                unacquire(self.pointer as _);
            }
        }
        // Format buffers stay alive through Unacquire and Release.
        unsafe { super::ddraw_session::release(self.pointer) }
    }
}
#[derive(Default)]
pub(super) struct InputObjects {
    pub(super) records: Vec<super::InputCallbackRecord>,
    pub(super) depth: usize,
    discovered: std::collections::BTreeSet<[u8; 16]>,
    module: usize,
    objects: BTreeMap<u32, usize>,
    devices: BTreeMap<u32, Device>,
}
impl InputObjects {
    pub(super) fn cleanup(&mut self) -> Vec<u32> {
        // Guest callbacks disabled, references discharged before CoUninitialize.
        let mut counts = vec![];
        for (_, device) in std::mem::take(&mut self.devices) {
            counts.push(device.release());
        }
        counts.extend(
            std::mem::take(&mut self.objects)
                .into_values()
                .map(|pointer| unsafe { super::ddraw_session::release(pointer) }),
        );
        if self.module != 0 {
            unsafe {
                FreeLibrary(self.module as _);
            }
            self.module = 0;
        }
        counts
    }
}
/// The launcher maps modern controllers onto DirectInput keyboard scan
/// codes. Capture player one's original configured bindings once, outside
/// the shared game state; sample the native device without writing guest RAM.
pub(super) struct OnlineInput {
    keyboard: u32,
    bindings: Vec<(usize, u16)>,
}

impl OnlineInput {
    pub(super) fn prepare(session: &Session) -> Result<Self> {
        let machine = session.machine.try_borrow_mut()?;
        let base = machine.memory.read32(0xd7bff8)?;
        let mut bindings = Vec::with_capacity(14);
        for index in 0..14u32 {
            match machine.memory.read32(base + index * 4)? {
                0 => {}
                1 => {
                    let scan = machine.memory.read32(base + 0x70 + index * 4)?;
                    let mask = machine.memory.read32(base + 0xe0 + index * 4)?;
                    if scan >= 256 || mask == 0 || mask & !0x3fff != 0 {
                        return Err("Invalid original player-one binding".into());
                    }
                    bindings.push((scan as usize, mask as u16));
                }
                _ => return Err("Online pilot requires launcher keyboard/controller bindings".into()),
            }
        }
        drop(machine);
        let keyboard = session.objects.borrow().input.devices.iter()
            .find(|(_, device)| device.keyboard && device.data_size == Some(256))
            .map(|(&id, _)| id).ok_or("Original keyboard device unavailable")?;
        Ok(Self { keyboard, bindings })
    }

    pub(super) fn sample(&self, session: &Session) -> Result<u16> {
        if !session.focused.get() { return Ok(0); }
        let request = Request::GetInputDeviceState {
            object: self.keyboard, destination: 0, initial: vec![0; 256],
        };
        let mut reply = invoke(session, &request)?;
        if (reply.value as i32) < 0 {
            let acquired = invoke(session, &Request::AcquireInputDevice { object: self.keyboard })?;
            if (acquired.value as i32) < 0 { return Ok(0); }
            reply = invoke(session, &request)?;
            if (reply.value as i32) < 0 { return Ok(0); }
        }
        let keys = &reply.writes.first().ok_or("Missing keyboard state")?.bytes;
        Ok(self.bindings.iter().fold(0, |held, &(scan, mask)| {
            if keys[scan] & 0x80 != 0 { held | mask } else { held }
        }))
    }
}

pub(super) fn invoke(session: &Session, request: &Request) -> Result<Reply> {
    match *request {
        Request::DirectInputCreate8 {
            module: token,
            destination,
        } => {
            let instance = session.host.borrow().window_resources(token, 0, 0, 0)?[0];
            if instance == 0 {
                return Err("DirectInput requires current own module instance".into());
            }
            let object = super::reserve_com_object(session)?;
            let mut module = session.objects.borrow().input.module;
            if module == 0 {
                // SAFETY: system DLL only; handle belongs to this session.
                let loaded = unsafe {
                    LoadLibraryExA(
                        c"dinput8.dll".as_ptr().cast(),
                        ptr::null_mut(),
                        LOAD_LIBRARY_SEARCH_SYSTEM32,
                    )
                };
                if loaded.is_null() {
                    return Err("System DirectInput8 library unavailable".into());
                }
                module = loaded as usize;
                session.objects.borrow_mut().input.module = module;
            }
            let address =
                unsafe { GetProcAddress(module as _, c"DirectInput8Create".as_ptr().cast()) }
                    .ok_or("DirectInput8Create export missing")?;
            let create: Create = unsafe { std::mem::transmute(address) };
            let mut native = ptr::null_mut();
            // SAFETY: own module, exact native IID and out-pointer, no aggregation.
            // No session/host/machine borrow survives the native call.
            let result =
                unsafe { create(instance as _, 0x800, &IID, &mut native, ptr::null_mut()) };
            if result >= 0 {
                if native.is_null() {
                    return Err("DirectInput succeeded with NULL interface".into());
                }
                session
                    .objects
                    .borrow_mut()
                    .input
                    .objects
                    .insert(object, native as usize);
                let mut reply =
                    Reply::with_bytes(result as u32, destination, object.to_le_bytes().to_vec());
                reply.writes.push(rbo_runtime::services::Write {
                    address: object,
                    bytes: com32::INPUT_VTABLE.to_le_bytes().to_vec(),
                });
                Ok(reply)
            } else {
                if !native.is_null() {
                    return Err("DirectInput failed with unexpected interface".into());
                }
                Ok(Reply::with_bytes(
                    result as u32,
                    destination,
                    0u32.to_le_bytes().to_vec(),
                ))
            }
        }
        Request::EnumInputDevices {
            object,
            device_class,
            callback,
            context,
            flags,
        } => enumerate(session, object, device_class, callback, context, flags),
        Request::EnumInputObjects {
            object,
            callback,
            context,
            flags,
        } => enumerate_objects(session, object, callback, context, flags),
        Request::GetInputDeviceStatus { object, guid } => {
            let pointer = *session
                .objects
                .borrow()
                .input
                .objects
                .get(&object)
                .ok_or("Unknown/released input parent")?;
            let selected = Guid {
                first: u32::from_le_bytes(guid[..4].try_into().unwrap()),
                second: u16::from_le_bytes(guid[4..6].try_into().unwrap()),
                third: u16::from_le_bytes(guid[6..8].try_into().unwrap()),
                last: guid[8..].try_into().unwrap(),
            };
            let table = unsafe { *(pointer as *const *const *const c_void) };
            let get: unsafe extern "system" fn(*mut c_void, *const Guid) -> i32 =
                unsafe { std::mem::transmute(*table.add(5)) };
            Ok(Reply::value(unsafe { get(pointer as _, &selected) } as u32))
        }
        Request::GetInputJoystickId {
            object,
            destination,
            ref initial,
        } => {
            if initial.len() != 20
                || initial[..16]
                    != [20u32, 16, 0, 0]
                        .into_iter()
                        .flat_map(u32::to_le_bytes)
                        .collect::<Vec<_>>()
            {
                return Err("Invalid joystick property buffer".into());
            }
            let pointer = session
                .objects
                .borrow()
                .input
                .devices
                .get(&object)
                .ok_or("Unknown/released input device")?
                .pointer;
            let mut property = DwordProperty {
                size: 20,
                header_size: 16,
                object: 0,
                how: 0,
                value: u32::from_le_bytes(initial[16..].try_into().unwrap()),
            };
            let table = unsafe { *(pointer as *const *const *const c_void) };
            let get: unsafe extern "system" fn(
                *mut c_void,
                *const Guid,
                *mut DwordProperty,
            ) -> i32 = unsafe { std::mem::transmute(*table.add(5)) };
            let result = unsafe { get(pointer as _, 15usize as *const Guid, &mut property) };
            let bytes = [
                property.size,
                property.header_size,
                property.object,
                property.how,
                property.value,
            ]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect();
            Ok(Reply::with_bytes(result as u32, destination, bytes))
        }
        Request::SetInputAxisRange {
            object,
            object_id,
            minimum,
            maximum,
        } => {
            #[repr(C)]
            struct Range {
                size: u32,
                header: u32,
                object: u32,
                how: u32,
                minimum: i32,
                maximum: i32,
            }
            let pointer = session
                .objects
                .borrow()
                .input
                .devices
                .get(&object)
                .ok_or("Unknown/released input device")?
                .pointer;
            let property = Range {
                size: 24,
                header: 16,
                object: object_id,
                how: 2,
                minimum,
                maximum,
            };
            let table = unsafe { *(pointer as *const *const *const c_void) };
            let set: unsafe extern "system" fn(*mut c_void, *const Guid, *const Range) -> i32 =
                unsafe { std::mem::transmute(*table.add(6)) };
            // SDK MAKEDIPROP(4), DIPH_BYID; all numeric fields explicitly marshalled.
            Ok(Reply::value(
                unsafe { set(pointer as _, 4usize as *const Guid, &property) } as u32,
            ))
        }
        Request::DirectInputCreateDevice8 {
            object,
            guid,
            destination,
        } => {
            if guid != com32::GUID_KEYBOARD
                && guid != com32::GUID_MOUSE
                && !session.objects.borrow().input.discovered.contains(&guid)
            {
                return Err("Unverified input device GUID".into());
            }
            let parent = *session
                .objects
                .borrow()
                .input
                .objects
                .get(&object)
                .ok_or("Unknown/released DirectInput parent")?;
            let object = super::reserve_com_object(session)?;
            let table = unsafe { *(parent as *const *const *const c_void) };
            let create: CreateDevice = unsafe { std::mem::transmute(*table.add(3)) };
            let selected = Guid {
                first: u32::from_le_bytes(guid[..4].try_into().unwrap()),
                second: u16::from_le_bytes(guid[4..6].try_into().unwrap()),
                third: u16::from_le_bytes(guid[6..8].try_into().unwrap()),
                last: guid[8..].try_into().unwrap(),
            };
            let mut native = ptr::null_mut();
            // SAFETY: live validated parent, native GUID/out-pointer, no aggregation.
            let result = unsafe { create(parent as _, &selected, &mut native, ptr::null_mut()) };
            if result >= 0 {
                if native.is_null() {
                    return Err("Input device success returned NULL".into());
                }
                session.objects.borrow_mut().input.devices.insert(
                    object,
                    Device {
                        keyboard: guid == com32::GUID_KEYBOARD,
                        pointer: native as usize,
                        formats: vec![],
                        acquired: false,
                        data_size: None,
                    },
                );
                let mut reply =
                    Reply::with_bytes(result as u32, destination, object.to_le_bytes().to_vec());
                reply.writes.push(rbo_runtime::services::Write {
                    address: object,
                    bytes: com32::DEVICE_VTABLE.to_le_bytes().to_vec(),
                });
                Ok(reply)
            } else {
                if !native.is_null() {
                    return Err("Input device failure returned unexpected interface".into());
                }
                Ok(Reply::with_bytes(
                    result as u32,
                    destination,
                    0u32.to_le_bytes().to_vec(),
                ))
            }
        }
        Request::DirectInputDeviceRelease { object } => {
            let device = session
                .objects
                .borrow_mut()
                .input
                .devices
                .remove(&object)
                .ok_or("Unknown/released DirectInput device")?;
            Ok(Reply::value(device.release()))
        }
        Request::AcquireInputDevice { object } | Request::UnacquireInputDevice { object } => {
            let acquiring = matches!(request, Request::AcquireInputDevice { .. });
            let pointer = session
                .objects
                .borrow()
                .input
                .devices
                .get(&object)
                .ok_or("Unknown/released input device")?
                .pointer;
            let table = unsafe { *(pointer as *const *const *const c_void) };
            let call: unsafe extern "system" fn(*mut c_void) -> i32 =
                unsafe { std::mem::transmute(*table.add(if acquiring { 7 } else { 8 })) };
            // SAFETY: live typed interface and scalar/no out-pointer arguments.
            // This does not read or record keyboard state. Preserve failure HRESULT.
            let result = unsafe { call(pointer as _) };
            if result >= 0 {
                session
                    .objects
                    .borrow_mut()
                    .input
                    .devices
                    .get_mut(&object)
                    .ok_or("Input device disappeared during acquisition")?
                    .acquired = acquiring;
            }
            Ok(Reply::value(result as u32))
        }
        Request::PollInputDevice { object } => {
            let pointer = session
                .objects
                .borrow()
                .input
                .devices
                .get(&object)
                .ok_or("Unknown/released input device")?
                .pointer;
            let table = unsafe { *(pointer as *const *const *const c_void) };
            let poll: unsafe extern "system" fn(*mut c_void) -> i32 =
                unsafe { std::mem::transmute(*table.add(25)) };
            // SAFETY: validated live interface, no output memory arguments.
            Ok(Reply::value(unsafe { poll(pointer as _) } as u32))
        }
        Request::GetInputDeviceState {
            object,
            destination,
            ref initial,
        } => {
            let objects = session.objects.borrow();
            let device = objects
                .input
                .devices
                .get(&object)
                .ok_or("Unknown/released input device")?;
            if initial.is_empty()
                || initial.len() > 65536
                || initial.len() % 4 != 0
                || device.data_size != Some(initial.len() as u32)
            {
                return Err("State does not match accepted input format".into());
            }
            let pointer = device.pointer;
            let keyboard = device.keyboard;
            drop(objects);
            // DWORD-aligned owned buffer initialized from guest: preserve native
            // partial/unchanged output on failure rather than inventing zeroes.
            let mut words = initial
                .chunks_exact(4)
                .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
                .collect::<Vec<_>>();
            let table = unsafe { *(pointer as *const *const *const c_void) };
            type GetState = unsafe extern "system" fn(*mut c_void, u32, *mut c_void) -> i32;
            let get: GetState = unsafe { std::mem::transmute(*table.add(9)) };
            // SAFETY: native aligned writable buffer of exactly the accepted size.
            let result = unsafe {
                get(
                    pointer as _,
                    initial.len() as u32,
                    words.as_mut_ptr().cast(),
                )
            };
            let mut bytes: Vec<u8> = words.into_iter().flat_map(u32::to_le_bytes).collect();
            if keyboard && result >= 0 && bytes.len() == 256 {
                apply_pads(&mut bytes);
            }
            Ok(Reply::with_bytes(result as u32, destination, bytes))
        }
        Request::SetInputDataFormat {
            object,
            flags,
            data_size,
            ref objects,
        } => {
            if objects.len() > 1024 || data_size > 65536 {
                return Err("Input format exceeds bounded host contract".into());
            }
            let pointer = session
                .objects
                .borrow()
                .input
                .devices
                .get(&object)
                .ok_or("Unknown/released input device")?
                .pointer;
            let prepared = PreparedFormat::new(flags, data_size, objects);
            let table = unsafe { *(pointer as *const *const *const c_void) };
            type SetFormat = unsafe extern "system" fn(*mut c_void, *const NativeFormat) -> i32;
            let set: SetFormat = unsafe { std::mem::transmute(*table.add(11)) };
            // SAFETY: live device; SDK layout with owned, aligned, stable nested storage.
            // No RefCell borrow spans the native method.
            let result = unsafe { set(pointer as _, &*prepared.header) };
            let mut objects = session.objects.borrow_mut();
            let device = objects
                .input
                .devices
                .get_mut(&object)
                .ok_or("Device disappeared during SetDataFormat")?;
            if result >= 0 {
                device.data_size = Some(data_size);
            }
            device.formats.push(prepared);
            Ok(Reply::value(result as u32))
        }
        Request::SetInputCooperativeLevel {
            object,
            window,
            flags,
        } => {
            // Source 0x4163C0..41641B: nonexclusive foreground (6) during
            // device creation, background (10) after applying window settings.
            // Both use our own live HWND; exclusive/system-key modes stay closed.
            if window != 0x10004 || ![6, 10].contains(&flags) {
                return Err(format!("Unverified input cooperative window/flags: window={window:08X}, flags={flags:08X}").into());
            }
            let pointer = session
                .objects
                .borrow()
                .input
                .devices
                .get(&object)
                .ok_or("Unknown/released input device")?
                .pointer;
            let hwnd = *session
                .objects
                .borrow()
                .windows
                .first()
                .ok_or("Input window not created")?;
            let table = unsafe { *(pointer as *const *const *const c_void) };
            type SetCooperative = unsafe extern "system" fn(
                *mut c_void,
                windows_sys::Win32::Foundation::HWND,
                u32,
            ) -> i32;
            let set: SetCooperative = unsafe { std::mem::transmute(*table.add(13)) };
            // SAFETY: live device and own live top-level window; no borrows cross call.
            Ok(Reply::value(
                unsafe { set(pointer as _, hwnd, flags) } as u32
            ))
        }
        Request::SetInputBufferSize { object, count } => {
            if count > 65536 {
                return Err("Input buffer count exceeds host contract".into());
            }
            let pointer = session
                .objects
                .borrow()
                .input
                .devices
                .get(&object)
                .ok_or("Unknown/released input device")?
                .pointer;
            let property = DwordProperty {
                size: 20,
                header_size: 16,
                object: 0,
                how: 0,
                value: count,
            };
            let table = unsafe { *(pointer as *const *const *const c_void) };
            type SetProperty =
                unsafe extern "system" fn(*mut c_void, *const Guid, *const DwordProperty) -> i32;
            let set: SetProperty = unsafe { std::mem::transmute(*table.add(6)) };
            // SAFETY: SDK MAKEDIPROP(1) is the special DIPROP_BUFFERSIZE identifier,
            // not a dereferenced GUID address. DIPROPDWORD has identical x86/x64 layout.
            Ok(Reply::value(
                unsafe { set(pointer as _, 1usize as *const Guid, &property) } as u32,
            ))
        }
        Request::DirectInputRelease { object } => {
            let native = session
                .objects
                .borrow_mut()
                .input
                .objects
                .remove(&object)
                .ok_or("Unknown/released IDirectInput8A")?;
            Ok(Reply::value(unsafe {
                super::ddraw_session::release(native)
            }))
        }
        _ => Err("DirectInput method outside bounded interface creation".into()),
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;
    #[test]
    fn native_format_layout_and_nested_storage_match_sdk_x64() {
        assert_eq!(std::mem::size_of::<DwordProperty>(), 20);
        assert_eq!(std::mem::offset_of!(DwordProperty, value), 16);
        assert_eq!(std::mem::size_of::<NativeFormat>(), 32);
        assert_eq!(std::mem::offset_of!(NativeFormat, objects), 24);
        assert_eq!(std::mem::size_of::<NativeObjectFormat>(), 24);
        assert_eq!(std::mem::offset_of!(NativeObjectFormat, offset), 8);
        let record = rbo_runtime::services::InputObjectFormat {
            guid: Some(com32::GUID_KEYBOARD),
            offset: 3,
            kind: 0x8000000c,
            flags: 0,
        };
        let prepared = PreparedFormat::new(2, 256, &[record]);
        assert_eq!(prepared.header.objects, prepared._objects.as_ptr());
        assert_eq!(
            prepared._objects[0].guid,
            &**prepared._guids[0].as_ref().unwrap() as *const Guid
        );
        // Heap allocations remain stable even when their owner is moved.
        let moved = Box::new(prepared);
        assert_eq!(moved.header.objects, moved._objects.as_ptr());
        assert_eq!(moved._guids[0].as_ref().unwrap().first, 0x6f1d2b61);
    }
}

// Group: synchronous native enumeration -> registered AOT callback 0x416190.
// GUIDs/names are value bytes. Native callback/context pointers never enter guest.
struct EnumContext<'a> {
    session: &'a Session,
    target: u32,
    context: u32,
    calls: u32,
    size: u32,
    error: Option<String>,
}
const SCRATCH: u32 = 0x77000000;
unsafe extern "system" fn enum_callback(instance: *const u8, context: *mut c_void) -> i32 {
    // SAFETY: EnumDevices calls synchronously with the exact stack context below.
    let context = unsafe { &mut *(context as *mut EnumContext) };
    let session = context.session;
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<u32> {
        if instance.is_null() {
            return Err("NULL input enumeration instance".into());
        }
        // SDK DIDEVICEINSTANCEA is 580 bytes, pointer-free and same x86/x64 layout.
        let size = unsafe { std::ptr::read_unaligned(instance.cast::<u32>()) };
        if size != context.size {
            return Err("Unverified input instance layout".into());
        }
        if context.calls >= 128 {
            return Err("Input enumeration callback budget exhausted".into());
        }
        context.calls += 1;
        let bytes = unsafe { std::slice::from_raw_parts(instance, context.size as usize) }.to_vec();
        let depth = session.objects.borrow().input.depth;
        if depth + session.frames.borrow().len() >= 32 {
            return Err("Input callback depth exhausted".into());
        }
        let address = SCRATCH + depth as u32 * 0x1000;
        let guid = bytes[4..20]
            .try_into()
            .map_err(|_| "Invalid instance GUID")?;
        session.machine.borrow_mut().memory.map(
            address,
            context.size,
            rbo_runtime::Permission::ReadOnly,
            "input callback instance",
            &bytes,
        )?;
        if context.size == 580 {
            session.objects.borrow_mut().input.discovered.insert(guid);
        }
        let record = session.objects.borrow().input.records.len();
        let sequence = super::callback_sequence(session);
        session
            .objects
            .borrow_mut()
            .input
            .records
            .push(super::InputCallbackRecord {
                sequence,
                owner_call: session.active_calls.borrow().last().copied().unwrap_or(0),
                target: context.target,
                args: [address, context.context],
                instance: bytes,
                depth,
                value: None,
            });
        session.objects.borrow_mut().input.depth += 1;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<u32> {
            let saved = session
                .machine
                .borrow_mut()
                .begin_callback(context.target, &[address, context.context])?;
            let execution = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                super::drive(session, rbo_runtime::machine::CALLBACK_RETURN)
            }))
            .unwrap_or_else(|_| Err("Panic in input AOT callback".into()));
            let value = session
                .machine
                .borrow_mut()
                .end_callback(saved, execution.is_ok());
            execution?;
            let value = value?;
            if value > 1 {
                return Err("Input callback returned non-BOOL enumeration decision".into());
            }
            Ok(value)
        }))
        .unwrap_or_else(|_| Err("Panic at input callback boundary".into()));
        session.objects.borrow_mut().input.depth -= 1;
        let cleanup = session
            .machine
            .borrow_mut()
            .memory
            .unmap_readonly(address, context.size);
        if let Ok(value) = result {
            session.objects.borrow_mut().input.records[record].value = Some(value);
        }
        cleanup?;
        result
    }))
    .unwrap_or_else(|_| Err("Panic while marshalling input enumeration".into()));
    match outcome {
        Ok(value) => value as i32,
        Err(error) => {
            context.error = Some(error);
            0
        }
    }
}
fn enumerate(
    session: &Session,
    object: u32,
    device_class: u32,
    callback: u32,
    context: u32,
    flags: u32,
) -> Result<Reply> {
    if device_class != 4 || flags != 1 || callback != 0x416190 {
        return Err("Unverified enumeration class/flags/callback".into());
    }
    let pointer = *session
        .objects
        .borrow()
        .input
        .objects
        .get(&object)
        .ok_or("Unknown/released input parent")?;
    let table = unsafe { *(pointer as *const *const *const c_void) };
    type Enumerate = unsafe extern "system" fn(
        *mut c_void,
        u32,
        unsafe extern "system" fn(*const u8, *mut c_void) -> i32,
        *mut c_void,
        u32,
    ) -> i32;
    let enumerate: Enumerate = unsafe { std::mem::transmute(*table.add(4)) };
    let mut context = EnumContext {
        session,
        target: callback,
        context,
        calls: 0,
        size: 580,
        error: None,
    };
    // SAFETY: live interface, native ABI callback and synchronous own context;
    // no machine/objects/host borrow crosses into the API.
    let result = unsafe {
        enumerate(
            pointer as _,
            device_class,
            enum_callback,
            &mut context as *mut _ as _,
            flags,
        )
    };
    if let Some(error) = context.error {
        return Err(error);
    }
    Ok(Reply::value(result as u32))
}

#[cfg(test)]
mod callback_tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    fn dispatch(m: &mut rbo_runtime::Machine) -> Result<rbo_runtime::Flow> {
        if m.pc != 0x401000 {
            return Err("Unknown own callback target".into());
        }
        let p = m.memory.read32(m.regs[4] + 4)?;
        assert!(m.memory.write32(p, 0).is_err());
        let value = m.memory.read32(p + 4)?;
        m.memory.write32(rbo_runtime::machine::STACK_BASE, value)?;
        m.flags = 0xad7;
        m.fpu.control = 0xf7f;
        m.regs[0] = value & 1;
        Ok(rbo_runtime::Flow::Return(8))
    }
    fn session() -> Session {
        Session {
            next_call: Cell::new(1),
            active_calls: RefCell::new(vec![42]),
            queued: RefCell::new(BTreeMap::new()),
            replies: RefCell::new(vec![]),
            machine: rbo_runtime::shared::SharedMachine::new(
                rbo_runtime::Machine::from_image(
                    rbo_runtime::Memory::default(),
                    vec![],
                    b"",
                    false,
                )
                .unwrap(),
            ),
            host: RefCell::new(crate::NativeHost::new(None).unwrap()),
            dispatch,
            target: 0,
            active: Cell::new(true),
            frames: RefCell::new(vec![]),
            failure: RefCell::new(None),
            application: true,
            deadline: None,
            manual_menu: false,
            windowed_placement: Cell::new(None),
            manual_closed: std::cell::Cell::new(false),
            focused: std::cell::Cell::new(true),
            objects: RefCell::new(Default::default()),
            callback_messages: RefCell::new(vec![]),
            records: RefCell::new(vec![]),
        }
    }
    #[test]
    fn native_callback_maps_values_restores_cpu_and_expires_pointer() {
        let session = session();
        let mut bytes = [0u32; 145];
        bytes[0] = 580;
        let before = {
            let m = session.machine.borrow();
            (m.regs, m.pc, m.flags, m.fpu.control)
        };
        for (size, decision) in [(580, 0), (580, 1), (316, 1)] {
            bytes[0] = size;
            bytes[1] = decision + 2;
            let mut context = EnumContext {
                session: &session,
                target: 0x401000,
                context: 0x1234,
                calls: 0,
                size,
                error: None,
            };
            // Own pointer-free native fixture, no game data/physical input required.
            assert_eq!(
                unsafe { enum_callback(bytes.as_ptr().cast(), &mut context as *mut _ as _) },
                decision as i32
            );
            assert!(context.error.is_none());
            assert_eq!(context.calls, 1);
            let m = session.machine.borrow();
            assert_eq!((m.regs, m.pc, m.flags, m.fpu.control), before);
            assert!(m.memory.read(SCRATCH, 580).is_err());
            assert_eq!(
                m.memory.read32(rbo_runtime::machine::STACK_BASE).unwrap(),
                decision + 2
            );
        }
        let o = session.objects.borrow();
        assert_eq!(o.input.depth, 0);
        assert_eq!(o.input.records.len(), 3);
        assert_eq!(o.input.records[0].owner_call, 42);
    }
    #[test]
    fn native_callback_faults_stop_enumeration_and_restore_state() {
        let session = session();
        let before = {
            let m = session.machine.borrow();
            (m.regs, m.pc, m.flags)
        };
        let mut bytes = [0u32; 145];
        bytes[0] = 580;
        let mut context = EnumContext {
            session: &session,
            target: 0xdeadbeef,
            context: 0,
            calls: 0,
            size: 580,
            error: None,
        };
        assert_eq!(
            unsafe { enum_callback(bytes.as_ptr().cast(), &mut context as *mut _ as _) },
            0
        );
        assert!(context.error.is_some());
        let m = session.machine.borrow();
        assert_eq!((m.regs, m.pc, m.flags), before);
        assert!(m.memory.read(SCRATCH, 580).is_err());
        assert_eq!(session.objects.borrow().input.depth, 0);
    }
}

fn enumerate_objects(
    session: &Session,
    object: u32,
    callback: u32,
    context: u32,
    flags: u32,
) -> Result<Reply> {
    if callback != 0x416800 || flags != 3 {
        return Err("Unverified object enumeration callback/flags".into());
    }
    let pointer = session
        .objects
        .borrow()
        .input
        .devices
        .get(&object)
        .ok_or("Unknown/released input device")?
        .pointer;
    let table = unsafe { *(pointer as *const *const *const c_void) };
    type Enumerate = unsafe extern "system" fn(
        *mut c_void,
        unsafe extern "system" fn(*const u8, *mut c_void) -> i32,
        *mut c_void,
        u32,
    ) -> i32;
    let call: Enumerate = unsafe { std::mem::transmute(*table.add(4)) };
    let mut context = EnumContext {
        session,
        target: callback,
        context,
        calls: 0,
        size: 316,
        error: None,
    };
    let result = unsafe {
        call(
            pointer as _,
            enum_callback,
            &mut context as *mut _ as _,
            flags,
        )
    };
    if let Some(error) = context.error {
        return Err(error);
    }
    Ok(Reply::value(result as u32))
}
