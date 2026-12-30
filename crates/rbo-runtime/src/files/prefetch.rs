//! Bounded read-ahead of read-only resources. A worker owns the native File
//! while reading; guest memory and source execution never leave the caller.
use std::{fs::File,io::{self,Read,Seek,SeekFrom},sync::{mpsc,OnceLock,atomic::{AtomicUsize,AtomicU64,Ordering}}};
const WINDOW:usize=256*1024;
static WINDOWS:AtomicUsize=AtomicUsize::new(0);
static PREFETCH_BYTES:AtomicU64=AtomicU64::new(0);
static HIT_BYTES:AtomicU64=AtomicU64::new(0);
pub(super) fn log_stats(){rbo_diagnostics::line(format_args!("RBO_RESOURCE read_ahead_bytes={} cache_hit_bytes={} retained_window_limit_bytes={} active_windows={}",PREFETCH_BYTES.load(Ordering::Relaxed),HIT_BYTES.load(Ordering::Relaxed),WINDOW*8,WINDOWS.load(Ordering::Relaxed)));}
struct Permit;
impl Permit{fn acquire()->Option<Self>{let mut n=WINDOWS.load(Ordering::Acquire);loop{if n>=8{return None}match WINDOWS.compare_exchange_weak(n,n+1,Ordering::AcqRel,Ordering::Acquire){Ok(_)=>return Some(Self),Err(actual)=>n=actual}}}}
impl Drop for Permit{fn drop(&mut self){WINDOWS.fetch_sub(1,Ordering::AcqRel);}}
struct Completed{file:File,bytes:Vec<u8>,permit:Permit}
struct Job{file:File,bytes:Vec<u8>,permit:Permit,reply:mpsc::SyncSender<Completed>}
fn worker()->Option<&'static mpsc::SyncSender<Job>> {
    static WORKER:OnceLock<Option<mpsc::SyncSender<Job>>>=OnceLock::new();
    WORKER.get_or_init(||{
        let(tx,rx)=mpsc::sync_channel::<Job>(2);
        std::thread::Builder::new().name("rbo-resource-read-ahead".into()).spawn(move||{
            while let Ok(mut job)=rx.recv(){
                let mut bytes=job.bytes;bytes.resize(WINDOW,0);
                match job.file.read(&mut bytes){Ok(n)=>bytes.truncate(n),Err(_)=>bytes.clear()}
                PREFETCH_BYTES.fetch_add(bytes.len()as u64,Ordering::Relaxed);
                let _=job.reply.send(Completed{file:job.file,bytes,permit:job.permit});
            }
        }).ok().map(|_|tx)
    }).as_ref()
}
pub(super) struct ResourceFile {
    file:Option<File>,pending:Option<mpsc::Receiver<Completed>>,
    window:Vec<u8>,permit:Option<Permit>,start:u64,position:u64,
    known_end: Option<u64>,
    physical: Option<u64>,
    last_read_end: Option<u64>,
    packed: bool,
    abandon_prefetch: bool,
}
impl ResourceFile {
    pub fn new(file:File)->Self{Self{file:Some(file),pending:None,window:Vec::new(),permit:None,start:0,position:0,known_end:None,physical:None,last_read_end:None,packed:false,abandon_prefetch:false}}

    pub(super) fn new_archive(file: File) -> Self {
        let mut archive = Self::new(file);
        archive.packed = true;
        archive.physical = Some(0);
        archive
    }
    pub(super) fn close_kind(&self) -> &'static str {
        match (self.packed, self.pending.is_some()) {
            (true, true) => "archive_pending",
            (true, false) => "archive_resident",
            (false, true) => "image_pending",
            (false, false) => "resident",
        }
    }

    fn complete(&mut self)->io::Result<()> {
        if let Some(rx)=self.pending.take(){
            let done=rx.recv().map_err(|_|io::Error::other("Read-ahead worker disconnected"))?;
            // A failed speculative read may leave an unknown native cursor.
            self.physical = if done.bytes.is_empty() { None } else { self.start.checked_add(done.bytes.len() as u64) };
            self.file=Some(done.file);self.window=done.bytes;self.permit=Some(done.permit);
            if self.window.is_empty(){self.window=Vec::new();self.permit=None;}
        }Ok(())
    }
    fn native(&mut self)->io::Result<&mut File>{self.complete()?;self.file.as_mut().ok_or_else(||io::Error::other("Resource file unavailable"))}
    #[cfg(feature = "online-experiment")]
    pub(super) fn logical_position(&self) -> u64 { self.position }
    // The read-ahead buffer is indexed by logical file offsets. A restored
    // cursor can reuse it; any cache miss seeks before reading.
    #[cfg(feature = "online-experiment")]
    pub(super) fn restore_logical_position(&mut self, position: u64) { self.position = position; }
    pub fn metadata(&mut self)->io::Result<std::fs::Metadata>{
        let info = self.native()?.metadata()?;
        self.known_end = Some(info.len());
        Ok(info)
    }
    // Newly opened image handles are positioned at byte zero.
    pub(super) fn new_image(file: File) -> Self {
        let mut image = Self::new(file);
        image.abandon_prefetch = true;
        image.prefetch();
        image
    }
    fn align(&mut self,position:u64)->io::Result<()> {
        if self.physical != Some(position) {
            self.physical = None;
            self.native()?.seek(SeekFrom::Start(position))?;
            self.physical = Some(position);
        }
        Ok(())
    }
    fn prefetch(&mut self) {
        // Only a small number of resource handles retain speculative windows.
        // One worker + two queued jobs bound outstanding I/O and queue memory.
        let Some(tx)=worker()else{return};
        let Some(permit)=self.permit.take().or_else(Permit::acquire)else{return};
        let Some(file)=self.file.take()else{return};
        let bytes=std::mem::take(&mut self.window);
        let(reply,rx)=mpsc::sync_channel(1);
        match tx.try_send(Job{file,bytes,permit,reply}){
            Ok(())=>{self.start=self.position;self.pending=Some(rx);},
            Err(mpsc::TrySendError::Full(job)|mpsc::TrySendError::Disconnected(job))=>{self.file=Some(job.file);self.window=job.bytes;self.permit=Some(job.permit);}
        }
    }
}
impl Read for ResourceFile {
    fn read(&mut self,destination:&mut[u8])->io::Result<usize>{
        self.complete()?;
        if destination.is_empty(){return Ok(0)}
        let offset=self.position.checked_sub(self.start).and_then(|n|usize::try_from(n).ok());
        // A window crossing only needs a native read for the missing suffix.
        let prefix = offset.and_then(|i| self.window.get(i..)).unwrap_or_default();
        let copied = prefix.len().min(destination.len());
        if copied > 0 {
            destination[..copied].copy_from_slice(&prefix[..copied]);
            HIT_BYTES.fetch_add(copied as u64, Ordering::Relaxed);
        }
        let cached = copied == destination.len();
        let n = if cached {
            copied
        } else {
            let position = self.position + copied as u64;
            self.align(position)?;
            self.physical = None;
            let read = self.native()?.read(&mut destination[copied..])?;
            self.physical = position.checked_add(read as u64);
            copied + read
        };
        let sequential = self.last_read_end == Some(self.position);
        self.position+=n as u64;
        self.last_read_end = Some(self.position);
        // A native read already leaves the handle at the next byte. Keep
        // streaming when a window is consumed in smaller texture chunks.
        // A PAC header is often followed by a seek. Do not pin one of the
        // eight windows until the stream actually reads sequentially.
        if self.packed && !cached && !sequential {
            self.window = Vec::new();
            self.permit = None;
            return Ok(n);
        }
        let archive_stream = self.packed && !cached && sequential && n >= 16;
        // Avoid scheduling a guaranteed EOF read that CloseHandle would wait
        // for. The size is a hint only, never a limit on real reads.
        if n == 0 || self.known_end.is_some_and(|end| self.position >= end) { return Ok(n); }
        if archive_stream || ((n >= 4096 || (cached && n > 0))
            && self.position >= self.start+self.window.len() as u64) {
            self.window.clear();let position=self.position;
            // A cached read may not match the native cursor after a source seek.
            if cached { self.align(position)?; }
            self.prefetch();
        }
        Ok(n)
    }
}
impl Seek for ResourceFile {
    fn seek(&mut self,from:SeekFrom)->io::Result<u64>{
        if matches!(from, SeekFrom::Current(0)) { return Ok(self.position); }
        // Resolve Current against the logical cursor, never speculative I/O.
        let target=match from {
            SeekFrom::Current(n)=>SeekFrom::Start(self.position.checked_add_signed(n).ok_or_else(||io::Error::from(io::ErrorKind::InvalidInput))?),
            other=>other,
        };
        // Reposition within completed look-ahead without a native seek.
        // A future miss always restores the native cursor before reading.
        if let SeekFrom::Start(position) = target {
            if position.checked_sub(self.start).is_some_and(|offset| offset < self.window.len() as u64) {
                self.position = position;
                return Ok(position);
            }
        }
        self.complete()?;
        self.physical = None;
        let position=self.native()?.seek(target)?;
        self.physical = Some(position);
        self.position=position;
        if !self.window.is_empty() && !position.checked_sub(self.start)
            .is_some_and(|offset| offset < self.window.len() as u64) {
            self.window = Vec::new();
            self.permit = None;
        }
        Ok(position)
    }
}
impl Drop for ResourceFile {
    fn drop(&mut self) {
        // The worker owns the file, permit and buffer. Dropping the receiver
        // discards late results. Loose files still close before a rename.
        if !self.packed && !self.abandon_prefetch { let _ = self.complete(); }
    }
}

#[cfg(test)]mod tests{
    use super::*;
    #[test]fn sequential_random_seek_eof_and_close_match_native_file(){
        use std::io::Write;
        let path=std::env::temp_dir().join(format!("rbo-read-ahead-{}-{:?}.bin",std::process::id(),std::thread::current().id()));
        let data:Vec<_>=(0..WINDOW*4+37).map(|n|(n.wrapping_mul(37)>>5)as u8).collect();
        {let mut f=File::create(&path).unwrap();f.write_all(&data).unwrap();}
        let mut expected=File::open(&path).unwrap();let mut actual=ResourceFile::new(File::open(&path).unwrap());
        assert_eq!(actual.metadata().unwrap().len(),data.len() as u64);
        actual.seek(SeekFrom::End(-4096)).unwrap();
        actual.read_exact(&mut [0u8;4096]).unwrap();
        assert!(actual.pending.is_none());
        assert_eq!(actual.stream_position().unwrap(),data.len() as u64);
        for seek in [SeekFrom::Start(0),SeekFrom::Current(27),SeekFrom::Current(-31),SeekFrom::End(-8192),SeekFrom::Start(0)]{
            assert_eq!(actual.seek(seek).unwrap(),expected.seek(seek).unwrap());
            for size in [65536,17,65536,WINDOW,8192,7]{
                let(mut a,mut b)=(vec![0;size],vec![0;size]);let na=actual.read(&mut a).unwrap();let nb=expected.read(&mut b).unwrap();assert_eq!(na,nb);assert_eq!(&a[..na],&b[..nb]);
            }
            assert_eq!(actual.metadata().unwrap().len(),data.len()as u64);
        }
        let mut packed = ResourceFile::new_archive(File::open(&path).unwrap());
        for offset in [0, 12345, 99, 65536, 113] {
            packed.seek(SeekFrom::Start(offset)).unwrap();
            let mut block = [0;64];
            packed.read_exact(&mut block).unwrap();
            assert_eq!(block[..],data[offset as usize..offset as usize+64]);
            assert!(packed.pending.is_none());
        }
        let mut block = [0;64];
        packed.read_exact(&mut block).unwrap();
        assert_eq!(block[..],data[177..241]);
        packed.complete().unwrap();
        drop(packed);
        drop(actual);drop(expected);std::fs::remove_file(path).unwrap();
    }
}
