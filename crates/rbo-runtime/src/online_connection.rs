//! Direct-IP transport for the diagnostic probe and cooperative game lobby.
//! The dedicated game protocol retains the connection, agrees on content and
//! checkpoints, and exchanges only explicitly selected character files.
use super::{
    pacing::OnlinePacer, tavern::TavernRoster, IsolatedRollback, RollbackTiming, TICKS_PER_SECOND,
};
use crate::{Machine, Memory, Permission, Result};
use bincode::Options;
use ggrs::{Message, NonBlockingSocket, SessionState};
use std::{
    cell::RefCell,
    io::{ErrorKind, Read, Write},
    net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream, ToSocketAddrs, UdpSocket},
    rc::Rc,
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

const PROTOCOL: &[u8; 16] = b"RBO-PROBE-000001";
const GAME_PROTOCOL: &[u8; 16] = b"RBO-GAME--000018";
const FRAMES: u64 = 5 * TICKS_PER_SECOND as u64;
const STATE: u32 = 0x2000;
const LIMIT: usize = 128 * 1024 * 1024;
const MAX_DATAGRAM: usize = 4096;
const POLL: Duration = Duration::from_millis(1);
const LOBBY_TIMEOUT: Duration = Duration::from_secs(120);
const IO_TIMEOUT: Duration = Duration::from_millis(100);
const PHASE_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, Debug)]
pub enum ProbeMode {
    Host {
        bind: SocketAddrV4,
        players: usize,
        timing: RollbackTiming,
    },
    Join {
        host: SocketAddrV4,
    },
}

#[derive(Debug)]
pub struct ProbeReport {
    pub players: usize,
    pub completed: u64,
    pub aps: f64,
    pub replayed: usize,
    pub max_rollback_ms: f64,
    pub ping_ms: u128,
    pub state_matches: bool,
}

fn check(cancelled: &AtomicBool, deadline: Instant) -> Result<()> {
    if cancelled.load(Ordering::Relaxed) {
        return Err("Connection cancelled".into());
    }
    if Instant::now() >= deadline {
        return Err("Connection timed out".into());
    }
    Ok(())
}

fn retryable(error: &std::io::Error) -> bool {
    matches!(
        error.kind(),
        ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
    )
}

fn configure(stream: &TcpStream) -> Result<()> {
    stream
        .set_read_timeout(Some(IO_TIMEOUT))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(IO_TIMEOUT))
        .map_err(|e| e.to_string())?;
    stream.set_nodelay(true).map_err(|e| e.to_string())
}

fn read_exact(
    stream: &mut TcpStream,
    data: &mut [u8],
    cancelled: &AtomicBool,
    deadline: Instant,
) -> Result<()> {
    read_with_poll(stream, data, cancelled, deadline, || Ok(()))
}

fn read_with_poll(
    stream: &mut TcpStream,
    mut data: &mut [u8],
    cancelled: &AtomicBool,
    deadline: Instant,
    mut poll: impl FnMut() -> Result<()>,
) -> Result<()> {
    while !data.is_empty() {
        check(cancelled, deadline)?;
        poll()?;
        match stream.read(data) {
            Ok(0) => return Err("Participant disconnected".into()),
            Ok(n) => data = &mut data[n..],
            Err(ref error) if retryable(error) => {}
            Err(error) => return Err(format!("Connection read failed: {:?}", error.kind())),
        }
    }
    Ok(())
}

fn write_all(
    stream: &mut TcpStream,
    mut data: &[u8],
    cancelled: &AtomicBool,
    deadline: Instant,
) -> Result<()> {
    while !data.is_empty() {
        check(cancelled, deadline)?;
        match stream.write(data) {
            Ok(0) => return Err("Participant disconnected".into()),
            Ok(n) => data = &data[n..],
            Err(ref error) if retryable(error) => {}
            Err(error) => return Err(format!("Connection write failed: {:?}", error.kind())),
        }
    }
    Ok(())
}

fn ipv4(address: SocketAddr) -> Result<SocketAddrV4> {
    match address {
        SocketAddr::V4(address) => Ok(address),
        _ => Err("Use an IPv4 address for this direct-IP probe".into()),
    }
}

fn valid_address(address: SocketAddrV4) -> Result<()> {
    if address.port() == 0
        || address.ip().is_unspecified()
        || address.ip().is_multicast()
        || address.ip().is_broadcast()
    {
        return Err("Enter a specific IPv4 address and a nonzero port".into());
    }
    Ok(())
}

/// Logical GGRS addresses are independent of the physical Internet route.
enum UdpRoute {
    Direct,
    HostRelay { endpoints: Vec<SocketAddr> },
    GuestRelay { host: SocketAddr, slot: usize },
}

fn logical_roster(players: usize) -> Vec<SocketAddr> {
    (0..players).map(|slot| SocketAddr::V4(SocketAddrV4::new(
        Ipv4Addr::LOCALHOST, 30001 + slot as u16,
    ))).collect()
}

pub fn resolve_join_address(address: &str, port: u16) -> Result<SocketAddrV4> {
    if address.trim().is_empty() || port == 0 {
        return Err("Enter a host IP or DNS name and a nonzero port".into());
    }
    (address.trim(), port).to_socket_addrs()
        .map_err(|error| format!("Cannot resolve host: {:?}", error.kind()))?
        .find_map(|address| match address {
            SocketAddr::V4(address) if valid_address(address).is_ok() => Some(address),
            _ => None,
        })
        .ok_or_else(|| "Host DNS has no usable IPv4 address".into())
}

/// An outbound UDP registration lets the host learn the actual NAT endpoint,
/// rather than assuming the client's locally bound UDP port is public.
fn register_guest(
    udp: &UdpSocket, stream: &mut TcpStream, host: SocketAddr, token: [u8; 16], slot: usize,
    cancelled: &AtomicBool,
) -> Result<()> {
    udp.set_nonblocking(true).map_err(|e| e.to_string())?;
    let mut packet = [0; 18];
    packet[..16].copy_from_slice(&token);
    packet[16] = slot as u8;
    packet[17] = 0xff;
    let deadline = Instant::now() + PHASE_TIMEOUT;
    let mut next_send = Instant::now();
    loop {
        check(cancelled, deadline)?;
        if Instant::now() >= next_send {
            if let Err(error) = udp.send_to(&packet, host) {
                if !retryable(&error) && error.kind() != ErrorKind::ConnectionReset {
                    return Err(format!("UDP registration send failed: {:?}", error.kind()));
                }
            }
            next_send = Instant::now() + Duration::from_millis(100);
        }
        let mut confirmation = [0];
        match stream.read(&mut confirmation) {
            Ok(1) if confirmation[0] == 1 => return Ok(()),
            Ok(_) => return Err("Host closed UDP registration".into()),
            Err(error) if retryable(&error) => {}
            Err(error) => return Err(format!("UDP registration confirmation failed: {:?}", error.kind())),
        }
        thread::sleep(POLL);
    }
}

fn accept_guest_registrations(
    udp: &UdpSocket, token: [u8; 16], tcp_peers: &[SocketAddr],
    cancelled: &AtomicBool,
) -> Result<Vec<SocketAddr>> {
    udp.set_nonblocking(true).map_err(|e| e.to_string())?;
    let deadline = Instant::now() + PHASE_TIMEOUT;
    let mut endpoints = vec![None; tcp_peers.len()];
    while endpoints.iter().any(Option::is_none) {
        check(cancelled, deadline)?;
        let mut bytes = [0u8; MAX_DATAGRAM + 1];
        match udp.recv_from(&mut bytes) {
            Ok((18, source)) if bytes[..16] == token && bytes[17] == 0xff => {
                let Some(index) = usize::from(bytes[16]).checked_sub(1) else { continue; };
                if index >= endpoints.len() || tcp_peers[index].ip() != source.ip()
                    || endpoints[index].is_some_and(|old| old != source)
                    || endpoints.iter().flatten().any(|&old| old == source && endpoints[index] != Some(source)) {
                    continue;
                }
                endpoints[index] = Some(source);
            }
            Ok(_) => {}
            Err(error) if retryable(&error) || error.kind() == ErrorKind::ConnectionReset => thread::sleep(POLL),
            Err(error) => return Err(format!("UDP registration failed: {:?}", error.kind())),
        }
    }
    Ok(endpoints.into_iter().flatten().collect())
}

struct Connected {
    roster: TavernRoster,
    timing: RollbackTiming,
    addresses: Vec<SocketAddr>,
    udp: UdpSocket,
    token: [u8; 16],
    control: Vec<TcpStream>,
    hosting: bool,
    route: UdpRoute,
}

const VERSION_BYTES: usize = 32;

fn version_field(version: &str) -> Result<[u8; VERSION_BYTES]> {
    if version.is_empty() || version.len() >= VERSION_BYTES
        || version.split('.').count() != 3
        || !version.split('.').all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit())) {
        return Err("Invalid product version for Online".into());
    }
    let mut field = [0; VERSION_BYTES];
    field[..version.len()].copy_from_slice(version.as_bytes());
    Ok(field)
}

fn version_label(field: &[u8; VERSION_BYTES]) -> Result<&str> {
    let end = field.iter().position(|&byte| byte == 0).ok_or("Invalid version field")?;
    let version = std::str::from_utf8(&field[..end]).map_err(|_| "Invalid version text")?;
    if version_field(version)? != *field { return Err("Invalid version field".into()); }
    Ok(version)
}

fn host(
    protocol: &[u8; 16],
    bind: SocketAddrV4,
    players: usize,
    timing: RollbackTiming,
    cancelled: &AtomicBool,
    status: &mut impl FnMut(String),
    start_requested: Option<&AtomicBool>,
    version: Option<[u8; VERSION_BYTES]>,
) -> Result<Connected> {
    super::session_builder_with_timing(players, timing)?;
    if players == 1 && start_requested.is_none() {
        if protocol != GAME_PROTOCOL {
            return Err("The network diagnostic requires two or three participants".into());
        }
        check(cancelled, Instant::now() + PHASE_TIMEOUT)?;
        // The solo pilot uses the normal GGRS and source execution path,
        // but has no remote endpoints and needs no externally bound port.
        let udp = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|error| error.to_string())?;
        let address = udp.local_addr().map_err(|error| error.to_string())?;
        status("Solo rollback test: ready for Start Game.".into());
        return Ok(Connected {
            roster: TavernRoster::new(vec![address], address)?,
            timing,
            addresses: vec![address],
            udp,
            token: [0; 16],
            control: Vec::new(),
            hosting: true,
            route: UdpRoute::Direct,
        });
    }
    if protocol == GAME_PROTOCOL && bind.ip().is_unspecified() {
        if bind.port() == 0 { return Err("Enter a nonzero host port".into()); }
    } else { valid_address(bind)?; }
    let listener =
        TcpListener::bind(bind).map_err(|e| format!("Host TCP bind failed: {:?}", e.kind()))?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let udp = UdpSocket::bind(bind).map_err(|e| format!("Host UDP bind failed: {:?}", e.kind()))?;
    let mut token = [0; 16];
    getrandom::getrandom(&mut token).map_err(|_| "Could not create session token")?;
    let mut addresses = vec![SocketAddr::V4(bind)];
    let mut control = Vec::new();
    let mut tcp_peers = Vec::new();
    let deadline = Instant::now() + LOBBY_TIMEOUT;
    let dynamic = start_requested.is_some();
    let mut version_blocked = false;
    if dynamic { status("Lobby open (1/3). Press Start Game when ready.".into()); }
    else { status(format!("Waiting for participants (1/{players})")); }
    loop {
        check(cancelled, deadline)?;
        if dynamic {
            // Detect clients that left while waiting for the host. No
            // post-hello bytes are expected before roster finalization.
            let mut index = 0;
            while index < control.len() {
                let stream: &TcpStream = &control[index];
                stream.set_nonblocking(true).map_err(|e| e.to_string())?;
                let mut byte = [0];
                let disconnected = match stream.peek(&mut byte) {
                    Err(error) if retryable(&error) => false,
                    _ => true,
                };
                stream.set_nonblocking(false).map_err(|e| e.to_string())?;
                if disconnected {
                    control.remove(index);
                    addresses.remove(index + 1);
                    tcp_peers.remove(index);
                    if !version_blocked {
                        status(format!("Lobby open ({}/3). Press Start Game when ready.", control.len() + 1));
                    }
                } else { index += 1; }
            }
            if !version_blocked && start_requested.unwrap().load(Ordering::Relaxed) { break; }
            if control.len() + 1 >= players {
                match listener.accept() {
                    Ok((stream, _)) => drop(stream),
                    Err(error) if retryable(&error) => thread::sleep(POLL),
                    Err(error) => return Err(format!("Host accept failed: {:?}", error.kind())),
                }
                continue;
            }
        } else if control.len() + 1 >= players { break; }
        match listener.accept() {
            Ok((mut stream, remote)) => {
                configure(&stream)?;
                let mut hello = [0; 18];
                let handshake_deadline = deadline.min(Instant::now() + Duration::from_secs(3));
                if read_exact(&mut stream, &mut hello, cancelled, handshake_deadline).is_err() {
                    continue;
                }
                if &hello[..16] != protocol {
                    if let Some(start) = start_requested {
                        if hello[..10] == protocol[..10] {
                            start.store(false, Ordering::Relaxed);
                            version_blocked = true;
                            status("Version mismatch: guest uses an incompatible Online protocol. Update and reconnect.".into());
                        }
                    }
                    continue;
                }
                if let Some(local_version) = version {
                    let mut remote_version = [0; VERSION_BYTES];
                    if read_exact(&mut stream, &mut remote_version, cancelled, handshake_deadline).is_err() {
                        continue;
                    }
                    let remote_label = version_label(&remote_version).unwrap_or("invalid");
                    let local_label = version_label(&local_version)?;
                    let compatible = remote_version == local_version;
                    if write_all(&mut stream, &[u8::from(compatible)], cancelled, handshake_deadline).is_err()
                        || write_all(&mut stream, &local_version, cancelled, handshake_deadline).is_err() {
                        continue;
                    }
                    if !compatible {
                        status(format!("Version mismatch: host {local_label}, guest {remote_label}. Reconnect with the same version."));
                        if let Some(start) = start_requested {
                            start.store(false, Ordering::Relaxed);
                            version_blocked = true;
                        }
                        continue;
                    }
                    version_blocked = false;
                }
                let remote = ipv4(remote)?;
                let endpoint = SocketAddr::V4(SocketAddrV4::new(
                    *remote.ip(),
                    u16::from_le_bytes([hello[16], hello[17]]),
                ));
                if endpoint.port() == 0 || (protocol != GAME_PROTOCOL && addresses.contains(&endpoint)) {
                    continue;
                }
                addresses.push(endpoint);
                tcp_peers.push(SocketAddr::V4(remote));
                control.push(stream);
                if dynamic {
                    status(format!("Lobby open ({}/3). Press Start Game when ready.", control.len() + 1));
                } else {
                    status(format!("Waiting for participants ({}/{players})", addresses.len()));
                }
            }
            Err(ref error) if retryable(error) => thread::sleep(Duration::from_millis(10)),
            Err(error) => return Err(format!("Host accept failed: {:?}", error.kind())),
        }
    }
    let players = control.len() + 1;
    let relay = protocol == GAME_PROTOCOL;
    if relay { addresses = logical_roster(players); }
    let roster = TavernRoster::new(addresses.clone(), addresses[0])?;
    let mut response = Vec::with_capacity(36 + 6 * players);
    response.extend_from_slice(protocol);
    response.extend_from_slice(&token);
    response.extend_from_slice(&[
        players as u8,
        timing.prediction as u8,
        timing.input_delay as u8,
    ]);
    for &address in &addresses {
        let address = ipv4(address)?;
        response.extend_from_slice(&address.ip().octets());
        response.extend_from_slice(&address.port().to_le_bytes());
    }
    let deadline = Instant::now() + PHASE_TIMEOUT;
    for (slot, stream) in control.iter_mut().enumerate() {
        write_all(stream, &[slot as u8 + 1], cancelled, deadline)?;
        write_all(stream, &response, cancelled, deadline)?;
    }
    let route = if relay {
        let endpoints = accept_guest_registrations(&udp, token, &tcp_peers, cancelled)?;
        let deadline = Instant::now() + PHASE_TIMEOUT;
        for stream in &mut control {
            write_all(stream, &[1], cancelled, deadline)?;
        }
        UdpRoute::HostRelay { endpoints }
    } else { UdpRoute::Direct };
    Ok(Connected {
        roster, timing, addresses, udp, token, control, hosting: true, route,
    })
}

fn join(
    protocol: &[u8; 16],
    host: SocketAddrV4,
    cancelled: &AtomicBool,
    status: &mut impl FnMut(String),
    version: Option<[u8; VERSION_BYTES]>,
) -> Result<Connected> {
    valid_address(host)?;
    check(cancelled, Instant::now() + PHASE_TIMEOUT)?;
    status("Connecting to host...".into());
    let mut stream = TcpStream::connect_timeout(&SocketAddr::V4(host), Duration::from_secs(3))
        .map_err(|e| format!("Cannot reach host: {:?}", e.kind()))?;
    configure(&stream)?;
    let local = ipv4(stream.local_addr().map_err(|e| e.to_string())?)?;
    let udp = UdpSocket::bind(SocketAddrV4::new(*local.ip(), 0)).map_err(|e| e.to_string())?;
    let endpoint = udp.local_addr().map_err(|e| e.to_string())?;
    let mut hello = [0; 18];
    hello[..16].copy_from_slice(protocol);
    hello[16..].copy_from_slice(&endpoint.port().to_le_bytes());
    let deadline = Instant::now() + LOBBY_TIMEOUT;
    write_all(&mut stream, &hello, cancelled, deadline)?;
    if let Some(local_version) = version {
        let handshake_deadline = Instant::now() + PHASE_TIMEOUT;
        write_all(&mut stream, &local_version, cancelled, handshake_deadline)?;
        let mut accepted = [0];
        let mut remote_version = [0; VERSION_BYTES];
        read_exact(&mut stream, &mut accepted, cancelled, handshake_deadline)?;
        read_exact(&mut stream, &mut remote_version, cancelled, handshake_deadline)?;
        let host_version = version_label(&remote_version)?;
        let guest_version = version_label(&local_version)?;
        if accepted != [1] || remote_version != local_version {
            return Err(format!("Version mismatch: host {host_version}, guest {guest_version}"));
        }
    }
    status("Waiting for host roster...".into());
    let mut header = [0; 36];
    read_exact(&mut stream, &mut header, cancelled, deadline)?;
    if &header[1..17] != protocol {
        return Err("Incompatible online probe protocol".into());
    }
    let slot = usize::from(header[0]);
    let token = header[17..33].try_into().unwrap();
    let players = usize::from(header[33]);
    let timing = RollbackTiming {
        prediction: usize::from(header[34]),
        input_delay: usize::from(header[35]),
    };
    super::session_builder_with_timing(players, timing)?;
    if !(2..=3).contains(&players) || slot == 0 || slot >= players {
        return Err("Host returned an invalid participant slot".into());
    }
    let mut addresses = Vec::new();
    for _ in 0..players {
        let mut bytes = [0; 6];
        read_exact(&mut stream, &mut bytes, cancelled, deadline)?;
        let address = SocketAddrV4::new(
            Ipv4Addr::new(bytes[0], bytes[1], bytes[2], bytes[3]),
            u16::from_le_bytes([bytes[4], bytes[5]]),
        );
        valid_address(address)?;
        addresses.push(SocketAddr::V4(address));
    }
    let (local_endpoint, route) = if protocol == GAME_PROTOCOL {
        if addresses != logical_roster(players) {
            return Err("Invalid logical relay roster".into());
        }
        status("Checking UDP route to host...".into());
        register_guest(&udp, &mut stream, SocketAddr::V4(host), token, slot, cancelled)?;
        (addresses[slot], UdpRoute::GuestRelay { host: SocketAddr::V4(host), slot })
    } else {
        if addresses[0] != SocketAddr::V4(host) || addresses[slot] != endpoint {
            return Err("Direct peer addresses differ from the local connection".into());
        }
        (endpoint, UdpRoute::Direct)
    };
    let roster = TavernRoster::new(addresses.clone(), local_endpoint)?;
    Ok(Connected {
        roster,
        timing,
        addresses,
        udp,
        token,
        control: vec![stream],
        hosting: false,
        route,
    })
}

struct ProbeSocket {
    socket: UdpSocket,
    peers: Vec<SocketAddr>,
    token: [u8; 16],
    failure: Rc<RefCell<Option<String>>>,
    route: UdpRoute,
}

impl ProbeSocket {
    fn send_raw(&self, bytes: &[u8], address: SocketAddr) {
        if let Err(error) = self.socket.send_to(bytes, address) {
            if !retryable(&error) && error.kind() != ErrorKind::ConnectionReset {
                *self.failure.borrow_mut() = Some(format!("UDP send failed: {:?}", error.kind()));
            }
        }
    }
}

impl NonBlockingSocket<SocketAddr> for ProbeSocket {
    fn send_to(&mut self, message: &Message, address: &SocketAddr) {
        let Some(destination) = self.peers.iter().position(|peer| peer == address) else {
            return;
        };
        let mut bytes = Vec::with_capacity(MAX_DATAGRAM);
        bytes.extend_from_slice(&self.token);
        let physical = match &self.route {
            UdpRoute::Direct => *address,
            UdpRoute::HostRelay { endpoints } => {
                let Some(endpoint) = destination.checked_sub(1).and_then(|index| endpoints.get(index)) else { return; };
                bytes.extend_from_slice(&[0, destination as u8]);
                *endpoint
            }
            UdpRoute::GuestRelay { host, slot } => {
                if destination == *slot { return; }
                bytes.extend_from_slice(&[*slot as u8, destination as u8]);
                *host
            }
        };
        let options = bincode::DefaultOptions::new()
            .with_fixint_encoding()
            .with_limit((MAX_DATAGRAM - bytes.len()) as u64);
        match options.serialize(message) {
            Ok(payload) => {
                bytes.extend_from_slice(&payload);
                self.send_raw(&bytes, physical);
            }
            Err(_) => *self.failure.borrow_mut() = Some("UDP message exceeds probe limit".into()),
        }
    }

    fn receive_all_messages(&mut self) -> Vec<(SocketAddr, Message)> {
        let mut buffer = [0; MAX_DATAGRAM + 1];
        let mut messages = Vec::new();
        for _ in 0..128 {
            match self.socket.recv_from(&mut buffer) {
                Ok((size, source)) if size > 16 && size <= MAX_DATAGRAM && buffer[..16] == self.token => {
                    let (peer, offset) = match &self.route {
                        UdpRoute::Direct if self.peers.contains(&source) => (source, 16),
                        UdpRoute::Direct => continue,
                        UdpRoute::HostRelay { endpoints } => {
                            if size <= 18 { continue; }
                            let from = usize::from(buffer[16]);
                            let to = usize::from(buffer[17]);
                            if from == 0 || endpoints.get(from - 1) != Some(&source)
                                || to >= self.peers.len() || to == from { continue; }
                            if to != 0 {
                                self.send_raw(&buffer[..size], endpoints[to - 1]);
                                continue;
                            }
                            (self.peers[from], 18)
                        }
                        UdpRoute::GuestRelay { host, slot } => {
                            if size <= 18 || source != *host { continue; }
                            let from = usize::from(buffer[16]);
                            if usize::from(buffer[17]) != *slot || from == *slot || from >= self.peers.len() {
                                continue;
                            }
                            (self.peers[from], 18)
                        }
                    };
                    let options = bincode::DefaultOptions::new()
                        .with_fixint_encoding()
                        .with_limit((MAX_DATAGRAM - offset) as u64)
                        .reject_trailing_bytes();
                    if let Ok(message) = options.deserialize(&buffer[offset..size]) {
                        messages.push((peer, message));
                    }
                }
                Ok(_) => {}
                Err(ref error) if retryable(error) => break,
                Err(ref error) if error.kind() == ErrorKind::ConnectionReset => continue,
                Err(error) => {
                    *self.failure.borrow_mut() = Some(format!("UDP receive failed: {:?}", error.kind()));
                    break;
                }
            }
        }
        messages
    }
}

fn fixture(players: usize) -> Result<IsolatedRollback> {
    let mut memory = Memory::default();
    memory.map(
        STATE,
        4096,
        Permission::ReadWrite,
        "online connection probe",
        &[],
    )?;
    IsolatedRollback::new(
        Machine::from_image(memory, vec![], b"", false)?,
        players,
        LIMIT,
        false,
    )
}

fn input(frame: u64, slot: usize) -> u16 {
    if frame + 40 >= FRAMES {
        0
    } else {
        ((frame * 73 + slot as u64 * 997 + 1) & 0x3fff) as u16
    }
}

fn tick(machine: &mut Machine, buttons: &[u16]) -> Result<()> {
    let mut value = machine.memory.read32(STATE)?;
    for &button in buttons {
        value = value.wrapping_mul(31).wrapping_add(u32::from(button));
    }
    machine.memory.write32(STATE, value)?;
    machine.record_logic_update();
    Ok(())
}

/// Host/join and run a real UDP GGRS connection probe over direct addresses.
/// Control streams exchange only version, roster, ready markers and digests.
pub fn run_probe(
    mode: ProbeMode,
    cancelled: &AtomicBool,
    mut status: impl FnMut(String),
) -> Result<ProbeReport> {
    let Connected {
        roster,
        timing,
        addresses,
        udp,
        token,
        mut control,
        hosting,
        route,
    } = match mode {
        ProbeMode::Host {
            bind,
            players,
            timing,
        } => host(PROTOCOL, bind, players, timing, cancelled, &mut status, None, None)?,
        ProbeMode::Join { host } => join(PROTOCOL, host, cancelled, &mut status, None)?,
    };
    let players = roster.player_count();
    let local = roster.local_slot();
    udp.set_nonblocking(true).map_err(|e| e.to_string())?;
    let failure = Rc::new(RefCell::new(None));
    let socket = ProbeSocket {
        socket: udp,
        peers: addresses,
        token,
        failure: failure.clone(),
        route,
    };
    let mut session = roster
        .builder_with_timing(timing)?
        .start_p2p_session(socket)
        .map_err(|e| e.to_string())?;
    let mut bridge = fixture(players)?;
    status(format!("Synchronizing {players} participants..."));
    let deadline = Instant::now() + PHASE_TIMEOUT;
    while session.current_state() != SessionState::Running {
        check(cancelled, deadline)?;
        session.poll_remote_clients();
        if let Some(error) = failure.borrow_mut().take() {
            return Err(error);
        }
        thread::sleep(POLL);
    }
    // GGRS handshakes have completed. TCP control supplies a bounded start
    // barrier; the pacer handles the small remaining network clock skew.
    let deadline = Instant::now() + PHASE_TIMEOUT;
    if hosting {
        for stream in &mut control {
            let mut ready = [0];
            read_with_poll(stream, &mut ready, cancelled, deadline, || {
                session.poll_remote_clients();
                Ok(())
            })?;
            if ready != [1] {
                return Err("Invalid ready response".into());
            }
        }
        for stream in &mut control {
            write_all(stream, &[1], cancelled, deadline)?;
        }
    } else {
        write_all(&mut control[0], &[1], cancelled, deadline)?;
        let mut ready = [0];
        read_with_poll(&mut control[0], &mut ready, cancelled, deadline, || {
            session.poll_remote_clients();
            Ok(())
        })?;
        if ready != [1] {
            return Err("Invalid start response".into());
        }
    }
    let start = Instant::now();
    let deadline = start + PHASE_TIMEOUT;
    let mut pacer = OnlinePacer::default();
    let mut replayed = 0;
    let mut maximum = 0f64;
    let mut next_status = 1;
    let mut completed_at_deadline = None;
    let mut ping = 0;
    loop {
        check(cancelled, deadline)?;
        pacer.pump(
            &mut session,
            &mut bridge,
            local,
            start.elapsed(),
            FRAMES,
            |frame| input(frame, local),
            tick,
            |batch| {
                replayed += batch.work.replayed_updates;
                if batch.work.restores > 0 {
                    maximum = maximum.max(batch.cost.as_secs_f64() * 1000.);
                }
            },
        )?;
        if let Some(error) = failure.borrow_mut().take() {
            return Err(error);
        }
        let elapsed = start.elapsed();
        if elapsed >= Duration::from_secs(5) && completed_at_deadline.is_none() {
            completed_at_deadline = Some(pacer.stats().completed);
        }
        if elapsed >= Duration::from_secs(next_status) {
            for slot in 0..players {
                if slot != local {
                    if let Ok(stats) = session.network_stats(slot) {
                        ping = ping.max(stats.ping);
                    }
                }
            }
            status(format!(
                "Connection test: {}/{} ticks, {} replayed",
                pacer.stats().completed,
                FRAMES,
                replayed
            ));
            next_status += 1;
        }
        if pacer.stats().completed == FRAMES && session.confirmed_frame() >= FRAMES as i32 - 1 {
            break;
        }
        thread::sleep(POLL);
    }
    // A final network poll may receive a corrected input without executing
    // the corresponding rollback. Request one neutral reconciliation tick
    // and compare the corrected checkpoint at the original 600-tick limit.
    // Keep the diagnostic wire format and reported tick count compatible.
    session
        .add_local_input(local, 0)
        .map_err(|error| error.to_string())?;
    let began = Instant::now();
    let requests = session.advance_frame().map_err(|error| error.to_string())?;
    let final_cell = requests
        .iter()
        .find_map(|request| match request {
            ggrs::GgrsRequest::SaveGameState { cell, frame } if *frame == FRAMES as i32 => {
                Some(cell.clone())
            }
            _ => None,
        })
        .ok_or("Missing reconciled connection-test checkpoint")?;
    let work = bridge.apply(requests, session.current_frame(), tick)?;
    replayed += work.replayed_updates;
    if work.restores > 0 {
        maximum = maximum.max(began.elapsed().as_secs_f64() * 1000.);
    }
    let state = final_cell
        .load()
        .ok_or("Missing confirmed connection-test state")?
        .state_hash();
    let mut reference = fixture(players)?;
    for frame in 0..FRAMES {
        let inputs: Vec<_> = (0..players)
            .map(|slot| {
                if frame < timing.input_delay as u64 {
                    0
                } else {
                    input(frame - timing.input_delay as u64, slot)
                }
            })
            .collect();
        tick(&mut reference.machine, &inputs)?;
    }
    let expected = reference
        .machine
        .capture_isolated_snapshot(LIMIT)?
        .state_hash();
    let mut matches = state == expected;
    let deadline = Instant::now() + PHASE_TIMEOUT;
    if hosting {
        for stream in &mut control {
            let mut remote = [0; 32];
            read_with_poll(stream, &mut remote, cancelled, deadline, || {
                session.poll_remote_clients();
                Ok(())
            })?;
            matches &= remote == expected;
        }
        for stream in &mut control {
            write_all(stream, &[u8::from(matches)], cancelled, deadline)?;
        }
    } else {
        write_all(&mut control[0], &state, cancelled, deadline)?;
        let mut result = [0];
        read_with_poll(&mut control[0], &mut result, cancelled, deadline, || {
            session.poll_remote_clients();
            Ok(())
        })?;
        matches &= result == [1];
    }
    Ok(ProbeReport {
        players,
        completed: pacer.stats().completed,
        aps: completed_at_deadline.unwrap_or(FRAMES) as f64 / 5.,
        replayed,
        max_rollback_ms: maximum,
        ping_ms: ping,
        state_matches: matches,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{mpsc, Arc};
    #[test]
    #[ignore = "real local TCP/UDP connection probe; run explicitly"]
    fn real_udp_probe_two_and_three_players() {
        for players in [2, 3] {
            let temporary = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = ipv4(temporary.local_addr().unwrap()).unwrap();
            drop(temporary);
            let cancelled = Arc::new(AtomicBool::new(false));
            let host_cancel = cancelled.clone();
            let (ready_tx, ready_rx) = mpsc::channel();
            let host = thread::spawn(move || {
                run_probe(
                    ProbeMode::Host {
                        bind: address,
                        players,
                        timing: RollbackTiming::STANDARD,
                    },
                    &host_cancel,
                    |text| {
                        if text.starts_with("Waiting for participants (1/") {
                            let _ = ready_tx.send(());
                        }
                    },
                )
            });
            ready_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            let mut clients = Vec::new();
            for _ in 1..players {
                let cancel = cancelled.clone();
                clients.push(thread::spawn(move || {
                    run_probe(ProbeMode::Join { host: address }, &cancel, |_| {})
                }));
            }
            let mut reports = vec![host.join().unwrap().unwrap()];
            for client in clients {
                reports.push(client.join().unwrap().unwrap());
            }
            assert!(reports.iter().all(|report| report.players == players
                && report.completed == FRAMES
                && report.state_matches));
            eprintln!("Direct UDP localhost: {players} participants, reports={reports:?}");
        }
    }
}
/// The real-game handshake is separate from the diagnostic probe protocol.
/// A lobby retains its transport until every participant has accepted the
/// same content fingerprint, selected character records, and starting state.
pub struct TavernStartPermit {
    _private: (),
}

#[cfg(test)]
impl TavernStartPermit {
    pub(crate) fn fixture() -> Self {
        Self { _private: () }
    }
}

pub struct GameLobby {
    connected: Connected,
    character_files: Vec<CharacterOffer>,
    owner_catalogs: Option<Vec<Vec<CharacterOffer>>>,
    plan: Option<super::tavern::SelectionPlan>,
    catalog_ready: bool,
    tavern_ready: bool,
    start_authorized: bool,
}

/// A numbered base-game character record supplied by its owning participant.
/// The record has an exact length and integrity check; no filesystem path is sent.
#[derive(Clone)]
pub struct CharacterOffer {
    pub save_slot: u8,
    pub bytes: Vec<u8>,
}

const CHARACTER_LIMIT: usize = super::character::FILE_BYTES;

impl CharacterOffer {
    /// Read the user's explicitly chosen slot through the same host file
    /// resolver as the original loader, including the local save overlay.
    /// No file path or other character slots leave the local machine.
    pub fn read_selected(host: &mut impl crate::Host, save_slot: u8) -> Result<Self> {
        use crate::Request;
        if !(1..=15).contains(&save_slot) {
            return Err("Invalid selected save slot".into());
        }
        let opened = host.invoke(&Request::OpenRead {
            path: format!(".\\Data\\SaveData\\chr_data{save_slot:02}.sav"),
            share: 1,
            flags: 0x80,
        })?;
        if opened.value == u32::MAX || opened.value == 0 {
            return Err("Selected character file is unavailable".into());
        }
        let handle = opened.value;
        let result: Result<Self> = (|| {
            let size = host.invoke(&Request::FileSize { handle, high: 0 })?;
            if size.value as usize != CHARACTER_LIMIT {
                return Err("Selected file is not a base-game character".into());
            }
            // Addresses are local reply tags only; no guest memory is touched.
            let read = host.invoke(&Request::ReadFile {
                handle,
                destination: 0x1000,
                count: CHARACTER_LIMIT as u32,
                read_count: 0x2000,
            })?;
            if read.value == 0
                || !read.writes.iter().any(|write| {
                    write.address == 0x2000 && write.bytes == (CHARACTER_LIMIT as u32).to_le_bytes()
                })
            {
                return Err("Selected character could not be read completely".into());
            }
            let bytes = read
                .writes
                .into_iter()
                .find(|write| write.address == 0x1000)
                .ok_or("Selected character payload missing")?
                .bytes;
            let offer = Self { save_slot, bytes };
            offer.validate()?;
            Ok(offer)
        })();
        let closed = host.invoke(&Request::CloseHandle { handle });
        let offer = result?;
        if closed?.value == 0 {
            return Err("Selected character handle could not be closed".into());
        }
        Ok(offer)
    }
    fn validate(&self) -> Result<()> {
        if !(1..=15).contains(&self.save_slot) || self.bytes.len() != CHARACTER_LIMIT {
            return Err("Invalid selected character file envelope".into());
        }
        super::character::decode_record(&self.bytes)?;
        Ok(())
    }

    fn send(
        &self,
        stream: &mut TcpStream,
        cancelled: &AtomicBool,
        deadline: Instant,
    ) -> Result<()> {
        self.validate()?;
        write_all(stream, &[self.save_slot], cancelled, deadline)?;
        write_all(
            stream,
            &(self.bytes.len() as u32).to_le_bytes(),
            cancelled,
            deadline,
        )?;
        write_all(stream, &self.bytes, cancelled, deadline)
    }

    fn receive(stream: &mut TcpStream, cancelled: &AtomicBool, deadline: Instant) -> Result<Self> {
        let mut header = [0; 5];
        read_exact(stream, &mut header, cancelled, deadline)?;
        let size = u32::from_le_bytes(header[1..].try_into().unwrap()) as usize;
        if !(1..=15).contains(&header[0]) || size != CHARACTER_LIMIT {
            return Err("Remote character file envelope exceeds bounds".into());
        }
        let mut bytes = vec![0; size];
        read_exact(stream, &mut bytes, cancelled, deadline)?;
        let offer = Self {
            save_slot: header[0],
            bytes,
        };
        offer.validate()?;
        Ok(offer)
    }
}

fn agree(connected: &mut Connected, value: [u8; 32], cancelled: &AtomicBool) -> Result<()> {
    let deadline = Instant::now() + PHASE_TIMEOUT;
    if connected.hosting {
        let mut accepted = true;
        for stream in &mut connected.control {
            let mut remote = [0; 32];
            read_exact(stream, &mut remote, cancelled, deadline)?;
            accepted &= remote == value;
        }
        for stream in &mut connected.control {
            write_all(stream, &[u8::from(accepted)], cancelled, deadline)?;
        }
        if !accepted {
            return Err("Participants disagree on the agreed game state".into());
        }
    } else {
        let stream = &mut connected.control[0];
        write_all(stream, &value, cancelled, deadline)?;
        let mut accepted = [0];
        read_exact(stream, &mut accepted, cancelled, deadline)?;
        if accepted != [1] {
            return Err("Host rejected the agreed game state".into());
        }
    }
    Ok(())
}

// The normal checkpoint hashes remain authoritative. Recursively localize a
// rejected state using bounded page and 16-byte span digests. Individual
// four-byte digests are exchanged only on loopback; remote peers log their
// own word digests locally and acknowledge the diagnostic request.
fn log_checkpoint_words(side: &str, base: u32, hashes: &[[u8;16]]) {
    for (index, digest) in hashes.iter().enumerate() {
        let address = base + index as u32 * 4;
        rbo_diagnostics::line(format_args!("RBO_ONLINE checkpoint_local_word side={side} address={address:08x} digest={:032x}",
            u128::from_le_bytes(*digest)));
    }
}
fn request_checkpoint_spans(
    stream: &mut TcpStream,
    report: &crate::threads::rollback::SourceCheckpoint,
    spans: &[(u32, u32)],
    chunk: usize,
    cancelled: &AtomicBool,
    deadline: Instant,
    mut poll: impl FnMut() -> Result<()>,
) -> Result<Vec<(u32, u32)>> {
    let local_word_log = chunk == 4 && !stream.peer_addr().map_err(|e| e.to_string())?.ip().is_loopback();
    // Pipeline all range headers so diagnostics do not cost a round trip
    // for every page/span on a real network.
    let mut request = Vec::with_capacity(2 + spans.len() * 8);
    request.extend_from_slice(&(spans.len() as u16).to_le_bytes());
    for &(base, length) in spans {
        request.extend_from_slice(&base.to_le_bytes());
        request.extend_from_slice(&length.to_le_bytes());
    }
    write_all(stream, &request, cancelled, deadline)?;
    let mut differences = Vec::new();
    for &(base, length) in spans {
        let local = report.guest.checkpoint_span_hashes(base, length, chunk)?;
        if local_word_log {
            log_checkpoint_words("host", base, &local);
            let mut ack = [0u8; 1];
            read_with_poll(stream, &mut ack, cancelled, deadline, &mut poll)?;
            if ack != [1] { return Err("Remote checkpoint diagnostic was not recorded".into()); }
            continue;
        }
        let mut remote = vec![0; local.len() * 16];
        read_with_poll(stream, &mut remote, cancelled, deadline, &mut poll)?;
        for (index, (left, right)) in local.iter().zip(remote.chunks_exact(16)).enumerate() {
            if left.as_slice() != right {
                let offset = index * chunk;
                differences.push((base + offset as u32, (length as usize - offset).min(chunk) as u32));
            }
        }
    }
    Ok(differences)
}

fn respond_checkpoint_spans(
    stream: &mut TcpStream,
    report: &crate::threads::rollback::SourceCheckpoint,
    chunk: usize,
    max_count: usize,
    cancelled: &AtomicBool,
    deadline: Instant,
    mut poll: impl FnMut() -> Result<()>,
) -> Result<()> {
    let mut count = [0u8; 2];
    read_with_poll(stream, &mut count, cancelled, deadline, &mut poll)?;
    let count = u16::from_le_bytes(count) as usize;
    let local_word_log = chunk == 4 && !stream.peer_addr().map_err(|e| e.to_string())?.ip().is_loopback();
    if count > max_count {
        return Err("Invalid checkpoint diagnostics request".into());
    }
    let mut headers = vec![0u8; count * 8];
    read_with_poll(stream, &mut headers, cancelled, deadline, &mut poll)?;
    for header in headers.chunks_exact(8) {
        let base = u32::from_le_bytes(header[..4].try_into().unwrap());
        let length = u32::from_le_bytes(header[4..].try_into().unwrap());
        let max_length = match chunk { 4096 => 262144, 16 => 4096, _ => 16 };
        if length == 0 || length > max_length || !report.regions.iter().any(|&(start, bytes, _)| {
            base >= start && u64::from(base) + u64::from(length) <= u64::from(start) + bytes
        }) {
            return Err("Checkpoint diagnostic span is outside the agreed region list".into());
        }
        let hashes = report.guest.checkpoint_span_hashes(base, length, chunk)?;
        if local_word_log {
            log_checkpoint_words("guest", base, &hashes);
            write_all(stream, &[1], cancelled, deadline)?;
        } else {
            let bytes: Vec<u8> = hashes.into_iter().flatten().collect();
            write_all(stream, &bytes, cancelled, deadline)?;
        }
    }
    Ok(())
}

impl GameLobby {
    pub fn connect(
        mode: ProbeMode,
        content_fingerprint: [u8; 32],
        cancelled: &AtomicBool,
        status: impl FnMut(String),
    ) -> Result<Self> {
        Self::connect_versioned(mode, content_fingerprint, env!("CARGO_PKG_VERSION"), cancelled, status)
    }

    pub fn connect_versioned(
        mode: ProbeMode, content_fingerprint: [u8; 32], product_version: &str,
        cancelled: &AtomicBool, mut status: impl FnMut(String),
    ) -> Result<Self> {
        let version = Some(version_field(product_version)?);
        if content_fingerprint == [0; 32] {
            return Err("Missing game content fingerprint".into());
        }
        let connected = match mode {
            ProbeMode::Host {
                bind,
                players,
                timing,
            } => host(GAME_PROTOCOL, bind, players, timing, cancelled, &mut status, None, version)?,
            ProbeMode::Join { host } => join(GAME_PROTOCOL, host, cancelled, &mut status, version)?,
        };
        Self::finish_connection(connected, content_fingerprint, cancelled)
    }

    pub fn connect_open_host(
        bind: SocketAddrV4, timing: RollbackTiming, content_fingerprint: [u8; 32],
        cancelled: &AtomicBool, start_requested: &AtomicBool, status: impl FnMut(String),
    ) -> Result<Self> {
        Self::connect_open_host_versioned(bind, timing, content_fingerprint, env!("CARGO_PKG_VERSION"), cancelled, start_requested, status)
    }

    pub fn connect_open_host_versioned(
        bind: SocketAddrV4, timing: RollbackTiming, content_fingerprint: [u8; 32],
        product_version: &str, cancelled: &AtomicBool, start_requested: &AtomicBool,
        mut status: impl FnMut(String),
    ) -> Result<Self> {
        let version = Some(version_field(product_version)?);
        if content_fingerprint == [0; 32] {
            return Err("Missing game content fingerprint".into());
        }
        let connected = host(GAME_PROTOCOL, bind, 3, timing, cancelled, &mut status, Some(start_requested), version)?;
        Self::finish_connection(connected, content_fingerprint, cancelled)
    }

    fn finish_connection(mut connected: Connected, content_fingerprint: [u8; 32], cancelled: &AtomicBool) -> Result<Self> {
        agree(&mut connected, content_fingerprint, cancelled)?;
        Ok(Self {
            connected,
            character_files: Vec::new(),
            owner_catalogs: None,
            plan: None,
            catalog_ready: false,
            tavern_ready: false,
            start_authorized: false,
        })
    }

    pub fn roster(&self) -> &TavernRoster {
        &self.connected.roster
    }

    /// Barrier before entering the original tavern. The caller supplies the
    /// canonical checkpoint at the reviewed title transition boundary.
    pub fn ready_for_tavern(
        &mut self,
        checkpoint: [u8; 32],
        cancelled: &AtomicBool,
    ) -> Result<TavernStartPermit> {
        if self.tavern_ready || checkpoint == [0; 32] {
            return Err("Missing or repeated tavern transition checkpoint".into());
        }
        agree(&mut self.connected, checkpoint, cancelled)?;
        self.tavern_ready = true;
        Ok(TavernStartPermit { _private: () })
    }

    /// Accept only records validated locally by the original loader. The host
    /// attributes received offers by TCP roster order, not by a remote slot claim.
    /// The file bytes are kept in memory and exposed to the guest loader by the
    /// caller. The matching record digest is agreed by all peers.
    pub fn select_characters(
        &mut self,
        local: CharacterOffer,
        cancelled: &AtomicBool,
        mut validate: impl FnMut(usize, &CharacterOffer) -> Result<[u8; 32]>,
    ) -> Result<()> {
        use sha2::{Digest, Sha256};
        if !self.tavern_ready || self.catalog_ready {
            return Err("Character selection requires the agreed tavern boundary".into());
        }
        local.validate()?;
        let c = &mut self.connected;
        let deadline = Instant::now() + LOBBY_TIMEOUT;
        let files = if c.hosting {
            let mut files = vec![local];
            for stream in &mut c.control {
                files.push(CharacterOffer::receive(stream, cancelled, deadline)?);
            }
            for stream in &mut c.control {
                for file in &files {
                    file.send(stream, cancelled, deadline)?;
                }
            }
            files
        } else {
            let stream = &mut c.control[0];
            local.send(stream, cancelled, deadline)?;
            let mut files = Vec::with_capacity(c.addresses.len());
            for _ in &c.addresses {
                files.push(CharacterOffer::receive(stream, cancelled, deadline)?);
            }
            let returned = &files[c.roster.local_slot()];
            if returned.save_slot != local.save_slot || returned.bytes != local.bytes {
                return Err("Host changed the selected local character offer".into());
            }
            files
        };
        let mut digest = Sha256::new();
        digest.update(b"RBO-Rebuilt character selection v1");
        let mut choices = Vec::with_capacity(files.len());
        for (slot, file) in files.iter().enumerate() {
            let record_digest = validate(slot, file)?;
            if record_digest != super::character::record_digest(&file.bytes)? {
                return Err("Character loader did not validate the exact offered record".into());
            }
            digest.update([file.save_slot]);
            digest.update(Sha256::digest(&file.bytes));
            digest.update(record_digest);
            choices.push((
                c.addresses[slot],
                super::tavern::CharacterChoice {
                    local_save_slot: file.save_slot,
                    record_digest,
                },
            ));
        }
        let plan = c.roster.selection_plan(&choices)?;
        agree(c, digest.finalize().into(), cancelled)?;
        self.character_files = files;
        self.plan = Some(plan);
        self.catalog_ready = true;
        Ok(())
    }

    /// Each participant supplies only its own original fifteen numbered slots.
    /// The host relays the bounded catalogs in the agreed TCP roster order.
    /// All peers retain the same temporary guest files for deterministic replay.
    pub fn prepare_character_catalogs(&mut self, mut local: Vec<CharacterOffer>, cancelled: &AtomicBool) -> Result<()> {
        use sha2::{Digest, Sha256};
        if !self.tavern_ready || self.catalog_ready || local.len() > 15 {
            return Err("Invalid character catalog preparation boundary".into());
        }
        local.sort_by_key(|offer| offer.save_slot);
        if local.windows(2).any(|pair| pair[0].save_slot == pair[1].save_slot) {
            return Err("Duplicate local character slot".into());
        }
        for offer in &local { offer.validate()?; }
        let c = &mut self.connected;
        let players = c.roster.player_count();
        let local_owner = c.roster.local_slot();
        let deadline = Instant::now() + PHASE_TIMEOUT;
        let send_catalog = |stream: &mut TcpStream, files: &[CharacterOffer]| -> Result<()> {
            write_all(stream, &[files.len() as u8], cancelled, deadline)?;
            for file in files { file.send(stream, cancelled, deadline)?; }
            Ok(())
        };
        let receive_catalog = |stream: &mut TcpStream| -> Result<Vec<CharacterOffer>> {
            let mut count = [0u8];
            read_exact(stream, &mut count, cancelled, deadline)?;
            if count[0] > 15 { return Err("Remote catalog exceeds fifteen slots".into()); }
            let mut files = Vec::with_capacity(usize::from(count[0]));
            for _ in 0..count[0] { files.push(CharacterOffer::receive(stream, cancelled, deadline)?); }
            if files.windows(2).any(|pair| pair[0].save_slot >= pair[1].save_slot) {
                return Err("Invalid remote catalog slot order".into());
            }
            Ok(files)
        };
        let local_count = local.len();
        rbo_diagnostics::line(format_args!("RBO_ONLINE catalog_exchange_begin owner={} local_records={local_count} players={players}", local_owner + 1));
        let catalogs = if c.hosting {
            let mut catalogs = vec![local];
            for stream in &mut c.control {
                catalogs.push(receive_catalog(stream)?);
            }
            for stream in &mut c.control {
                for files in &catalogs { send_catalog(stream, files)?; }
            }
            catalogs
        } else {
            let stream = &mut c.control[0];
            send_catalog(stream, &local)?;
            let mut catalogs = Vec::with_capacity(players);
            for _ in 0..players { catalogs.push(receive_catalog(stream)?); }
            let returned = &catalogs[local_owner];
            if returned.len() != local.len() || returned.iter().zip(&local).any(|(a,b)| a.save_slot != b.save_slot || a.bytes != b.bytes) {
                return Err("Host changed the local character catalog".into());
            }
            catalogs
        };
        let mut hash = Sha256::new();
        hash.update(b"RBO-Rebuilt owner character catalogs v3");
        hash.update([players as u8]);
        for (owner, files) in catalogs.iter().enumerate() {
            hash.update([owner as u8, files.len() as u8]);
            for file in files {
                hash.update([file.save_slot]);
                hash.update(Sha256::digest(&file.bytes));
            }
        }
        agree(c, hash.finalize().into(), cancelled)?;
        let remote_count = catalogs.iter().enumerate().filter(|(owner,_)| *owner != local_owner).map(|(_,files)| files.len()).sum::<usize>();
        rbo_diagnostics::line(format_args!("RBO_ONLINE catalog_ready owner={} local_records={local_count} remote_records={remote_count} temporary_slots={} players={players}", local_owner + 1, (players-1)*15));
        self.owner_catalogs = Some(catalogs);
        self.catalog_ready = true;
        Ok(())
    }

    pub fn selection(&self) -> Option<&super::tavern::SelectionPlan> {
        self.plan.as_ref()
    }
    pub fn session_characters(&self) -> Result<super::character::SessionCharacters> {
        if !self.catalog_ready {
            return Err("Session character catalog has not been agreed".into());
        }
        if let Some(catalogs) = &self.owner_catalogs {
            return if catalogs.len() == 1 {
                super::character::SessionCharacters::with_local_slots(&catalogs[0], true)
            } else {
                super::character::SessionCharacters::with_owner_catalogs(catalogs)
            };
        }
        super::character::SessionCharacters::new(
            self.character_files
                .iter()
                .map(|offer| offer.bytes.clone())
                .collect(),
        )
    }
    pub fn character_file(&self, slot: usize) -> Option<&CharacterOffer> {
        if let Some(catalogs) = &self.owner_catalogs {
            catalogs.iter().flatten().nth(slot)
        } else {
            self.character_files.get(slot)
        }
    }

    /// Only the host may release the ready lobby into the start handshake.
    pub fn authorize_start(&mut self, cancelled: &AtomicBool) -> Result<()> {
        if !self.connected.hosting || !self.catalog_ready || self.start_authorized {
            return Err("Only a ready host may start the lobby once".into());
        }
        let deadline = Instant::now() + PHASE_TIMEOUT;
        for stream in &mut self.connected.control {
            write_all(stream, b"S", cancelled, deadline)?;
        }
        self.start_authorized = true;
        Ok(())
    }

    /// A guest waits for the host's command. The socket's short read timeout
    /// lets Cancel interrupt the wait without imposing a lobby countdown.
    pub fn wait_for_host_start(&mut self, cancelled: &AtomicBool) -> Result<()> {
        if self.connected.hosting || !self.catalog_ready || self.start_authorized {
            return Err("Only a ready guest may wait for the host".into());
        }
        let stream = &mut self.connected.control[0];
        loop {
            if cancelled.load(Ordering::Relaxed) {
                return Err("Connection cancelled".into());
            }
            let mut command = [0];
            match stream.read(&mut command) {
                Ok(1) if command == *b"S" => {
                    self.start_authorized = true;
                    return Ok(());
                }
                Ok(0) => return Err("Host disconnected before Start Game".into()),
                Ok(_) => return Err("Invalid host start command".into()),
                Err(ref error) if retryable(error) => {}
                Err(error) => return Err(format!("Host start read failed: {:?}", error.kind())),
            }
        }
    }

    /// Agree on a single virtual clock origin before adopting the source
    /// process. Frequency must match the original timer configuration.
    pub fn synchronize_clock(
        &mut self,
        local: crate::threads::rollback::ClockOrigin,
        cancelled: &AtomicBool,
    ) -> Result<crate::threads::rollback::ClockOrigin> {
        use crate::threads::rollback::ClockOrigin;
        if !self.start_authorized { return Err("Waiting for host Start Game".into()); }
        if local.frequency == 0 { return Err("Invalid original QPC frequency".into()); }
        local.validate_calendar()?;
        let c = &mut self.connected;
        let mut frequency = [0u8; 32];
        frequency[..8].copy_from_slice(&local.frequency.to_le_bytes());
        agree(c, frequency, cancelled).map_err(|error| format!("Original QPC frequency agreement failed: {error}"))?;
        let deadline = Instant::now() + LOBBY_TIMEOUT;
        let mut bytes = [0u8; 60];
        if c.hosting {
            bytes[..4].copy_from_slice(&local.milliseconds.to_le_bytes());
            bytes[4..8].copy_from_slice(&local.media_milliseconds.to_le_bytes());
            bytes[8..16].copy_from_slice(&local.counter.to_le_bytes());
            bytes[16..24].copy_from_slice(&local.frequency.to_le_bytes());
            for (index, value) in local.local_calendar.into_iter().chain(local.utc_calendar).enumerate() {
                bytes[24 + index * 2..26 + index * 2].copy_from_slice(&value.to_le_bytes());
            }
            bytes[56..60].copy_from_slice(&local.timezone_status.to_le_bytes());
            for stream in &mut c.control {
                write_all(stream, &bytes, cancelled, deadline)?;
            }
        } else {
            read_exact(&mut c.control[0], &mut bytes, cancelled, deadline)?;
        }
        let agreed = ClockOrigin {
            milliseconds: u32::from_le_bytes(bytes[..4].try_into().unwrap()),
            media_milliseconds: u32::from_le_bytes(bytes[4..8].try_into().unwrap()),
            counter: u64::from_le_bytes(bytes[8..16].try_into().unwrap()),
            frequency: u64::from_le_bytes(bytes[16..24].try_into().unwrap()),
            local_calendar: std::array::from_fn(|index| u16::from_le_bytes(bytes[24 + index * 2..26 + index * 2].try_into().unwrap())),
            utc_calendar: std::array::from_fn(|index| u16::from_le_bytes(bytes[40 + index * 2..42 + index * 2].try_into().unwrap())),
            timezone_status: i32::from_le_bytes(bytes[56..60].try_into().unwrap()),
        };
        if agreed.frequency == 0 || agreed.frequency != local.frequency {
            return Err("Original QPC frequency differs between participants".into());
        }
        agreed.validate_calendar()?;
        Ok(agreed)
    }

    /// The original SystemData stores three last-selected slot indices
    /// followed by nine title/unlock flags. Adopt the host's flags only in
    /// the synchronized simulation, and choose each owner's own initial slot.
    /// The local SystemData files remain untouched.
    pub fn synchronize_character_system(&mut self, local: [u32; 12], cancelled: &AtomicBool) -> Result<[u32; 12]> {
        let catalogs = self.owner_catalogs.as_ref().ok_or("Missing owner character catalogs")?;
        if !self.start_authorized { return Err("Online system agreement requires Start Game".into()); }
        if catalogs.len() == 1 { return Ok(local); }
        let c = &mut self.connected;
        let deadline = Instant::now() + PHASE_TIMEOUT;
        let mut flags = [0u8; 36];
        if c.hosting {
            for (destination, value) in flags.chunks_exact_mut(4).zip(local[3..].iter()) {
                destination.copy_from_slice(&value.to_le_bytes());
            }
            for stream in &mut c.control { write_all(stream, &flags, cancelled, deadline)?; }
        } else {
            read_exact(&mut c.control[0], &mut flags, cancelled, deadline)?;
        }
        let mut agreed = [0u32; 12];
        for (index, value) in flags.chunks_exact(4).enumerate() {
            agreed[index + 3] = u32::from_le_bytes(value.try_into().unwrap());
        }
        for (owner, files) in catalogs.iter().enumerate() {
            agreed[owner] = files.first().map_or(0, |offer| u32::from(offer.save_slot - 1));
        }
        rbo_diagnostics::line(format_args!("RBO_ONLINE character_system_agreed players={} initial_slots={:?}", catalogs.len(), &agreed[..catalogs.len()]));
        Ok(agreed)
    }

    /// Agree on the actual cooperative source boundary instead of a caller's
    /// synthetic digest. Mismatched clock origins or source state reject Start.
    pub fn start_source(
        self,
        execution: &mut crate::threads::rollback::RollbackExecution,
        maximum_bytes: usize,
        cancelled: &AtomicBool,
    ) -> Result<GameConnection> {
        let report = execution.source_start_report(maximum_bytes)?;
        self.start_with_mode(report.state, cancelled, Some(report))
    }

    /// Retain the real UDP transport and reliable control connection. The start
    /// checkpoint must reflect the same source state on every participant.
    pub fn start(self, checkpoint: [u8; 32], cancelled: &AtomicBool) -> Result<GameConnection> {
        self.start_with_mode(checkpoint, cancelled, None)
    }

    fn start_with_mode(
        mut self, checkpoint: [u8; 32], cancelled: &AtomicBool,
        report: Option<crate::threads::rollback::SourceCheckpoint>,
    ) -> Result<GameConnection> {
        let source = report.is_some();
        if !self.start_authorized || !self.catalog_ready || checkpoint == [0; 32] {
            return Err("Start requires an agreed catalog and a common checkpoint".into());
        }
        let Connected {
            roster,
            timing,
            addresses,
            udp,
            token,
            mut control,
            hosting,
            route,
        } = self.connected;
        udp.set_nonblocking(true).map_err(|e| e.to_string())?;
        let failure = Rc::new(RefCell::new(None));
        let socket = ProbeSocket {
            socket: udp,
            peers: addresses,
            token,
            failure: failure.clone(),
            route,
        };
        let mut builder = roster.cooperative_builder(timing)?;
        if source && roster.player_count() > 1 {
            builder = builder.with_desync_detection_mode(ggrs::DesyncDetection::On {
                interval: 1,
            });
        }
        let mut session = builder
            .start_p2p_session(socket)
            .map_err(|e| e.to_string())?;
        let deadline = Instant::now() + PHASE_TIMEOUT;
        while session.current_state() != SessionState::Running {
            check(cancelled, deadline)?;
            session.poll_remote_clients();
            if let Some(error) = failure.borrow_mut().take() {
                return Err(error);
            }
            thread::sleep(POLL);
        }
        // Poll GGRS while waiting on the final acknowledged starting hash.
        if hosting {
            let mut accepted = true;
            for (peer_index, stream) in control.iter_mut().enumerate() {
                let mut remote = [0; 32];
                read_with_poll(stream, &mut remote, cancelled, deadline, || {
                    session.poll_remote_clients();
                    Ok(())
                })?;
                let matches = remote == checkpoint;
                if let Some(local_report) = &report {
                    let mut remote_components = [[0u8; 32]; crate::threads::rollback::CHECKPOINT_COMPONENTS.len()];
                    for digest in &mut remote_components {
                        read_with_poll(stream, digest, cancelled, deadline, || {
                            session.poll_remote_clients();
                            Ok(())
                        })?;
                    }
                    if !matches {
                        for ((name, local), remote) in crate::threads::rollback::CHECKPOINT_COMPONENTS
                            .iter().zip(&local_report.components).zip(&remote_components) {
                            rbo_diagnostics::line(format_args!(
                                "RBO_ONLINE checkpoint_component peer_slot={} component={name} matched={} local_hash={:032x} remote_hash={:032x}",
                                peer_index + 2, local == remote,
                                u128::from_le_bytes(local[..16].try_into().unwrap()),
                                u128::from_le_bytes(remote[..16].try_into().unwrap()),
                            ));
                        }
                    }
                    let mut count = [0u8; 2];
                    read_with_poll(stream, &mut count, cancelled, deadline, || {
                        session.poll_remote_clients();
                        Ok(())
                    })?;
                    let count = u16::from_le_bytes(count) as usize;
                    if count > 1024 { return Err("Invalid checkpoint region list".into()); }
                    let mut remote_regions = std::collections::BTreeMap::new();
                    for _ in 0..count {
                        let mut bytes = [0u8; 44];
                        read_with_poll(stream, &mut bytes, cancelled, deadline, || {
                            session.poll_remote_clients();
                            Ok(())
                        })?;
                        let base = u32::from_le_bytes(bytes[..4].try_into().unwrap());
                        let length = u64::from_le_bytes(bytes[4..12].try_into().unwrap());
                        let digest: [u8; 32] = bytes[12..].try_into().unwrap();
                        if remote_regions.insert(base, (length, digest)).is_some() {
                            return Err("Duplicate checkpoint region".into());
                        }
                    }
                    let mut diagnostic_groups = Vec::new();
                    if !matches {
                        let mut differences = 0;
                        for (base, length, digest) in &local_report.regions {
                            let remote_group = remote_regions.remove(base);
                            if remote_group != Some((*length, *digest)) {
                                differences += 1;
                                if diagnostic_groups.len() < 16
                                    && remote_group.is_some_and(|(remote_length, _)| remote_length == *length) {
                                    diagnostic_groups.push((*base, *length as u32));
                                }
                                if differences <= 16 {
                                    rbo_diagnostics::line(format_args!(
                                        "RBO_ONLINE checkpoint_region peer_slot={} base={base:08x} local_bytes={length} matched=false", peer_index + 2,
                                    ));
                                }
                            }
                        }
                        rbo_diagnostics::line(format_args!(
                            "RBO_ONLINE checkpoint_regions peer_slot={} different_local_regions={differences} remote_only_regions={}", peer_index + 2, remote_regions.len(),
                        ));
                    }
                    let mut pages = request_checkpoint_spans(stream, local_report, &diagnostic_groups, 4096, cancelled, deadline, || {
                        session.poll_remote_clients(); Ok(())
                    })?;
                    let page_count = pages.len();
                    pages.truncate(64);
                    for &(base, bytes) in &pages {
                        rbo_diagnostics::line(format_args!("RBO_ONLINE checkpoint_page peer_slot={} base={base:08x} bytes={bytes}", peer_index + 2));
                    }
                    let spans = request_checkpoint_spans(stream, local_report, &pages, 16, cancelled, deadline, || {
                        session.poll_remote_clients(); Ok(())
                    })?;
                    let word_spans: Vec<_> = spans.iter().copied().take(256).collect();
                    let words = request_checkpoint_spans(stream, local_report, &word_spans, 4, cancelled, deadline, || {
                        session.poll_remote_clients(); Ok(())
                    })?;
                    let mut heap_owners = std::collections::BTreeSet::new();
                    for (base, bytes) in words {
                        rbo_diagnostics::line(format_args!("RBO_ONLINE checkpoint_word peer_slot={} base={base:08x} bytes={bytes}", peer_index+2));
                        if let Some((owner, size)) = local_report.guest.checkpoint_heap_owner(base) {
                            rbo_diagnostics::line(format_args!("RBO_ONLINE checkpoint_heap_word owner={owner:08x} size={size} offset={:x}", base - owner));
                            if heap_owners.len() < 8 && heap_owners.insert(owner) {
                                let references = local_report.guest.checkpoint_image_references(owner);
                                rbo_diagnostics::line(format_args!("RBO_ONLINE checkpoint_heap_refs owner={owner:08x} image_candidates={references:08x?}"));
                            }
                        }
                    }
                    let mut ranges: Vec<(u32, u32)> = Vec::new();
                    for (base, length) in spans {
                        if let Some((start, bytes)) = ranges.last_mut() {
                            if start.checked_add(*bytes) == Some(base) {
                                *bytes += length;
                                continue;
                            }
                        }
                        ranges.push((base, length));
                    }
                    if !diagnostic_groups.is_empty() {
                        rbo_diagnostics::line(format_args!("RBO_ONLINE checkpoint_detail peer_slot={} differing_pages={page_count} compared_pages={} differing_spans={}", peer_index+2, pages.len(), ranges.len()));
                        for (base, bytes) in ranges.into_iter().take(256) {
                            rbo_diagnostics::line(format_args!("RBO_ONLINE checkpoint_span peer_slot={} base={base:08x} bytes={bytes}", peer_index+2));
                        }
                    }
                }
                if !matches {
                    rbo_diagnostics::line(format_args!(
                        "RBO_ONLINE checkpoint_agreement peer_slot={} matched=false local_hash={:032x} remote_hash={:032x}",
                        peer_index + 2,
                        u128::from_le_bytes(checkpoint[..16].try_into().unwrap()),
                        u128::from_le_bytes(remote[..16].try_into().unwrap()),
                    ));
                }
                accepted &= matches;
            }
            for stream in &mut control {
                write_all(stream, &[u8::from(accepted)], cancelled, deadline)?;
            }
            if !accepted {
                return Err("Start checkpoint differs between players".into());
            }
        } else {
            write_all(&mut control[0], &checkpoint, cancelled, deadline)?;
            if let Some(report) = &report {
                for digest in &report.components {
                    write_all(&mut control[0], digest, cancelled, deadline)?;
                }
                write_all(&mut control[0], &(report.regions.len() as u16).to_le_bytes(), cancelled, deadline)?;
                for (base, length, digest) in &report.regions {
                    let mut bytes = [0u8; 44];
                    bytes[..4].copy_from_slice(&base.to_le_bytes());
                    bytes[4..12].copy_from_slice(&length.to_le_bytes());
                    bytes[12..].copy_from_slice(digest);
                    write_all(&mut control[0], &bytes, cancelled, deadline)?;
                }
                respond_checkpoint_spans(&mut control[0], report, 4096, 16, cancelled, deadline, || {
                    session.poll_remote_clients(); Ok(())
                })?;
                respond_checkpoint_spans(&mut control[0], report, 16, 64, cancelled, deadline, || {
                    session.poll_remote_clients(); Ok(())
                })?;
                respond_checkpoint_spans(&mut control[0], report, 4, 256, cancelled, deadline, || {
                    session.poll_remote_clients(); Ok(())
                })?;
            }
            let mut accepted = [0];
            read_with_poll(&mut control[0], &mut accepted, cancelled, deadline, || {
                session.poll_remote_clients();
                Ok(())
            })?;
            if accepted != [1] {
                return Err("Host rejected the starting checkpoint".into());
            }
        }
        Ok(GameConnection {
            session,
            roster,
            timing,
            selection: self.plan.take(),
            character_files: self.character_files,
            owner_catalogs: self.owner_catalogs,
            _control: control,
            failure,
        })
    }
}

pub struct GameConnection {
    pub session: ggrs::P2PSession<crate::threads::rollback::CooperativeConfig>,
    pub roster: TavernRoster,
    pub timing: RollbackTiming,
    pub selection: Option<super::tavern::SelectionPlan>,
    character_files: Vec<CharacterOffer>,
    owner_catalogs: Option<Vec<Vec<CharacterOffer>>>,
    _control: Vec<TcpStream>,
    failure: Rc<RefCell<Option<String>>>,
}

impl GameConnection {
    pub fn session_characters(&self) -> Result<super::character::SessionCharacters> {
        if let Some(catalogs) = &self.owner_catalogs {
            return if catalogs.len() == 1 {
                super::character::SessionCharacters::with_local_slots(&catalogs[0], true)
            } else {
                super::character::SessionCharacters::with_owner_catalogs(catalogs)
            };
        }
        super::character::SessionCharacters::new(
            self.character_files
                .iter()
                .map(|offer| offer.bytes.clone())
                .collect(),
        )
    }

    /// The source checkpoint agreement precedes irreversible native worker
    /// transfer. Wait for every participant to report successful ownership
    /// transfer before the first simulated frame.
    pub fn confirm_native_handoff(&mut self, ready: bool, cancelled: &AtomicBool) -> Result<()> {
        let deadline = Instant::now() + PHASE_TIMEOUT;
        let mut accepted = ready;
        if self.roster.local_slot() == 0 {
            for stream in &mut self._control {
                let mut remote = [0];
                read_with_poll(stream, &mut remote, cancelled, deadline, || {
                    self.session.poll_remote_clients();
                    Ok(())
                })?;
                accepted &= remote == [1];
            }
            for stream in &mut self._control {
                write_all(stream, &[u8::from(accepted)], cancelled, deadline)?;
            }
        } else {
            write_all(&mut self._control[0], &[u8::from(ready)], cancelled, deadline)?;
            let mut response = [0];
            read_with_poll(&mut self._control[0], &mut response, cancelled, deadline, || {
                self.session.poll_remote_clients();
                Ok(())
            })?;
            accepted &= response == [1];
        }
        if !accepted { return Err("A participant could not transfer native execution ownership".into()); }
        self.check_transport()
    }

    /// Use the original main-loop checkpoint and its synchronized poll.
    pub fn pump_source(
        &mut self,
        pacer: &mut OnlinePacer,
        execution: &mut crate::threads::rollback::RollbackExecution,
        elapsed: Duration,
        frame_limit: u64,
        maximum_rounds: usize,
        maximum_bytes: usize,
        sample: impl FnMut(u64) -> u16,
        native_media: impl FnMut(
            &crate::Request,
            super::media::MediaContext,
        ) -> Result<crate::services::Reply>,
        observe: impl FnMut(super::pacing::PacedBatch),
    ) -> Result<()> {
        self.pump(
            pacer, execution, elapsed, frame_limit,
            crate::machine::SOURCE_TICK_CHECKPOINT, maximum_rounds, maximum_bytes,
            sample, |_, _| Ok(()), native_media, observe,
        )
    }

    /// Drive the cooperative source execution on the real transport and commit
    /// presentation only through the confirmed input frontier. The host owns
    /// the actual device resources and provides their native command dispatcher.
    pub fn pump(
        &mut self,
        pacer: &mut OnlinePacer,
        execution: &mut crate::threads::rollback::RollbackExecution,
        elapsed: Duration,
        frame_limit: u64,
        checkpoint: u32,
        maximum_rounds: usize,
        maximum_bytes: usize,
        sample: impl FnMut(u64) -> u16,
        mut apply_inputs: impl FnMut(&mut Memory, &[u16]) -> Result<()>,
        native_media: impl FnMut(
            &crate::Request,
            super::media::MediaContext,
        ) -> Result<crate::services::Reply>,
        observe: impl FnMut(super::pacing::PacedBatch),
    ) -> Result<()> {
        let players = self.roster.player_count();
        self.check_transport()?;
        let frame = i32::try_from(execution.frame()).map_err(|_| "Online frame overflow")?;
        pacer.pump_requests(
            &mut self.session,
            frame,
            self.roster.local_slot(),
            elapsed,
            frame_limit.min(i32::MAX as u64),
            sample,
            |requests, frame| {
                execution.apply_requests(
                    requests,
                    frame,
                    checkpoint,
                    maximum_rounds,
                    maximum_bytes,
                    players,
                    false,
                    &mut apply_inputs,
                )
            },
            observe,
        )?;
        self.check_transport()?;
        let started = Instant::now();
        let commands = execution.confirm_media(pacer.stats().applied_confirmed, native_media)?;
        pacer.record_media(commands, started.elapsed());
        Ok(())
    }
    pub fn check_transport(&self) -> Result<()> {
        if let Some(error) = self.failure.borrow().as_ref() {
            return Err(error.clone());
        }
        Ok(())
    }
}
#[cfg(test)]
mod game_tests {
    use super::*;
    use crate::{threads::rollback::RollbackExecution, Flow};
    use std::sync::mpsc;
    const CHECKPOINT: u32 = 0x401100;
    const WORK: u32 = 0x401104;
    const SNAPSHOT_LIMIT: usize = 128 * 1024 * 1024;

    fn dispatch(machine: &mut Machine) -> Result<Flow> {
        if machine.pc == CHECKPOINT {
            return Ok(Flow::Jump(WORK));
        }
        if machine.pc != WORK {
            return Err("Unexpected fixture PC".into());
        }
        let state = machine.memory.read32(STATE)?;
        let input = machine.memory.read32(STATE + 4)?;
        machine
            .memory
            .write32(STATE, state.wrapping_mul(31).wrapping_add(input))?;
        machine.record_logic_update();
        Ok(Flow::Jump(CHECKPOINT))
    }

    fn source_dispatch(machine: &mut Machine) -> Result<Flow> {
        let checkpoint = crate::machine::SOURCE_TICK_CHECKPOINT;
        if machine.pc == 0x46c0c1 { return Ok(Flow::Jump(checkpoint)); }
        if machine.pc != checkpoint || !machine.source_input_poll()? {
            return Err("Missing synchronized source poll".into());
        }
        let scene = machine.memory.read32(0xd7d0c8)?;
        let (input, logic, draw) = match scene {
            2 => (0x4395c5, 0x4395eb, 0x439672),
            4 => (0x4397c5, 0x4397ea, 0x439847),
            6 => (0x439865, 0x43988a, 0x4398d4),
            0 => (0x4394fc, 0x439521, 0x4395a7),
            _ => return Err("Unexpected source fixture scene".into()),
        };
        for caller in [input, logic] {
            machine.memory.write32(machine.regs[4] + 4, caller)?;
            machine.gameplay_timer_gate()?;
            if machine.regs[0] != 1 { return Err("Source gate denied confirmed frame".into()); }
        }
        let mut value = machine.memory.read32(STATE)?;
        for slot in 0..3 {
            value = value.wrapping_mul(31).wrapping_add(machine.memory.read32(0x700010 + slot * 4)?);
        }
        machine.memory.write32(STATE, value)?;
        machine.record_logic_update();
        let next = match (scene, machine.logic_updates) {
            (2, 1) => 4, (4, 30) => 6, (6, 60) => 0, _ => scene,
        };
        if scene == 4 && next == 6 {
            let players = machine.memory.read32(STATE + 8)?;
            for slot in 0..3 {
                // All participants independently confirm their local slot 15.
                let selected = if slot < players { 14 } else { u32::MAX };
                machine.memory.write32(0x0265734c + slot * 4, selected)?;
                let identifier = if slot < players { slot + 1 } else { u32::MAX };
                machine.memory.write32(0x02657c88 + slot * 0x598, identifier)?;
            }
        }
        machine.memory.write32(0xd7d0cc, next)?;
        machine.memory.write32(machine.regs[4] + 4, draw)?;
        machine.gameplay_timer_gate()?;
        machine.memory.write32(0xd7d0c8, next)?;
        Ok(Flow::Jump(checkpoint))
    }

    fn run(mode: ProbeMode, ready: impl FnMut(String), id: u32, source: bool, mismatch: bool) -> Result<([u8; 32], u64)> {
        let cancel = AtomicBool::new(false);
        let mut lobby = GameLobby::connect(mode, [1; 32], &cancel, ready)?;
        let _permit = lobby.ready_for_tavern([2; 32], &cancel)?;
        // Exercise the full capacity with distinct profiles and overlapping
        // local slot numbers across different owners.
        let catalog = (1..=15).map(|save_slot| CharacterOffer {
            save_slot, bytes: super::super::character::fixture(id * 100 + u32::from(save_slot), id + 7),
        }).collect();
        lobby.prepare_character_catalogs(catalog, &cancel)?;
        let characters = lobby.session_characters()?;
        for owner in 0..lobby.roster().player_count() {
            assert!(characters.record_digest(owner * 15).is_some());
            assert!(characters.record_digest(owner * 15 + 1).is_some());
            assert!(characters.record_digest(owner * 15 + 14).is_some());
        }
        assert_eq!(characters.record_digest(lobby.roster().local_slot()*15+14),
            Some(super::super::character::record_digest(&super::super::character::fixture(id*100+15,id+7))?));
        assert!(characters.record_digest(lobby.roster().player_count()*15).is_none());
        if lobby.roster().local_slot() == 0 {
            assert!(lobby.wait_for_host_start(&cancel).is_err());
            lobby.authorize_start(&cancel)?;
            assert!(lobby.authorize_start(&cancel).is_err());
        } else {
            assert!(lobby.authorize_start(&cancel).is_err());
            lobby.wait_for_host_start(&cancel)?;
        }
        let mut local_system = [0u32; 12];
        local_system[0] = id;
        local_system[3] = u32::from(id == 10);
        let agreed_system = lobby.synchronize_character_system(local_system, &cancel)?;
        if lobby.roster().player_count() > 1 {
            assert_eq!(&agreed_system[..3], &[0, 0, 0]);
            assert_eq!(agreed_system[3], 1);
        }
        let clock = lobby.synchronize_clock(crate::threads::rollback::ClockOrigin {
            counter: u64::from(id),
            timezone_status: if id == 10 { 1 } else { 0 },
            local_calendar: [2026, 12, 6, 19, 12, 0, 0, id as u16],
            utc_calendar: [2026, 12, 6, 19, 15, 0, 0, id as u16],
            ..Default::default()
        }, &cancel)?;
        assert_eq!(clock.counter, 10);
        assert_eq!(clock.timezone_status, 1);
        assert_eq!(clock.local_calendar, [2026, 12, 6, 19, 12, 0, 0, 10]);
        assert_eq!(clock.utc_calendar, [2026, 12, 6, 19, 15, 0, 0, 10]);
        let mut memory = Memory::default();
        memory.map(
            STATE,
            4096,
            Permission::ReadWrite,
            "game connection fixture",
            &[],
        )?;
        let mut machine = Machine::from_image(memory, vec![], b"", false)?;
        let checkpoint = if source { crate::machine::SOURCE_TICK_CHECKPOINT } else { CHECKPOINT };
        let mut execution = if source {
            let source_memory = &mut machine.memory;
            for (address, size) in [(0xd7bff4, 20), (0xd7d0c8, 8), (0xd7ba90 + 112, 4),
                                     (0xae36e0, 4), (0x700000, 128), (0x0265734c, 12),
                                     (0x02657c88, 0x598 * 3)] {
                source_memory.map(address, size, Permission::ReadWrite, "source driver fixture", &[])?;
            }
            for (address, value) in [(0xd7bff4, 0x700000), (0xd7bffc, 0x700010),
                                      (0xd7c000, 3), (0xd7d0c8, 2), (0xd7d0cc, 2),
                                      (0xd7ba90 + 112, 1), (0xae36e0, 120)] {
                source_memory.write32(address, value)?;
            }
            for slot in 0..3 {
                source_memory.write32(0x700000 + slot * 4, 0x700020 + slot * 8)?;
            }
            source_memory.write32(STATE + 8, lobby.roster().player_count() as u32)?;
            if mismatch && id != 10 { source_memory.write32(STATE, 1)?; }
            // Create the resident from its original title branch fixture.
            machine.pc = 0x46c0c1;
            RollbackExecution::adopt_shared(crate::shared::SharedMachine::new(machine), source_dispatch,
                Default::default(), Default::default(), clock)?
        } else {
            machine.pc = CHECKPOINT;
            RollbackExecution::new(machine, dispatch)?
        }.with_characters(lobby.session_characters()?)?;
        let mut game = if source {
            execution = execution.with_source_roster(lobby.roster().clone())?;
            let original = if mismatch { Some(execution.capture(SNAPSHOT_LIMIT)?) } else { None };
            execution.finish_title_start(32)?;
            if lobby.roster().player_count() > 1 {
                execution.finish_online_title_prelude(32)?;
                assert_eq!(execution.frame(), 0);
                assert_eq!(execution.read32(0xd7d0c8)?, 4);
            }
            match lobby.start_source(&mut execution, SNAPSHOT_LIMIT, &cancel) {
                Ok(game) => game,
                Err(error) => {
                    if let Some(snapshot) = original {
                        let expected = snapshot.state_hash()?;
                        execution.restore(&snapshot)?;
                        assert_eq!(execution.frame(), 0);
                        assert_eq!(execution.capture(SNAPSHOT_LIMIT)?.state_hash()?, expected);
                    }
                    return Err(error);
                }
            }
        } else {
            lobby.start([3; 32], &cancel)?
        };
        if source { game.confirm_native_handoff(true, &cancel)?; }
        let _ = execution.capture(SNAPSHOT_LIMIT)?;
        let mut pacer = OnlinePacer::default();
        let start = Instant::now();
        let deadline = start + Duration::from_secs(20);
        let pump = |game: &mut GameConnection,
                    pacer: &mut OnlinePacer,
                    execution: &mut RollbackExecution,
                    elapsed| {
            if source {
                return game.pump_source(pacer, execution, elapsed, 120, 32, SNAPSHOT_LIMIT,
                    |frame| if frame >= 116 { 0 } else { (id as u16 + frame as u16) & 0x3fff },
                    |_, _| Err("Unexpected native effect in source fixture".into()), |_| {});
            }
            game.pump(
                pacer,
                execution,
                elapsed,
                120,
                CHECKPOINT,
                32,
                SNAPSHOT_LIMIT,
                |frame| {
                    if frame >= 116 {
                        0
                    } else {
                        (id as u16 + frame as u16) & 0x3fff
                    }
                },
                |memory, inputs| {
                    memory.write32(
                        STATE + 4,
                        inputs.iter().map(|&input| u32::from(input)).sum(),
                    )
                },
                |_, _| Err("Unexpected native effect in connection fixture".into()),
                |_| {},
            )
        };
        while execution.frame() < 120 || game.session.confirmed_frame() < 119 {
            check(&cancel, deadline)?;
            pump(&mut game, &mut pacer, &mut execution, start.elapsed())?;
            thread::sleep(POLL);
        }
        let elapsed = start.elapsed();
        eprintln!(
            "Game peer {}: {} ticks, {:.2} APS including confirmation, pending {}",
            game.roster.local_slot(),
            execution.frame(),
            execution.frame() as f64 / elapsed.as_secs_f64(),
            pacer.stats().pending
        );
        assert_eq!(pacer.stats().pending, 0);
        // Receiving all inputs is not yet reconciliation. Execute one
        // neutral tick outside the measured window and compare the corrected
        // checkpoint at frame 120, rather than a still predicted state.
        let measured = pacer.stats().completed;
        game.session
            .add_local_input(game.roster.local_slot(), 0)
            .map_err(|e| e.to_string())?;
        let requests = game.session.advance_frame().map_err(|e| e.to_string())?;
        let final_cell = requests
            .iter()
            .find_map(|request| match request {
                ggrs::GgrsRequest::SaveGameState { cell, frame: 120 } => Some(cell.clone()),
                _ => None,
            })
            .ok_or("Missing final reconciled game checkpoint")?;
        execution.apply_requests(
            requests,
            game.session.current_frame(),
            checkpoint,
            32,
            SNAPSHOT_LIMIT,
            game.roster.player_count(),
            false,
            |memory, inputs| {
                memory.write32(
                    STATE + 4,
                    inputs.iter().map(|&input| u32::from(input)).sum(),
                )
            },
        )?;
        let hash = final_cell
            .load()
            .ok_or("Missing reconciled game state")?
            .state_hash()?;
        // Keep the real control/UDP connection alive until the peers have
        // finished and compared their cooperative execution digests.
        if game.roster.local_slot() == 0 {
            for stream in &mut game._control {
                let mut peer = [0; 32];
                read_with_poll(stream, &mut peer, &cancel, deadline, || {
                    game.session.poll_remote_clients();
                    Ok(())
                })?;
                if peer != hash {
                    return Err("Final gameplay fixture digest mismatch".into());
                }
            }
            for stream in &mut game._control {
                write_all(stream, &[1], &cancel, deadline)?;
            }
        } else {
            write_all(&mut game._control[0], &hash, &cancel, deadline)?;
            let mut accepted = [0];
            read_with_poll(
                &mut game._control[0],
                &mut accepted,
                &cancel,
                deadline,
                || {
                    game.session.poll_remote_clients();
                    Ok(())
                },
            )?;
            if accepted != [1] {
                return Err("Final digest rejected".into());
            }
        }
        Ok((hash, measured))
    }

    #[test]
    fn selected_file_uses_only_requested_slot_and_closes_handle() {
        struct Source(super::super::character::SessionCharacters, usize);
        impl crate::Host for Source {
            fn invoke(&mut self, request: &crate::Request) -> Result<crate::services::Reply> {
                if matches!(request, crate::Request::CloseHandle { .. }) {
                    self.1 += 1;
                }
                self.0
                    .invoke(request)?
                    .ok_or("Unexpected file operation".into())
            }
        }
        let files = vec![
            super::super::character::fixture(1, 3),
            super::super::character::fixture(2, 4),
        ];
        let mut source = Source(
            super::super::character::SessionCharacters::new(files.clone()).unwrap(),
            0,
        );
        let offer = CharacterOffer::read_selected(&mut source, 2).unwrap();
        assert_eq!(offer.bytes, files[1]);
        assert_eq!(source.1, 1);
        assert!(CharacterOffer::read_selected(&mut source, 3).is_err());
        assert_eq!(source.1, 1);
    }

    #[test]
    fn mismatched_product_versions_block_start_until_compatible_guest_joins() {
        use std::sync::Arc;
        let temporary = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = ipv4(temporary.local_addr().unwrap()).unwrap();
        drop(temporary);
        let (tx, rx) = mpsc::channel();
        let start = Arc::new(AtomicBool::new(false));
        let host_start = Arc::clone(&start);
        let host = thread::spawn(move || {
            GameLobby::connect_open_host_versioned(
                address, RollbackTiming::STANDARD, [1; 32], "0.2.845",
                &AtomicBool::new(false), &host_start,
                |message| { let _ = tx.send(message); },
            ).map(|lobby| lobby.roster().player_count())
        });
        assert!(rx.recv_timeout(Duration::from_secs(5)).unwrap().contains("1/3"));
        let result = GameLobby::connect_versioned(
            ProbeMode::Join { host: address }, [1; 32], "0.2.844",
            &AtomicBool::new(false), |_| {},
        );
        assert!(result.err().unwrap().contains("host 0.2.845, guest 0.2.844"));
        assert!(rx.recv_timeout(Duration::from_secs(5)).unwrap().contains("Version mismatch"));
        start.store(true, Ordering::Relaxed);
        thread::sleep(Duration::from_millis(50));
        assert!(!host.is_finished());
        start.store(false, Ordering::Relaxed);
        let guest = thread::spawn(move || {
            GameLobby::connect_versioned(
                ProbeMode::Join { host: address }, [1; 32], "0.2.845",
                &AtomicBool::new(false), |_| {},
            ).map(|lobby| lobby.roster().player_count())
        });
        assert!(rx.recv_timeout(Duration::from_secs(5)).unwrap().contains("2/3"));
        start.store(true, Ordering::Relaxed);
        assert_eq!(host.join().unwrap().unwrap(), 2);
        assert_eq!(guest.join().unwrap().unwrap(), 2);
    }

    #[test]
    fn open_lobby_freezes_actual_roster_only_when_host_starts() {
        use std::sync::Arc;
        for players in 1..=3 {
            let temporary = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = ipv4(temporary.local_addr().unwrap()).unwrap();
            drop(temporary);
            let (tx, rx) = mpsc::channel();
            let start = Arc::new(AtomicBool::new(false));
            let host_start = Arc::clone(&start);
            let host = thread::spawn(move || {
                let lobby = GameLobby::connect_open_host(
                    address, RollbackTiming::STANDARD, [1; 32],
                    &AtomicBool::new(false), &host_start,
                    |message| { let _ = tx.send(message); },
                ).unwrap();
                lobby.roster().player_count()
            });
            assert!(rx.recv_timeout(Duration::from_secs(5)).unwrap().contains("1/3"));
            let mut guests = Vec::new();
            for count in 2..=players {
                guests.push(thread::spawn(move || {
                    let lobby = GameLobby::connect(
                        ProbeMode::Join { host: resolve_join_address("localhost", address.port()).unwrap() },
                        [1; 32], &AtomicBool::new(false), |_| {},
                    ).unwrap();
                    lobby.roster().player_count()
                }));
                assert!(rx.recv_timeout(Duration::from_secs(5)).unwrap().contains(&format!("{count}/3")));
            }
            assert!(!host.is_finished());
            start.store(true, Ordering::Relaxed);
            assert_eq!(host.join().unwrap(), players);
            for guest in guests { assert_eq!(guest.join().unwrap(), players); }
        }
    }

    #[test]
    fn game_lobby_synchronizes_distinct_local_slots_and_keeps_real_transport_for_120_ticks() {
        for (players, source) in [(2, false), (3, false), (2, true), (3, true)] {
            let temporary = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = ipv4(temporary.local_addr().unwrap()).unwrap();
            drop(temporary);
            let (tx, rx) = mpsc::channel();
            let host = thread::spawn(move || {
                run(
                    ProbeMode::Host {
                        bind: address,
                        players,
                        timing: RollbackTiming::STANDARD,
                    },
                    |message| {
                        if message.starts_with("Waiting for participants (1/") {
                            let _ = tx.send(());
                        }
                    },
                    10,
                    source,
                    false,
                )
            });
            rx.recv_timeout(Duration::from_secs(5)).unwrap();
            let workers: Vec<_> = (1..players)
                .map(|slot| {
                    thread::spawn(move || {
                        run(ProbeMode::Join { host: address }, |_| {}, slot as u32 + 10, source, false)
                    })
                })
                .collect();
            let expected = host.join().unwrap().unwrap();
            assert_eq!(expected.1, 120);
            for worker in workers {
                assert_eq!(worker.join().unwrap().unwrap(), expected);
            }
            eprintln!("Game transport: {players} peers, 120 ticks, matching checkpoint");
        }
    }
    #[test]
    fn solo_source_lobby_advances_without_remote_participants_or_listening_port() {
        let result = run(
            ProbeMode::Host {
                bind: SocketAddrV4::new(Ipv4Addr::LOCALHOST, 0),
                players: 1,
                timing: RollbackTiming::STANDARD,
            },
            |_| {},
            10,
            true,
            false,
        ).unwrap();
        assert_eq!(result.1, 120);
    }

    #[test]
    fn only_host_releases_ready_lobby_and_waiting_guest_detects_cancellation() {
        fn ready_lobby(mode: ProbeMode, _id: u32, ready: impl FnMut(String)) -> GameLobby {
            let cancelled = AtomicBool::new(false);
            let mut lobby = GameLobby::connect(mode, [1; 32], &cancelled, ready).unwrap();
            lobby.ready_for_tavern([2; 32], &cancelled).unwrap();
            lobby.prepare_character_catalogs(Vec::new(), &cancelled).unwrap();
            assert!(lobby.session_characters().unwrap().record_digest(0).is_none());
            lobby
        }
        for start in [true, false] {
            let temporary = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = ipv4(temporary.local_addr().unwrap()).unwrap();
            drop(temporary);
            let (listening_tx, listening_rx) = mpsc::channel();
            let (host_tx, host_rx) = mpsc::channel();
            let (waiting_tx, waiting_rx) = mpsc::channel();
            let (result_tx, result_rx) = mpsc::channel();
            let host = thread::spawn(move || {
                let mut lobby = ready_lobby(ProbeMode::Host {
                    bind: address, players: 2, timing: RollbackTiming::STANDARD,
                }, 10, |message| {
                    if message.starts_with("Waiting for participants (1/") {
                        let _ = listening_tx.send(());
                    }
                });
                host_rx.recv_timeout(Duration::from_secs(5)).unwrap();
                if start { lobby.authorize_start(&AtomicBool::new(false)).unwrap(); }
            });
            listening_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            let guest = thread::spawn(move || {
                let mut lobby = ready_lobby(ProbeMode::Join { host: address }, 11, |_| {});
                let cancelled = AtomicBool::new(false);
                assert!(lobby.authorize_start(&cancelled).is_err());
                assert!(lobby.synchronize_clock(Default::default(), &cancelled).is_err());
                waiting_tx.send(()).unwrap();
                result_tx.send(lobby.wait_for_host_start(&cancelled)).unwrap();
            });
            waiting_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            assert!(matches!(result_rx.recv_timeout(Duration::from_millis(100)), Err(mpsc::RecvTimeoutError::Timeout)));
            host_tx.send(()).unwrap();
            let result = result_rx.recv_timeout(Duration::from_secs(5)).unwrap();
            assert_eq!(result.is_ok(), start);
            host.join().unwrap();
            guest.join().unwrap();
        }
    }

    #[test]
    fn different_local_catalogs_preserve_each_owners_slot_and_empty_catalog() {
        let temporary = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = ipv4(temporary.local_addr().unwrap()).unwrap();
        drop(temporary);
        let (tx, rx) = mpsc::channel();
        let check = |mode, ready: &mut dyn FnMut(String), id| {
            let cancelled = AtomicBool::new(false);
            let mut lobby = GameLobby::connect(mode, [1; 32], &cancelled, ready).unwrap();
            lobby.ready_for_tavern([2; 32], &cancelled).unwrap();
            let local = if id == 10 { vec![CharacterOffer {
                save_slot: 15,
                bytes: super::super::character::fixture(id, 17),
            }] } else { Vec::new() };
            lobby.prepare_character_catalogs(local, &cancelled).unwrap();
            let characters = lobby.session_characters().unwrap();
            assert_eq!(characters.record_digest(14), Some(super::super::character::record_digest(&super::super::character::fixture(10,17)).unwrap()));
            assert!(characters.record_digest(0).is_none());
            assert!((15..30).all(|slot| characters.record_digest(slot).is_none()));
            assert!(characters.has_owner_namespaces());
        };
        let host = thread::spawn(move || check(
            ProbeMode::Host { bind: address, players: 2, timing: RollbackTiming::STANDARD },
            &mut |message| { if message.starts_with("Waiting for participants (1/") { let _ = tx.send(()); } },
            10,
        ));
        rx.recv_timeout(Duration::from_secs(5)).unwrap();
        check(ProbeMode::Join { host: address }, &mut |_| {}, 11);
        host.join().unwrap();
    }

    #[test]
    fn source_lobby_rejects_different_resident_states_before_native_commit() {
        check_source_mismatch(Ipv4Addr::LOCALHOST);
    }

    #[test]
    #[ignore = "requires the local machine's non-loopback IPv4 address"]
    fn source_lobby_diagnoses_non_loopback_resident_states() {
        let bind: Ipv4Addr = std::env::var("RBO_TEST_LAN_IP").unwrap().parse().unwrap();
        assert!(!bind.is_loopback() && !bind.is_unspecified());
        check_source_mismatch(bind);
    }

    fn check_source_mismatch(bind: Ipv4Addr) {
        let temporary = TcpListener::bind(SocketAddrV4::new(bind, 0)).unwrap();
        let address = ipv4(temporary.local_addr().unwrap()).unwrap();
        drop(temporary);
        let (tx, rx) = mpsc::channel();
        let host = thread::spawn(move || run(
            ProbeMode::Host { bind: address, players: 2, timing: RollbackTiming::STANDARD },
            |message| { if message.starts_with("Waiting for participants (1/") { let _ = tx.send(()); } },
            10, true, true,
        ));
        rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let join = run(ProbeMode::Join { host: address }, |_| {}, 11, true, true);
        assert!(join.unwrap_err().contains("checkpoint"));
        assert!(host.join().unwrap().unwrap_err().contains("checkpoint"));
    }

}
