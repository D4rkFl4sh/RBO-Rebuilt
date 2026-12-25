//! Group: default system DirectSound factory/cooperation. Primary and checked PCM secondary buffers; no playback.
use super::{Reply, Request, Result, Session};
use std::{
    collections::BTreeMap,
    ffi::c_void,
    ptr,
    sync::{Arc, Mutex},
};
use windows_sys::Win32::{
    Foundation::FreeLibrary,
    System::LibraryLoader::{GetProcAddress, LoadLibraryExA, LOAD_LIBRARY_SEARCH_SYSTEM32},
};
type NotificationEvents = Arc<Mutex<Option<crate::sync::AudioEvents>>>;
type NotificationPositions = Arc<Mutex<Vec<[u32;2]>>>;
/// Native platform adaptation only: the source BGM buffer lacks GLOBALFOCUS,
/// unlike its SFX buffer. Keep source requests/formats/loop flags untouched.
fn secondary_flags(source:u32,manual:bool)->Result<u32>{
    if ![0x101e8,0x180e0].contains(&source){return Err("Unreviewed secondary sound buffer flags".into());}
    Ok(if manual{source|0x8000}else{source})
}
struct SoundModule(usize);
impl Drop for SoundModule {
    fn drop(&mut self) {
        unsafe {
            FreeLibrary(self.0 as _);
        }
    }
}
type SharedBuffer = Arc<Mutex<Buffer>>;
// The source Stop routine polls native thread completion, but a worker may still
// be dropping its host lease. Wait outside the VM/object/PCM locks; never invent
// a Release count or recycle a buffer still referenced by a worker.
fn await_unique<T>(mut shared:Arc<T>,timeout:std::time::Duration)->std::result::Result<T,Arc<T>>{
    let until=std::time::Instant::now()+timeout;
    loop{match Arc::try_unwrap(shared){Ok(value)=>return Ok(value),Err(live)=>shared=live,}
        if std::time::Instant::now()>=until{return Err(shared);}
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

#[cfg(test)] mod failed_worker_tests {
    use super::*;
    #[repr(C)] struct Fake {table:*const usize,stops:u32,unlocks:u32,releases:u32,hr:i32}
    unsafe extern "system" fn stop(p:*mut c_void)->i32 {let f=unsafe{&mut *p.cast::<Fake>()};f.stops+=1;f.hr}
    unsafe extern "system" fn release(p:*mut c_void)->u32 {let f=unsafe{&mut *p.cast::<Fake>()};f.releases+=1;0}
    unsafe extern "system" fn unlock(p:*mut c_void,_a:*mut c_void,na:u32,_b:*mut c_void,nb:u32)->i32 {assert_eq!((na,nb),(8,0));let f=unsafe{&mut *p.cast::<Fake>()};f.unlocks+=1;0}
    #[test] fn failed_worker_stops_loop_and_releases_only_its_own_shadow() {
        let mut table=[0usize;20];table[2]=release as *const () as usize;table[18]=stop as *const () as usize;table[19]=unlock as *const () as usize;
        for hr in [0,-1] {
            let mut fake=Fake{table:table.as_ptr(),stops:0,unlocks:0,releases:0,hr};let pointer=&mut fake as *mut _ as usize;
            let machine=rbo_runtime::shared::SharedMachine::new(rbo_runtime::Machine::from_image(rbo_runtime::Memory::default(),vec![],b"",false).unwrap());
            let other=machine.borrow_mut().memory.lease_audio_lock(&[7;8]).unwrap();let own=machine.borrow_mut().memory.lease_audio_lock(&[9;8]).unwrap();assert_ne!(own,other);
            let library=unsafe{LoadLibraryExA(c"dsound.dll".as_ptr().cast(),ptr::null_mut(),LOAD_LIBRARY_SEARCH_SYSTEM32)};assert!(!library.is_null());let module=Arc::new(SoundModule(library as usize));
            let buffer=Arc::new(Mutex::new(Buffer{pointer,bytes:8,master_volume:100,source_volume:0,sample_group:0,positions:Arc::new(Mutex::new(Vec::new())),events:Arc::new(Mutex::new(None)),locked:Some(BufferLock{shadow_base:own,first:1,second:0,first_len:8,second_len:0}),_device:Arc::new(DeviceLease{pointer,_module:module.clone()}),_module:module}));
            let audio=ThreadAudioHost{object:0x76000000,buffer:buffer.clone(),machine:machine.clone()};
            assert_eq!(audio.stop_failed_worker().is_ok(),hr==0);assert_eq!((fake.stops,fake.unlocks),(1,1));
            assert!(machine.borrow().memory.read(own,8).is_err());assert_eq!(machine.borrow().memory.read(other,8).unwrap(),[7;8]);assert!(buffer.lock().unwrap().locked.is_none());
            drop(audio);drop(buffer);assert_eq!(fake.releases,2);
        }
    }
}
// A worker may outlive the UI's sound map. Keep the device, not merely its DLL,
// alive until the last buffer/notification has completed native Release.
struct DeviceLease {pointer:usize,_module:Arc<SoundModule>}
impl Drop for DeviceLease {
    fn drop(&mut self) {unsafe{super::ddraw_session::release(self.pointer);}}
}
unsafe fn retain_device(pointer:usize,module:Arc<SoundModule>)->Arc<DeviceLease> {
    let table=unsafe{*(pointer as *const *const *const c_void)};
    let addref:unsafe extern "system" fn(*mut c_void)->u32=unsafe{std::mem::transmute(*table.add(1))};
    unsafe{addref(pointer as _);}
    Arc::new(DeviceLease{pointer,_module:module})
}
struct PendingSoundBuffer(usize);
impl PendingSoundBuffer {
    fn into_raw(mut self)->usize {std::mem::replace(&mut self.0,0)}
}
impl Drop for PendingSoundBuffer {
    fn drop(&mut self) {if self.0!=0 {unsafe{super::ddraw_session::release(self.0);}}}
}
// SDK slot5 duplicates the native shared PCM allocation, with independent
// playback/control state. Never alias the source Buffer or copy original code.
unsafe fn duplicate_native(parent:usize,source:usize,bytes:u32)->Result<(u32,Option<PendingSoundBuffer>)> {
    let table=unsafe{*(parent as *const *const *const c_void)};
    let duplicate:unsafe extern "system" fn(*mut c_void,*mut c_void,*mut *mut c_void)->i32=
        unsafe{std::mem::transmute(*table.add(5))};
    let mut output=ptr::null_mut();
    let hr=unsafe{duplicate(parent as _,source as _,&mut output)};
    let pending=PendingSoundBuffer(output as usize);
    if hr<0 {
        if !output.is_null() {return Err("DuplicateSoundBuffer failure returned unexpected interface".into());}
        return Ok((hr as u32,None));
    }
    if output.is_null() {return Err("DuplicateSoundBuffer success returned NULL".into());}
    let child_table=unsafe{*(output as *const *const *const c_void)};
    let get_caps:unsafe extern "system" fn(*mut c_void,*mut u32)->i32=
        unsafe{std::mem::transmute(*child_table.add(3))};
    let mut caps=[20,0,0,0,0];
    if unsafe{get_caps(output,caps.as_mut_ptr())}<0 || caps[0]!=20 || caps[2]!=bytes {
        return Err("Duplicated sound buffer caps mismatch".into());
    }
    let source_table=unsafe{*(source as *const *const *const c_void)};
    let get_volume:unsafe extern "system" fn(*mut c_void,*mut i32)->i32=
        unsafe{std::mem::transmute(*source_table.add(6))};
    let set_volume:unsafe extern "system" fn(*mut c_void,i32)->i32=
        unsafe{std::mem::transmute(*child_table.add(15))};
    let mut volume=0;
    if unsafe{get_volume(source as _,&mut volume)}<0 || !(-10000..=0).contains(&volume) {
        return Err("Cannot read duplicated source volume".into());
    }
    // DirectSound documents a duplicate-volume bug: toggle by one millibel,
    // then restore the inherited physical level (which already includes master
    // gain). Do not apply the launcher gain twice.
    let temporary=if volume==0 {-1}else{volume+1};
    for value in [temporary,volume] {
        let result=unsafe{set_volume(output,value)};
        if result<0 {return Err(format!("Cannot initialize duplicated volume: HRESULT={result:08x}"));}
    }
    Ok((hr as u32,Some(pending)))
}
#[derive(Clone, Copy)]
struct BufferLock {
    shadow_base:u32,
    first: usize,
    second: usize,
    first_len: u32,
    second_len: u32,
}
fn native_unlock(pointer: usize, locked: BufferLock) -> i32 {
    // SAFETY: record is installed only after a successful native Lock. The
    // buffer remains owned; exact pointers/counts are returned to the SDK.
    unsafe {
        let table = *(pointer as *const *const *const c_void);
        let unlock: unsafe extern "system" fn(
            *mut c_void,
            *mut c_void,
            u32,
            *mut c_void,
            u32,
        ) -> i32 = std::mem::transmute(*table.add(19));
        unlock(
            pointer as _,
            locked.first as _,
            locked.first_len,
            locked.second as _,
            locked.second_len,
        )
    }
}
struct Buffer {
    _device:Arc<DeviceLease>,
    pointer: usize,
    bytes: u32,
    master_volume:u8,
    source_volume:i32,
    sample_group:u64,
    positions: NotificationPositions,
    events: NotificationEvents,
    locked: Option<BufferLock>,
    _module: Arc<SoundModule>,
}
struct Notify {
    buffer_id: u32,
    positions: NotificationPositions,
    _device:Arc<DeviceLease>,
    _module: Arc<SoundModule>,
    pointer: usize,
    bytes: u32,
    events: NotificationEvents,
}
#[derive(Default)]
pub(super) struct SoundObjects {
    // Native interfaces remain host-owned; guest memory receives arena identities only.
    module: Option<Arc<SoundModule>>,
    buffers: BTreeMap<u32, SharedBuffer>,
    // Only source417F20 workers: buffer identity -> (source stream, native thread).
    stream_workers: BTreeMap<u32, (u32, u32)>,
    notifications: BTreeMap<u32, Notify>,
    virtual_notifications: std::collections::BTreeSet<u32>,
    next_sample_group:u64,
    objects: BTreeMap<u32, usize>,
}
impl SoundObjects {
    pub(super) fn append_rollback_resources(&self, resources: &mut rbo_runtime::online::resources::MediaResources) -> Result<()> {
        for (&id, shared) in &self.buffers {
            let buffer = shared.lock().map_err(|_| "Poisoned native sound buffer")?;
            if buffer.bytes == 0 { continue; }
            if buffer.locked.is_some() { return Err("Native PCM capture requires an unlocked buffer".into()); }
            let native = buffer.pointer;
            let table = unsafe { *(native as *const *const *const c_void) };
            let mut format = [0u8;18];
            let mut written = 0;
            let get_format: unsafe extern "system" fn(*mut c_void,*mut u8,u32,*mut u32)->i32 = unsafe { std::mem::transmute(*table.add(5)) };
            if unsafe { get_format(native as _,format.as_mut_ptr(),18,&mut written) } < 0 || ![16,18].contains(&written) { return Err("Cannot capture native PCM format".into()); }
            let pcm = rbo_runtime::audio::PcmBuffer::checked(buffer.bytes, format)?;
            let get_position: unsafe extern "system" fn(*mut c_void,*mut u32,*mut u32)->i32 = unsafe { std::mem::transmute(*table.add(4)) };
            let get_status: unsafe extern "system" fn(*mut c_void,*mut u32)->i32 = unsafe { std::mem::transmute(*table.add(9)) };
            let (mut cursor,mut status)=(0,0);
            if unsafe { get_position(native as _,&mut cursor,ptr::null_mut()) } < 0 || unsafe { get_status(native as _,&mut status) } < 0 || status & !5 != 0 { return Err("Cannot capture native PCM cursor/status".into()); }
            let bytes = with_native_pcm_spans(native, buffer.bytes, 0, buffer.bytes, |first,second| {
                let mut bytes=first.to_vec(); bytes.extend_from_slice(second); bytes
            })?;
            resources.insert_sound_group(id,rbo_runtime::online::resources::SoundResource::new(pcm,bytes,cursor,buffer.source_volume,status&1!=0,status&4!=0)?,buffer.sample_group)?;
            resources.set_initial_notifications(id,buffer.positions.lock().map_err(|_|"Poisoned sound notification positions")?.clone())?;
        }
        for (&id, notify) in &self.notifications { resources.insert_notification(id,notify.buffer_id,notify.positions.lock().map_err(|_|"Poisoned sound notification positions")?.clone())?; }
        Ok(())
    }
    pub(super) fn append_online_media(&self, objects: &mut BTreeMap<u32, rbo_runtime::online::media::MediaObject>) -> Result<()> {
        objects.extend(self.objects.keys().map(|&id|(id,rbo_runtime::online::media::MediaObject::SoundRoot)));
        objects.extend(self.notifications.keys().map(|&id|(id,rbo_runtime::online::media::MediaObject::SoundNotify)));
        for (&id, buffer) in &self.buffers {
            if buffer.lock().map_err(|_| "Poisoned native sound buffer")?.locked.is_some() {
                return Err("Native sound buffer has an outstanding lock".into());
            }
            objects.insert(id, rbo_runtime::online::media::MediaObject::SoundBuffer);
        }
        Ok(())
    }
    pub(super) fn diagnostic_counts(&self) -> [usize; 3] {
        [
            self.objects.len(),
            self.buffers.len(),
            self.notifications.len(),
        ]
    }
    pub(super) fn cleanup(&mut self) -> Vec<u32> {
        // Release children first while their COM implementation DLL is still loaded.
        self.stream_workers.clear();
        self.virtual_notifications.clear();
        let mut counts: Vec<u32> = std::mem::take(&mut self.notifications)
            .into_values()
            .map(|n| unsafe { super::ddraw_session::release(n.pointer) })
            .collect();
        counts.extend(std::mem::take(&mut self.buffers).into_values().map(|b| {
            match Arc::try_unwrap(b) {
                Ok(m) => m.into_inner().unwrap_or_else(|e| e.into_inner()).release(),
                Err(_live_worker) => u32::MAX, // Last owner will release after worker ends.
            }
        }));
        counts.extend(
            std::mem::take(&mut self.objects)
                .into_values()
                .map(|p| unsafe { super::ddraw_session::release(p) }),
        );
        self.module.take();
        counts
    }
}
impl Buffer {
    fn release(mut self) -> u32 {
        if let Some(locked) = self.locked.take() {
            let _ = native_unlock(self.pointer, locked);
        }
        let pointer = std::mem::take(&mut self.pointer);
        if pointer == 0 {
            0
        } else {
            unsafe { super::ddraw_session::release(pointer) }
        }
    }
}
impl Drop for Buffer {
    fn drop(&mut self) {
        if self.pointer != 0 {
            if let Some(locked) = self.locked.take() {
                let _ = native_unlock(self.pointer, locked);
            }
            unsafe {
                super::ddraw_session::release(self.pointer);
            }
            self.pointer = 0;
        }
    }
}
/// A worker receives only its already-created buffer, the VM and a DLL lease.
/// It cannot create/release interfaces or access window/graphics registries.
#[derive(Clone)]
pub(crate) struct ThreadAudioHost {
    object: u32,
    buffer: SharedBuffer,
    machine: rbo_runtime::shared::SharedMachine,
}
impl ThreadAudioHost {
    pub(crate) fn stop_failed_worker(&self)->Result<()> {
        let stopped=invoke_buffer(&self.buffer,&self.machine,&Request::StopSoundBuffer{object:self.object});
        let mut buffer=self.buffer.lock().map_err(|_|"Poisoned failed audio worker buffer")?;
        if let Some(locked)=buffer.locked {
            let hr=native_unlock(buffer.pointer,locked);
            if hr<0 {return Err(format!("Failed worker Unlock HRESULT={hr:08x}"));}
            buffer.locked=None;
            self.machine.borrow_mut().memory.unmap_audio_lock_at(locked.shadow_base,locked.first_len+locked.second_len)?;
        }
        let reply=stopped?;
        if (reply.value as i32)<0 {return Err(format!("Failed worker Stop HRESULT={:08x}",reply.value));}
        Ok(())
    }
    pub(super) fn for_worker(session: &Session, parameter: u32) -> Result<Option<Self>> {
        let object = session.machine.borrow().memory.read32(parameter + 0x21c)?;
        if object == 0 {
            return Ok(None);
        }
        let buffer = session
            .objects
            .borrow()
            .sound
            .buffers
            .get(&object)
            .cloned()
            .ok_or("Unknown worker audio buffer")?;
        Ok(Some(Self {
            object,
            buffer,
            machine: session.machine.clone(),
        }))
    }
    pub(crate) fn invoke(&self, request: &Request) -> Option<Result<Reply>> {
        let object = buffer_request_object(request)?;
        if object != self.object {
            return Some(Err("Worker audio buffer outside owned lease".into()));
        }
        Some(invoke_buffer(&self.buffer, &self.machine, request))
    }
}
fn buffer_request_object(request: &Request) -> Option<u32> {
    match request {
        Request::SetSoundPosition { object, .. }
        | Request::SetSoundVolume { object, .. }
        | Request::PlaySoundBuffer { object }
        | Request::PlaySoundBufferOnce { object }
        | Request::LockSoundBuffer { object, .. }
        | Request::UnlockSoundBuffer { object, .. }
        | Request::StopSoundBuffer { object }
        | Request::SoundBufferStatus { object, .. } => Some(*object),
        _ => None,
    }
}
// Preserve native one-shot0 versus looping1, including native HRESULT.
unsafe fn play_native(native:usize,flags:u32)->i32 {
    let table=unsafe{*(native as *const *const *const c_void)};
    let play:unsafe extern "system" fn(*mut c_void,u32,u32,u32)->i32=
        unsafe{std::mem::transmute(*table.add(12))};
    unsafe{play(native as _,0,0,flags)}
}
/// Temporary native buffer access wholly contained in the confirmed host
/// command or the initial media export. No Win32 pointer enters guest state.
fn with_native_pcm_spans<T>(native: usize, capacity: u32, offset: u32, count: u32, access: impl FnOnce(&mut [u8], &mut [u8])->T) -> Result<T> {
    if capacity == 0 || offset >= capacity || count == 0 || count > capacity { return Err("Invalid native PCM span".into()); }
    let table = unsafe { *(native as *const *const *const c_void) };
    let lock: unsafe extern "system" fn(*mut c_void,u32,u32,*mut *mut c_void,*mut u32,*mut *mut c_void,*mut u32,u32)->i32 = unsafe { std::mem::transmute(*table.add(11)) };
    let (mut a,mut b)=(ptr::null_mut(),ptr::null_mut()); let (mut na,mut nb)=(0,0);
    let hr=unsafe { lock(native as _,offset,count,&mut a,&mut na,&mut b,&mut nb,0) };
    if hr < 0 { return Err(format!("Confirmed PCM Lock failed: {hr:08x}")); }
    let locked=BufferLock{shadow_base:0,first:a as usize,second:b as usize,first_len:na,second_len:nb};
    let valid_ranges=(a as usize).checked_add(na as usize).is_some_and(|end_a| {
        nb==0 || (!b.is_null() && (b as usize).checked_add(nb as usize).is_some_and(|end_b| end_a<=b as usize || end_b<=a as usize))
    });
    if hr != 0 || na != count.min(capacity-offset) || nb != count-na || a.is_null() || !valid_ranges {
        let _=native_unlock(native,locked); return Err("Native PCM spans differ from logical lock".into());
    }
    let first=unsafe { std::slice::from_raw_parts_mut(a.cast::<u8>(),na as usize) };
    let second=if nb==0 { &mut [] } else { unsafe { std::slice::from_raw_parts_mut(b.cast::<u8>(),nb as usize) } };
    let value=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||access(first,second)));
    let hr=native_unlock(native,locked);
    if hr != 0 { return Err(format!("Confirmed PCM Unlock failed: {hr:08x}")); }
    value.map_err(|_|"Panic while accessing confirmed PCM spans".into())
}

pub(super) fn invoke_confirmed_sound_lifecycle(session:&Session, request:&Request)->Result<Reply>{
    match request {
        Request::OnlineSoundCreate{parent,object,flags,pcm}=>{
            let reply=invoke(session,&Request::CreateSecondarySoundBuffer{object:*parent,destination:*object,flags:*flags,pcm:*pcm})?;
            if reply.value!=0 || !reply.writes.iter().any(|w|w.address==*object&&w.bytes==object.to_le_bytes()) {return Err("Native sound identity differs from rollback allocation".into());}
            write_confirmed_pcm(session,*object,0,&vec![0;pcm.bytes as usize])?;
        }
        Request::OnlineSoundDuplicate{parent,source,object}=>{
            let reply=invoke(session,&Request::DuplicateSoundBuffer{object:*parent,source:*source,destination:*object})?;
            if reply.value!=0||!reply.writes.iter().any(|w|w.address==*object&&w.bytes==object.to_le_bytes()){return Err("Confirmed duplicate sound identity differs".into());}
        }
        Request::OnlineSoundRelease{object}=>{
            let shared=session.objects.borrow_mut().sound.buffers.remove(object).ok_or("Unknown confirmed sound identity")?;
            let buffer=Arc::try_unwrap(shared).map_err(|_|"Native sound still has a worker lease")?.into_inner().map_err(|_|"Poisoned confirmed sound")?;
            if buffer.locked.is_some(){return Err("Confirmed sound release still locked".into());}
            if buffer.release()!=0{return Err("Confirmed native sound Release count differs".into());}
            session.objects.borrow_mut().sound.stream_workers.remove(object);
            super::recycle_com_object(session,*object)?;
        }
        Request::OnlineNotifyCreate{object,..}=>{
            if super::reserve_com_object(session)?!=*object{return Err("Native notification identity differs from rollback allocation".into());}
            if !session.objects.borrow_mut().sound.virtual_notifications.insert(*object){return Err("Duplicate native notification reservation".into());}
        }
        Request::OnlineNotifyRelease{object}=>{
            let mut state=session.objects.borrow_mut();
            let virtual_object=state.sound.virtual_notifications.remove(object);
            let native=state.sound.notifications.remove(object);
            drop(state);
            if let Some(native)=native {if unsafe{super::ddraw_session::release(native.pointer)}!=0{return Err("Native notification Release count differs".into());}}
            else if !virtual_object{return Err("Unknown confirmed notification identity".into());}
            super::recycle_com_object(session,*object)?;
        }
        _=>return Err("Unknown confirmed sound lifetime command".into()),
    }
    Ok(Reply::value(0))
}

pub(super) fn write_confirmed_pcm(session: &Session, object: u32, offset: u32, bytes: &[u8]) -> Result<Reply> {
    let shared=session.objects.borrow().sound.buffers.get(&object).cloned().ok_or("Unknown confirmed PCM identity")?;
    let buffer=shared.lock().map_err(|_| "Poisoned PCM buffer")?;
    if buffer.locked.is_some() { return Err("Confirmed PCM write overlaps a native lock".into()); }
    let count=u32::try_from(bytes.len()).map_err(|_| "Confirmed PCM payload overflow")?;
    with_native_pcm_spans(buffer.pointer,buffer.bytes,offset,count,|first,second| {
        let split=first.len(); first.copy_from_slice(&bytes[..split]); second.copy_from_slice(&bytes[split..]);
    })?;
    Ok(Reply::value(0))
}

fn invoke_buffer(
    shared: &SharedBuffer,
    machine: &rbo_runtime::shared::SharedMachine,
    request: &Request,
) -> Result<Reply> {
    let mut buffer = shared.lock().map_err(|_| "Poisoned audio buffer lock")?;
    match *request {
        Request::SetSoundPosition { object: _, .. }
        | Request::SetSoundVolume { object: _, .. }
        | Request::PlaySoundBuffer { object: _ }
        | Request::PlaySoundBufferOnce { object: _ } => {
            let (native, bytes) = (buffer.pointer, buffer.bytes);
            let table = unsafe { *(native as *const *const *const c_void) };
            let result = match *request {
                Request::SetSoundPosition { offset, .. } => {
                    if bytes == 0 || offset >= bytes {
                        return Err("Unverified sound position".into());
                    }
                    let set: unsafe extern "system" fn(*mut c_void, u32) -> i32 =
                        unsafe { std::mem::transmute(*table.add(13)) };
                    unsafe { set(native as _, offset) }
                }
                Request::SetSoundVolume { volume, .. } => {
                    if !(-10000..=0).contains(&volume) {
                        return Err("Unverified sound volume".into());
                    }
                    let set: unsafe extern "system" fn(*mut c_void, i32) -> i32 =
                        unsafe { std::mem::transmute(*table.add(15)) };
                    let adjusted=crate::master_volume::directsound_volume(volume,buffer.master_volume)?;
                    unsafe { set(native as _, adjusted) }
                }
                _ => {
                    if bytes == 0 {
                        return Err("Primary sound playback unverified".into());
                    }
                    let flags=if matches!(request,Request::PlaySoundBufferOnce{..}){0}else{1};
                    unsafe { play_native(native,flags) }
                }
            };
            if result >= 0 { if let Request::SetSoundVolume { volume, .. } = *request { buffer.source_volume=volume; } }
            Ok(Reply::value(result as u32))
        }
        Request::LockSoundBuffer {
            object: _,
            offset,
            bytes,
            outputs,
            flags,
        } => {
            if buffer.locked.is_some() {
                return Err("Audio buffer already locked".into());
            }
            let (native, capacity) = (buffer.pointer, buffer.bytes);
            let count = if flags == 2 { capacity } else { bytes };
            if capacity == 0
                || offset >= capacity
                || count == 0
                || count > capacity
                || ![0, 2].contains(&flags)
            {
                return Err("Unverified audio Lock range".into());
            }
            {
                let m = machine.borrow();
                for address in outputs {
                    m.memory.validate_write(address, 4)?;
                }
            }
            let mut a = ptr::null_mut();
            let mut b = ptr::null_mut();
            let (mut na, mut nb) = (0, 0);
            let table = unsafe { *(native as *const *const *const c_void) };
            let lock: unsafe extern "system" fn(
                *mut c_void,
                u32,
                u32,
                *mut *mut c_void,
                *mut u32,
                *mut *mut c_void,
                *mut u32,
                u32,
            ) -> i32 = unsafe { std::mem::transmute(*table.add(11)) };
            let result = unsafe {
                lock(
                    native as _,
                    offset,
                    bytes,
                    &mut a,
                    &mut na,
                    &mut b,
                    &mut nb,
                    flags,
                )
            };
            if result < 0 {
                return Ok(Reply::value(result as u32));
            }
            let mut locked = BufferLock {
                shadow_base:0,
                first: a as usize,
                second: b as usize,
                first_len: na,
                second_len: nb,
            };
            if result != 0
                || u64::from(na) + u64::from(nb) != u64::from(count)
                || na == 0
                || a.is_null()
                || (nb > 0 && b.is_null())
            {
                let _ = native_unlock(native, locked);
                return Err("Native audio Lock returned inconsistent spans".into());
            }
            let mut shadow =
                unsafe { std::slice::from_raw_parts(a.cast::<u8>(), na as usize) }.to_vec();
            if nb > 0 {
                shadow.extend_from_slice(unsafe {
                    std::slice::from_raw_parts(b.cast::<u8>(), nb as usize)
                });
            }
            let base=match machine.borrow_mut().memory.lease_audio_lock(&shadow) {
                Ok(base)=>base,Err(error)=>{let _=native_unlock(native,locked);return Err(error);}
            };
            locked.shadow_base=base;
            buffer.locked = Some(locked);
            let values = [base, na, if nb > 0 { base + na } else { 0 }, nb];
            let mut reply = Reply::value(result as u32);
            for (address, value) in outputs.into_iter().zip(values) {
                reply.writes.push(rbo_runtime::services::Write {
                    address,
                    bytes: value.to_le_bytes().to_vec(),
                });
            }
            Ok(reply)
        }
        Request::UnlockSoundBuffer {
            object: _,
            first,
            second,
            ref first_bytes,
            ref second_bytes,
        } => {
            let (native, locked) = (
                buffer.pointer,
                buffer.locked.ok_or("Audio Unlock without Lock")?,
            );
            let base = locked.shadow_base;
            if first != base
                || first_bytes.len() != locked.first_len as usize
                || second_bytes.len() != locked.second_len as usize
                || second
                    != if locked.second_len > 0 {
                        base + locked.first_len
                    } else {
                        0
                    }
            {
                return Err("Audio Unlock does not match owned Lock spans".into());
            }
            unsafe {
                ptr::copy_nonoverlapping(
                    first_bytes.as_ptr(),
                    locked.first as *mut u8,
                    first_bytes.len(),
                );
                if !second_bytes.is_empty() {
                    ptr::copy_nonoverlapping(
                        second_bytes.as_ptr(),
                        locked.second as *mut u8,
                        second_bytes.len(),
                    );
                }
            }
            let result = native_unlock(native, locked);
            if result >= 0 {
                buffer.locked = None;
                machine
                    .borrow_mut()
                    .memory
                    .unmap_audio_lock_at(base,locked.first_len + locked.second_len)?;
            }
            Ok(Reply::value(result as u32))
        }
        Request::StopSoundBuffer { object: _ } | Request::SoundBufferStatus { object: _, .. } => {
            let native = buffer.pointer;
            let table = unsafe { *(native as *const *const *const c_void) };
            if let Request::SoundBufferStatus { destination, .. } = *request {
                let get: unsafe extern "system" fn(*mut c_void, *mut u32) -> i32 =
                    unsafe { std::mem::transmute(*table.add(9)) };
                let mut status = 0;
                let result = unsafe { get(native as _, &mut status) };
                return Ok(if result >= 0 {
                    Reply::with_bytes(result as u32, destination, status.to_le_bytes().to_vec())
                } else {
                    Reply::value(result as u32)
                });
            }
            let stop: unsafe extern "system" fn(*mut c_void) -> i32 =
                unsafe { std::mem::transmute(*table.add(18)) };
            Ok(Reply::value(unsafe { stop(native as _) } as u32))
        }

        _ => Err("Unsupported shared audio request".into()),
    }
}
/// Complete the reviewed stream Stop lifecycle before its COM buffer is freed.
/// Source418490 skips joining when status is outside1/3;418080 then releases
/// the buffer before its fallback TerminateThread. Wake the ORIGINAL417F20
/// stop-event branch instead, join it, and perform the same handle cleanup.
/// Never cancel arbitrary workers, bypass locked PCM, or synthesize a COM count.
pub(super) fn register_stream_worker(session:&Session,entry:u32,parameter:u32,handle:u32)->Result<()> {
    if entry != 0x417f20 { return Ok(()); }
    let object=session.machine.borrow().memory.read32(parameter+0x21c)?;
    if object!=0 { session.objects.borrow_mut().sound.stream_workers.insert(object,(parameter,handle)); }
    Ok(())
}
fn finish_replaced_stream(session:&Session,object:u32)->Result<()> {
    let Some((parameter,handle))=session.objects.borrow().sound.stream_workers.get(&object).copied() else { return Ok(()); };
    let caller={let m=session.machine.borrow();m.memory.read32(m.regs[4]).ok()};
    if !matches!(caller,Some(0x4180e7|0x417c1a)) { return Ok(()); }
    {
        let m=session.machine.borrow();
        if m.memory.read32(parameter+0x1fc)?!=object || m.memory.read32(parameter+0x21c)?!=object {
            return Err("Stream replacement ownership mismatch".into());
        }
        let current=m.memory.read32(parameter+0x210)?;
        if current==0 { return Ok(()); } //Source Stop already closed it.
        if current!=handle { return Err("Stream replacement thread mismatch".into()); }
        m.memory.validate_write(parameter+0x1ec,4)?;
        m.memory.validate_write(parameter+0x210,4)?;
    }
    let shared=session.objects.borrow().sound.buffers.get(&object).cloned().ok_or("Missing replaced stream buffer")?;
    // The caller checked the lock; retain that guard across this native Stop.
    {
        let b=shared.lock().map_err(|_|"Poisoned replaced stream")?;
        if b.locked.is_some(){return Err("Releasing locked sound buffer is unverified".into());}
    }
    let stopped=invoke_buffer(&shared,&session.machine,&Request::StopSoundBuffer{object})?;
    if (stopped.value as i32)<0 {return Err(format!("Replaced stream Stop HRESULT={:08x}",stopped.value));}
    session.machine.borrow_mut().memory.write32(parameter+0x1ec,0)?;
    // Use the retained native STOP notification, even if playback already ended.
    // This makes the source worker run417F52..417F68 and its normal ExitThread.
    let events=shared.lock().map_err(|_|"Poisoned replaced stream")?.events.clone();
    {
        let events=events.lock().map_err(|_|"Poisoned stream notifications")?;
        let stop=events.as_ref().and_then(|e|e.0.get(2)).ok_or("Missing stream STOP event")?;
        if unsafe{windows_sys::Win32::System::Threading::SetEvent(*stop as _)}==0 {return Err("Stream STOP signal failed".into());}
    }
    if session.objects.borrow().threads.wait(handle,1000)?!=0 {return Err("Replaced stream worker did not exit".into());}
    let code=session.objects.borrow().threads.exit_code(handle)?;
    session.objects.borrow_mut().threads.close(handle)?;
    session.machine.borrow_mut().memory.write32(parameter+0x210,0)?;
    eprintln!("RBO_AUDIO retired_replaced_stream object={object:08x} stream={parameter:08x} exit_code={code}");
    Ok(())
}
pub(super) fn invoke(session: &Session, request: &Request) -> Result<Reply> {
    if let Some(object) = buffer_request_object(request) {
        let buffer = session
            .objects
            .borrow()
            .sound
            .buffers
            .get(&object)
            .cloned()
            .ok_or("Unknown sound buffer")?;
        return invoke_buffer(&buffer, &session.machine, request);
    }
    match *request {
        Request::DuplicateSoundBuffer{object,source,destination} => {
            session.machine.borrow().memory.validate_write(destination,4)?;
            let (parent,shared)={
                let objects=session.objects.borrow();
                (*objects.sound.objects.get(&object).ok_or("Unknown duplicate sound parent")?,
                 objects.sound.buffers.get(&source).cloned().ok_or("Unknown duplicate sound source")?)
            };
            let (source_pointer,bytes,master_volume,source_volume,sample_group,module,device)={
                let buffer=shared.lock().map_err(|_|"Poisoned duplicate sound source")?;
                if buffer.bytes==0 || buffer.locked.is_some() {return Err("Primary or locked sound duplication is unreviewed".into());}
                (buffer.pointer,buffer.bytes,buffer.master_volume,buffer.source_volume,buffer.sample_group,buffer._module.clone(),buffer._device.clone())
            };
            // Keep the source Arc/module alive across native calls without a
            // session borrow or buffer mutex; native code can reenter Windows.
            let (hr,pending)=unsafe{duplicate_native(parent,source_pointer,bytes)}?;
            let Some(pending)=pending else {
                return Ok(Reply::with_bytes(hr,destination,0u32.to_le_bytes().to_vec()));
            };
            let identity=super::reserve_com_object(session)?;
            session.objects.borrow_mut().sound.buffers.insert(identity,Arc::new(Mutex::new(Buffer{
                pointer:pending.into_raw(),bytes,master_volume,source_volume,sample_group,_module:module,_device:device,
                positions:Arc::new(Mutex::new(Vec::new())),
                events:Arc::new(Mutex::new(None)),locked:None,
            })));
            let mut reply=Reply::with_bytes(hr,destination,identity.to_le_bytes().to_vec());
            reply.writes.push(rbo_runtime::services::Write{address:identity,bytes:rbo_runtime::com32::SOUND_BUFFER_VTABLE.to_le_bytes().to_vec()});
            Ok(reply)
        }
        Request::CreatePrimarySoundBuffer {
            object,
            destination,
        }
        | Request::CreateSecondarySoundBuffer {
            object,
            destination,
            ..
        } => {
            #[repr(C)]
            struct Descriptor {
                size: u32,
                flags: u32,
                bytes: u32,
                reserved: u32,
                format: *const c_void,
                guid: [u8; 16],
            }
            let parent = *session
                .objects
                .borrow()
                .sound
                .objects
                .get(&object)
                .ok_or("Unknown/released sound interface")?;
            let module = session
                .objects
                .borrow()
                .sound
                .module
                .clone()
                .ok_or("Missing sound DLL lease")?;
            let identity = super::reserve_com_object(session)?;
            // A native aligned copy owns the packed 18-byte WAVEFORMATEX. Never
            // widen a guest pointer into an x64 address. Tail padding is zero.
            #[repr(C, align(4))]
            struct Wave([u8; 20]);
            let mut wave = Wave([0; 20]);
            let secondary = match *request {
                Request::CreateSecondarySoundBuffer { pcm, .. } => {
                    let checked = rbo_runtime::audio::PcmBuffer::checked(pcm.bytes, pcm.format)?;
                    wave.0[..18].copy_from_slice(&checked.format);
                    Some(checked)
                }
                _ => None,
            };
            let descriptor = Descriptor {
                size: std::mem::size_of::<Descriptor>() as u32,
                flags: match *request {
                    Request::CreateSecondarySoundBuffer { flags, .. } => secondary_flags(flags,session.manual_menu)?,
                    _ => 1,
                },
                bytes: secondary.map_or(0, |p| p.bytes),
                reserved: 0,
                format: if secondary.is_some() {
                    wave.0.as_ptr().cast()
                } else {
                    ptr::null()
                },
                guid: [0; 16],
            };
            let mut buffer = ptr::null_mut();
            // SAFETY: live IDirectSound8 from system factory; SDK slot 3, native
            // descriptor and out-pointer. No guest pointer crosses this call.
            let table = unsafe { *(parent as *const *const *const c_void) };
            type Create = unsafe extern "system" fn(
                *mut c_void,
                *const Descriptor,
                *mut *mut c_void,
                *mut c_void,
            ) -> i32;
            let create: Create = unsafe { std::mem::transmute(*table.add(3)) };
            let result = unsafe { create(parent as _, &descriptor, &mut buffer, ptr::null_mut()) };
            if result >= 0 {
                if buffer.is_null() {
                    return Err("Sound buffer success returned NULL".into());
                }
                if let Some(pcm) = secondary {
                    // SDK DSBCAPS is five DWORDs on both architectures. Check the
                    // native allocation before publishing a guest identity.
                    let mut caps = [20u32, 0, 0, 0, 0];
                    let table = unsafe { *(buffer as *const *const *const c_void) };
                    let get: unsafe extern "system" fn(*mut c_void, *mut u32) -> i32 =
                        unsafe { std::mem::transmute(*table.add(3)) };
                    let hr = unsafe { get(buffer, caps.as_mut_ptr()) };
                    if hr < 0 || caps[0] != 20 || caps[2] != pcm.bytes {
                        unsafe {
                            super::ddraw_session::release(buffer as usize);
                        }
                        return Err("Native PCM allocation caps mismatch".into());
                    }
                }
                // Apply the launcher gain to secondary channels only. Applying
                // it to primary as well would attenuate every sound twice.
                let master_volume=match *request {
                    // Match the original flags before native GLOBALFOCUS is added.
                    Request::CreateSecondarySoundBuffer { flags, .. } =>
                        session.host.borrow().channel_volume_percent(flags == 0x101e8),
                    _ => 100,
                };
                if secondary.is_some() && master_volume<100 {
                    let adjusted=crate::master_volume::directsound_volume(0,master_volume)?;
                    let table=unsafe{*(buffer as *const *const *const c_void)};
                    let set:unsafe extern "system" fn(*mut c_void,i32)->i32=unsafe{std::mem::transmute(*table.add(15))};
                    let hr=unsafe{set(buffer as _,adjusted)};
                    if hr<0 {
                        unsafe{super::ddraw_session::release(buffer as usize);}
                        return Err(format!("Cannot apply launcher audio volume: HRESULT={hr:08x}"));
                    }
                }
                let sample_group={ let mut state=session.objects.borrow_mut(); state.sound.next_sample_group=state.sound.next_sample_group.checked_add(1).ok_or("Native sound group overflow")?; state.sound.next_sample_group };
                session.objects.borrow_mut().sound.buffers.insert(
                    identity,
                    Arc::new(Mutex::new(Buffer {
                        _device:unsafe{retain_device(parent,module.clone())},
                        _module: module,
                        pointer: buffer as usize,
                        bytes: descriptor.bytes,
                        master_volume,
                        source_volume:0,
                        sample_group,
                        positions:Arc::new(Mutex::new(Vec::new())),
                        events: Arc::new(Mutex::new(None)),
                        locked: None,
                    })),
                );
                let mut reply =
                    Reply::with_bytes(result as u32, destination, identity.to_le_bytes().to_vec());
                reply.writes.push(rbo_runtime::services::Write {
                    address: identity,
                    bytes: rbo_runtime::com32::SOUND_BUFFER_VTABLE
                        .to_le_bytes()
                        .to_vec(),
                });
                Ok(reply)
            } else {
                if !buffer.is_null() {
                    return Err("Sound buffer failure returned unexpected pointer".into());
                }
                let mut reply =
                    Reply::with_bytes(result as u32, destination, 0u32.to_le_bytes().to_vec());
                reply
                    .writes
                    .push(super::recycle_com_object(session, identity)?);
                Ok(reply)
            }
        }
        Request::SoundBufferRelease { object } => {
            {
                let state = session.objects.borrow();
                let shared = state
                    .sound
                    .buffers
                    .get(&object)
                    .ok_or("Unknown sound buffer")?;
                if shared
                    .lock()
                    .map_err(|_| "Poisoned sound buffer")?
                    .locked
                    .is_some()
                {
                    return Err("Releasing locked sound buffer is unverified".into());
                }
            }
            finish_replaced_stream(session, object)?;
            let shared = session
                .objects
                .borrow_mut()
                .sound
                .buffers
                .remove(&object)
                .ok_or("Unknown sound buffer")?;
            let lease_count=Arc::strong_count(&shared);let lease_started=std::time::Instant::now();
            match await_unique(shared,std::time::Duration::from_millis(500)) {
                Ok(buffer) => {
                    if lease_count>1{eprintln!("RBO_AUDIO release_lease_wait object={object:08x} initial_owners={lease_count} elapsed_ms={:.3}",lease_started.elapsed().as_secs_f64()*1000.);}
                    session.objects.borrow_mut().sound.stream_workers.remove(&object);
                    let count = buffer
                        .into_inner()
                        .map_err(|_| "Poisoned sound buffer")?
                        .release();
                    let mut reply = Reply::value(count);
                    if count == 0 {
                        reply
                            .writes
                            .push(super::recycle_com_object(session, object)?);
                    }
                    Ok(reply)
                }
                Err(live) => {
                    eprintln!("RBO_AUDIO release_lease_timeout object={object:08x} initial_owners={lease_count} remaining_owners={} elapsed_ms={:.3}",Arc::strong_count(&live),lease_started.elapsed().as_secs_f64()*1000.);
                    session
                        .objects
                        .borrow_mut()
                        .sound
                        .buffers
                        .insert(object, live);
                    Err("Sound buffer still leased by worker".into())
                }
            }
        }
        Request::QuerySoundNotify {
            object,
            destination,
        } => {
            let (native, bytes, events, positions, device) = {
                let state = session.objects.borrow();
                let b = state
                    .sound
                    .buffers
                    .get(&object)
                    .ok_or("Unknown sound buffer")?;
                let b = b.lock().map_err(|_| "Poisoned sound buffer")?;
                if b.bytes == 0 {
                    return Err("Primary notification interface is unverified".into());
                }
                (b.pointer, b.bytes, b.events.clone(),b.positions.clone(),b._device.clone())
            };
            let identity = super::reserve_com_object(session)?;
            let mut notify = ptr::null_mut();
            let table = unsafe { *(native as *const *const *const c_void) };
            let query: unsafe extern "system" fn(*mut c_void, *const u8, *mut *mut c_void) -> i32 =
                unsafe { std::mem::transmute(*table) };
            #[repr(C, align(4))]
            struct Guid([u8; 16]);
            let iid = Guid(rbo_runtime::com32::IID_SOUND_NOTIFY);
            let result = unsafe { query(native as _, iid.0.as_ptr(), &mut notify) };
            if result < 0 {
                if !notify.is_null() {
                    return Err("Notify failure returned pointer".into());
                }
                let mut reply =
                    Reply::with_bytes(result as u32, destination, 0u32.to_le_bytes().to_vec());
                reply
                    .writes
                    .push(super::recycle_com_object(session, identity)?);
                return Ok(reply);
            }
            if notify.is_null() {
                return Err("Notify success returned NULL".into());
            }
            let module = session
                .objects
                .borrow()
                .sound
                .module
                .clone()
                .ok_or("Missing notify DLL lease")?;
            session.objects.borrow_mut().sound.notifications.insert(
                identity,
                Notify {
                    buffer_id:object,
                    positions,
                    _device:device,
                    _module: module,
                    pointer: notify as usize,
                    bytes,
                    events,
                },
            );
            let mut reply =
                Reply::with_bytes(result as u32, destination, identity.to_le_bytes().to_vec());
            reply.writes.push(rbo_runtime::services::Write {
                address: identity,
                bytes: rbo_runtime::com32::SOUND_NOTIFY_VTABLE
                    .to_le_bytes()
                    .to_vec(),
            });
            Ok(reply)
        }
        Request::SoundNotifyRelease { object } => {
            let n = session
                .objects
                .borrow_mut()
                .sound
                .notifications
                .remove(&object)
                .ok_or("Unknown/released sound notification")?;
            let count = unsafe { super::ddraw_session::release(n.pointer) };
            let mut reply = Reply::value(count);
            if count == 0 {
                reply
                    .writes
                    .push(super::recycle_com_object(session, object)?);
            }
            Ok(reply)
        }
        Request::SetSoundNotifications {
            object,
            ref positions,
        } => {
            let (native, bytes, events, saved_positions) = {
                let state = session.objects.borrow();
                let n = state
                    .sound
                    .notifications
                    .get(&object)
                    .ok_or("Unknown sound notification")?;
                (n.pointer, n.bytes, n.events.clone(), n.positions.clone())
            };
            if !(1..=3).contains(&positions.len())
                || positions.iter().any(|p| p[0] != u32::MAX && p[0] >= bytes)
            {
                return Err("Unverified sound notification positions".into());
            }
            let leases = session
                .host
                .borrow()
                .audio_events(&positions.iter().map(|p| p[1]).collect::<Vec<_>>())?;
            #[repr(C)]
            struct Position {
                offset: u32,
                event: windows_sys::Win32::Foundation::HANDLE,
            }
            let data = positions
                .iter()
                .zip(&leases.0)
                .map(|(p, h)| Position {
                    offset: p[0],
                    event: *h as _,
                })
                .collect::<Vec<_>>();
            let table = unsafe { *(native as *const *const *const c_void) };
            let set: unsafe extern "system" fn(*mut c_void, u32, *const Position) -> i32 =
                unsafe { std::mem::transmute(*table.add(3)) };
            let result = unsafe { set(native as _, data.len() as u32, data.as_ptr()) };
            if result >= 0 {
                *events.lock().map_err(|_| "Poisoned notification events")? = Some(leases);
                *saved_positions.lock().map_err(|_| "Poisoned notification positions")? = positions.clone();
            }
            Ok(Reply::value(result as u32))
        }
        Request::DirectSoundCreate8 { destination } => {
            let object = super::reserve_com_object(session)?;
            let mut module = session
                .objects
                .borrow()
                .sound
                .module
                .as_ref()
                .map_or(0, |m| m.0);
            if module == 0 {
                let native = unsafe {
                    LoadLibraryExA(
                        c"dsound.dll".as_ptr().cast(),
                        ptr::null_mut(),
                        LOAD_LIBRARY_SEARCH_SYSTEM32,
                    )
                };
                if native.is_null() {
                    return Err("System DirectSound DLL unavailable".into());
                }
                module = native as usize;
                session.objects.borrow_mut().sound.module = Some(Arc::new(SoundModule(module)));
            }
            let address =
                unsafe { GetProcAddress(module as _, c"DirectSoundCreate8".as_ptr().cast()) }
                    .ok_or("DirectSoundCreate8 export absent")?;
            type Create =
                unsafe extern "system" fn(*const c_void, *mut *mut c_void, *mut c_void) -> i32;
            let create: Create = unsafe { std::mem::transmute(address) };
            let mut native = ptr::null_mut();
            // SAFETY: native out-pointer, documented default GUID/no aggregation;
            // only system DLL loaded; no RefCell borrow spans the API call.
            let result = unsafe { create(ptr::null(), &mut native, ptr::null_mut()) };
            if result >= 0 {
                if native.is_null() {
                    return Err("DirectSound success returned NULL".into());
                }
                session
                    .objects
                    .borrow_mut()
                    .sound
                    .objects
                    .insert(object, native as usize);
                let mut reply =
                    Reply::with_bytes(result as u32, destination, object.to_le_bytes().to_vec());
                reply.writes.push(rbo_runtime::services::Write {
                    address: object,
                    bytes: rbo_runtime::com32::SOUND_VTABLE.to_le_bytes().to_vec(),
                });
                Ok(reply)
            } else {
                if !native.is_null() {
                    return Err("DirectSound failure returned unexpected interface".into());
                }
                let mut reply =
                    Reply::with_bytes(result as u32, destination, 0u32.to_le_bytes().to_vec());
                reply
                    .writes
                    .push(super::recycle_com_object(session, object)?);
                Ok(reply)
            }
        }
        Request::DirectSoundRelease { object } => {
            let native = session
                .objects
                .borrow_mut()
                .sound
                .objects
                .remove(&object)
                .ok_or("Unknown/released DirectSound object")?;
            let count = unsafe { super::ddraw_session::release(native) };
            let mut reply = Reply::value(count);
            if count == 0 {
                reply
                    .writes
                    .push(super::recycle_com_object(session, object)?);
            }
            Ok(reply)
        }
        Request::SetSoundCooperativeLevel {
            object,
            window,
            level,
        } => {
            if window != 0x10004 || level != 1 {
                return Err("Unverified DirectSound cooperation arguments".into());
            }
            let native = *session
                .objects
                .borrow()
                .sound
                .objects
                .get(&object)
                .ok_or("Unknown/released DirectSound object")?;
            let hwnd = *session
                .objects
                .borrow()
                .windows
                .first()
                .ok_or("Sound window not created")?;
            // SAFETY: live native IDirectSound8 and owned HWND; SDK slot 6.
            let table = unsafe { *(native as *const *const *const c_void) };
            let set: unsafe extern "system" fn(
                *mut c_void,
                windows_sys::Win32::Foundation::HWND,
                u32,
            ) -> i32 = unsafe { std::mem::transmute(*table.add(6)) };
            Ok(Reply::value(unsafe { set(native as _, hwnd, level) } as u32))
        }
        _ => Err("Unsupported DirectSound request".into()),
    }
}

/// Readback for own PCM diagnostics only, through the same checked Lock bridge.
pub(super) fn diagnostic_pcm_snapshot(session: &Session, object: u32) -> Result<Vec<u8>> {
    let locked = invoke(
        session,
        &Request::LockSoundBuffer {
            object,
            offset: 0,
            bytes: 0,
            outputs: [0x72000900, 0x72000904, 0x72000908, 0x7200090c],
            flags: 2,
        },
    )?;
    if locked.value != 0 {
        return Err("PCM diagnostic readback Lock failed".into());
    }
    let fields = locked
        .writes
        .iter()
        .map(|w| u32::from_le_bytes(w.bytes[..4].try_into().unwrap()))
        .collect::<Vec<_>>();
    let bytes = session
        .machine
        .borrow()
        .memory
        .read(
            rbo_runtime::audio::LOCK_SHADOW,
            (fields[1] + fields[3]) as usize,
        )?
        .to_vec();
    let unlocked = invoke(
        session,
        &Request::UnlockSoundBuffer {
            object,
            first: fields[0],
            second: fields[2],
            first_bytes: bytes[..fields[1] as usize].to_vec(),
            second_bytes: bytes[fields[1] as usize..].to_vec(),
        },
    )?;
    if unlocked.value != 0 {
        return Err("PCM diagnostic readback Unlock failed".into());
    }
    Ok(bytes)
}
/// Group: opt-in own silent fixture for the source Stop lifecycle diagnostic.
/// Native Lock/Unlock/Play below seed silence only; they are NOT guest services.
pub(super) fn prepare_silent_stop_fixture(session: &Session, event: u32) -> Result<()> {
    use windows_sys::Win32::{System::LibraryLoader::GetModuleHandleA, UI::WindowsAndMessaging::*};
    let window = unsafe {
        CreateWindowExA(
            0,
            c"STATIC".as_ptr().cast(),
            c"RBO silent stop fixture".as_ptr().cast(),
            WS_POPUP,
            0,
            0,
            64,
            64,
            ptr::null_mut(),
            ptr::null_mut(),
            GetModuleHandleA(ptr::null()),
            ptr::null(),
        )
    };
    if window.is_null() {
        return Err("Silent stop fixture window creation failed".into());
    }
    session.objects.borrow_mut().windows.push(window);
    let apply = |request: Request| -> Result<u32> {
        let reply = invoke(session, &request)?;
        if (reply.value as i32) < 0 {
            return Err(format!("Silent fixture HRESULT {:08x}", reply.value));
        }
        let identity = reply
            .writes
            .first()
            .map(|w| u32::from_le_bytes(w.bytes[..4].try_into().unwrap()))
            .unwrap_or(0);
        let mut m = session.machine.borrow_mut();
        for w in reply.writes {
            m.memory.write(w.address, &w.bytes)?;
        }
        Ok(identity)
    };
    let root = apply(Request::DirectSoundCreate8 {
        destination: 0x72000800,
    })?;
    apply(Request::SetSoundCooperativeLevel {
        object: root,
        window: 0x10004,
        level: 1,
    })?;
    let pcm = rbo_runtime::audio::PcmBuffer::checked(
        58800,
        [
            1, 0, 2, 0, 0x44, 0xac, 0, 0, 0x10, 0xb1, 2, 0, 4, 0, 16, 0, 0, 0,
        ],
    )?;
    let buffer = apply(Request::CreateSecondarySoundBuffer {
        object: root,
        destination: 0x720001fc,
        pcm,
        flags: 0x101e8,
    })?;
    let notify = apply(Request::QuerySoundNotify {
        object: buffer,
        destination: 0x72000200,
    })?;
    apply(Request::SetSoundNotifications {
        object: notify,
        positions: vec![[u32::MAX, event]],
    })?;
    {
        let mut m = session.machine.borrow_mut();
        m.memory.write32(0xa80810, root)?;
        m.memory.write32(0x720001f0, 1)?; // own fixture is now playing, not source constructor proof.
    }
    let pointer = session
        .objects
        .borrow()
        .sound
        .buffers
        .get(&buffer)
        .ok_or("Missing fixture buffer")?
        .lock()
        .map_err(|_| "Poisoned fixture buffer")?
        .pointer;
    // SAFETY: native buffer from the checked factory, local pointers/counts,
    // system SDK slots; no RefCell borrow or VM guard spans native operations.
    unsafe {
        let table = *(pointer as *const *const *const c_void);
        let lock: unsafe extern "system" fn(
            *mut c_void,
            u32,
            u32,
            *mut *mut c_void,
            *mut u32,
            *mut *mut c_void,
            *mut u32,
            u32,
        ) -> i32 = std::mem::transmute(*table.add(11));
        let unlock: unsafe extern "system" fn(
            *mut c_void,
            *mut c_void,
            u32,
            *mut c_void,
            u32,
        ) -> i32 = std::mem::transmute(*table.add(19));
        let volume: unsafe extern "system" fn(*mut c_void, i32) -> i32 =
            std::mem::transmute(*table.add(15));
        let play: unsafe extern "system" fn(*mut c_void, u32, u32, u32) -> i32 =
            std::mem::transmute(*table.add(12));
        let (mut a, mut b) = (ptr::null_mut(), ptr::null_mut());
        let (mut na, mut nb) = (0, 0);
        if lock(pointer as _, 0, 0, &mut a, &mut na, &mut b, &mut nb, 2) < 0 {
            return Err("Silent fixture Lock failed".into());
        }
        if na + nb != 58800 || (na > 0 && a.is_null()) || (nb > 0 && b.is_null()) {
            let _ = unlock(pointer as _, a, na, b, nb);
            return Err("Silent fixture Lock spans inconsistent".into());
        }
        if na > 0 {
            ptr::write_bytes(a, 0, na as usize);
        }
        if nb > 0 {
            ptr::write_bytes(b, 0, nb as usize);
        }
        if unlock(pointer as _, a, na, b, nb) < 0
            || volume(pointer as _, -10000) < 0
            || play(pointer as _, 0, 0, 1) < 0
        {
            return Err("Silent fixture Unlock/Volume/Play failed".into());
        }
    }
    std::thread::sleep(std::time::Duration::from_millis(10));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rbo_runtime::Host;
    #[test]fn bgm_and_sfx_native_buffers_keep_playing_outside_focus_without_changing_probe_contracts(){
        assert_eq!(secondary_flags(0x101e8,true).unwrap(),0x181e8);
        assert_eq!(secondary_flags(0x180e0,true).unwrap(),0x180e0);
        for flags in[0x101e8,0x180e0]{assert_eq!(secondary_flags(flags,false).unwrap(),flags);}
        for flags in[0,1,0x181e8,u32::MAX]{assert!(secondary_flags(flags,true).is_err());}
    }
    /// Explicit local hardware check, run with --ignored. No playback or assets.
    #[test]
    #[ignore = "requires a local Windows default audio device"]
    fn native_pcm_creation_caps_and_release() {
        let session = super::super::ddraw_session::tests::session();
        let root = invoke(
            &session,
            &Request::DirectSoundCreate8 {
                destination: 0x70000000,
            },
        )
        .unwrap();
        assert_eq!(root.value, 0);
        let object = u32::from_le_bytes(root.writes[0].bytes[..4].try_into().unwrap());
        // A real owned window and cooperation are required before playback.
        let window = unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::CreateWindowExA(
                0,
                c"STATIC".as_ptr().cast(),
                c"RBO silent audio test".as_ptr().cast(),
                windows_sys::Win32::UI::WindowsAndMessaging::WS_POPUP,
                0,
                0,
                64,
                64,
                ptr::null_mut(),
                ptr::null_mut(),
                windows_sys::Win32::System::LibraryLoader::GetModuleHandleA(ptr::null()),
                ptr::null(),
            )
        };
        assert!(!window.is_null());
        session.objects.borrow_mut().windows.push(window);
        assert_eq!(
            invoke(
                &session,
                &Request::SetSoundCooperativeLevel {
                    object,
                    window: 0x10004,
                    level: 1
                }
            )
            .unwrap()
            .value,
            0
        );
        let pcm = rbo_runtime::audio::PcmBuffer::checked(
            58800,
            [
                1, 0, 2, 0, 0x44, 0xac, 0, 0, 0x10, 0xb1, 2, 0, 4, 0, 16, 0, 0, 0,
            ],
        )
        .unwrap();
        let buffer = invoke(
            &session,
            &Request::CreateSecondarySoundBuffer {
                object,
                destination: 0x70000004,
                pcm,
                flags: 0x101e8,
            },
        )
        .unwrap();
        assert_eq!(buffer.value, 0);
        let child = u32::from_le_bytes(buffer.writes[0].bytes[..4].try_into().unwrap());
        assert_ne!(child, object);
        session
            .machine
            .borrow_mut()
            .memory
            .map(
                0x72000000,
                0x1000,
                rbo_runtime::Permission::ReadWrite,
                "own thread audio fixture",
                &[],
            )
            .unwrap();
        session
            .machine
            .borrow_mut()
            .memory
            .write32(0x7200021c, child)
            .unwrap();
        let lease = ThreadAudioHost::for_worker(&session, 0x72000000)
            .unwrap()
            .unwrap();
        assert!(invoke(&session, &Request::SoundBufferRelease { object: child }).is_err());
        let mut worker = crate::NativeHost::new(None).unwrap();
        worker.set_thread_audio(Some(lease));
        let observed = std::thread::spawn(move || {
            worker
                .invoke(&Request::SoundBufferStatus {
                    object: child,
                    destination: 0x70000020,
                })
                .unwrap()
        })
        .join()
        .unwrap();
        assert_eq!(observed.value, 0);
        assert_eq!(observed.writes[0].bytes, 0u32.to_le_bytes());
        // Exact native-span and byte roundtrip checks: contiguous and wrapped.
        for (offset, count, expected_first, expected_second) in
            [(0, 58800, 58800, 0), (58000, 1600, 800, 800)]
        {
            let locked = invoke(
                &session,
                &Request::LockSoundBuffer {
                    object: child,
                    offset,
                    bytes: count,
                    outputs: [0x70000040, 0x70000044, 0x70000048, 0x7000004c],
                    flags: 0,
                },
            )
            .unwrap();
            assert_eq!(locked.value, 0);
            let values = locked
                .writes
                .iter()
                .map(|w| u32::from_le_bytes(w.bytes[..4].try_into().unwrap()))
                .collect::<Vec<_>>();
            assert_eq!(
                values,
                [
                    rbo_runtime::audio::LOCK_SHADOW,
                    expected_first,
                    if expected_second > 0 {
                        rbo_runtime::audio::LOCK_SHADOW + expected_first
                    } else {
                        0
                    },
                    expected_second
                ]
            );
            assert!(invoke(&session, &Request::SoundBufferRelease { object: child }).is_err());
            let pattern = (0..count).map(|n| (n % 251) as u8).collect::<Vec<_>>();
            session
                .machine
                .borrow_mut()
                .memory
                .write(rbo_runtime::audio::LOCK_SHADOW, &pattern)
                .unwrap();
            let unlock = Request::UnlockSoundBuffer {
                object: child,
                first: values[0],
                second: values[2],
                first_bytes: pattern[..expected_first as usize].to_vec(),
                second_bytes: pattern[expected_first as usize..].to_vec(),
            };
            assert!(invoke(
                &session,
                &Request::UnlockSoundBuffer {
                    object: child,
                    first: values[0] + 1,
                    second: values[2],
                    first_bytes: pattern[..expected_first as usize].to_vec(),
                    second_bytes: pattern[expected_first as usize..].to_vec()
                }
            )
            .is_err());
            assert_eq!(invoke(&session, &unlock).unwrap().value, 0);
            assert!(invoke(&session, &unlock).is_err());
            assert!(session
                .machine
                .borrow()
                .memory
                .read(rbo_runtime::audio::LOCK_SHADOW, 1)
                .is_err());
            let pointer = session
                .objects
                .borrow()
                .sound
                .buffers
                .get(&child)
                .unwrap()
                .lock()
                .unwrap()
                .pointer;
            unsafe {
                let table = *(pointer as *const *const *const c_void);
                let lock: unsafe extern "system" fn(
                    *mut c_void,
                    u32,
                    u32,
                    *mut *mut c_void,
                    *mut u32,
                    *mut *mut c_void,
                    *mut u32,
                    u32,
                ) -> i32 = std::mem::transmute(*table.add(11));
                let (mut a, mut b) = (ptr::null_mut(), ptr::null_mut());
                let (mut na, mut nb) = (0, 0);
                assert_eq!(
                    lock(
                        pointer as _,
                        offset,
                        count,
                        &mut a,
                        &mut na,
                        &mut b,
                        &mut nb,
                        0
                    ),
                    0
                );
                assert_eq!((na, nb), (expected_first, expected_second));
                assert_eq!(
                    std::slice::from_raw_parts(a.cast::<u8>(), na as usize),
                    &pattern[..na as usize]
                );
                if nb > 0 {
                    assert_eq!(
                        std::slice::from_raw_parts(b.cast::<u8>(), nb as usize),
                        &pattern[na as usize..]
                    );
                }
                assert_eq!(
                    native_unlock(
                        pointer,
                        BufferLock {
                            shadow_base:0,
                            first: a as usize,
                            second: b as usize,
                            first_len: na,
                            second_len: nb
                        }
                    ),
                    0
                );
            }
        }
        let queried = invoke(
            &session,
            &Request::QuerySoundNotify {
                object: child,
                destination: 0x70000008,
            },
        )
        .unwrap();
        assert_eq!(queried.value, 0);
        let notify = u32::from_le_bytes(queried.writes[0].bytes[..4].try_into().unwrap());
        let event = session
            .host
            .borrow_mut()
            .invoke(&Request::CreateEvent {
                manual_reset: false,
                initial_state: false,
                name: None,
            })
            .unwrap()
            .value;
        assert_ne!(event, 0);
        assert!(invoke(
            &session,
            &Request::SetSoundNotifications {
                object: notify,
                positions: vec![[58800, event]]
            }
        )
        .is_err());
        assert!(invoke(
            &session,
            &Request::SetSoundNotifications {
                object: notify,
                positions: vec![[u32::MAX, 0xdead]]
            }
        )
        .is_err());
        assert_eq!(
            invoke(
                &session,
                &Request::SetSoundNotifications {
                    object: notify,
                    positions: vec![[u32::MAX, event]]
                }
            )
            .unwrap()
            .value,
            0
        );
        let witness = session.host.borrow().audio_events(&[event]).unwrap();
        // Deliberately close the guest event. The buffer retains its duplicate;
        // the witness below observes the same kernel event without guest access.
        assert_eq!(
            session
                .host
                .borrow_mut()
                .invoke(&Request::CloseHandle { handle: event })
                .unwrap()
                .value,
            1
        );
        let pointer = session
            .objects
            .borrow()
            .sound
            .buffers
            .get(&child)
            .unwrap()
            .lock()
            .unwrap()
            .pointer;
        // Own silent PCM fixture only: raw SDK-equivalent Lock/Unlock/Play. No
        // source upload path is implemented or inferred from these test calls.
        unsafe {
            let table = *(pointer as *const *const *const c_void);
            let lock: unsafe extern "system" fn(
                *mut c_void,
                u32,
                u32,
                *mut *mut c_void,
                *mut u32,
                *mut *mut c_void,
                *mut u32,
                u32,
            ) -> i32 = std::mem::transmute(*table.add(11));
            let unlock: unsafe extern "system" fn(
                *mut c_void,
                *mut c_void,
                u32,
                *mut c_void,
                u32,
            ) -> i32 = std::mem::transmute(*table.add(19));
            let volume: unsafe extern "system" fn(*mut c_void, i32) -> i32 =
                std::mem::transmute(*table.add(15));
            let play: unsafe extern "system" fn(*mut c_void, u32, u32, u32) -> i32 =
                std::mem::transmute(*table.add(12));
            let (mut a, mut b) = (ptr::null_mut(), ptr::null_mut());
            let (mut na, mut nb) = (0, 0);
            assert_eq!(
                lock(pointer as _, 0, 0, &mut a, &mut na, &mut b, &mut nb, 2),
                0
            );
            assert_eq!(na + nb, 58800);
            if na > 0 {
                assert!(!a.is_null());
                ptr::write_bytes(a, 0, na as usize);
            }
            if nb > 0 {
                assert!(!b.is_null());
                ptr::write_bytes(b, 0, nb as usize);
            }
            assert_eq!(unlock(pointer as _, a, na, b, nb), 0);
            assert_eq!(volume(pointer as _, -10000), 0);
            assert_eq!(play(pointer as _, 0, 0, 1), 0);
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        assert_eq!(
            invoke(&session, &Request::StopSoundBuffer { object: child })
                .unwrap()
                .value,
            0
        );
        assert_eq!(
            unsafe {
                windows_sys::Win32::System::Threading::WaitForSingleObject(witness.0[0] as _, 1000)
            },
            0
        );
        let status = invoke(
            &session,
            &Request::SoundBufferStatus {
                object: child,
                destination: 0x7000000c,
            },
        )
        .unwrap();
        assert_eq!(status.value, 0);
        assert_eq!(status.writes[0].bytes, 0u32.to_le_bytes());
        assert_eq!(
            invoke(&session, &Request::SoundNotifyRelease { object: notify })
                .unwrap()
                .value,
            0
        );

        assert_eq!(
            invoke(&session, &Request::SoundBufferRelease { object: child })
                .unwrap()
                .value,
            0
        );
        assert!(invoke(&session, &Request::SoundBufferRelease { object: child }).is_err());
        assert_eq!(
            invoke(&session, &Request::DirectSoundRelease { object })
                .unwrap()
                .value,
            0
        );
        assert!(session.objects.borrow_mut().sound.cleanup().is_empty());
    }
}

#[cfg(test)]
mod play_contract_tests {
    use super::*;
    #[repr(C)] struct Fake {table:*const usize,flags:u32,reserved:u32,priority:u32,calls:u32,result:i32}
    unsafe extern "system" fn play(p:*mut c_void,reserved:u32,priority:u32,flags:u32)->i32 {
        let f=unsafe{&mut *p.cast::<Fake>()};f.flags=flags;f.reserved=reserved;f.priority=priority;f.calls+=1;f.result
    }
    #[test] fn sound_play_native_abi_preserves_flags_and_hresult_without_audio_device() {
        let mut table=[0usize;13];table[12]=play as *const () as usize;
        let mut f=Fake{table:table.as_ptr(),flags:99,reserved:99,priority:99,calls:0,result:0};
        let p=(&mut f as *mut Fake) as usize;
        for flags in [0,1]{assert_eq!(unsafe{play_native(p,flags)},0);assert_eq!((f.flags,f.reserved,f.priority),(flags,0,0));}
        f.result=-12345;assert_eq!(unsafe{play_native(p,0)},-12345);assert_eq!(f.calls,3);
    }
}

#[cfg(test)]
mod duplicate_contract_tests {
    use super::*;
    #[test]
    fn device_lease_outlives_ui_owner_until_last_worker_buffer() {
        #[repr(C)] struct Device {table:*const usize,refs:u32}
        unsafe extern "system" fn add(p:*mut c_void)->u32 {let d=unsafe{&mut *p.cast::<Device>()};d.refs+=1;d.refs}
        unsafe extern "system" fn release(p:*mut c_void)->u32 {let d=unsafe{&mut *p.cast::<Device>()};assert!(d.refs>0);d.refs-=1;d.refs}
        let table=[0,add as *const () as usize,release as *const () as usize];
        let mut device=Device{table:table.as_ptr(),refs:1};let pointer=&mut device as *mut _ as usize;
        // Load only the system implementation DLL, without creating audio or windows.
        let library=unsafe{LoadLibraryExA(c"dsound.dll".as_ptr().cast(),ptr::null_mut(),LOAD_LIBRARY_SEARCH_SYSTEM32)};
        assert!(!library.is_null());let module=Arc::new(SoundModule(library as usize));
        let lease=unsafe{retain_device(pointer,module)};assert_eq!(device.refs,2);
        let worker=lease.clone();let duplicate=lease.clone();drop(lease);
        assert_eq!(unsafe{release(pointer as _)},1); // UI drops its own reference.
        drop(duplicate);assert_eq!(device.refs,1);
        drop(worker);assert_eq!(device.refs,0); // Last worker owns the final release.
    }
    #[repr(C)] struct FakeBuffer {table:*const usize,bytes:u32,volume:i32,caps_hr:i32,get_hr:i32,set_hr:i32,sets:[i32;2],set_count:usize,releases:u32}
    #[repr(C)] struct FakeParent {table:*const usize,source:usize,output:usize,hr:i32,calls:u32}
    unsafe extern "system" fn duplicate(p:*mut c_void,source:*mut c_void,out:*mut *mut c_void)->i32 {
        let f=unsafe{&mut *p.cast::<FakeParent>()};assert_eq!(source as usize,f.source);f.calls+=1;
        unsafe{*out=f.output as *mut c_void};f.hr
    }
    unsafe extern "system" fn release(p:*mut c_void)->u32 {let f=unsafe{&mut *p.cast::<FakeBuffer>()};f.releases+=1;0}
    unsafe extern "system" fn caps(p:*mut c_void,out:*mut u32)->i32 {
        let f=unsafe{&mut *p.cast::<FakeBuffer>()};assert_eq!(unsafe{*out},20);unsafe{*out.add(2)=f.bytes};f.caps_hr
    }
    unsafe extern "system" fn volume(p:*mut c_void,out:*mut i32)->i32 {let f=unsafe{&mut *p.cast::<FakeBuffer>()};unsafe{*out=f.volume};f.get_hr}
    unsafe extern "system" fn set_volume(p:*mut c_void,value:i32)->i32 {
        let f=unsafe{&mut *p.cast::<FakeBuffer>()};assert!(f.set_count<2);f.sets[f.set_count]=value;f.set_count+=1;f.volume=value;f.set_hr
    }
    fn buffer(table:*const usize,volume:i32)->FakeBuffer {FakeBuffer{table,bytes:1024,volume,caps_hr:0,get_hr:0,set_hr:0,sets:[0;2],set_count:0,releases:0}}
    #[test]
    fn duplicate_sound_contract_preserves_native_identity_volume_and_failure_cleanup() {
        let mut child_table=[0usize;16];child_table[2]=release as *const () as usize;child_table[3]=caps as *const () as usize;
        child_table[6]=volume as *const () as usize;child_table[15]=set_volume as *const () as usize;
        let mut parent_table=[0usize;6];parent_table[5]=duplicate as *const () as usize;
        for value in [0,-400,-10000] {
            let mut source=buffer(child_table.as_ptr(),value);let mut child=buffer(child_table.as_ptr(),0);
            let mut parent=FakeParent{table:parent_table.as_ptr(),source:&mut source as *mut _ as usize,output:&mut child as *mut _ as usize,hr:0,calls:0};
            let (hr,pending)=unsafe{duplicate_native(&mut parent as *mut _ as usize,parent.source,1024)}.unwrap();
            assert_eq!(hr,0);assert_eq!(parent.calls,1);assert_eq!(pending.as_ref().unwrap().0,parent.output);
            assert_eq!(child.sets,[if value==0 {-1}else{value+1},value]);assert_eq!(child.volume,value);
            assert_eq!((source.volume,source.set_count,source.releases),(value,0,0));
            drop(pending);assert_eq!(child.releases,1);
        }
        for kind in 0..7 {
            let mut source=buffer(child_table.as_ptr(),-500);let mut child=buffer(child_table.as_ptr(),0);
            let mut parent=FakeParent{table:parent_table.as_ptr(),source:&mut source as *mut _ as usize,output:&mut child as *mut _ as usize,hr:0,calls:0};
            match kind {
                0=>{parent.hr=0x88780032u32 as i32;parent.output=0;},
                1=>parent.output=0,
                2=>child.bytes=512,
                3=>source.get_hr=-1,
                4=>child.set_hr=-1,
                5=>parent.hr=-1,
                6=>child.caps_hr=-1,
                _=>unreachable!(),
            }
            let result=unsafe{duplicate_native(&mut parent as *mut _ as usize,parent.source,1024)};
            if kind==0 {let (hr,pending)=result.unwrap();assert_eq!(hr,0x88780032);assert!(pending.is_none());}
            else {assert!(result.is_err());}
            assert_eq!(child.releases,if kind<=1 {0}else{1});assert_eq!(source.releases,0);
        }
    }
}

#[cfg(test)]mod lease_completion_tests{
 use super::*;
 #[test]fn release_waits_for_worker_lease_and_drops_payload_exactly_once(){
  let count=Arc::new(std::sync::atomic::AtomicUsize::new(0));struct Payload(Arc<std::sync::atomic::AtomicUsize>);impl Drop for Payload{fn drop(&mut self){self.0.fetch_add(1,std::sync::atomic::Ordering::SeqCst);}}
  let shared=Arc::new(Payload(count.clone()));let worker=shared.clone();let t=std::thread::spawn(move||{std::thread::sleep(std::time::Duration::from_millis(5));drop(worker);});let value=await_unique(shared,std::time::Duration::from_secs(1)).ok().unwrap();assert_eq!(count.load(std::sync::atomic::Ordering::SeqCst),0);drop(value);t.join().unwrap();assert_eq!(count.load(std::sync::atomic::Ordering::SeqCst),1);
 }
 #[test]fn lease_timeout_preserves_ownership_and_allows_a_later_safe_release(){
  let shared=Arc::new(17u32);let worker=shared.clone();let held=await_unique(shared,std::time::Duration::ZERO).err().unwrap();assert_eq!(*held,17);assert_eq!(Arc::strong_count(&held),2);drop(worker);assert_eq!(await_unique(held,std::time::Duration::ZERO).ok(),Some(17));
 }
}

#[cfg(test)]mod leased_buffer_release_tests{
 use super::*;
 #[repr(C)]struct Fake{table:*const usize,releases:u32}
 unsafe extern "system" fn release(p:*mut c_void)->u32{unsafe{(*p.cast::<Fake>()).releases+=1;}7}
 #[test]fn buffer_release_waits_for_lease_and_returns_actual_native_count(){
  let table=[0usize,0,release as *const () as usize];let mut fake=Fake{table:table.as_ptr(),releases:0};let pointer=&mut fake as *mut _ as usize;
  let library=unsafe{LoadLibraryExA(c"dsound.dll".as_ptr().cast(),ptr::null_mut(),LOAD_LIBRARY_SEARCH_SYSTEM32)};assert!(!library.is_null());let module=Arc::new(SoundModule(library as usize));
  let buffer=Arc::new(Mutex::new(Buffer{pointer,bytes:8,master_volume:100,source_volume:0,sample_group:0,positions:Arc::new(Mutex::new(Vec::new())),events:Arc::new(Mutex::new(None)),locked:None,_device:Arc::new(DeviceLease{pointer,_module:module.clone()}),_module:module}));
  let session=super::super::ddraw_session::tests::session();session.objects.borrow_mut().sound.buffers.insert(0x76000000,buffer.clone());let worker=buffer;let thread=std::thread::spawn(move||{std::thread::sleep(std::time::Duration::from_millis(5));drop(worker);});
  let reply=invoke(&session,&Request::SoundBufferRelease{object:0x76000000}).unwrap();thread.join().unwrap();assert_eq!(reply.value,7);assert!(reply.writes.is_empty());assert!(session.objects.borrow().sound.buffers.is_empty());assert_eq!(fake.releases,2);
 }
}

#[cfg(test)]
mod replaced_stream_tests {
    use super::*;
    use rbo_runtime::{Flow,Host,Machine,Memory,Permission,image::Import,threads::Process};
    #[repr(C)] struct Fake {table:*const usize,stops:u32,releases:u32}
    unsafe extern "system" fn release(p:*mut c_void)->u32 {unsafe{(*p.cast::<Fake>()).releases+=1;}7}
    unsafe extern "system" fn stop(p:*mut c_void)->i32 {unsafe{(*p.cast::<Fake>()).stops+=1;}0}
    // Independent worker fixture follows the observed stop-event/ExitThread path;
    // it holds a real ThreadAudioHost lease while blocked on native event handles.
    fn worker(m:&mut Machine)->Result<Flow>{m.tick(m.pc)?;match m.pc{
        0x417f20=>{m.regs[6]=m.memory.read32(m.regs[4]+4)?;m.push32(5000)?;m.push32(0)?;m.push32(m.regs[6]+0x300)?;m.push32(3)?;Ok(Flow::Call{target:0x20000000,return_to:0x417f46})},
        0x417f46=>{if m.regs[0]!=2 || m.memory.read32(m.regs[6]+0x1ec)?!=0{return Err("Unexpected stream stop event/state".into());}m.memory.write32(m.regs[6]+0x1f0,2)?;m.push32(1)?;Ok(Flow::Call{target:0x20000020,return_to:0x417f6e})},
        _=>Err("Unexpected stream fixture block".into())}}
    #[test]
    fn source_replacement_joins_an_inactive_worker_before_native_buffer_release(){
        for state in [0,2,4] {for caller in [0x4180e7,0x417c1a] {
            let mut session=super::super::ddraw_session::tests::session();
            let imports=vec![Import{stub:0x20000000,slot:0,library:"KERNEL32.dll".into(),name:Some("WaitForMultipleObjects".into()),ordinal:None},Import{stub:0x20000020,slot:0,library:"KERNEL32.dll".into(),name:Some("ExitThread".into()),ordinal:None}];
            let mut m=Machine::from_image(Memory::default(),imports,b"",false).unwrap();
            m.memory.map(0x72000000,4096,Permission::ReadWrite,"own retired stream fixture",&[]).unwrap();
            let object=0x76000000;
            for (offset,value) in [(0x1fc,object),(0x21c,object),(0x1ec,1),(0x1f0,state)] {m.memory.write32(0x72000000+offset,value).unwrap();}
            m.memory.write32(m.regs[4],caller).unwrap();m.regs[6]=0x72000000;
            let mut tokens=vec![];
            for i in 0..3 {let token=session.host.borrow_mut().invoke(&Request::CreateEvent{manual_reset:false,initial_state:false,name:None}).unwrap().value;m.memory.write32(0x72000300+i*4,token).unwrap();tokens.push(token);}
            session.machine=rbo_runtime::shared::SharedMachine::new(m);
            let events=session.host.borrow().audio_events(&tokens).unwrap();
            let mut table=[0usize;20];table[2]=release as *const () as usize;table[18]=stop as *const () as usize;
            let mut fake=Fake{table:table.as_ptr(),stops:0,releases:0};let pointer=&mut fake as *mut _ as usize;
            let library=unsafe{LoadLibraryExA(c"dsound.dll".as_ptr().cast(),ptr::null_mut(),LOAD_LIBRARY_SEARCH_SYSTEM32)};assert!(!library.is_null());let module=Arc::new(SoundModule(library as usize));
            let buffer=Arc::new(Mutex::new(Buffer{pointer,bytes:8,master_volume:100,source_volume:0,sample_group:0,positions:Arc::new(Mutex::new(Vec::new())),events:Arc::new(Mutex::new(Some(events))),locked:None,_device:Arc::new(DeviceLease{pointer,_module:module.clone()}),_module:module}));
            session.objects.borrow_mut().sound.buffers.insert(object,buffer);
            let mut host=session.host.borrow().experimental_thread_host().unwrap();host.set_thread_audio(ThreadAudioHost::for_worker(&session,0x72000000).unwrap());
            let process=Arc::new(Process::from_shared(session.machine.clone(),worker));let context=process.create_context_auto(0x417f20,0x72000000).unwrap();
            let (handle,_)=session.objects.borrow_mut().threads.create(process,context,Box::new(host)).unwrap();
            session.machine.borrow_mut().memory.write32(0x72000210,handle).unwrap();
            register_stream_worker(&session,0x417f20,0x72000000,handle).unwrap();
            assert_eq!(session.objects.borrow().threads.wait(handle,0).unwrap(),258);
            let reply=invoke(&session,&Request::SoundBufferRelease{object}).unwrap();
            assert_eq!(reply.value,7);assert!(reply.writes.is_empty());assert_eq!((fake.stops,fake.releases),(1,2));
            assert!(!session.objects.borrow().threads.owns(handle));assert!(session.objects.borrow().sound.buffers.is_empty());assert!(session.objects.borrow().sound.stream_workers.is_empty());
            let m=session.machine.borrow();assert_eq!(m.memory.read32(0x72000210).unwrap(),0);assert_eq!(m.memory.read32(0x720001f0).unwrap(),2);assert_eq!(m.memory.read32(m.regs[4]).unwrap(),caller);
            drop(m);for handle in tokens {session.host.borrow_mut().invoke(&Request::CloseHandle{handle}).unwrap();}
        }}
    }
}

#[cfg(test)]
mod rollback_pcm_tests {
    use super::*;
    #[repr(C)]
    struct Fake {table:*const usize,bytes:[u8;16],unlocks:u32}
    unsafe extern "system" fn lock(p:*mut c_void,offset:u32,count:u32,a:*mut *mut c_void,na:*mut u32,b:*mut *mut c_void,nb:*mut u32,_flags:u32)->i32{
        let f=unsafe{&mut *p.cast::<Fake>()};let first=count.min(16-offset);
        unsafe{*a=f.bytes.as_mut_ptr().add(offset as usize).cast();*na=first;*nb=count-first;*b=if *nb==0{ptr::null_mut()}else{f.bytes.as_mut_ptr().cast()};}0
    }
    unsafe extern "system" fn unlock(p:*mut c_void,_a:*mut c_void,_na:u32,_b:*mut c_void,_nb:u32)->i32{unsafe{(*p.cast::<Fake>()).unlocks+=1;}0}
    #[test]
    fn confirmed_pcm_wrap_writes_exact_native_spans_and_always_unlocks(){
        let mut table=[0usize;20];table[11]=lock as *const () as usize;table[19]=unlock as *const () as usize;
        let mut fake=Fake{table:table.as_ptr(),bytes:[0;16],unlocks:0};let pointer=&mut fake as *mut Fake as usize;
        with_native_pcm_spans(pointer,16,12,10,|a,b|{a.fill(7);b.fill(9);}).unwrap();
        assert_eq!(&fake.bytes[..6],&[9;6]);assert_eq!(&fake.bytes[12..],&[7;4]);assert_eq!(fake.unlocks,1);
        let data=with_native_pcm_spans(pointer,16,12,10,|a,b|[&*a,&*b].concat()).unwrap();assert_eq!(data,[vec![7;4],vec![9;6]].concat());assert_eq!(fake.unlocks,2);
    }
}
