mod bump_layers;
mod bump_state;
mod bump_format;
mod bump_height;
mod bump_stride;
mod deterministic;
mod demo_capture;
mod music_windows;
mod savegame_fix;
mod sound_trace;
mod video_fix;
#[path = "wgl_window.rs"]
mod rust_renderer_window;

use std::ffi::{c_char, c_void, CStr};
use std::fs::OpenOptions;
use std::io::Write;
use std::os::windows::ffi::OsStringExt;
use std::ptr;
use std::sync::atomic::{AtomicI32, AtomicPtr, AtomicUsize, Ordering};
use sha2::{Digest, Sha256};

type Handle = *mut c_void;

/// x86 thiscall bridges for selected original network-helper call sites.
/// Socket storage belongs to the engine; only the documented fields are read.
unsafe extern "thiscall" fn network_no_pending_bridge(_network: *mut u8, socket: *const u8) -> u32 {
    let mut state = shine_launcher::engine::network::ReliableChannelState::default();
    state.unacknowledged_reliable_size = ptr::read_unaligned(socket.add(0x18174).cast::<u32>());
    shine_launcher::engine::network::socket_has_no_pending_reliable_bytes(&state) as u32
}

unsafe extern "thiscall" fn network_pending_bridge(_network: *mut u8, socket: *const u8) -> u32 {
    let state = shine_launcher::engine::network::ReliableChannelState {
        incoming_acknowledged_sequence: ptr::read_unaligned(socket.add(0x40fc).cast::<u32>()),
        incoming_reliable_ack_bit: ptr::read_unaligned(socket.add(0x4100).cast::<u32>()),
        outgoing_reliable_sequence_bit: ptr::read_unaligned(socket.add(0x410c).cast::<u32>()),
        last_reliable_send_sequence: ptr::read_unaligned(socket.add(0x4110).cast::<u32>()),
        queued_reliable_used: ptr::read_unaligned(socket.add(0x6144).cast::<i32>()),
        unacknowledged_reliable_size: ptr::read_unaligned(socket.add(0x18174).cast::<u32>()),
        ..Default::default()
    };
    shine_launcher::engine::network::has_pending_reliable_data(&state) as u32
}

unsafe extern "thiscall" fn network_queued_bridge(_network: *mut u8, socket: *const u8) -> u32 {
    let state = shine_launcher::engine::network::ReliableChannelState {
        queued_reliable_used: ptr::read_unaligned(socket.add(0x6144).cast::<i32>()),
        outgoing_used: ptr::read_unaligned(socket.add(0x4124).cast::<i32>()),
        unacknowledged_reliable_size: ptr::read_unaligned(socket.add(0x18174).cast::<u32>()),
        ..Default::default()
    };
    shine_launcher::engine::network::socket_has_queued_or_pending_data(&state) as u32
}

unsafe extern "thiscall" fn network_client_port_base_bridge(_network: *mut u8) -> u32 {
    u32::from(shine_launcher::engine::network::client_port_base())
}

/// Winsock LAN driver slot +0x48: scan using the driver's own open callback.
unsafe extern "thiscall" fn network_port_scan_bridge(driver: *mut u8) -> i32 {
    let vtable = ptr::read(driver.cast::<*const usize>());
    let open: unsafe extern "thiscall" fn(*mut u8, i32) -> i32 =
        std::mem::transmute(ptr::read(vtable.add(3)));
    shine_launcher::engine::network::open_client_port_range(|port| open(driver, i32::from(port)))
}

static NETWORK_ORACLE_RESULT: AtomicI32 = AtomicI32::new(0);
static NETWORK_ORACLE_ERROR: AtomicI32 = AtomicI32::new(0);
static NETWORK_ORACLE_ERRORS_CALLED: AtomicI32 = AtomicI32::new(0);
static NETWORK_ORACLE_CALLS: AtomicI32 = AtomicI32::new(0);
static NETWORK_ORACLE_BAD_ARGS: AtomicI32 = AtomicI32::new(0);
static NETWORK_ORACLE_BUFFER: AtomicUsize = AtomicUsize::new(0);
static NETWORK_ORACLE_ADDRESS: AtomicUsize = AtomicUsize::new(0);

unsafe extern "system" fn network_oracle_recvfrom(
    socket: usize, buffer: *mut u8, len: i32, flags: i32, address: *mut u8, address_len: *mut i32,
) -> i32 {
    NETWORK_ORACLE_CALLS.fetch_add(1, Ordering::SeqCst);
    if socket != 42 || buffer as usize != NETWORK_ORACLE_BUFFER.load(Ordering::SeqCst)
        || len != 64 || flags != 0 || address as usize != NETWORK_ORACLE_ADDRESS.load(Ordering::SeqCst)
        || address_len.is_null() || *address_len != 16
    {
        NETWORK_ORACLE_BAD_ARGS.fetch_add(1, Ordering::SeqCst);
    }
    if !address_len.is_null() { *address_len = 4; }
    NETWORK_ORACLE_RESULT.load(Ordering::SeqCst)
}

unsafe extern "system" fn network_oracle_sendto(
    socket: usize, buffer: *const u8, len: i32, flags: i32, address: *const u8, address_len: i32,
) -> i32 {
    NETWORK_ORACLE_CALLS.fetch_add(1, Ordering::SeqCst);
    if socket != 42 || buffer as usize != NETWORK_ORACLE_BUFFER.load(Ordering::SeqCst)
        || len != 64 || flags != 0 || address as usize != NETWORK_ORACLE_ADDRESS.load(Ordering::SeqCst)
        || address_len != 16
    {
        NETWORK_ORACLE_BAD_ARGS.fetch_add(1, Ordering::SeqCst);
    }
    NETWORK_ORACLE_RESULT.load(Ordering::SeqCst)
}

unsafe extern "system" fn network_oracle_last_error() -> i32 {
    NETWORK_ORACLE_ERRORS_CALLED.fetch_add(1, Ordering::SeqCst);
    NETWORK_ORACLE_ERROR.load(Ordering::SeqCst)
}

/// Temporarily replaces DLL callback pointers only in the isolated oracle
/// process; restores them even if a comparison returns early.
struct NetworkOracleCallbacks<const N: usize> {
    slots: [*mut usize; N],
    original: [usize; N],
}

impl<const N: usize> Drop for NetworkOracleCallbacks<N> {
    fn drop(&mut self) {
        unsafe {
            for i in 0..self.slots.len() {
                ptr::write_volatile(self.slots[i], self.original[i]);
            }
        }
    }
}

static SOCKET_ORACLE_RETURNS: [AtomicI32; 3] = [AtomicI32::new(0), AtomicI32::new(0), AtomicI32::new(0)];
static SOCKET_ORACLE_TRACE: std::sync::Mutex<Vec<[i64; 6]>> = std::sync::Mutex::new(Vec::new());

unsafe extern "system" fn socket_oracle_create(family: i32, kind: i32, protocol: i32) -> i32 {
    SOCKET_ORACLE_TRACE.lock().unwrap().push([1, family.into(), kind.into(), protocol.into(), 0, 0]);
    SOCKET_ORACLE_RETURNS[0].load(Ordering::SeqCst)
}

unsafe extern "system" fn socket_oracle_ioctl(socket: i32, command: u32, enabled: *mut u32) -> i32 {
    SOCKET_ORACLE_TRACE.lock().unwrap().push([2, socket.into(), command.into(), (*enabled).into(), 0, 0]);
    *enabled = 7; // verify mutations do not alter the subsequent bind arguments
    SOCKET_ORACLE_RETURNS[1].load(Ordering::SeqCst)
}

unsafe extern "system" fn socket_oracle_htons(port: u16) -> u16 {
    SOCKET_ORACLE_TRACE.lock().unwrap().push([3, port.into(), 0, 0, 0, 0]);
    port.swap_bytes()
}

unsafe extern "system" fn socket_oracle_bind(socket: i32, address: *const u8, len: i32) -> i32 {
    let family = ptr::read_unaligned(address.cast::<u16>());
    let port = ptr::read_unaligned(address.add(2).cast::<u16>());
    let ip = ptr::read_unaligned(address.add(4).cast::<u32>());
    SOCKET_ORACLE_TRACE.lock().unwrap().push([4, socket.into(), family.into(), port.into(), ip.into(), len.into()]);
    SOCKET_ORACLE_RETURNS[2].load(Ordering::SeqCst)
}

unsafe extern "system" fn socket_oracle_close(socket: i32) -> i32 {
    SOCKET_ORACLE_TRACE.lock().unwrap().push([5, socket.into(), 0, 0, 0, 0]);
    -1 // ignored by the DLL
}

struct SocketOracleOps;
impl shine_launcher::engine::network::UdpSocketOpenOps for SocketOracleOps {
    fn socket(&mut self, family: i32, kind: i32, protocol: i32) -> i32 {
        unsafe { socket_oracle_create(family, kind, protocol) }
    }
    fn ioctl_nonblocking(&mut self, socket: i32, command: u32, enabled: &mut u32) -> i32 {
        unsafe { socket_oracle_ioctl(socket, command, enabled) }
    }
    fn htons(&mut self, port: u16) -> u16 { unsafe { socket_oracle_htons(port) } }
    fn bind(&mut self, socket: i32, family: u16, port: u16, ip: u32, len: i32) -> i32 {
        let mut addr = [0u8; 16];
        addr[..2].copy_from_slice(&family.to_le_bytes());
        addr[2..4].copy_from_slice(&port.to_le_bytes());
        addr[4..8].copy_from_slice(&ip.to_le_bytes());
        unsafe { socket_oracle_bind(socket, addr.as_ptr(), len) }
    }
    fn close(&mut self, socket: i32) { unsafe { socket_oracle_close(socket); } }
}

unsafe fn compare_network_socket_open(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let base = engine as usize;
    if std::slice::from_raw_parts((base + 0x12d990) as *const u8, 6) != [0x83, 0xec, 0x14, 0x56, 0x6a, 0x11] {
        return Err("UDP socket opener entry differs".into());
    }
    let slots = [0x19d03c, 0x19d038, 0x19d018, 0x19d034, 0x19d030].map(|rva| (base + rva) as *mut usize);
    let _saved = NetworkOracleCallbacks { slots, original: slots.map(|slot| ptr::read_volatile(slot)) };
    for (slot, replacement) in slots.into_iter().zip([
        socket_oracle_create as *const () as usize, socket_oracle_ioctl as *const () as usize,
        socket_oracle_htons as *const () as usize, socket_oracle_bind as *const () as usize,
        socket_oracle_close as *const () as usize,
    ]) { ptr::write_volatile(slot, replacement); }
    let original: unsafe extern "thiscall" fn(*mut u8, i32) -> i32 = std::mem::transmute(base + 0x12d990);
    for (socket, ioctl, bind) in [(-1, 0, 0), (0, -1, 0), (42, -2, 1), (42, 0, -1), (0, 0, 0), (42, 0, 0)] {
        for port in [-1, 0, 29202, 0x12345] {
            for (i, value) in [socket, ioctl, bind].into_iter().enumerate() {
                SOCKET_ORACLE_RETURNS[i].store(value, Ordering::SeqCst);
            }
            SOCKET_ORACLE_TRACE.lock().unwrap().clear();
            let dll = original(ptr::null_mut(), port);
            let dll_trace = std::mem::take(&mut *SOCKET_ORACLE_TRACE.lock().unwrap());
            let rust = shine_launcher::engine::network::open_bound_udp_socket(&mut SocketOracleOps, port);
            let rust_trace = std::mem::take(&mut *SOCKET_ORACLE_TRACE.lock().unwrap());
            if dll != rust || dll_trace != rust_trace {
                return Err(format!("UDP socket opener differs socket={socket} ioctl={ioctl} bind={bind} port={port}: DLL={dll} {dll_trace:?}, Rust={rust} {rust_trace:?}"));
            }
        }
    }
    log("network socket-open DLL comparison passed: mock Winsock callbacks; no sockets opened");
    Ok(())
}

unsafe fn compare_network_datagram_wrappers(engine: Handle) -> Result<(), String> {
    use shine_launcher::engine::network::{receive_datagram, send_datagram};
    use std::cell::Cell;
    verify_engine(engine)?;
    let base = engine as usize;
    for (rva, prefix) in [
        (0x12dad0, &[0x51, 0x8b, 0x4c, 0x24, 0x14][..]),
        (0x12dc00, &[0x8b, 0x44, 0x24, 0x10, 0x8b, 0x4c][..]),
    ] {
        if std::slice::from_raw_parts((base + rva) as *const u8, prefix.len()) != prefix {
            return Err(format!("datagram wrapper RVA {rva:#x} entry differs"));
        }
    }
    let slots = [
        (base + 0x19d044) as *mut usize,
        (base + 0x19d04c) as *mut usize,
        (base + 0x19d01c) as *mut usize,
    ];
    let saved = NetworkOracleCallbacks {
        slots,
        original: slots.map(|slot| ptr::read_volatile(slot)),
    };
    for (slot, replacement) in slots.into_iter().zip([
        network_oracle_recvfrom as *const () as usize,
        network_oracle_sendto as *const () as usize,
        network_oracle_last_error as *const () as usize,
    ]) { ptr::write_volatile(slot, replacement); }
    type Wrapper = unsafe extern "thiscall" fn(*mut u8, usize, *mut u8, i32, *mut u8) -> i32;
    let recv: Wrapper = std::mem::transmute(base + 0x12dad0);
    let send: Wrapper = std::mem::transmute(base + 0x12dc00);
    let mut buffer = [0u8; 64];
    let mut address = [0u8; 16];
    NETWORK_ORACLE_BUFFER.store(buffer.as_mut_ptr() as usize, Ordering::SeqCst);
    NETWORK_ORACLE_ADDRESS.store(address.as_mut_ptr() as usize, Ordering::SeqCst);
    for result in [-2, -1, 0, 1, 64] {
        for error in [0, 10035, 10061, 10054] {
            for is_receive in [true, false] {
                NETWORK_ORACLE_RESULT.store(result, Ordering::SeqCst);
                NETWORK_ORACLE_ERROR.store(error, Ordering::SeqCst);
                NETWORK_ORACLE_ERRORS_CALLED.store(0, Ordering::SeqCst);
                NETWORK_ORACLE_CALLS.store(0, Ordering::SeqCst);
                NETWORK_ORACLE_BAD_ARGS.store(0, Ordering::SeqCst);
                let original = (if is_receive { recv } else { send })(
                    ptr::null_mut(), 42, buffer.as_mut_ptr(), 64, address.as_mut_ptr(),
                );
                let rust_errors = Cell::new(0);
                let rust = if is_receive {
                    receive_datagram(|flags, len| {
                        assert_eq!((flags, *len), (0, 16));
                        *len = 4;
                        result
                    }, || { rust_errors.set(rust_errors.get() + 1); error })
                } else {
                    send_datagram(|flags, len| { assert_eq!((flags, len), (0, 16)); result },
                        || { rust_errors.set(rust_errors.get() + 1); error })
                };
                if original != rust
                    || NETWORK_ORACLE_CALLS.load(Ordering::SeqCst) != 1
                    || NETWORK_ORACLE_BAD_ARGS.load(Ordering::SeqCst) != 0
                    || NETWORK_ORACLE_ERRORS_CALLED.load(Ordering::SeqCst) != rust_errors.get()
                {
                    return Err(format!("datagram wrapper differs: recv={is_receive}, result={result}, error={error}, DLL={original}, Rust={rust}"));
                }
            }
        }
    }
    drop(saved);
    log("network datagram DLL comparison passed: mock sendto/recvfrom/error; no sockets opened");
    Ok(())
}

#[repr(C)]
struct NetworkOracleDriver {
    vtable: *const usize,
    success_port: i32,
    result: i32,
    count: usize,
    ports: [u16; 256],
}

unsafe extern "thiscall" fn network_oracle_open(driver: *mut NetworkOracleDriver, port: i32) -> i32 {
    let driver = &mut *driver;
    if driver.count < driver.ports.len() {
        driver.ports[driver.count] = port as u16;
    }
    driver.count += 1;
    if port == driver.success_port { driver.result } else { -1 }
}

/// Synthetic in-memory oracle; executes only the selected, hash-checked DLL
/// functions and never installs a hook or opens a network socket.
unsafe fn compare_network_channel_helpers(engine: Handle) -> Result<(), String> {
    use shine_launcher::engine::network::{
        compare_ipv4_addresses, Ipv4Endpoint, ReliableChannelState,
    };
    verify_engine(engine)?;
    let base = engine as usize;
    for (rva, prefix) in [
        (0x3e50, &[0x8b, 0x4c, 0x24, 0x04, 0x33, 0xc0][..]),
        (0x3e70, &[0x8b, 0x44, 0x24, 0x04, 0x8b, 0x88][..]),
        (0x3ec0, &[0x8b, 0x44, 0x24, 0x04][..]),
        (0x41e0, &[0xb8, 0x10, 0x72, 0, 0, 0xc3][..]),
        (0x12da20, &[0x56, 0x57, 0x8b, 0xf1, 0x33, 0xff][..]),
        (0x12df30, &[0x8b, 0x44, 0x24, 0x04, 0x8b, 0x4c][..]),
    ] {
        if std::slice::from_raw_parts((base + rva) as *const u8, prefix.len()) != prefix {
            return Err(format!("network helper RVA {rva:#x} entry differs"));
        }
    }
    type Original = unsafe extern "thiscall" fn(*mut u8, *mut u8) -> u32;
    let empty: Original = std::mem::transmute(base + 0x3e50);
    let pending: Original = std::mem::transmute(base + 0x3e70);
    let queued: Original = std::mem::transmute(base + 0x3ec0);
    let mut socket = vec![0u32; (0x18178 + 3) / 4];
    let mut seed = 0x6a09e667u32;
    let values = [0, 1, 2, 0x7fff_ffff, 0x8000_0000, 0xffff_ffff];
    for case in 0..12000 {
        let mut next = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            values[(seed >> 16) as usize % values.len()]
        };
        let state = ReliableChannelState {
            incoming_acknowledged_sequence: next(),
            incoming_reliable_ack_bit: next(),
            outgoing_reliable_sequence_bit: next(),
            last_reliable_send_sequence: next(),
            queued_reliable_used: next() as i32,
            outgoing_used: next() as i32,
            unacknowledged_reliable_size: next(),
        };
        for (offset, value) in [
            (0x40fc, state.incoming_acknowledged_sequence),
            (0x4100, state.incoming_reliable_ack_bit),
            (0x410c, state.outgoing_reliable_sequence_bit),
            (0x4110, state.last_reliable_send_sequence),
            (0x6144, state.queued_reliable_used as u32),
            (0x4124, state.outgoing_used as u32),
            (0x18174, state.unacknowledged_reliable_size),
        ] { socket[offset / 4] = value; }
        let p = socket.as_mut_ptr().cast::<u8>();
        let original = [empty(ptr::null_mut(), p), pending(ptr::null_mut(), p), queued(ptr::null_mut(), p)];
        let rust = [
            network_no_pending_bridge(ptr::null_mut(), p),
            network_pending_bridge(ptr::null_mut(), p),
            network_queued_bridge(ptr::null_mut(), p),
        ];
        if original != rust {
            return Err(format!("network helpers case {case}: {state:?}, DLL {original:?}, Rust {rust:?}"));
        }
    }
    let base_original: unsafe extern "thiscall" fn(*mut u8) -> u32 = std::mem::transmute(base + 0x41e0);
    if base_original(ptr::null_mut()) != network_client_port_base_bridge(ptr::null_mut()) {
        return Err("network port base differs".into());
    }
    let scan: unsafe extern "thiscall" fn(*mut NetworkOracleDriver) -> i32 =
        std::mem::transmute(base + 0x12da20);
    let vtable = [0usize, 0, 0, network_oracle_open as *const () as usize];
    for (success_port, result) in [(29200, 0), (29202, 17), (29455, 42), (-1, 55)] {
        let mut driver = NetworkOracleDriver {
            vtable: vtable.as_ptr(), success_port, result, count: 0, ports: [0; 256],
        };
        let original = scan(&mut driver);
        let mut replacement_driver = NetworkOracleDriver {
            vtable: vtable.as_ptr(), success_port, result, count: 0, ports: [0; 256],
        };
        let rust = network_port_scan_bridge((&mut replacement_driver as *mut NetworkOracleDriver).cast());
        if original != rust || driver.count != replacement_driver.count
            || driver.ports[..driver.count] != replacement_driver.ports[..replacement_driver.count] {
            return Err(format!("network port scanner differs for {success_port}"));
        }
    }
    let compare: unsafe extern "thiscall" fn(*mut u8, *const u8, *const u8) -> i32 =
        std::mem::transmute(base + 0x12df30);
    for family in [2u16, 10] {
        for port in [0u16, 29199, 29202, u16::MAX] {
            for address in [[192, 0, 2, 1], [1, 2, 3, 4]] {
                let left = Ipv4Endpoint { family: 2, port: 29199, address: [192, 0, 2, 1] };
                let right = Ipv4Endpoint { family, port, address };
                let encode = |endpoint: Ipv4Endpoint, padding: u8| {
                    let mut raw = [padding; 16];
                    raw[..2].copy_from_slice(&endpoint.family.to_le_bytes());
                    raw[2..4].copy_from_slice(&endpoint.port.to_be_bytes());
                    raw[4..8].copy_from_slice(&endpoint.address);
                    raw
                };
                let a = encode(left, 0);
                let b = encode(right, 0xff);
                if compare(ptr::null_mut(), a.as_ptr(), b.as_ptr()) != compare_ipv4_addresses(left, right) {
                    return Err(format!("network address comparison differs: {left:?} {right:?}"));
                }
            }
        }
    }
    log("network channel DLL comparison passed: 12000 synthetic states; no hook installed");
    Ok(())
}

unsafe fn install_network_port_scan(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let base = engine as usize;
    let slot = (base + 0x15bd10) as *mut usize;
    if ptr::read_volatile(slot) != base + 0x12da20 {
        return Err("Winsock port scanner vtable slot does not match baseline".into());
    }
    let mut old = 0;
    if VirtualProtect(slot.cast(), std::mem::size_of::<usize>(), 0x04, &mut old) == 0 {
        return Err(format!("VirtualProtect failed: {}", GetLastError()));
    }
    ptr::write_volatile(slot, network_port_scan_bridge as *const () as usize);
    let mut ignored = 0;
    if VirtualProtect(slot.cast(), std::mem::size_of::<usize>(), old, &mut ignored) == 0 {
        log(&format!("fatal: could not restore network vtable page protection: {}", GetLastError()));
        std::process::exit(1);
    }
    log("network port scanner vtable replacement installed: slot RVA=0x15bd10");
    Ok(())
}

unsafe fn test_network_helper_installation(engine: Handle, enabled: bool) -> Result<(), String> {
    let base = engine as usize;
    for (site, original, replacement) in [
        (0x3af5, 0x3e50, network_no_pending_bridge as *const ()),
        (0x3f08, 0x3e70, network_pending_bridge as *const ()),
        (0x1a83e, 0x3e70, network_pending_bridge as *const ()),
        (0x556b6, 0x3ec0, network_queued_bridge as *const ()),
        (0x12da2b, 0x41e0, network_client_port_base_bridge as *const ()),
    ] {
        let p = (base + site) as *const u8;
        if *p != 0xe8 { return Err(format!("network call {site:#x} is not CALL")); }
        let displacement = ptr::read_unaligned(p.add(1).cast::<u32>());
        let actual = ((p as u32).wrapping_add(5)).wrapping_add(displacement);
        let expected = if enabled { replacement as u32 } else { (base + original) as u32 };
        if actual != expected {
            return Err(format!("network call {site:#x} target {actual:#x}, expected {expected:#x}"));
        }
    }
    // Execute the DLL wrapper containing the patched call in both modes.
    let wrapper: unsafe extern "thiscall" fn(*mut u8, *mut u8) -> u32 =
        std::mem::transmute(base + 0x3af0);
    let mut socket = vec![0u32; (0x18178 + 3) / 4];
    for (size, expected) in [(0, 1), (1, 0), (u32::MAX, 0)] {
        socket[0x18174 / 4] = size;
        if wrapper(ptr::null_mut(), socket.as_mut_ptr().cast()) != expected {
            return Err(format!("network wrapper returned wrong result for size {size}"));
        }
    }
    // Exercise the port-base call through the real scanner and mock vtable.
    let scan: unsafe extern "thiscall" fn(*mut NetworkOracleDriver) -> i32 =
        std::mem::transmute(base + 0x12da20);
    let vtable = [0usize, 0, 0, network_oracle_open as *const () as usize];
    let mut driver = NetworkOracleDriver {
        vtable: vtable.as_ptr(), success_port: 29202, result: 42, count: 0, ports: [0; 256],
    };
    if scan(&mut driver) != 42 || driver.count != 3 || driver.ports[..3] != [29200, 29201, 29202] {
        return Err("installed network port-base call failed".into());
    }
    let scan_enabled = replacement_enabled("SHINE_REPLACE_NETWORK_PORT_SCAN");
    let slot = ptr::read_volatile((base + 0x15bd10) as *const usize);
    let expected = if scan_enabled { network_port_scan_bridge as *const () as usize } else { base + 0x12da20 };
    if slot != expected { return Err(format!("network scanner vtable target {slot:#x}, expected {expected:#x}")); }
    let installed: unsafe extern "thiscall" fn(*mut NetworkOracleDriver) -> i32 = std::mem::transmute(slot);
    driver.count = 0;
    if installed(&mut driver) != 42 || driver.count != 3 || driver.ports[..3] != [29200, 29201, 29202] {
        return Err("installed network scanner vtable call failed".into());
    }
    log("network helper installed-call test passed");
    Ok(())
}

static SIZE_BUFFER_ENGINE: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static SIZE_BUFFER_TEST_SIZE: AtomicI32 = AtomicI32::new(0);
static SIZE_BUFFER_TEST_LABEL: AtomicI32 = AtomicI32::new(0);
static SIZE_BUFFER_TEST_FAIL: AtomicI32 = AtomicI32::new(0);
static POINTER_ARRAY_ENGINE: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static POINTER_ARRAY_TEST_SIZE: AtomicI32 = AtomicI32::new(0);
static POINTER_ARRAY_TEST_LABEL: AtomicI32 = AtomicI32::new(0);
static CONFIG_LOOKUP_ENGINE: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static CONFIG_SECTION_ENGINE: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static CONFIG_KEY_ENGINE: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static CONFIG_ENUM_ENGINE: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static CONFIG_SECTION_ENUM_ENGINE: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());

type ConfigSectionCallback = unsafe extern "C" fn(*mut c_void, *const c_char) -> i32;

unsafe extern "thiscall" fn config_enumerate_sections(
    config: *mut u8, section: *const c_char, callback: ConfigSectionCallback, context: *mut c_void,
) -> u32 {
    let base = CONFIG_SECTION_ENUM_ENGINE.load(Ordering::Acquire) as usize;
    let find: unsafe extern "thiscall" fn(*mut u8, *const c_char) -> *mut u8 =
        if CONFIG_SECTION_ENGINE.load(Ordering::Acquire).is_null() {
            std::mem::transmute(base + 0x14ec20)
        } else { config_find_section };
    let array = find(config, section);
    if array.is_null() { return 0; }
    let count = ptr::read_volatile(array.add(4).cast::<i32>());
    for i in 0..count {
        if ptr::read_volatile(array.add(4).cast::<i32>()) <= i {
            let resize: unsafe extern "thiscall" fn(*mut u8, i32) =
                std::mem::transmute(base + 0x1508c0);
            resize(array, i + 1);
        }
        let entries = ptr::read_volatile(array.add(0x10).cast::<*mut *mut u8>());
        let item = *entries.add(i as usize);
        if *item == 1 && callback(context, *item.add(8).cast()) != 0 { break; }
    }
    1
}

unsafe extern "C" fn config_section_test_callback(context: *mut c_void, name: *const c_char) -> i32 {
    let state = &mut *context.cast::<ConfigEnumTest>();
    state.records[state.count] = (name as usize, 0, 0);
    state.count += 1;
    (state.count == state.stop) as i32
}

unsafe fn compare_config_enumerate_sections(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let entry = (engine as usize + 0x14ea20) as *const u8;
    if std::slice::from_raw_parts(entry, 6) != [0x8b,0x44,0x24,0x04,0x57,0x50] {
        return Err("config section enumeration entry differs".into());
    }
    let original: unsafe extern "thiscall" fn(*mut u8, *const c_char, ConfigSectionCallback, *mut c_void) -> u32 =
        std::mem::transmute(entry);
    let old = CONFIG_SECTION_ENUM_ENGINE.swap(engine, Ordering::AcqRel);
    let a = [1usize, 0, b"one\0".as_ptr() as usize, 0, 0];
    let b = [1usize, 0, b"one\0".as_ptr() as usize, 0, 0];
    let other = [2usize, 0, 0, 0, 0];
    let records = [a.as_ptr() as usize, other.as_ptr() as usize, b.as_ptr() as usize];
    let mut config = [0usize, 0, 3, 3, 0, records.as_ptr() as usize];
    let mut matches = true;
    for count in [-1, 0, 1, 2, 3] {
        config[2] = count as usize;
        for section in [ptr::null(), b"missing\0".as_ptr().cast()] {
            for stop in [0, 1, 2] {
                let mut expected = ConfigEnumTest { count: 0, stop, records: [(0, 0, 0); 4] };
                let mut actual = ConfigEnumTest { count: 0, stop, records: [(0, 0, 0); 4] };
                let receiver = config.as_mut_ptr().cast();
                let er = original(receiver, section, config_section_test_callback, (&mut expected as *mut ConfigEnumTest).cast());
                let ar = config_enumerate_sections(receiver, section, config_section_test_callback, (&mut actual as *mut ConfigEnumTest).cast());
                if er != ar || expected.count != actual.count || expected.records != actual.records { matches = false; }
            }
        }
    }
    CONFIG_SECTION_ENUM_ENGINE.store(old, Ordering::Release);
    if !matches { return Err("config section enumeration DLL comparison differs".into()); }
    log("config section enumeration comparison passed: ordered duplicates, count and early stop");
    Ok(())
}

type ConfigEnumCallback = unsafe extern "C" fn(*mut c_void, *const c_char, u32, *const c_char) -> i32;

unsafe extern "thiscall" fn config_enumerate_keys(
    config: *mut u8, section: *const c_char, callback: ConfigEnumCallback, context: *mut c_void,
) -> u32 {
    let base = CONFIG_ENUM_ENGINE.load(Ordering::Acquire) as usize;
    let find: unsafe extern "thiscall" fn(*mut u8, *const c_char) -> *mut u8 =
        if CONFIG_SECTION_ENGINE.load(Ordering::Acquire).is_null() {
            std::mem::transmute(base + 0x14ec20)
        } else { config_find_section };
    let array = find(config, section);
    if array.is_null() { return 0; }
    let count = ptr::read_volatile(array.add(4).cast::<i32>());
    for i in 0..count {
        if ptr::read_volatile(array.add(4).cast::<i32>()) <= i {
            let resize: unsafe extern "thiscall" fn(*mut u8, i32) =
                std::mem::transmute(base + 0x1508c0);
            resize(array, i + 1);
        }
        let entries = ptr::read_volatile(array.add(0x10).cast::<*mut *mut u8>());
        let item = *entries.add(i as usize);
        if *item == 2 && callback(context, *item.add(8).cast(), *item.add(12).cast(),
                                  *item.add(16).cast()) != 0 { break; }
    }
    1
}

#[repr(C)]
struct ConfigEnumTest {
    count: usize,
    stop: usize,
    records: [(usize, u32, usize); 4],
}

unsafe extern "C" fn config_enum_test_callback(
    context: *mut c_void, key: *const c_char, length: u32, value: *const c_char,
) -> i32 {
    let state = &mut *context.cast::<ConfigEnumTest>();
    state.records[state.count] = (key as usize, length, value as usize);
    state.count += 1;
    (state.count == state.stop) as i32
}

unsafe fn compare_config_enumerate_keys(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let entry = (engine as usize + 0x14ea90) as *const u8;
    if std::slice::from_raw_parts(entry, 6) != [0x8b,0x44,0x24,0x04,0x57,0x50] {
        return Err("config enumeration entry differs".into());
    }
    let original: unsafe extern "thiscall" fn(
        *mut u8, *const c_char, ConfigEnumCallback, *mut c_void,
    ) -> u32 = std::mem::transmute(entry);
    let old_base = CONFIG_ENUM_ENGINE.swap(engine, Ordering::AcqRel);
    let a = [2usize, 0, b"one\0".as_ptr() as usize, 2, b"aa\0".as_ptr() as usize];
    let b = [2usize, 0, b"one\0".as_ptr() as usize, 0, 0];
    let comment = [3usize, 0, 0, 0, 0];
    let records = [a.as_ptr() as usize, comment.as_ptr() as usize, b.as_ptr() as usize];
    let mut list = [0usize, 3, 3, 0, records.as_ptr() as usize];
    let section = [1usize, 0, b"Section\0".as_ptr() as usize, list.as_mut_ptr() as usize, 0];
    let sections = [section.as_ptr() as usize];
    let mut config = [0usize, 0, 1, 1, 0, sections.as_ptr() as usize];
    let mut matches = true;
    for count in [-1, 0, 1, 2, 3] {
        list[1] = count as usize;
        std::hint::black_box(&list);
        for section_name in [&b"section\0"[..], &b"missing\0"[..]] {
            for stop in [0, 1, 2] {
                let mut expected = ConfigEnumTest { count: 0, stop, records: [(0, 0, 0); 4] };
                let mut actual = ConfigEnumTest { count: 0, stop, records: [(0, 0, 0); 4] };
                let section_name = section_name.as_ptr().cast();
                let receiver = config.as_mut_ptr().cast();
                let er = original(receiver, section_name, config_enum_test_callback, (&mut expected as *mut ConfigEnumTest).cast());
                let ar = config_enumerate_keys(receiver, section_name, config_enum_test_callback, (&mut actual as *mut ConfigEnumTest).cast());
                if er != ar || expected.count != actual.count || expected.records != actual.records {
                    matches = false;
                }
            }
        }
    }
    CONFIG_ENUM_ENGINE.store(old_base, Ordering::Release);
    if !matches { return Err("config enumeration DLL comparison differs".into()); }
    log("config enumeration comparison passed: ordered duplicates, early stop and missing section");
    Ok(())
}

unsafe extern "thiscall" fn config_find_key(
    config: *mut u8, section: *const c_char, key: *const c_char,
    value_out: *mut *const c_char, length_out: *mut u32,
) -> u32 {
    let base = CONFIG_KEY_ENGINE.load(Ordering::Acquire) as usize;
    let find_section: unsafe extern "thiscall" fn(*mut u8, *const c_char) -> *mut u8 =
        if CONFIG_SECTION_ENGINE.load(Ordering::Acquire).is_null() {
            std::mem::transmute(base + 0x14ec20)
        } else {
            config_find_section
        };
    let array = find_section(config, section);
    *value_out = ptr::null();
    *length_out = 0;
    if array.is_null() { return 0; }
    let count = ptr::read_volatile(array.add(4).cast::<i32>());
    for i in 0..count {
        if ptr::read_volatile(array.add(4).cast::<i32>()) <= i {
            let resize: unsafe extern "thiscall" fn(*mut u8, i32) =
                std::mem::transmute(base + 0x1508c0);
            resize(array, i + 1);
        }
        let entries = ptr::read_volatile(array.add(0x10).cast::<*mut *mut u8>());
        let item = *entries.add(i as usize);
        if *item == 2 && _stricmp(key, *item.add(8).cast::<*const c_char>()) == 0 {
            *value_out = *item.add(0x10).cast::<*const c_char>();
            *length_out = *item.add(0x0c).cast::<u32>();
            return 1;
        }
    }
    0
}

unsafe fn compare_config_find_key(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let entry = (engine as usize + 0x14ec90) as *const u8;
    if std::slice::from_raw_parts(entry, 9) !=
        [0x8b,0x44,0x24,0x04,0x53,0x55,0x56,0x57,0x50] {
        return Err("config key lookup entry differs".into());
    }
    let original: unsafe extern "thiscall" fn(
        *mut u8, *const c_char, *const c_char, *mut *const c_char, *mut u32,
    ) -> u32 = std::mem::transmute(entry);
    let old_base = CONFIG_KEY_ENGINE.swap(engine, Ordering::AcqRel);
    let first = [2usize, 0, b"Name\0".as_ptr() as usize, 5, b"Value\0".as_ptr() as usize];
    let second = [2usize, 0, b"NAME\0".as_ptr() as usize, 0, 0];
    let comment = [3usize, 0, 0, 0, 0];
    let records = [comment.as_ptr() as usize, first.as_ptr() as usize, second.as_ptr() as usize];
    let mut list = [0usize, 3, 3, 0, records.as_ptr() as usize];
    let section = [1usize, 0, b"Section\0".as_ptr() as usize, list.as_mut_ptr() as usize, 0];
    let sections = [section.as_ptr() as usize];
    let mut config = [0usize, 0, 1, 1, 0, sections.as_ptr() as usize];
    let mut matches = true;
    for count in [-1, 0, 1, 2, 3] {
        list[1] = count as usize;
        std::hint::black_box(&list);
        for (section_name, key) in [
            (&b"section\0"[..], &b"name\0"[..]),
            (&b"section\0"[..], &b"missing\0"[..]),
            (&b"missing\0"[..], &b"name\0"[..]),
        ] {
            let mut expected = 0x1234usize as *const c_char;
            let mut actual = expected;
            let mut expected_len = 0x12345678;
            let mut actual_len = expected_len;
            let receiver = config.as_mut_ptr().cast();
            let section_name = section_name.as_ptr().cast();
            let key = key.as_ptr().cast();
            let er = original(receiver, section_name, key, &mut expected, &mut expected_len);
            let ar = config_find_key(receiver, section_name, key, &mut actual, &mut actual_len);
            if er != ar || expected != actual || expected_len != actual_len { matches = false; }
        }
    }
    CONFIG_KEY_ENGINE.store(old_base, Ordering::Release);
    if !matches { return Err("config key lookup DLL comparison differs".into()); }
    log("config key lookup comparison passed: case, duplicates, types and outputs");
    Ok(())
}

unsafe extern "thiscall" fn config_find_section(
    config: *mut u8, name: *const c_char,
) -> *mut u8 {
    let array = config.add(4);
    if name.is_null() { return array; }
    let initial_count = ptr::read_volatile(config.add(8).cast::<i32>());
    for i in 0..initial_count {
        if ptr::read_volatile(config.add(8).cast::<i32>()) <= i {
            let base = CONFIG_SECTION_ENGINE.load(Ordering::Acquire) as usize;
            let resize: unsafe extern "thiscall" fn(*mut u8, i32) =
                std::mem::transmute(base + 0x1508c0);
            resize(array, i + 1);
        }
        let entries = ptr::read_volatile(config.add(0x14).cast::<*mut *mut u8>());
        let item = *entries.add(i as usize);
        if *item == 1 && _stricmp(name, *item.add(8).cast::<*const c_char>()) == 0 {
            return *item.add(0x0c).cast::<*mut u8>();
        }
    }
    ptr::null_mut()
}

unsafe fn compare_config_find_section(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let entry = (engine as usize + 0x14ec20) as *const u8;
    if std::slice::from_raw_parts(entry, 12) !=
        [0x8b,0x44,0x24,0x04,0x53,0x55,0x56,0x85,0xc0,0x57,0x75,0x0a] {
        return Err("config section lookup entry differs".into());
    }
    let original: unsafe extern "thiscall" fn(*mut u8, *const c_char) -> *mut u8 =
        std::mem::transmute(entry);
    let old_base = CONFIG_SECTION_ENGINE.swap(engine, Ordering::AcqRel);
    let first = [1usize, 0, b"Section\0".as_ptr() as usize, 0x12345678, 0];
    let comment = [3usize, 0, 0, 0, 0];
    let second = [1usize, 0, b"SECTION\0".as_ptr() as usize, 0x23456789, 0];
    let records = [comment.as_ptr() as usize, first.as_ptr() as usize, second.as_ptr() as usize];
    let mut config = [0usize, 0, 3, 3, 0, records.as_ptr() as usize];
    let mut matches = true;
    for count in [-1, 0, 1, 2, 3] {
        config[2] = count as usize;
        for name in [ptr::null(), b"section\0".as_ptr().cast(), b"missing\0".as_ptr().cast()] {
            let receiver = config.as_mut_ptr().cast();
            if original(receiver, name) != config_find_section(receiver, name) {
                matches = false;
            }
        }
    }
    CONFIG_SECTION_ENGINE.store(old_base, Ordering::Release);
    if !matches { return Err("config section lookup DLL comparison differs".into()); }
    log("config section lookup comparison passed: null, counts, case, duplicates and record types");
    Ok(())
}

unsafe extern "thiscall" fn config_get_string(
    config: *mut c_void, section: *const c_char, key: *const c_char, default: *const c_char,
) -> *const c_char {
    let base = CONFIG_LOOKUP_ENGINE.load(Ordering::Acquire) as usize;
    let find: unsafe extern "thiscall" fn(
        *mut c_void, *const c_char, *const c_char, *mut *const c_char, *mut u32,
    ) -> u32 = if CONFIG_KEY_ENGINE.load(Ordering::Acquire).is_null() {
        std::mem::transmute(base + 0x14ec90)
    } else {
        std::mem::transmute(config_find_key as *const ())
    };
    let mut value = ptr::null();
    let mut length = 0;
    find(config, section, key, &mut value, &mut length);
    if value.is_null() { default } else { value }
}

static CONFIG_INTEGER_ENGINE: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static CONFIG_FLOAT_ENGINE: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static CVAR_STRING_ENGINE: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static COMMAND_LOOKUP_ENGINE: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static CVAR_FIND_ENGINE: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());

unsafe extern "C" fn cvar_find(name: *const c_char) -> *const u8 {
    let base = CVAR_FIND_ENGINE.load(Ordering::Acquire) as usize;
    let sentinel = (base + 0x3a98d0) as *const u8;
    let mut link = *((base + 0x3a98d4) as *const *const u8);
    while link != sentinel {
        let variable = link.sub(0x18);
        let next = *link.add(4).cast::<*const u8>();
        let stored_name = *variable.cast::<*const c_char>();
        if _stricmp(name, stored_name) == 0 { return variable; }
        link = next;
    }
    ptr::null()
}

unsafe fn compare_cvar_find(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let base = engine as usize;
    let entry = (base + 0x1251c0) as *const u8;
    if std::slice::from_raw_parts(entry, 4) != [0x53,0x55,0x56,0x8b] {
        return Err("cvar find entry differs".into());
    }
    let original: unsafe extern "C" fn(*const c_char) -> *const u8 = std::mem::transmute(entry);
    let old_base = CVAR_FIND_ENGINE.swap(engine, Ordering::AcqRel);
    let head = (base + 0x3a98d4) as *mut usize;
    let sentinel = base + 0x3a98d0;
    let old_head = *head;
    let mut second = [0usize; 8];
    second[0] = b"Second\0".as_ptr() as usize;
    second[7] = sentinel;
    let mut first = [0usize; 8];
    first[0] = b"First\0".as_ptr() as usize;
    first[7] = second.as_ptr().add(6) as usize;
    let mut matches = true;
    for head_value in [sentinel, first.as_ptr().add(6) as usize] {
        *head = head_value;
        for name in [&b"first\0"[..], &b"SECOND\0"[..], &b"missing\0"[..], &b"\0"[..]] {
            let name = name.as_ptr().cast();
            if original(name) != cvar_find(name) { matches = false; }
        }
    }
    *head = old_head;
    CVAR_FIND_ENGINE.store(old_base, Ordering::Release);
    if !matches { return Err("cvar find DLL comparison differs".into()); }
    log("cvar find comparison passed: empty list, order, case and missing");
    Ok(())
}

unsafe extern "thiscall" fn command_name_exists(_receiver: *mut c_void, name: *const c_char) -> u32 {
    let base = COMMAND_LOOKUP_ENGINE.load(Ordering::Acquire) as usize;
    let mut node = *((base + 0x348f08) as *const *const usize);
    while !node.is_null() {
        let candidate = *node.add(1) as *const c_char;
        if CStr::from_ptr(name).to_bytes() == CStr::from_ptr(candidate).to_bytes() { return 1; }
        node = *node as *const usize;
    }
    0
}

unsafe fn compare_command_name_exists(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let base = engine as usize;
    let entry = (base + 0x1244e0) as *const u8;
    if std::slice::from_raw_parts(entry, 3) != [0x53,0x56,0x8b] {
        return Err("command lookup bytes differ".into());
    }
    let original: unsafe extern "thiscall" fn(*mut c_void, *const c_char) -> u32 =
        std::mem::transmute(entry);
    let old_base = COMMAND_LOOKUP_ENGINE.swap(engine, Ordering::AcqRel);
    let head = (base + 0x348f08) as *mut usize;
    let old_head = *head;
    let second = [0usize, b"second\0".as_ptr() as usize, 0];
    let first = [second.as_ptr() as usize, b"First\0".as_ptr() as usize, 0];
    let mut matches = true;
    for head_value in [0, first.as_ptr() as usize] {
        *head = head_value;
        for name in [&b"First\0"[..], &b"first\0"[..], &b"second\0"[..], &b"\0"[..]] {
            let name = name.as_ptr().cast();
            if original(ptr::null_mut(), name) != command_name_exists(ptr::null_mut(), name) {
                matches = false;
            }
        }
    }
    *head = old_head;
    COMMAND_LOOKUP_ENGINE.store(old_base, Ordering::Release);
    if !matches { return Err("command lookup DLL comparison differs".into()); }
    log("command lookup comparison passed: empty list, order and case sensitivity");
    Ok(())
}

unsafe extern "C" fn cvar_get_string(name: *const c_char) -> *const c_char {
    let base = CVAR_STRING_ENGINE.load(Ordering::Acquire) as usize;
    let find: unsafe extern "C" fn(*const c_char) -> *const u8 =
        if CVAR_FIND_ENGINE.load(Ordering::Acquire).is_null() {
            std::mem::transmute(base + 0x1251c0)
        } else { cvar_find };
    let variable = find(name);
    if variable.is_null() {
        *((base + 0x191d28) as *const *const c_char)
    } else {
        *variable.add(0x14).cast::<*const c_char>()
    }
}

unsafe fn compare_cvar_get_string(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let base = engine as usize;
    let entry = (base + 0x125330) as *const u8;
    if std::slice::from_raw_parts(entry, 5) != [0x8b,0x44,0x24,0x04,0x50] {
        return Err("cvar string getter bytes differ".into());
    }
    let original: unsafe extern "C" fn(*const c_char) -> *const c_char = std::mem::transmute(entry);
    let old_base = CVAR_STRING_ENGINE.swap(engine, Ordering::AcqRel);
    let head = (base + 0x3a98d4) as *mut usize;
    let sentinel = base + 0x3a98d0;
    let old_head = *head;
    let mut variable = [0usize; 8];
    variable[0] = b"Example\0".as_ptr() as usize;
    variable[5] = b"value\0".as_ptr() as usize;
    variable[7] = sentinel;
    *head = variable.as_mut_ptr().add(6) as usize;
    let mut matches = true;
    for value in [b"value\0".as_ptr() as usize, 0] {
        variable[5] = value;
        std::hint::black_box(&variable);
        for name in [&b"example\0"[..], &b"missing\0"[..]] {
            if original(name.as_ptr().cast()) != cvar_get_string(name.as_ptr().cast()) {
                matches = false;
            }
        }
    }
    *head = old_head;
    CVAR_STRING_ENGINE.store(old_base, Ordering::Release);
    if !matches { return Err("cvar string getter DLL comparison differs".into()); }
    log("cvar string getter comparison passed: case, missing and null string");
    Ok(())
}

unsafe extern "thiscall" fn config_get_float(
    config: *mut c_void, section: *const c_char, key: *const c_char, default: f32,
) -> f32 {
    let base = CONFIG_FLOAT_ENGINE.load(Ordering::Acquire) as usize;
    let get_string: unsafe extern "thiscall" fn(
        *mut c_void, *const c_char, *const c_char, *const c_char,
    ) -> *const c_char = std::mem::transmute(base + 0x14f0b0);
    let value = get_string(config, section, key, ptr::null());
    if value.is_null() { return default; }
    let sscanf: unsafe extern "C" fn(*const c_char, *const c_char, ...) -> i32 =
        std::mem::transmute(*((base + 0x1561f0) as *const usize));
    let mut bits = key as usize as u32;
    sscanf(value, (base + 0x1707a8) as *const c_char, &mut bits as *mut u32);
    f32::from_bits(bits)
}

unsafe fn compare_config_get_float(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let entry = (engine as usize + 0x14f0e0) as *const u8;
    if std::slice::from_raw_parts(entry, 12) !=
        [0x8b,0x44,0x24,0x08,0x8b,0x54,0x24,0x04,0x6a,0x00,0x50,0x52] {
        return Err("config float getter bytes differ".into());
    }
    let original: unsafe extern "thiscall" fn(*mut c_void, *const c_char, *const c_char, f32) -> f32 =
        std::mem::transmute(entry);
    let old = CONFIG_FLOAT_ENGINE.swap(engine, Ordering::AcqRel);
    let mut record = [2usize, 0, b"number\0".as_ptr() as usize, 0, 0];
    let records = [record.as_mut_ptr() as usize];
    let mut list = [0usize, 1, 1, 0, records.as_ptr() as usize];
    let section_record = [1usize, 0, b"section\0".as_ptr() as usize, list.as_mut_ptr() as usize, 0];
    let sections = [section_record.as_ptr() as usize];
    let mut config = [0usize, 0, 1, 1, 0, sections.as_ptr() as usize];
    let mut matches = true;
    for data in [&b"1.25\0"[..], &b" -17.5 trailing\0"[..], &b"\0"[..],
                 &b"bad\0"[..], &b"1e9999\0"[..], &b"-0\0"[..]] {
        record[4] = data.as_ptr() as usize;
        std::hint::black_box(&record);
        for key in [&b"number\0"[..], &b"missing\0"[..]] {
            let receiver = config.as_mut_ptr().cast();
            let section = b"section\0".as_ptr().cast();
            let key = key.as_ptr().cast();
            if original(receiver, section, key, -123.5).to_bits()
                != config_get_float(receiver, section, key, -123.5).to_bits() {
                matches = false;
            }
        }
    }
    CONFIG_FLOAT_ENGINE.store(old, Ordering::Release);
    if !matches { return Err("config float getter DLL comparison differs".into()); }
    log("config float getter comparison passed: missing, signed, malformed and overflow values");
    Ok(())
}

unsafe extern "thiscall" fn config_get_integer(
    config: *mut c_void, section: *const c_char, key: *const c_char, default: i32,
) -> i32 {
    let base = CONFIG_INTEGER_ENGINE.load(Ordering::Acquire) as usize;
    let get_string: unsafe extern "thiscall" fn(
        *mut c_void, *const c_char, *const c_char, *const c_char,
    ) -> *const c_char = std::mem::transmute(base + 0x14f0b0);
    let value = get_string(config, section, key, ptr::null());
    if value.is_null() { return default; }
    let sscanf: unsafe extern "C" fn(*const c_char, *const c_char, ...) -> i32 =
        std::mem::transmute(*(base.wrapping_add(0x1561f0) as *const usize));
    let mut result = key as usize as i32;
    sscanf(value, (base + 0x177884) as *const c_char, &mut result as *mut i32);
    result
}

unsafe fn compare_config_get_integer(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let entry = (engine as usize + 0x14f120) as *const u8;
    if std::slice::from_raw_parts(entry, 12) !=
        [0x8b,0x44,0x24,0x08,0x8b,0x54,0x24,0x04,0x6a,0x00,0x50,0x52] {
        return Err("config integer getter bytes differ".into());
    }
    let original: unsafe extern "thiscall" fn(
        *mut c_void, *const c_char, *const c_char, i32,
    ) -> i32 = std::mem::transmute(entry);
    let old = CONFIG_INTEGER_ENGINE.swap(engine, Ordering::AcqRel);
    let mut record = [2usize, 0, b"number\0".as_ptr() as usize, 0, 0];
    let records = [record.as_mut_ptr() as usize];
    let mut list = [0usize, 1, 1, 0, records.as_ptr() as usize];
    let section_record = [1usize, 0, b"section\0".as_ptr() as usize, list.as_mut_ptr() as usize, 0];
    let sections = [section_record.as_ptr() as usize];
    let mut config = [0usize, 0, 1, 1, 0, sections.as_ptr() as usize];
    let mut matches = true;
    for data in [&b"42\0"[..], &b" -17 trailing\0"[..], &b"\0"[..],
                 &b"bad\0"[..], &b"9999999999999999999999\0"[..]] {
        record[4] = data.as_ptr() as usize;
        std::hint::black_box(&record);
        for key in [&b"number\0"[..], &b"missing\0"[..]] {
            let receiver = config.as_mut_ptr().cast();
            let section = b"section\0".as_ptr().cast();
            let key = key.as_ptr().cast();
            if original(receiver, section, key, -123) != config_get_integer(receiver, section, key, -123) {
                matches = false;
            }
        }
    }
    CONFIG_INTEGER_ENGINE.store(old, Ordering::Release);
    if !matches { return Err("config integer getter DLL comparison differs".into()); }
    log("config integer getter comparison passed: missing, signed, malformed and overflow values");
    Ok(())
}

unsafe fn compare_config_get_string(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let base = engine as usize;
    let entry = (base + 0x14f0b0) as *const u8;
    if std::slice::from_raw_parts(entry, 20) !=
        [0x8d,0x44,0x24,0x04,0x8d,0x54,0x24,0x08,0x50,0x8b,0x44,0x24,0x0c,0x52,0x8b,0x54,0x24,0x0c,0x50,0x52] {
        return Err("config string getter bytes differ".into());
    }
    let original: unsafe extern "thiscall" fn(
        *mut c_void, *const c_char, *const c_char, *const c_char,
    ) -> *const c_char = std::mem::transmute(entry);
    let old_base = CONFIG_LOOKUP_ENGINE.swap(engine, Ordering::AcqRel);
    let key = b"Name\0".as_ptr() as usize;
    let value = b"Value\0".as_ptr() as usize;
    let empty = b"\0".as_ptr() as usize;
    let mut record = [2usize, 0, key, 5, value];
    let entries = [record.as_mut_ptr() as usize];
    let mut list = [0usize, 1, 1, 0, entries.as_ptr() as usize];
    let section_record = [1usize, 0, b"Section\0".as_ptr() as usize, list.as_mut_ptr() as usize, 0];
    let sections = [section_record.as_ptr() as usize];
    let mut config = [0usize, 0, 1, 1, 0, sections.as_ptr() as usize];
    let config_ptr = config.as_mut_ptr().cast();
    let mut matches = true;
    for data in [value, empty, 0] {
        record[4] = data;
        std::hint::black_box(&record);
        for (section, query) in [
            (&b"section\0"[..], &b"name\0"[..]),
            (&b"missing\0"[..], &b"name\0"[..]),
            (&b"section\0"[..], &b"missing\0"[..]),
        ] {
            for fallback in [ptr::null(), b"fallback\0".as_ptr().cast()] {
                let section = section.as_ptr().cast();
                let query = query.as_ptr().cast();
                if original(config_ptr, section, query, fallback)
                    != config_get_string(config_ptr, section, query, fallback) {
                    matches = false;
                }
            }
        }
    }
    CONFIG_LOOKUP_ENGINE.store(old_base, Ordering::Release);
    if !matches { return Err("config string getter DLL comparison differs".into()); }
    log("config string getter comparison passed: case, missing, empty and null values");
    Ok(())
}

unsafe extern "thiscall" fn pointer_array_test_allocate(
    _allocator: *mut c_void, size: i32, label: *const c_char,
) -> *mut u8 {
    POINTER_ARRAY_TEST_SIZE.store(size, Ordering::Relaxed);
    POINTER_ARRAY_TEST_LABEL.store((CStr::from_ptr(label).to_bytes() == b"malloc") as i32, Ordering::Relaxed);
    if SIZE_BUFFER_TEST_FAIL.load(Ordering::Relaxed) != 0 { ptr::null_mut() }
    else { 0x12345678usize as *mut u8 }
}

unsafe extern "thiscall" fn pointer_array_construct(
    object: *mut u8, capacity: i32, quantum: i32,
) -> *mut u8 {
    let base = POINTER_ARRAY_ENGINE.load(Ordering::Acquire) as usize;
    ptr::write_unaligned(object.add(8).cast::<i32>(), capacity);
    ptr::write_unaligned(object.cast::<usize>(), base + 0x15cd44);
    let bytes = capacity.wrapping_mul(4);
    let data = if bytes == 0 { ptr::null_mut() } else {
        let allocator = ptr::read_volatile((base + 0x34d84c) as *const *mut c_void);
        let vtable = *(allocator as *const *const *const c_void);
        let allocate: unsafe extern "thiscall" fn(*mut c_void, i32, *const c_char) -> *mut u8 =
            std::mem::transmute(*vtable);
        allocate(allocator, bytes, (base + 0x1699ec) as *const c_char)
    };
    ptr::write_unaligned(object.add(0x10).cast::<*mut u8>(), data);
    ptr::write_unaligned(object.add(4).cast::<i32>(), 0);
    ptr::write_unaligned(object.add(0x0c).cast::<i32>(), quantum);
    object
}

unsafe fn compare_pointer_array_construct(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let base = engine as usize;
    let entry = (base + 0x1507a0) as *const u8;
    if std::slice::from_raw_parts(entry.add(0x32), 7) != [0xc1,0xe0,0x02,0x85,0xc0,0x74,0x10] {
        return Err("pointer array constructor entry differs".into());
    }
    let original: unsafe extern "thiscall" fn(*mut u8, i32, i32) -> *mut u8 = std::mem::transmute(entry);
    let global = (base + 0x34d84c) as *mut *mut c_void;
    let old_allocator = ptr::read_volatile(global);
    let old_base = POINTER_ARRAY_ENGINE.swap(engine, Ordering::AcqRel);
    let table = [pointer_array_test_allocate as *const ()];
    let mut fake = table.as_ptr();
    ptr::write_volatile(global, (&mut fake as *mut *const *const ()).cast());
    let mut matches = true;
    for capacity in [0, 1, 64, -1, i32::MIN, 0x40000000, i32::MAX] {
        for (offset, fail) in [(4usize, 0), (5, 0), (4, 1)] {
            SIZE_BUFFER_TEST_FAIL.store(fail, Ordering::Relaxed);
            let mut expected = [0xa5u8; 32];
            let mut actual = expected;
            POINTER_ARRAY_TEST_SIZE.store(0x123, Ordering::Relaxed);
            POINTER_ARRAY_TEST_LABEL.store(0, Ordering::Relaxed);
            let ep = expected.as_mut_ptr().add(offset);
            let ap = actual.as_mut_ptr().add(offset);
            let er = original(ep, capacity, -7);
            let size = POINTER_ARRAY_TEST_SIZE.load(Ordering::Relaxed);
            let label = POINTER_ARRAY_TEST_LABEL.load(Ordering::Relaxed);
            POINTER_ARRAY_TEST_SIZE.store(0x123, Ordering::Relaxed);
            POINTER_ARRAY_TEST_LABEL.store(0, Ordering::Relaxed);
            let ar = pointer_array_construct(ap, capacity, -7);
            if er != ep || ar != ap || expected != actual
                || size != POINTER_ARRAY_TEST_SIZE.load(Ordering::Relaxed)
                || label != POINTER_ARRAY_TEST_LABEL.load(Ordering::Relaxed) {
                matches = false;
            }
        }
    }
    ptr::write_volatile(global, old_allocator);
    POINTER_ARRAY_ENGINE.store(old_base, Ordering::Release);
    SIZE_BUFFER_TEST_FAIL.store(0, Ordering::Relaxed);
    if !matches { return Err("pointer array constructor DLL comparison differs".into()); }
    log("pointer array constructor comparison passed: wraparound, alignment and allocation failure");
    Ok(())
}

unsafe extern "thiscall" fn size_buffer_test_allocate(
    _allocator: *mut c_void, size: i32, label: *const c_char,
) -> *mut u8 {
    SIZE_BUFFER_TEST_SIZE.store(size, Ordering::Relaxed);
    SIZE_BUFFER_TEST_LABEL.store((CStr::from_ptr(label).to_bytes() == b"sizebuf") as i32, Ordering::Relaxed);
    if SIZE_BUFFER_TEST_FAIL.load(Ordering::Relaxed) != 0 {
        ptr::null_mut()
    } else {
        0x12345678usize as *mut u8
    }
}

// Original returns the allocator's result in EAX, despite its void prototype.
unsafe extern "C" fn size_buffer_initialize(buffer: *mut u8, size: i32) -> *mut u8 {
    let base = SIZE_BUFFER_ENGINE.load(Ordering::Acquire) as usize;
    let allocator = ptr::read_volatile((base + 0x34d84c) as *const *mut c_void);
    let vtable = *(allocator as *const *const *const c_void);
    let allocate: unsafe extern "thiscall" fn(*mut c_void, i32, *const c_char) -> *mut u8 =
        std::mem::transmute(*vtable);
    let capacity = size.max(0x100);
    let data = allocate(allocator, capacity, (base + 0x191c70) as *const c_char);
    ptr::write_unaligned(buffer.add(0x0c).cast::<i32>(), capacity);
    ptr::write_unaligned(buffer.add(0x08).cast::<*mut u8>(), data);
    ptr::write_unaligned(buffer.add(0x10).cast::<u32>(), 0);
    ptr::write_unaligned(buffer.add(0x18).cast::<u32>(), 0);
    data
}

unsafe fn compare_size_buffer_initialize(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let base = engine as usize;
    let entry = (base + 0x124c40) as *const u8;
    if std::slice::from_raw_parts(entry, 18) !=
        [0x56,0x8b,0x74,0x24,0x0c,0x81,0xfe,0,1,0,0,0x7d,0x2f,0xbe,0,1,0,0] {
        return Err("size buffer initializer bytes differ".into());
    }
    let original: unsafe extern "C" fn(*mut u8, i32) -> *mut u8 = std::mem::transmute(entry);
    let allocator_global = (base + 0x34d84c) as *mut *mut c_void;
    let old_allocator = ptr::read_volatile(allocator_global);
    let old_base = SIZE_BUFFER_ENGINE.swap(engine, Ordering::AcqRel);
    let table = [size_buffer_test_allocate as *const ()];
    let mut fake = table.as_ptr();
    ptr::write_volatile(allocator_global, (&mut fake as *mut *const *const ()).cast());
    let mut matches = true;
    for size in [i32::MIN, -1, 0, 255, 256, 257, 8192, 100000, i32::MAX] {
        for (offset, fail) in [(4usize, 0), (5, 0), (4, 1)] {
            SIZE_BUFFER_TEST_FAIL.store(fail, Ordering::Relaxed);
            let mut expected = [0xa5u8; 40];
            let mut actual = expected;
            SIZE_BUFFER_TEST_SIZE.store(-1, Ordering::Relaxed);
            SIZE_BUFFER_TEST_LABEL.store(0, Ordering::Relaxed);
            let result = original(expected.as_mut_ptr().add(offset), size);
            let original_size = SIZE_BUFFER_TEST_SIZE.load(Ordering::Relaxed);
            let original_label = SIZE_BUFFER_TEST_LABEL.load(Ordering::Relaxed);
            SIZE_BUFFER_TEST_SIZE.store(-1, Ordering::Relaxed);
            SIZE_BUFFER_TEST_LABEL.store(0, Ordering::Relaxed);
            let rust_result = size_buffer_initialize(actual.as_mut_ptr().add(offset), size);
            if result != rust_result || expected != actual || original_size != size.max(256)
                || SIZE_BUFFER_TEST_SIZE.load(Ordering::Relaxed) != original_size
                || original_label != 1 || SIZE_BUFFER_TEST_LABEL.load(Ordering::Relaxed) != 1 {
                matches = false;
            }
        }
    }
    ptr::write_volatile(allocator_global, old_allocator);
    SIZE_BUFFER_TEST_FAIL.store(0, Ordering::Relaxed);
    SIZE_BUFFER_ENGINE.store(old_base, Ordering::Release);
    if !matches { return Err("size buffer initializer DLL comparison differs".into()); }
    log("size buffer initializer comparison passed: sizes, allocator, canaries and alignment");
    Ok(())
}

unsafe extern "fastcall" fn initialize_record_5c_hook(object: *mut u8) -> u32 {
    shine_launcher::engine::record::initialize_record_5c(object);
    0
}

unsafe fn compare_record_5c(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let entry = (engine as usize + 0xf82f0) as *const u8;
    if std::slice::from_raw_parts(entry, 73) != [
        0xb0,0xff,0xc6,0x41,0x12,1,0x88,0x41,0x1c,0x88,0x41,0x1d,0x33,0xc0,0x89,0x41,
        0x20,0x89,0x41,0x24,0x89,0x41,0x28,0x88,0x41,0x13,0x89,0x41,0x34,0x89,0x41,
        0x30,0x89,0x41,0x2c,0x89,0x41,0x3c,0x66,0x89,0x41,0x40,0x66,0x89,0x41,0x42,
        0x89,0x41,0x44,0x66,0x89,0x41,0x48,0x66,0x89,0x41,0x4a,0x88,0x41,0x1f,0x89,
        0x41,0x4c,0x89,0x41,0x50,0x89,0x41,0x54,0x89,0x41,0x58,0xc3,
    ] { return Err("record 5c initializer bytes differ".into()); }
    let original: unsafe extern "fastcall" fn(*mut u8) -> u32 = std::mem::transmute(entry);
    for seed in [0u32, 0xa5a5a5a5, 0xffffffff, 0x12345678] {
        for offset in [4usize, 5] {
            let mut expected = [seed; 28];
            let mut actual = expected;
            let ep = expected.as_mut_ptr().cast::<u8>().add(offset);
            let ap = actual.as_mut_ptr().cast::<u8>().add(offset);
            if original(ep) != initialize_record_5c_hook(ap) || expected != actual {
                return Err(format!("record 5c initializer differs: {seed:#x} offset {offset}"));
            }
        }
    }
    log("record 5c comparison passed: four patterns, aligned and unaligned, canaries");
    Ok(())
}

unsafe extern "fastcall" fn initialize_vector_record(object: *mut u8) -> u32 {
    for (offset, value) in [
        (0x24,0x3f800000u32),(0x20,0x3f800000),(0x1c,0x3f800000),
        (0x0c,0),(0x08,0),(0x04,0),(0x18,0),(0x14,0),(0x10,0),
        (0x30,0),(0x2c,0),(0x28,0),(0x34,0),
        (0x40,0x3f000000),(0x3c,0x3f000000),(0x38,0x3f000000),
        (0x4c,0x3e4ccccd),(0x48,0x3e4ccccd),(0x44,0x3e4ccccd),
        (0x58,0),(0x54,0),(0x50,0),
        (0x64,0x3f000000),(0x60,0x3f000000),(0x5c,0x3f000000),
    ] {
        ptr::write_unaligned(object.add(offset).cast::<u32>(), value);
    }
    0
}

unsafe fn compare_vector_record(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let entry = (engine as usize + 0x1bd50) as *const u8;
    if std::slice::from_raw_parts(entry, 100) != [
        0xba,0,0,0x80,0x3f,0x33,0xc0,0x89,0x51,0x24,0x89,0x51,0x20,0x89,0x51,0x1c,
        0xba,0,0,0,0x3f,0x89,0x41,0x0c,0x89,0x41,0x08,0x89,0x41,0x04,0x89,0x41,
        0x18,0x89,0x41,0x14,0x89,0x41,0x10,0x89,0x41,0x30,0x89,0x41,0x2c,0x89,0x41,
        0x28,0x89,0x41,0x34,0x89,0x51,0x40,0x89,0x51,0x3c,0x89,0x51,0x38,0xc7,0x41,
        0x4c,0xcd,0xcc,0x4c,0x3e,0xc7,0x41,0x48,0xcd,0xcc,0x4c,0x3e,0xc7,0x41,0x44,
        0xcd,0xcc,0x4c,0x3e,0x89,0x41,0x58,0x89,0x41,0x54,0x89,0x41,0x50,0x89,0x51,
        0x64,0x89,0x51,0x60,0x89,0x51,0x5c,0xc3,
    ] { return Err("vector record initializer bytes differ".into()); }
    let original: unsafe extern "fastcall" fn(*mut u8) -> u32 = std::mem::transmute(entry);
    for seed in [0u32, 0xa5a5a5a5, 0xffffffff, 0x12345678] {
        let mut expected = [seed; 30];
        let mut actual = expected;
        if original(expected.as_mut_ptr().add(1).cast()) !=
            initialize_vector_record(actual.as_mut_ptr().add(1).cast()) || expected != actual {
            return Err(format!("vector record initializer differs for pattern {seed:#x}"));
        }
    }
    let mut expected = [0xa5a5a5a5u32; 30];
    let mut actual = expected;
    if original(expected.as_mut_ptr().cast::<u8>().add(1)) != initialize_vector_record(actual.as_mut_ptr().cast::<u8>().add(1)) || expected != actual {
        return Err("vector record initializer differs on unaligned object".into());
    }
    log("vector record initializer comparison passed: four patterns and canaries");
    Ok(())
}

// EAX retains the cursor on a NUL exit; the original's AL membership scan
// clears its low byte on a non-member exit. Some callers may observe it.
unsafe extern "C" fn script_skip_chars(cursor: *mut *const u8, skip: *const u8) -> usize {
    loop {
        let current = ptr::read_unaligned(cursor);
        let byte = *current;
        if byte == 0 { return current as usize; }
        if (byte as i8) >= 0x20 {
            let mut item = skip;
            while *item != 0 && *item != byte { item = item.add(1); }
            if *item == 0 { return (current as usize) & !0xff; }
        }
        ptr::write_unaligned(cursor, current.add(1));
    }
}

unsafe fn compare_script_skip_chars(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let entry = (engine as usize + 0x14f430) as *const u8;
    if std::slice::from_raw_parts(entry, 64) != [
        0x56,0x8b,0x74,0x24,0x08,0x57,0x8b,0x06,0x8a,0x10,0x84,0xd2,0x74,0x2f,0x8b,0x7c,
        0x24,0x10,0x80,0xfa,0x20,0x7c,0x19,0x8a,0x07,0x8b,0xcf,0x84,0xc0,0x74,0x0c,0x3a,
        0xd0,0x74,0x08,0x8a,0x41,0x01,0x41,0x84,0xc0,0x75,0xf4,0x80,0x39,0x00,0x74,0x0d,
        0x8b,0x0e,0x41,0x8b,0xc1,0x89,0x0e,0x8a,0x10,0x84,0xd2,0x75,0xd5,0x5f,0x5e,0xc3,
    ] { return Err("script skip entry bytes differ".into()); }
    let original: unsafe extern "C" fn(*mut *const u8, *const u8) -> usize = std::mem::transmute(entry);
    for byte in 0..=255u8 {
        for set in [&b"\0"[..], &b" ,;=\0"[..], &b"A\xff\0"[..]] {
            let text = [byte, b' ', b'A', 0];
            let (mut expected, mut actual) = (text.as_ptr(), text.as_ptr());
            let expected_result = original(&mut expected, set.as_ptr());
            let actual_result = script_skip_chars(&mut actual, set.as_ptr());
            if expected != actual || expected_result != actual_result {
                return Err(format!("script skip differs for byte {byte:#x} and set {set:?}"));
            }
        }
    }
    log("script skip comparison passed: all byte values and three skip sets");
    Ok(())
}

unsafe extern "C" fn input_measure_token(text: *const u8, length: *mut u32) -> *const u8 {
    shine_launcher::engine::input_tokens::measure(text, length)
}

unsafe extern "C" fn input_skip_to_token(text: *const u8, end: *mut u32, delimiter: i32) -> *const u8 {
    shine_launcher::engine::input_tokens::skip(text, end, delimiter)
}

unsafe fn compare_input_tokens(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let base = engine as usize;
    let measure = (base + 0x1477f0) as *const u8;
    let skip = (base + 0x147820) as *const u8;
    if std::slice::from_raw_parts(measure, 34) !=
        [0x8b,0x44,0x24,0x04,0x33,0xd2,0x8a,0x0c,0x02,0x80,0xf9,0x30,0x7c,0x0d,0x80,0xf9,0x39,0x7e,0x05,0x80,0xf9,0x40,0x7c,0x03,0x42,0xeb,0xeb,0x8b,0x4c,0x24,0x08,0x89,0x11,0xc3] ||
       std::slice::from_raw_parts(skip, 81) !=
        [0x8b,0x4c,0x24,0x08,0x8b,0x44,0x24,0x04,0xc7,0x01,0,0,0,0,0x8a,0x10,0x80,0xfa,0x20,0x75,0x09,0x8a,0x50,0x01,0x40,0x80,0xfa,0x20,0x74,0xf7,0x0f,0xbe,0x10,0x56,0x8b,0x74,0x24,0x10,0x3b,0xd6,0x5e,0x75,0x06,0xc7,0x01,1,0,0,0,0x80,0x38,0,0x75,0x07,0xc7,0x01,1,0,0,0,0xc3,0x8a,0x08,0x80,0xf9,0x30,0x7c,0x0a,0x80,0xf9,0x39,0x7e,0xf3,0x80,0xf9,0x40,0x7d,0xee,0x40,0xeb,0xec] {
        return Err("input token entry bytes differ".into());
    }
    let original_measure: unsafe extern "C" fn(*const u8, *mut u32) -> *const u8 = std::mem::transmute(measure);
    let original_skip: unsafe extern "C" fn(*const u8, *mut u32, i32) -> *const u8 = std::mem::transmute(skip);
    for byte in 0..=255u8 {
        for prefix in [0usize, 2] {
            let mut input = [b' '; 6];
            input[prefix] = byte;
            input[prefix + 1] = b'A';
            input[prefix + 2] = 0;
            let text = input.as_ptr();
            let (mut expected, mut actual) = (0xdeadbeefu32, 0xdeadbeefu32);
            if original_measure(text, &mut expected) != input_measure_token(text, &mut actual) || expected != actual {
                return Err(format!("input token measure differs for {byte:#x} prefix {prefix}"));
            }
            for delimiter in [0, b':' as i32, byte as i8 as i32, 255] {
                expected = 0xdeadbeef;
                actual = expected;
                if original_skip(text, &mut expected, delimiter) != input_skip_to_token(text, &mut actual, delimiter) || expected != actual {
                    return Err(format!("input token skip differs for {byte:#x} prefix {prefix} delimiter {delimiter}"));
                }
            }
        }
    }
    log("input token comparison passed: all byte values, prefixes, and delimiters");
    Ok(())
}

// SizeBufferClear returns its input pointer in EAX, despite being decompiled
// as void. Only the used count and shared bit offset are changed.
unsafe extern "C" fn size_buffer_clear(buffer: *mut u8) -> *mut u8 {
    ptr::write_unaligned(buffer.add(0x10).cast::<u32>(), 0);
    ptr::write_unaligned(buffer.add(0x18).cast::<u32>(), 0);
    buffer
}

// Original receives this in ECX and explicitly returns zero in EAX.
unsafe extern "fastcall" fn clear_object_fields_4_and_8(object: *mut u8) -> u32 {
    ptr::write_unaligned(object.add(8).cast::<u32>(), 0);
    ptr::write_unaligned(object.add(4).cast::<u32>(), 0);
    0
}

unsafe fn compare_startup_clear_helpers(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let base = engine as usize;
    let buffer_entry = (base + 0x124c90) as *const u8;
    let object_entry = (base + 0x5ccb0) as *const u8;
    if std::slice::from_raw_parts(buffer_entry, 13) !=
        [0x8b, 0x44, 0x24, 0x04, 0x33, 0xc9, 0x89, 0x48, 0x10, 0x89, 0x48, 0x18, 0xc3] ||
       std::slice::from_raw_parts(object_entry, 9) !=
        [0x33, 0xc0, 0x89, 0x41, 0x08, 0x89, 0x41, 0x04, 0xc3] {
        return Err("startup clear helper entry bytes differ".into());
    }
    let original_buffer: unsafe extern "C" fn(*mut u8) -> *mut u8 = std::mem::transmute(buffer_entry);
    let original_object: unsafe extern "fastcall" fn(*mut u8) -> u32 = std::mem::transmute(object_entry);
    for seed in [0u32, 0xa5a5a5a5, 0xffffffff, 0x12345678] {
        let mut expected = [seed; 12];
        let mut actual = expected;
        let expected_ptr = expected.as_mut_ptr().add(1).cast::<u8>();
        let actual_ptr = actual.as_mut_ptr().add(1).cast::<u8>();
        if original_buffer(expected_ptr) != expected_ptr ||
            size_buffer_clear(actual_ptr) != actual_ptr || expected != actual {
            return Err("size buffer clear comparison differs".into());
        }
        expected = [seed; 12];
        actual = expected;
        if original_object(expected.as_mut_ptr().add(1).cast()) !=
            clear_object_fields_4_and_8(actual.as_mut_ptr().add(1).cast()) || expected != actual {
            return Err("object clear comparison differs".into());
        }
    }
    log("startup clear helper comparison passed: 4 patterns and canaries");
    Ok(())
}

#[repr(C)]
#[derive(Default)]
struct SystemTime {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    milliseconds: u16,
}

#[repr(C)]
struct StartupInfoA {
    cb: u32,
    reserved: *mut c_char,
    desktop: *mut c_char,
    title: *mut c_char,
    x: u32,
    y: u32,
    x_size: u32,
    y_size: u32,
    x_count_chars: u32,
    y_count_chars: u32,
    fill_attribute: u32,
    flags: u32,
    show_window: u16,
    reserved2_size: u16,
    reserved2: *mut u8,
    std_input: Handle,
    std_output: Handle,
    std_error: Handle,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCommandLineA() -> *mut c_char;
    fn GetModuleHandleA(name: *const c_char) -> Handle;
    fn GetStartupInfoA(info: *mut StartupInfoA);
    fn GetLocalTime(time: *mut SystemTime);
    fn LoadLibraryA(name: *const c_char) -> Handle;
    fn GetProcAddress(module: Handle, name: *const c_char) -> *mut c_void;
    fn FreeLibrary(module: Handle) -> i32;
    fn GetModuleFileNameA(module: Handle, path: *mut u8, size: u32) -> u32;
    fn GetModuleFileNameW(module: Handle, path: *mut u16, size: u32) -> u32;
    fn GetLastError() -> u32;
    fn SetLastError(error: u32);
    fn GetCurrentProcess() -> Handle;
    fn ExitProcess(code: u32) -> !;
    fn ReadProcessMemory(process: Handle, address: *const c_void, buffer: *mut c_void, size: usize, read: *mut usize) -> i32;
    fn VirtualProtect(address: *mut c_void, size: usize, protection: u32, old: *mut u32) -> i32;
    fn VirtualAlloc(address: *mut c_void, size: usize, allocation: u32, protection: u32) -> *mut c_void;
    fn VirtualFree(address: *mut c_void, size: usize, free_type: u32) -> i32;
    fn FlushInstructionCache(process: Handle, address: *const c_void, size: usize) -> i32;
    fn DebugBreak();
}

#[link(name = "msvcrt")]
unsafe extern "C" {
    fn _stricmp(a: *const c_char, b: *const c_char) -> i32;
    fn _snprintf(dest: *mut c_char, size: usize, format: *const c_char, ...) -> i32;
}

#[link(name = "winmm")]
unsafe extern "system" {
    fn timeGetTime() -> u32;
}

#[link(name = "avifil32")]
unsafe extern "system" {
    fn AVIFileInit();
    fn AVIFileExit();
    fn AVIFileOpenA(file: *mut Handle, name: *const c_char, mode: u32, handler: Handle) -> i32;
    fn AVIFileRelease(file: Handle) -> u32;
    fn AVIFileGetStream(file: Handle, stream: *mut Handle, kind: u32, index: i32) -> i32;
    fn AVIStreamRelease(stream: Handle) -> u32;
    fn AVIStreamSampleToTime(stream: Handle, sample: i32) -> i32;
    fn AVIStreamLength(stream: Handle) -> i32;
    fn AVIStreamStart(stream: Handle) -> i32;
    fn AVIStreamGetFrameOpen(stream: Handle, format: *mut c_void) -> Handle;
    fn AVIStreamGetFrameClose(decoder: Handle) -> i32;
    fn AVIStreamTimeToSample(stream: Handle, time: i32) -> i32;
    fn AVIStreamGetFrame(decoder: Handle, sample: i32) -> *mut c_void;
}

// Candidate replacement, currently used only by the comparison harness.
// The original expects disjoint, NUL-terminated input and writable output;
// callers must ensure both 32-byte string fields fit.
unsafe extern "C" fn parse_renderer_selection(input: *const u8, output: *mut u8) {
    let mut n = 0;
    while *input.add(n) != 0 && *input.add(n) != b'.' {
        *output.add(4 + n) = *input.add(n);
        n += 1;
    }
    *output.add(4 + n) = 0;
    let mut suffix = if *input.add(n) == 0 {
        b"Auto\0".as_ptr()
    } else {
        input.add(n + 1)
    };
    let mut dst = output.add(36);
    loop {
        let byte = *suffix;
        *dst = byte;
        if byte == 0 { break; }
        suffix = suffix.add(1);
        dst = dst.add(1);
    }
    let name = output.add(4).cast();
    let kind = if _stricmp(name, b"RendOGL\0".as_ptr().cast()) == 0 {
        0u32
    } else if _stricmp(name, b"RendD3D8\0".as_ptr().cast()) == 0 {
        1u32
    } else {
        ptr::copy_nonoverlapping(b"RendOGL\0".as_ptr(), output.add(4), 8);
        0u32
    };
    ptr::write_unaligned(output.cast::<u32>(), kind);
}

unsafe fn compare_renderer_parser(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let entry = (engine as usize + 0x263f0) as *const u8;
    if std::slice::from_raw_parts(entry, 8) != [0x53, 0x55, 0x8b, 0x5c, 0x24, 0x10, 0x56, 0x8b] {
        return Err("parser entry bytes differ from expected baseline".into());
    }
    let original: unsafe extern "C" fn(*const u8, *mut u8) = std::mem::transmute(entry);
    let mut cases: Vec<Vec<u8>> = [
        "", "RendOGL", "rendogl.Default", "RendD3D8", "rEnDd3D8.foo",
        "unknown.bar", ".Default", "RendOGL.", "RendOGL.a.b",
    ].iter().map(|s| s.as_bytes().to_vec()).collect();
    for len in 0..=31 {
        cases.push(vec![b'X'; len]);
        let mut input = b"RendOGL.".to_vec();
        input.extend(vec![b'Y'; len]);
        cases.push(input);
    }
    let count = cases.len();
    for (index, mut input) in cases.into_iter().enumerate() {
        input.push(0);
        // Include untouched bytes and canaries on both sides of the record.
        let mut expected = [0xa5u8; 84];
        let mut actual = expected;
        original(input.as_ptr(), expected.as_mut_ptr().add(8));
        parse_renderer_selection(input.as_ptr(), actual.as_mut_ptr().add(8));
        if expected != actual {
            return Err(format!("parser case {} input {:?} differs: original={:02x?} rust={:02x?}",
                index, input, expected, actual));
        }
    }
    log(&format!("renderer parser comparison passed: {} ASCII, non-overlapping in-bounds cases; comparison alone installs no hook", count));
    Ok(())
}

// Candidate for FUN_100260f0. Not hooked: caller timing and purpose are not
// established, and the known direct call is outside a recognized function.
unsafe fn reset_three_globals(base: *mut u8) -> u32 {
    ptr::write_volatile(base.add(0x29cd58).cast::<u32>(), 0);
    ptr::write_volatile(base.add(0x29cd60).cast::<u32>(), 0);
    ptr::write_volatile(base.add(0x29cd5c).cast::<u32>(), 0);
    0
}

// Only run in the test-only process: it temporarily mutates engine globals.
unsafe fn compare_global_reset(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let base = engine.cast::<u8>();
    let entry = base.add(0x260f0);
    // Validate relocated absolute operands as well as opcodes and return.
    let mut expected = vec![0x33, 0xc0];
    for rva in [0x29cd58usize, 0x29cd60, 0x29cd5c] {
        expected.push(0xa3);
        expected.extend_from_slice(&((base as usize + rva) as u32).to_le_bytes());
    }
    expected.push(0xc3);
    if std::slice::from_raw_parts(entry, expected.len()) != expected {
        return Err("global reset instructions differ from expected baseline".into());
    }
    let original: unsafe extern "C" fn() -> u32 = std::mem::transmute(entry);
    let offsets = [0x29cd58usize, 0x29cd5c, 0x29cd60];
    let saved = offsets.map(|offset| ptr::read_volatile(base.add(offset).cast::<u32>()));
    let mut matches = true;
    for values in [[1, 2, 3], [u32::MAX, 0, 0x12345678]] {
        for (offset, value) in offsets.iter().zip(values) {
            ptr::write_volatile(base.add(*offset).cast::<u32>(), value);
        }
        let original_result = original();
        let original_values = offsets.map(|offset| ptr::read_volatile(base.add(offset).cast::<u32>()));
        for (offset, value) in offsets.iter().zip(values) {
            ptr::write_volatile(base.add(*offset).cast::<u32>(), value);
        }
        let rust_result = reset_three_globals(base);
        let rust_values = offsets.map(|offset| ptr::read_volatile(base.add(offset).cast::<u32>()));
        matches &= original_result == rust_result && original_values == rust_values;
    }
    for (offset, value) in offsets.iter().zip(saved) {
        ptr::write_volatile(base.add(*offset).cast::<u32>(), value);
    }
    if !matches { return Err("global reset results differ".into()); }
    log("global reset comparison passed: 2 initial states; test-only, no hook installed");
    Ok(())
}

// FUN_10125b90: ECX points to an object, no stack arguments. The original
// writes only AL on the true path, preserving bits 8..31 of the second field.
unsafe extern "fastcall" fn object_fields_nonzero(object: *const u8) -> u32 {
    let first = ptr::read_unaligned(object.add(0x1c).cast::<u32>());
    if first == 0 { return 0; }
    let second = ptr::read_unaligned(object.add(0x18).cast::<u32>());
    if second == 0 { 0 } else { (second & 0xffff_ff00) | 1 }
}

static OBJECT_CHECK_CALLS: AtomicUsize = AtomicUsize::new(0);

unsafe extern "fastcall" fn replace_object_fields_nonzero(object: *const u8) -> u32 {
    let result = object_fields_nonzero(object);
    if OBJECT_CHECK_CALLS.fetch_add(1, Ordering::Relaxed) == 0 {
        let error = GetLastError();
        log("console variable link check: Rust replacement first call");
        SetLastError(error);
    }
    result
}

unsafe fn compare_object_fields(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let entry = (engine as usize + 0x125b90) as *const u8;
    if std::slice::from_raw_parts(entry, 8) != [0x8b, 0x41, 0x1c, 0x85, 0xc0, 0x74, 0x0a, 0x8b] {
        return Err("object field test entry bytes differ".into());
    }
    let original: unsafe extern "fastcall" fn(*const u8) -> u32 = std::mem::transmute(entry);
    let values = [0u32, 1, 0x100, 0x1234_5678, u32::MAX];
    for first in values {
        for second in values {
            let mut object = [0xa5u8; 40];
            ptr::write_unaligned(object.as_mut_ptr().add(0x1c).cast::<u32>(), first);
            ptr::write_unaligned(object.as_mut_ptr().add(0x18).cast::<u32>(), second);
            let before = object;
            let expected = original(object.as_ptr());
            let actual = object_fields_nonzero(object.as_ptr());
            if expected != actual || object != before {
                return Err(format!("object field test differs for first={first:#x} second={second:#x}: original={expected:#x} rust={actual:#x}"));
            }
        }
    }
    log("object field comparison passed: 25 cases including full EAX; comparison alone installs no hook");
    Ok(())
}

// AviPlayerInvalidateVideoClock: ECX is the player and EAX is zero on return.
unsafe extern "fastcall" fn avi_invalidate_clock(player: *mut u8) -> u32 {
    ptr::write_unaligned(player.add(0x28).cast::<u32>(), u32::MAX);
    0
}

unsafe fn compare_avi_invalidate_clock(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let entry = (engine as usize + 0x19410) as *const u8;
    let bytes = [0xc7, 0x41, 0x28, 0xff, 0xff, 0xff, 0xff, 0x33, 0xc0, 0xc3];
    if std::slice::from_raw_parts(entry, bytes.len()) != bytes {
        return Err("AVI clock helper instructions differ".into());
    }
    let original: unsafe extern "fastcall" fn(*mut u8) -> u32 = std::mem::transmute(entry);
    for fill in [0u8, 0xa5, 0xff] {
        let mut expected = [fill; 0x1c8];
        let mut actual = expected;
        let a = original(expected.as_mut_ptr().add(8));
        let b = avi_invalidate_clock(actual.as_mut_ptr().add(8));
        if a != b || expected != actual {
            return Err(format!("AVI clock helper differs for fill {fill:#x}"));
        }
    }
    log("AVI clock comparison passed: 3 complete objects and canaries");
    Ok(())
}

// AviPlayerStartVideoClock, thiscall with one callee-cleaned argument.
unsafe extern "thiscall" fn avi_start_video_clock(player: *mut u8, sample: i32) -> u32 {
    let field = |offset: usize| player.add(offset).cast::<u32>();
    if sample >= 0 {
        ptr::write_unaligned(field(0x64), sample as u32);
    }
    let ticks = timeGetTime();
    let stream = ptr::read_unaligned(field(8)) as usize as Handle;
    ptr::write_unaligned(field(0x28), ticks);
    let selected = ptr::read_unaligned(field(0x64)) as i32;
    let start_ms = AVIStreamSampleToTime(stream, selected);
    ptr::write_unaligned(field(0x30), start_ms as u32);
    let length = AVIStreamLength(ptr::read_unaligned(field(8)) as usize as Handle);
    let start = AVIStreamStart(ptr::read_unaligned(field(8)) as usize as Handle);
    let end_ms = AVIStreamSampleToTime(
        ptr::read_unaligned(field(8)) as usize as Handle,
        length.wrapping_add(start),
    );
    let selected = ptr::read_unaligned(field(0x64));
    ptr::write_unaligned(field(0x2c), end_ms as u32);
    ptr::write_unaligned(field(0x34), selected);
    0
}

// Test-only: run against an actual VfW video stream, not a fabricated COM object.
unsafe fn compare_avi_start_clock(engine: Handle, path: &CStr) -> Result<(), String> {
    verify_engine(engine)?;
    let entry = (engine as usize + 0x195d0) as *const u8;
    if std::slice::from_raw_parts(entry, 12) !=
        [0x8b, 0x44, 0x24, 0x04, 0x56, 0x85, 0xc0, 0x57, 0x8b, 0xf1, 0x7c, 0x03] {
        return Err("AVI start clock entry differs".into());
    }
    let original: unsafe extern "thiscall" fn(*mut u8, i32) -> u32 = std::mem::transmute(entry);
    AVIFileInit();
    let mut file: Handle = ptr::null_mut();
    let mut stream: Handle = ptr::null_mut();
    let mut result = Err("AVI test open or video stream acquisition failed".to_string());
    if AVIFileOpenA(&mut file, path.as_ptr(), 0x20, ptr::null_mut()) == 0 &&
        AVIFileGetStream(file, &mut stream, 0x7364_6976, 0) == 0 {
        result = Ok(());
        for sample in [-1, 0, 1, 625, i32::MAX] {
            let mut expected = [0xa5u8; 0x1c8];
            let mut actual = expected;
            ptr::write_unaligned(expected.as_mut_ptr().add(8 + 8).cast::<u32>(), stream as usize as u32);
            ptr::write_unaligned(expected.as_mut_ptr().add(8 + 0x64).cast::<u32>(), 7);
            actual.copy_from_slice(&expected);
            let before = timeGetTime();
            let a = original(expected.as_mut_ptr().add(8), sample);
            let b = avi_start_video_clock(actual.as_mut_ptr().add(8), sample);
            let after = timeGetTime();
            let ticks_a = ptr::read_unaligned(expected.as_ptr().add(8 + 0x28).cast::<u32>());
            let ticks_b = ptr::read_unaligned(actual.as_ptr().add(8 + 0x28).cast::<u32>());
            // Timing is intentionally compared as an interval rather than exact equality.
            expected[8 + 0x28..8 + 0x2c].fill(0);
            actual[8 + 0x28..8 + 0x2c].fill(0);
            if a != b || expected != actual ||
                ticks_a.wrapping_sub(before) > after.wrapping_sub(before) ||
                ticks_b.wrapping_sub(before) > after.wrapping_sub(before) {
                result = Err(format!("AVI start clock differs for sample {sample}"));
                break;
            }
        }
    }
    if !stream.is_null() { AVIStreamRelease(stream); }
    if !file.is_null() { AVIFileRelease(file); }
    AVIFileExit();
    result?;
    log("AVI start clock comparison passed: 5 samples and real VfW stream");
    Ok(())
}

unsafe extern "fastcall" fn avi_close_file(player: *mut u8) -> u32 {
    let slot = player.add(4).cast::<Handle>();
    let file = ptr::read_unaligned(slot);
    if !file.is_null() {
        AVIFileRelease(file);
        ptr::write_unaligned(slot, ptr::null_mut());
    }
    0
}

unsafe extern "thiscall" fn avi_open_file(player: *mut u8, path: *const c_char) -> i32 {
    let slot = player.add(4).cast::<Handle>();
    if !ptr::read_unaligned(slot).is_null() {
        avi_close_file(player);
    }
    ptr::write_unaligned(player.add(0x0c).cast::<u32>(), 0);
    ptr::write_unaligned(player.add(0x08).cast::<u32>(), 0);
    let status = AVIFileOpenA(slot, path, 0x20, ptr::null_mut());
    if status != 0 {
        avi_close_file(player);
    }
    status
}

unsafe fn compare_avi_file_functions(engine: Handle, path: &CStr) -> Result<(), String> {
    verify_engine(engine)?;
    let base = engine.cast::<u8>();
    let open = base.add(0x18f90);
    let close = base.add(0x18fe0);
    if std::slice::from_raw_parts(open, 12) !=
        [0x56, 0x8b, 0xf1, 0x57, 0x8b, 0x46, 0x04, 0x8d, 0x7e, 0x04, 0x85, 0xc0] ||
        std::slice::from_raw_parts(close, 10) !=
        [0x56, 0x8b, 0xf1, 0x8b, 0x46, 0x04, 0x85, 0xc0, 0x74, 0x0d] {
        return Err("AVI file helper entry differs".into());
    }
    let original_open: unsafe extern "thiscall" fn(*mut u8, *const c_char) -> i32 = std::mem::transmute(open);
    let original_close: unsafe extern "fastcall" fn(*mut u8) -> u32 = std::mem::transmute(close);
    let missing = std::ffi::CString::new(format!("{}.shine-oracle-missing", path.to_string_lossy())).unwrap();
    AVIFileInit();
    let mut expected = [0xa5u8; 0x1c8];
    let mut actual = expected;
    ptr::write_unaligned(expected.as_mut_ptr().add(12).cast::<u32>(), 0);
    ptr::write_unaligned(actual.as_mut_ptr().add(12).cast::<u32>(), 0);
    let mut result = Ok(());
    // Existing handle on second open; final failed open also checks release.
    for (index, candidate) in [path, path, missing.as_c_str(), path].into_iter().enumerate() {
        let a = original_open(expected.as_mut_ptr().add(8), candidate.as_ptr());
        let b = avi_open_file(actual.as_mut_ptr().add(8), candidate.as_ptr());
        let file_a = ptr::read_unaligned(expected.as_ptr().add(12).cast::<u32>());
        let file_b = ptr::read_unaligned(actual.as_ptr().add(12).cast::<u32>());
        let mut normalized_a = expected;
        let mut normalized_b = actual;
        normalized_a[12..16].fill(0);
        normalized_b[12..16].fill(0);
        if a != b || (index != 2 && a != 0) || (index == 2 && a == 0) ||
            (file_a == 0) != (file_b == 0) || normalized_a != normalized_b {
            result = Err(format!("AVI file open differs: original={a:#x} rust={b:#x}"));
            break;
        }
    }
    let a = original_close(expected.as_mut_ptr().add(8));
    let b = avi_close_file(actual.as_mut_ptr().add(8));
    if a != b || expected != actual {
        result = Err("AVI file close differs".into());
    }
    if original_close(expected.as_mut_ptr().add(8)) != avi_close_file(actual.as_mut_ptr().add(8)) ||
        expected != actual {
        result = Err("AVI null file close differs".into());
    }
    AVIFileExit();
    result?;
    log("AVI file comparison passed: open, reopen, missing file and close");
    Ok(())
}

// This particular caller supplies a stack string and a separate global record.
// Unsupported input is passed to the original, including its original risks.
unsafe extern "C" fn replace_renderer_parser(input: *const u8, output: *mut u8) {
    let saved_error = GetLastError();
    let mut name_len = 0usize;
    let mut suffix_len = 0usize;
    let mut suffix = false;
    let mut supported = !input.is_null() && !output.is_null();
    if supported {
        for i in 0..=63 {
            let byte = *input.add(i);
            if byte == 0 { break; }
            if !byte.is_ascii() { supported = false; break; }
            if byte == b'.' && !suffix {
                suffix = true;
            } else if suffix {
                suffix_len += 1;
            } else {
                name_len += 1;
            }
            if name_len > 31 || suffix_len > 31 { supported = false; break; }
        }
    }
    SetLastError(saved_error);
    if supported {
        parse_renderer_selection(input, output);
    } else {
        let original: unsafe extern "C" fn(*const u8, *mut u8) =
            std::mem::transmute(ORIGINAL_RENDER_PARSER.load(Ordering::Acquire));
        original(input, output);
    }
    let result_error = GetLastError();
    log(if supported {
        "renderer parser call: Rust replacement used"
    } else {
        "renderer parser call: original fallback used"
    });
    SetLastError(result_error);
}

static INSTANCE: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static COMMAND_LINE: AtomicPtr<c_char> = AtomicPtr::new(ptr::null_mut());
static SHOW: AtomicI32 = AtomicI32::new(10); // SW_SHOWDEFAULT
static INSTANCE_CALLS: AtomicUsize = AtomicUsize::new(0);
static COMMAND_CALLS: AtomicUsize = AtomicUsize::new(0);
static SHOW_CALLS: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL_STARTUP: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static OPTION_ENGINE_BASE: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static ORIGINAL_APP_INIT: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static ENGINE_BASE: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static ORIGINAL_RENDER_LOAD: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static ORIGINAL_RENDER_PARSER: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());

// Mirrors 10124a20 and uses the same CRT case comparison as the engine.
unsafe extern "C" fn startup_find_option(name: *const c_char) -> i32 {
    let base = OPTION_ENGINE_BASE.load(Ordering::Acquire) as usize;
    let argc = (base + 0x34d420) as *const i32;
    let argv = (base + 0x34d41c) as *const *const *const c_char;
    let mut i = 1i32;
    while i < ptr::read_volatile(argc) {
        let current = *ptr::read_volatile(argv).add(i as usize);
        if !current.is_null() && _stricmp(name, current) == 0 {
            return i;
        }
        i += 1;
    }
    0
}

unsafe fn compare_startup_option_lookup(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let base = engine as usize;
    let entry = (base + 0x124a20) as *const u8;
    // The absolute operand is relocated, so check the opcode and stable suffix.
    if *entry != 0xa1 || std::slice::from_raw_parts(entry.add(5), 7) !=
        [0x53, 0x56, 0xbe, 0x01, 0x00, 0x00, 0x00] {
        return Err("option lookup entry differs".into());
    }
    let argc = (base + 0x34d420) as *mut i32;
    let argv = (base + 0x34d41c) as *mut *const *const c_char;
    let old_count = ptr::read_volatile(argc);
    let old_args = ptr::read_volatile(argv);
    let old_base = OPTION_ENGINE_BASE.swap(engine, Ordering::AcqRel);
    let args = [
        b"-listen\0".as_ptr().cast(), ptr::null(), b"-LISTEN\0".as_ptr().cast(),
        b"-record\0".as_ptr().cast(), b"-listen\0".as_ptr().cast(),
        b"\x80x\0".as_ptr().cast(),
    ];
    let original: unsafe extern "C" fn(*const c_char) -> i32 = std::mem::transmute(entry);
    ptr::write_volatile(argv, args.as_ptr());
    let mut matched = true;
    for count in [0, 1, 2, 3, 5, 6] {
        ptr::write_volatile(argc, count);
        for name in [&b"-listen\0"[..], &b"-record\0"[..], &b"-missing\0"[..], &b"\x80x\0"[..]] {
            let name = name.as_ptr().cast();
            if original(name) != startup_find_option(name) {
                matched = false;
            }
        }
    }
    ptr::write_volatile(argc, old_count);
    ptr::write_volatile(argv, old_args);
    OPTION_ENGINE_BASE.store(old_base, Ordering::Release);
    if !matched {
        return Err("option lookup DLL comparison differs".into());
    }
    log("startup option lookup comparison passed: counts, null entry, case and duplicates");
    Ok(())
}

unsafe fn log_arguments(label: &str, argc: i32, argv: *const *const c_char) {
    log(&format!("{} argc={} argv={:p}", label, argc, argv));
    if !argv.is_null() && (0..=50).contains(&argc) {
        for i in 0..argc as usize {
            let arg = *argv.add(i);
            if !arg.is_null() {
                log(&format!("{} argv[{}]={:?}", label, i, CStr::from_ptr(arg).to_string_lossy()));
            }
        }
    }
}

// Patch only this one direct call, not the callee's entry. Other callers are
// unaffected. Ghidra shows cdecl with two stack arguments and a 32-bit return.
unsafe extern "C" fn trace_startup(argc: i32, argv: *const *const c_char) -> u32 {
    log_arguments("startup hook enter", argc, argv);
    let original = ORIGINAL_STARTUP.load(Ordering::Acquire);
    // Future replacements can be selected here, after their exact ABI and
    // behavior have been verified. This initial hook always forwards.
    let run: unsafe extern "C" fn(i32, *const *const c_char) -> u32 = std::mem::transmute(original);
    let result = run(argc, argv);
    log(&format!("startup hook returned {:#x}", result));
    result
}

// Vtable slot +4 points to 0x1013cc30. It receives this in ECX, two
// stack arguments and returns with `ret 8` (MSVC x86 thiscall).
unsafe extern "thiscall" fn trace_app_initialize(
    this: *mut c_void,
    argc: i32,
    argv: *const *const c_char,
) {
    let base = ENGINE_BASE.load(Ordering::Acquire) as usize;
    let dedicated = ptr::read_volatile((base + 0x460ad4) as *const u32);
    log(&format!("CRealShineApp::mfInitialize enter this={:p} dedicated_flag={:#x}", this, dedicated));
    log_arguments("CRealShineApp::mfInitialize", argc, argv);
    let original = ORIGINAL_APP_INIT.load(Ordering::Acquire);
    let initialize: unsafe extern "thiscall" fn(*mut c_void, i32, *const *const c_char) =
        std::mem::transmute(original);
    initialize(this, argc, argv);
    log(&format!("CRealShineApp::mfInitialize returned this={:p}", this));
}

unsafe extern "C" fn skip_cd_check() {
    log("CD check replacement called; returning without checking for a disc");
}

// Experimental process-lifetime storage. Nothing is handed back to the engine
// until initialization succeeds; shutdown and multi-instance support are absent.
// Same size as RendOGL's primary vtable (0x200950d0..0x2009522c = 0x15c bytes = 87 slots).
static mut RUST_RENDERER_VTABLE: [usize; 0x15c / 4] = [0; 0x15c / 4];
static mut RUST_RENDERER_OBJECT: [u32; 0x4cc4 / 4] = [0; 0x4cc4 / 4];
static mut RUST_MODEL_ITEMS: u32 = 0;
static mut RUST_MODEL_COUNT: u32 = 0;
static mut RUST_TEXTURE_REGISTRY: shine_launcher::rendogl_abi::registry::TextureRegistry32 =
    shine_launcher::rendogl_abi::registry::TextureRegistry32 {
        high_water: 0, items: [0; shine_launcher::rendogl_abi::registry::TEXTURE_SLOTS],
    };
// The original factory publishes addresses of the first two words of a
// three-word dynamic-array header, not the array itself. Keep the header and
// pointer table at stable process-lifetime addresses; no effectors are
// published until a complete supported record exists.
static mut RUST_EFFECTOR_HEADER: shine_launcher::rendogl_abi::registry::EffectorArrayHeader32 =
    shine_launcher::rendogl_abi::registry::EffectorArrayHeader32 {
        items_address: 0, count_candidate: 0, capacity: 0,
    };
static mut RUST_EFFECTOR_TABLE: [u32; shine_launcher::rendogl_abi::registry::EFFECTOR_SLOTS] =
    [0; shine_launcher::rendogl_abi::registry::EFFECTOR_SLOTS];
static mut RUST_FIND_CVAR: u32 = 0;
static mut RUST_ENGINE_ALLOCATOR: u32 = 0;
static mut RUST_REGISTER_CVAR: u32 = 0;
static mut RUST_WINDOW_INPUTS: [u32; 3] = [0; 3];
static mut RUST_TEXTURE_DIRECTORY: u32 = 0;
static mut RUST_CURSOR_X_PTR: *mut i32 = ptr::null_mut();
static mut RUST_CURSOR_Y_PTR: *mut i32 = ptr::null_mut();
static mut RUST_RENDERER_SELECTION: [u8; 256] = [0; 256];
thread_local! {
    // Experimental engine-return mode only; destroyed on this thread's exit.
    static RUST_ENGINE_CONTEXT: std::cell::RefCell<Option<rust_renderer_window::WindowContext>> =
        const { std::cell::RefCell::new(None) };
    static RUST_OWNED_TEXTURES: std::cell::RefCell<Vec<Option<OwnedRendererTexture>>> =
        const { std::cell::RefCell::new(Vec::new()) };
    static RUST_OWNED_EFFECTORS: std::cell::RefCell<Vec<Option<OwnedRendererEffector>>> =
        const { std::cell::RefCell::new(Vec::new()) };
    static RUST_EFFECTOR_SCRIPTS: std::cell::RefCell<Option<shine_launcher::renderer::formats::effector::EffectorScriptIndex>> =
        const { std::cell::RefCell::new(None) };
    static RUST_UI_QUAD_QUEUE: std::cell::RefCell<shine_launcher::renderer::formats::effector::UiQuadQueue> =
        std::cell::RefCell::new(shine_launcher::renderer::formats::effector::UiQuadQueue::default());
    static RUST_OWNED_MODELS: std::cell::RefCell<Vec<OwnedRendererModel>> =
        const { std::cell::RefCell::new(Vec::new()) };
    static RUST_WEAPON_ACTIONS: std::cell::RefCell<std::collections::HashMap<(u32, usize), WeaponAction>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
    static RUST_ACTION_UPDATE_GATE: shine_launcher::renderer::formats::sma::ActionUpdateGate =
        shine_launcher::renderer::formats::sma::ActionUpdateGate::default();
}

static mut RUST_MODEL_TABLE: [u32; 1024] = [0; 1024];

struct OwnedRendererModel {
    name: Vec<u8>,
    record: Box<shine_launcher::rendogl_abi::registry::ModelRecord32>,
    smd: Option<shine_launcher::renderer::formats::smd::SmdModelData>,
    sma_actions: Vec<shine_launcher::renderer::formats::sma::Action>,
    bone_aliases: Vec<(Vec<u8>, Vec<u8>)>,
    bone_groups: Vec<Option<usize>>,
    bone_group_count: usize,
    smd_texture_gl: u32,
    smd_layer1_gl: u32,
    smd_player_materials: std::collections::HashMap<Vec<u8>, (u32, u32)>,
    smd_fire: Option<shine_launcher::renderer::fire::DeskFire>,
    slv: Option<shine_launcher::renderer::formats::slv_runtime::OwnedLevel32>,
    slv_preview: Vec<shine_launcher::renderer::formats::slv_geometry::SurfaceMesh>,
    slv_lightmaps: Vec<Vec<u8>>,
    slv_lightmap_handles: Vec<u32>,
    slv_lightmap_upload_attempted: bool,
    slv_material_handles: Vec<Option<(u32, i32, i32, bool, Option<(u32, f32, [f32; 2], bool, bool)>, bool, bool, Option<f32>)>>,
    slv_invisible_materials: Vec<bool>,
    slv_lightflow: Vec<Option<shine_launcher::renderer::formats::resource::VertDecay>>,
    slv_lightflow_maxima: Vec<Option<f32>>,
    slv_lava: Vec<Option<[f32; 4]>>,
    slv_lava_procedure: Option<(u32, shine_launcher::renderer::lava::LavaPreview)>,
    slv_sequences: Vec<Option<(Vec<Option<(u32, i32, i32)>>, f32, Option<(u32, i32, i32)>)>>,
    slv_additive: Vec<Option<shine_launcher::renderer::formats::resource::FallbackWallBlend>>,
    slv_material_upload_attempted: bool,
    published_address: u32,
    _inline_storage: Option<Box<[u32; 0x13c / 4]>>,
}

struct WeaponAction {
    clock: shine_launcher::renderer::formats::sma::ForwardClock,
    events: Vec<shine_launcher::renderer::formats::sma::FrameEvent>,
    completion: u32,
    loop_range: Option<(u32, u32)>,
    frame_time: f32,
    generation: u64,
    initial_step: bool,
}

unsafe fn publish_weapon_pose(base: *mut u8, pose: (u32, u32, f32, f32, f32)) {
    ptr::write_unaligned(base.add(4).cast::<u32>(), pose.0);
    ptr::write_unaligned(base.add(8).cast::<u32>(), pose.1);
    ptr::write_unaligned(base.add(0x28).cast::<f32>(), pose.2);
    ptr::write_unaligned(base.add(0x2c).cast::<f32>(), pose.3);
    ptr::write_unaligned(base.add(0x30).cast::<f32>(), pose.4);
}

unsafe fn read_action_name(address: u32) -> Option<Vec<u8>> {
    let mut name = Vec::new();
    for i in 0..64usize {
        let mut b = 0u8;
        let mut count = 0usize;
        if ReadProcessMemory(GetCurrentProcess(), (address as *const u8).wrapping_add(i).cast(),
            (&mut b as *mut u8).cast(), 1, &mut count) == 0 || count != 1 { return None; }
        if b == 0 { return Some(name); }
        name.push(b);
    }
    None
}

unsafe fn read_action_events(address: u32) -> Option<Vec<shine_launcher::renderer::formats::sma::FrameEvent>> {
    if address == 0 { return Some(Vec::new()); }
    let mut bytes = Vec::new();
    for i in 0..65usize {
        let mut record = [0u8; 16];
        let mut count = 0usize;
        if ReadProcessMemory(GetCurrentProcess(), (address as *const u8).wrapping_add(i * 16).cast(),
            record.as_mut_ptr().cast(), 16, &mut count) == 0 || count != 16 { return None; }
        bytes.extend_from_slice(&record);
        if i32::from_le_bytes(record[..4].try_into().unwrap()) < 0 {
            let events = shine_launcher::renderer::formats::sma::parse_frame_events(&bytes, 64).ok()?;
            if events.iter().any(|e| e.movement_callback != 0) { return None; }
            return Some(events);
        }
    }
    None
}

unsafe fn start_weapon_action(
    this: *mut c_void,
    a1: u32, a2: u32, a3: u32, a4: u32, a5: u32, a6: u32,
    a7: u32, a8: u32, a9: u32, a10: u32, a11: u32,
) -> u32 {
    if a1 == 0 || a2 == 0 || a11 > 4 || a4 > 65535 || a5 > 65535 { return 0; }
    let Some(name) = read_action_name(a2) else { return 0; };
    let player_experiment = player_animation_enabled()
        && RUST_OWNED_MODELS.with(|slot| slot.borrow().iter().any(|m|
            m.published_address == this as u32 && shine_launcher::renderer::formats::skeleton::is_player_model(&m.name)));
    let action_info = RUST_OWNED_MODELS.with(|slot| {
        slot.borrow().iter().find(|m| m.published_address == this as u32)
            .filter(|m| shine_launcher::renderer::formats::skeleton::is_first_person_weapon_model(&m.name)
                || player_experiment)
            .and_then(|m| m.sma_actions.iter().enumerate().find(|(_, a)| a.name.eq_ignore_ascii_case(&name))
                .and_then(|(index, a)| a.frame_time.map(|time| {
                    let limit = m.smd.as_ref().and_then(|s| s.skeleton.as_ref())
                        .and_then(|s| shine_launcher::renderer::formats::sma::root_track_frame_limit(a, &s.bone_names));
                    (index, time, limit)
                })))
    });
    if a3 & 1 != 0 {
        if let Some((index, _, _)) = action_info {
            if let Ok(id) = u32::try_from(index + 1) {
                let slots = std::array::from_fn(|i| {
                    let base = (a1 as *const u8).add(0x14 + i * 0x40);
                    (ptr::read_unaligned(base.cast::<u32>()), ptr::read_unaligned(base.add(12).cast::<u32>()))
                });
                if shine_launcher::renderer::formats::sma::rejects_active_duplicate(a3, id, slots) {
                    return 0;
                }
            }
        }
    }
    let player_fire = player_experiment
        && shine_launcher::renderer::formats::sma::player_action_enabled(std::env::var_os("SHINE_EXPERIMENT_PLAYER_FIRE").as_deref())
        && shine_launcher::renderer::formats::sma::is_player_fire_action(&name)
        && read_action_events(a8).is_some_and(|events|
            shine_launcher::renderer::formats::sma::supported_player_fire_layer(
                &name, a3, a4, a5, a6, a7, a9, a11, &events));
    let player_death = player_experiment
        && shine_launcher::renderer::formats::sma::player_action_enabled(std::env::var_os("SHINE_EXPERIMENT_PLAYER_DEATH").as_deref())
        && read_action_events(a8).is_some_and(|events|
            shine_launcher::renderer::formats::sma::supported_player_death_action(
                &name, a3, a4, a5, a6, a7, a9, a11, &events));
    if player_experiment && !player_fire && !player_death && !shine_launcher::renderer::formats::sma::supported_player_loop(a3, a4, a5, a6, a7, a8, a9, a11)
        && !(shine_launcher::renderer::formats::sma::supported_player_transition(a3, a4, a5, a6, a7, a8, a11)
            && (a3 != 0x241 || name.eq_ignore_ascii_case(b"running_legs")))
        && !shine_launcher::renderer::formats::sma::supported_player_standing_layer(&name, a3, a4, a5, a6, a7, a8, a11)
        && !shine_launcher::renderer::formats::sma::supported_player_running_weapon_layer(&name, a3, a4, a5, a6, a7, a8, a11) {
        // A replacement in the same slot must not leave the old experimental
        // player loop visible indefinitely. Clear only a slot owned by us.
        if (1..=4).contains(&a11) && RUST_WEAPON_ACTIONS.with(|actions|
            actions.borrow().contains_key(&(a1, (a11 - 1) as usize))) {
            rust_model_clear_actions(this, a1, 1 << (a11 - 1));
        }
        return 0;
    }
    let Some((action_index, frame_time, frame_limit)) = action_info else { return 0; };
    let clamp = |frame| frame_limit.map_or(frame, |limit| shine_launcher::renderer::formats::sma::clamp_action_frame(frame, limit));
    let (a4, a5, a6, a7) = (clamp(a4), clamp(a5), clamp(a6), clamp(a7));
    let Ok(action_id) = u32::try_from(action_index + 1) else { return 0; };
    let Some(events) = read_action_events(a8) else { return 0; };
    let now = f32::from_bits(a10);
    let Ok(clock) = shine_launcher::renderer::formats::sma::ForwardClock::new(a4, a5, now, frame_time) else { return 0; };
    let Some(initial_pose) = clock.pose_state(now) else { return 0; };
    let Ok(loop_range) = shine_launcher::renderer::formats::sma::action_loop_range(a3, a4, a5, a6, a7) else { return 0; };
    let automatic = if !player_experiment && a11 == 0 {
        let flags = std::array::from_fn(|i| {
            let base = (a1 as *const u8).add(0x14 + i * 0x40);
            ptr::read_unaligned(base.add(12).cast::<u32>())
        });
        match shine_launcher::renderer::formats::sma::automatic_weapon_blend_slot(a3, flags) {
            Ok(choice) => choice,
            Err(_) => return 0,
        }
    } else { None };
    let index = automatic.map_or_else(|| if a11 == 0 { 0 } else { (a11 - 1) as usize }, |(i, _)| i);
    if !player_experiment && !shine_launcher::renderer::formats::sma::mode6_weapon_start_allowed(
        a3, a11, index, RUST_ACTION_UPDATE_GATE.with(|gate| gate.contains(a1))) {
        return 0;
    }
    let key = (a1, index);
    static GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let generation = GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    RUST_WEAPON_ACTIONS.with(|actions| {
        let mut actions = actions.borrow_mut();
        if actions.len() < 4096 || actions.contains_key(&key) {
            actions.insert(key, WeaponAction { clock, events, completion: a9, loop_range, frame_time, generation, initial_step: true });
        }
    });
    if !RUST_WEAPON_ACTIONS.with(|actions| actions.borrow().get(&key).is_some_and(|a| a.generation == generation)) { return 0; }
    if !player_experiment && a3 & 0xf0 == 0x80 && (a11 != 0 || index != 0) {
        let slots = std::slice::from_raw_parts_mut((a1 as *mut u8).add(0x14), 4 * 0x40);
        shine_launcher::renderer::formats::sma::clear_mode6_earlier_durations(slots, index).unwrap();
    }
    let base = (a1 as *mut u8).add(0x14 + index * 0x40);
    ptr::write_unaligned(base.cast::<u32>(), action_id);
    publish_weapon_pose(base, initial_pose);
    let flags = shine_launcher::renderer::formats::sma::started_action_flags(a3, a4, a5, loop_range.is_some());
    ptr::write_unaligned(base.add(12).cast::<u32>(), flags);
    let slot = std::slice::from_raw_parts_mut(base, 0x40);
    shine_launcher::renderer::formats::sma::write_primary_range(slot, a4, a5).unwrap();
    shine_launcher::renderer::formats::sma::write_action_callbacks(slot, a8, a9).unwrap();
    let (secondary_first, secondary_last) =
        shine_launcher::renderer::formats::sma::published_secondary_range(loop_range, a6, a7);
    ptr::write_unaligned(base.add(24).cast::<u32>(), secondary_first);
    ptr::write_unaligned(base.add(28).cast::<u32>(), secondary_last);
    ptr::write_unaligned(base.add(32).cast::<f32>(), frame_time);
    ptr::write_unaligned(base.add(36).cast::<f32>(), now);
    if player_experiment {
        let blend = match a3 & 0xf0 { 0x20 => 1, 0x40 => 7, _ => 0 };
        ptr::write_unaligned(base.add(0x3c).cast::<u32>(), blend);
    } else {
        let previous = ptr::read_unaligned(base.add(0x3c).cast::<u32>());
        let blend = automatic.map_or_else(
            || shine_launcher::renderer::formats::sma::explicit_weapon_action_mode(a3, a11, previous),
            |(_, mode)| mode);
        ptr::write_unaligned(base.add(0x3c).cast::<u32>(), blend);
    }
    ptr::write_unaligned((a1 as *mut u8).add(4).cast::<u32>(), a3 | 8);
    if std::env::var_os("SHINE_TRACE_SMD_ACTIONS").is_some_and(|v| v == "1") {
        log(&format!("Rust renderer: {} action accepted name={:?} state={a1:#x} slot={} frames={a4}..{a5} events={} completion={a9:#x}", if player_experiment { "player" } else { "weapon" }, String::from_utf8_lossy(&name), index + 1,
            RUST_WEAPON_ACTIONS.with(|actions| actions.borrow().get(&key).map_or(0, |a| a.events.len()))));
    }
    (index + 1) as u32
}

unsafe extern "thiscall" fn rust_effector_first_virtual_method(
    _this: *mut c_void, _arg1: u32, _arg2: u32,
) -> u32 { 0 }

static RUST_EFFECTOR_VTABLE: [unsafe extern "thiscall" fn(*mut c_void, u32, u32) -> u32; 1] = [
    rust_effector_first_virtual_method,
];

macro_rules! model_missing_slots {
    ($($slot:expr),* $(,)?) => {
        [
            $({
                unsafe extern "C" fn trap() -> ! {
                    log(&format!("Rust renderer: unimplemented model virtual method slot +{:#05x}; aborting", $slot * 4));
                    std::process::abort()
                }
                trap as unsafe extern "C" fn() -> !
            }),*
        ]
    };
}

unsafe extern "thiscall" fn rust_model_delete(this: *mut c_void, _flags: u32) -> *mut c_void {
    this
}
unsafe extern "thiscall" fn rust_model_noop_0(_this: *mut c_void) -> u32 { 0 }
unsafe extern "thiscall" fn rust_model_noop_1(_this: *mut c_void, _a1: u32) -> u32 { 0 }
unsafe extern "thiscall" fn rust_model_noop_2(_this: *mut c_void, _a1: u32, _a2: u32) -> u32 { 0 }
unsafe extern "thiscall" fn rust_model_noop_3(_this: *mut c_void, _a1: u32, _a2: u32, _a3: u32) -> u32 { 0 }
unsafe extern "thiscall" fn rust_model_noop_4(
    _this: *mut c_void, _a1: u32, _a2: u32, _a3: u32, _a4: u32,
) -> u32 {
    0
}
unsafe extern "thiscall" fn rust_model_ret1_4(
    _this: *mut c_void, _a1: u32, _a2: u32, _a3: u32, _a4: u32,
) -> u32 {
    1
}
unsafe extern "thiscall" fn rust_model_ret1_f32_1(_this: *mut c_void, _a: i32) -> f32 {
    1.0
}
unsafe extern "thiscall" fn rust_model_find_neg1(_this: *mut c_void, _a1: u32) -> i32 { -1 }
unsafe extern "thiscall" fn rust_model_bone_group(this: *mut c_void, bone: i32) -> i32 {
    let Ok(bone) = usize::try_from(bone) else { return -1; };
    RUST_OWNED_MODELS.with(|models| models.borrow().iter()
        .find(|m| m.published_address == this as u32)
        .and_then(|m| m.bone_groups.get(bone).copied().flatten())
        .and_then(|group| i32::try_from(group).ok()).unwrap_or(-1))
}
unsafe extern "thiscall" fn rust_model_find_bone_alias(this: *mut c_void, name: u32) -> i32 {
    let Some(name) = read_action_name(name) else { return -1; };
    RUST_OWNED_MODELS.with(|models| {
        let models = models.borrow();
        let Some(model) = models.iter().find(|m| m.published_address == this as u32) else { return -1; };
        let Some(skeleton) = model.smd.as_ref().and_then(|s| s.skeleton.as_ref()) else { return -1; };
        shine_launcher::renderer::formats::sms_animation::resolve_bone_alias(
            &model.bone_aliases, &skeleton.bone_names, &name)
            .and_then(|index| i32::try_from(index).ok()).unwrap_or(-1)
    })
}
unsafe extern "thiscall" fn rust_model_start_action(
    this: *mut c_void,
    a1: u32, a2: u32, a3: u32, a4: u32, a5: u32, a6: u32,
    a7: u32, a8: u32, a9: u32, a10: u32, a11: u32,
) -> u32 {
    if std::env::var_os("SHINE_TRACE_SMD_ACTIONS").is_some_and(|v| v == "1") {
        static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        if COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 256 {
            log(&format!("Rust renderer: SMD action start model={this:p} args=[{a1:#x},{a2:#x},{a3:#x},{a4:#x},{a5:#x},{a6:#x},{a7:#x},{a8:#x},{a9:#x},{a10:#x},{a11:#x}]"));
        }
    }
    start_weapon_action(this, a1, a2, a3, a4, a5, a6, a7, a8, a9, a10, a11)
}
unsafe extern "thiscall" fn rust_model_update_actions(
    this: *mut c_void, a1: u32, a2: u32, a3: u32,
) -> u32 {
    update_model_actions(this, a1, a2, a3, true)
}

unsafe extern "thiscall" fn rust_model_update_actions_without_event_timing(
    this: *mut c_void, a1: u32, a2: u32, a3: u32,
) -> u32 {
    update_model_actions(this, a1, a2, a3, false)
}

unsafe fn update_model_actions(
    this: *mut c_void, a1: u32, a2: u32, a3: u32, write_timing: bool,
) -> u32 {
    if std::env::var_os("SHINE_TRACE_SMD_ACTIONS").is_some_and(|v| v == "1") {
        static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        if COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 32 {
            log(&format!("Rust renderer: SMD action update model={this:p} args=[{a1:#x},{a2:#x},{a3:#x}]"));
        }
    }
    let now = f32::from_bits(a3);
    if a1 == 0 || a2 == 0 || !now.is_finite() { return 0; }
    let Some(_permit) = RUST_ACTION_UPDATE_GATE.with(|gate| gate.enter(a1)) else {
        // A callback reentered this state. Do not advance it or publish a pose;
        // report the currently published active count without mutating slots.
        let slots = std::array::from_fn(|index| {
            let base = (a1 as *const u8).add(0x14 + index * 0x40);
            (ptr::read_unaligned(base.cast::<u32>()), ptr::read_unaligned(base.add(12).cast::<u32>()))
        });
        return shine_launcher::renderer::formats::sma::aggregate_action_slots(slots).1;
    };
    if std::env::var_os("SHINE_TRACE_SMD_ACTIONS").is_some_and(|v| v == "1") {
        static WEAPON_UPDATES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let is_weapon = RUST_OWNED_MODELS.with(|models| models.borrow().iter().any(|m|
            m.published_address == this as u32 && shine_launcher::renderer::formats::skeleton::is_first_person_weapon_model(&m.name)));
        if is_weapon && WEAPON_UPDATES.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 1024 {
            let tracked = RUST_WEAPON_ACTIONS.with(|actions| actions.borrow().keys().filter(|(state, _)| *state == a1).count());
            log(&format!("Rust renderer: weapon update state={a1:#x} owner={a2:#x} now={now} tracked={tracked}"));
        }
    }
    let mut pending_completions = Vec::new();
    let mut pending_poses = Vec::new();
    for index in 0..4usize {
        let key = (a1, index);
        let base = (a1 as *mut u8).add(0x14 + index * 0x40);
        let id = ptr::read_unaligned(base.cast::<u32>());
        let flags = ptr::read_unaligned(base.add(12).cast::<u32>());
        let blend = ptr::read_unaligned(base.add(0x3c).cast::<u32>());
        if shine_launcher::renderer::formats::sma::remove_inactive_blended_slot(id, flags, blend) {
            ptr::write_unaligned(base.cast::<u32>(), 0);
            RUST_WEAPON_ACTIONS.with(|actions| { actions.borrow_mut().remove(&key); });
            continue;
        }
        // Preflight the existing catch-up bound before publishing any partial
        // progress. Callbacks may subsequently replace or modify the slot.
        let valid = RUST_WEAPON_ACTIONS.with(|actions| {
            let actions = actions.borrow();
            let Some(action) = actions.get(&key) else { return false; };
            let mut clock = action.clock.clone();
            let frame_time = ptr::read_unaligned(base.add(32).cast::<f32>());
            clock.set_frame_time(frame_time).is_ok() && clock.advance(now, 1024).is_ok()
        });
        if !valid { continue; }
        let mut slot_save = None;
        let mut checked_initial_dispatch = false;
        for _ in 0..=1024 {
            let published_frame_time = ptr::read_unaligned(base.add(32).cast::<f32>());
            let update = RUST_WEAPON_ACTIONS.with(|actions| {
                let mut actions = actions.borrow_mut();
                let action = actions.get_mut(&key)?;
                action.clock.set_frame_time(published_frame_time).ok()?;
                action.frame_time = published_frame_time;
                let before_pose = action.clock.pose_state(now)?;
                let initial_step = action.initial_step;
                let first = ptr::read_unaligned(base.add(0x10).cast::<u32>());
                let last = ptr::read_unaligned(base.add(0x14).cast::<u32>());
                let mode = ptr::read_unaligned(base.add(0x3c).cast::<u32>());
                let start = ptr::read_unaligned(base.add(0x24).cast::<f32>());
                let loop_range = shine_launcher::renderer::formats::sma::effective_single_frame_loop(
                    first, last, mode, action.loop_range);
                let hold = shine_launcher::renderer::formats::sma::single_frame_transition_hold(
                    first, last, mode, published_frame_time, start, now);
                let step = action.clock.advance_one_holding_single(now, hold).ok()?;
                action.initial_step = false;
                let flags = ptr::read_unaligned(base.add(12).cast::<u32>());
                let needs_initial_event = !checked_initial_dispatch
                    && shine_launcher::renderer::formats::sma::initial_event_needed(flags);
                checked_initial_dispatch = true;
                let restart = if index == 0 && first == last && step.completed {
                    loop_range.and_then(|range|
                        shine_launcher::renderer::formats::sma::prepare_single_frame_loop_clock(
                            range, flags & 0x2000_0000 != 0, now, published_frame_time).ok()
                            .map(|clock| (range, clock)))
                } else { None };
                let single = first == last && (loop_range.is_none() || restart.is_some());
                let mut batches = if single {
                    shine_launcher::renderer::formats::sma::single_frame_event_batches(first, needs_initial_event, &action.events)
                } else {
                    shine_launcher::renderer::formats::sma::multi_frame_event_batches(
                        before_pose.0, initial_step, needs_initial_event, &step.frames, &action.events)
                };
                if let Some(((loop_first, _), _)) = &restart {
                    batches.push(shine_launcher::renderer::formats::sma::matching_events(&[*loop_first], &action.events));
                }
                let pose = shine_launcher::renderer::formats::sma::terminal_pose_state(
                    before_pose, action.clock.pose_state(now)?, step.completed, loop_range.is_some());
                Some((action.generation, step.completed, batches, action.events.clone(), action.completion, loop_range, action.frame_time, step.frames.last().copied(), pose, needs_initial_event, single, restart, initial_step))
            });
            let Some((generation, completed, batches, events, registered_completion, loop_range, frame_time, last_frame, mut pose, needs_initial_event, single, mut restart, initial_step)) = update else { break; };
            if !events.is_empty() && std::env::var_os("SHINE_TRACE_SMD_ACTIONS").is_some_and(|v| v == "1") {
                static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
                if COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 128 {
                    log(&format!("Rust renderer: weapon event action update state={a1:#x} slot={} now={now} frame={last_frame:?} frame_time={frame_time} completed={completed} matches={}", index + 1, batches.iter().map(Vec::len).sum::<usize>()));
                }
            }
            let first = ptr::read_unaligned(base.add(0x10).cast::<u32>());
            let last = ptr::read_unaligned(base.add(0x14).cast::<u32>());
            let terminal_batch = usize::from(needs_initial_event && !initial_step && !single);
            let mut event_stopped = false;
            let restart_batch = restart.as_ref().map(|_| batches.len() - 1);
            let mut reentered = false;
            for (batch_index, matches) in batches.into_iter().enumerate() {
              if batch_index == terminal_batch {
                  if completed && loop_range.is_none() && first != last {
                      ptr::write_unaligned(base.add(4).cast::<u32>(), pose.0);
                      ptr::write_unaligned(base.add(8).cast::<u32>(), pose.1);
                  }
                  let current_flags = ptr::read_unaligned(base.add(12).cast::<u32>());
                  let event_flags = shine_launcher::renderer::formats::sma::terminal_event_flags(
                      current_flags, first, last, completed, loop_range.is_some());
                  if event_flags != current_flags { ptr::write_unaligned(base.add(12).cast::<u32>(), event_flags); }
              }
              if restart_batch == Some(batch_index) {
                  let Some(((first, last), clock)) = restart.take() else { break; };
                  let Some(restart_pose) = clock.pose_state(now) else { event_stopped = true; break; };
                  let slot = std::slice::from_raw_parts_mut(base, 0x40);
                  shine_launcher::renderer::formats::sma::write_primary_range(slot, first, last).unwrap();
                  ptr::write_unaligned(base.add(4).cast::<u32>(), restart_pose.0);
                  ptr::write_unaligned(base.add(8).cast::<u32>(), restart_pose.1);
                  ptr::write_unaligned(base.add(36).cast::<f32>(), now);
                  RUST_WEAPON_ACTIONS.with(|actions| {
                      if let Some(action) = actions.borrow_mut().get_mut(&key) { action.clock = clock; }
                  });
                  pose = restart_pose;
                  reentered = true;
              }
              for (_, event_index) in matches {
                let still_current = RUST_WEAPON_ACTIONS.with(|actions| actions.borrow().get(&key).is_some_and(|a| a.generation == generation));
                if !still_current { event_stopped = true; break; }
                let callback = events[event_index].event_callback;
                if callback != 0 {
                    if std::env::var_os("SHINE_TRACE_SMD_ACTIONS").is_some_and(|v| v == "1") {
                        log(&format!("Rust renderer: weapon action event state={a1:#x} slot={} callback={callback:#x}", index + 1));
                    }
                    let start_time = ptr::read_unaligned(base.add(36).cast::<f32>());
                    if let Some(elapsed) = shine_launcher::renderer::formats::sma::event_callback_elapsed(write_timing, now, start_time) {
                        ptr::write_unaligned((a2 as *mut u8).add(0x390).cast::<f32>(), elapsed);
                    }
                    let before = ptr::read_unaligned(base.cast::<[u8; 0x40]>());
                    let f: unsafe extern "C" fn(*mut c_void) = std::mem::transmute(callback as usize);
                    f(a2 as *mut c_void);
                    let after = ptr::read_unaligned(base.cast::<[u8; 0x40]>());
                    let current_flags = ptr::read_unaligned(base.add(12).cast::<u32>());
                    let same_generation = RUST_WEAPON_ACTIONS.with(|actions|
                        actions.borrow().get(&key).is_some_and(|a| a.generation == generation));
                    let (marked, stop, discard_clock) =
                        shine_launcher::renderer::formats::sma::event_callback_outcome(&before, &after, current_flags, same_generation);
                    if marked != current_flags { ptr::write_unaligned(base.add(12).cast::<u32>(), marked); }
                    if discard_clock {
                        RUST_WEAPON_ACTIONS.with(|actions| {
                            let mut actions = actions.borrow_mut();
                            if actions.get(&key).is_some_and(|a| a.generation == generation) { actions.remove(&key); }
                        });
                    }
                    if stop { event_stopped = true; break; }
                }
              }
              if event_stopped { break; }
              if needs_initial_event && batch_index == 0 {
                  let flags = ptr::read_unaligned(base.add(12).cast::<u32>());
                  ptr::write_unaligned(base.add(12).cast::<u32>(),
                      shine_launcher::renderer::formats::sma::initial_event_dispatched_flags(flags));
              }
            }
            if event_stopped { slot_save = None; break; }
            let still_current = RUST_WEAPON_ACTIONS.with(|actions| actions.borrow().get(&key).is_some_and(|a| a.generation == generation));
            if !still_current { slot_save = None; break; }
            slot_save = Some((id, Some(generation), pose));
            if reentered { break; }
            if completed {
                if let Some((first, last)) = loop_range {
                    if let Ok(clock) = shine_launcher::renderer::formats::sma::ForwardClock::new(first, last, now, frame_time) {
                        let slot = std::slice::from_raw_parts_mut(base, 0x40);
                        shine_launcher::renderer::formats::sma::write_primary_range(slot, first, last).unwrap();
                        if let Some(pose) = clock.pose_state(now) { slot_save = Some((id, Some(generation), pose)); }
                        RUST_WEAPON_ACTIONS.with(|actions| {
                            if let Some(a) = actions.borrow_mut().get_mut(&key) { a.clock = clock; }
                        });
                        ptr::write_unaligned(base.add(36).cast::<f32>(), now);
                    }
                } else {
                    RUST_WEAPON_ACTIONS.with(|actions| { actions.borrow_mut().remove(&key); });
                    let flags = ptr::read_unaligned(base.add(12).cast::<u32>()) & !8;
                    ptr::write_unaligned(base.add(12).cast::<u32>(), flags);
                    pending_completions.push((index, id, registered_completion));
                    slot_save = Some((id, None, pose));
                }
                break;
            }
            if single || last_frame.is_none() { break; }
        }
        if let Some((id, generation, pose)) = slot_save {
            let snapshot = ptr::read_unaligned(base.cast::<[u8; 0x40]>());
            pending_poses.push((index, id, generation, pose, snapshot));
        }
    }
    for (index, original_id, registered_completion) in pending_completions {
        let base = (a1 as *mut u8).add(0x14 + index * 0x40);
        let id = ptr::read_unaligned(base.cast::<u32>());
        let flags = ptr::read_unaligned(base.add(12).cast::<u32>());
        let replaced = RUST_WEAPON_ACTIONS.with(|actions| actions.borrow().contains_key(&(a1, index)));
        if id != original_id || replaced || !shine_launcher::renderer::formats::sma::completion_callback_eligible(id, flags) {
            continue;
        }
        ptr::write_unaligned(base.add(12).cast::<u32>(), flags | 0x1000_0000);
        let completion = shine_launcher::renderer::formats::sma::published_action_completion(
            std::slice::from_raw_parts(base, 0x40)).unwrap();
        if completion != 0 && completion != registered_completion {
            log(&format!("Rust renderer: skipping changed action completion state={a1:#x} slot={} registered={registered_completion:#x} published={completion:#x}", index + 1));
        }
        if let Some(completion) = shine_launcher::renderer::formats::sma::guarded_action_completion(registered_completion, completion) {
            if std::env::var_os("SHINE_TRACE_SMD_ACTIONS").is_some_and(|v| v == "1") {
                log(&format!("Rust renderer: weapon action completion state={a1:#x} slot={} callback={completion:#x}", index + 1));
            }
            let before = ptr::read_unaligned(base.cast::<[u8; 0x40]>());
            let f: unsafe extern "C" fn(*mut c_void) = std::mem::transmute(completion as usize);
            f(a2 as *mut c_void);
            let after = ptr::read_unaligned(base.cast::<[u8; 0x40]>());
            let current_flags = ptr::read_unaligned(base.add(12).cast::<u32>());
            let marked = shine_launcher::renderer::formats::sma::completion_callback_slot_flags(&before, &after, current_flags);
            if marked != current_flags {
                ptr::write_unaligned(base.add(12).cast::<u32>(), marked);
            }
        }
    }
    // The DLL serializes root-track state after all completion callbacks.
    // Do not write a stale pose over a replacement or a callback-mutated slot.
    for (index, original_id, expected_generation, pose, snapshot) in pending_poses {
        let key = (a1, index);
        let base = (a1 as *mut u8).add(0x14 + index * 0x40);
        let id = ptr::read_unaligned(base.cast::<u32>());
        let flags = ptr::read_unaligned(base.add(12).cast::<u32>());
        let current = ptr::read_unaligned(base.cast::<[u8; 0x40]>());
        let generation = RUST_WEAPON_ACTIONS.with(|actions| actions.borrow().get(&key).map(|a| a.generation));
        if shine_launcher::renderer::formats::sma::deferred_pose_save_allowed(
            original_id, id, flags, expected_generation, generation)
            && shine_launcher::renderer::formats::sma::deferred_pose_slot_unchanged(&snapshot, &current)
        {
            publish_weapon_pose(base, pose);
        }
    }
    // Callbacks can replace slots, so read the published state after dispatch.
    let slots = std::array::from_fn(|index| {
        let base = (a1 as *const u8).add(0x14 + index * 0x40);
        (ptr::read_unaligned(base.cast::<u32>()), ptr::read_unaligned(base.add(12).cast::<u32>()))
    });
    let (flags, active) = shine_launcher::renderer::formats::sma::aggregate_action_slots(slots);
    ptr::write_unaligned((a1 as *mut u8).add(4).cast::<u32>(), flags);
    for (index, (id, slot_flags)) in slots.into_iter().enumerate() {
        let saved = shine_launcher::renderer::formats::sma::saved_action_slot_flags(id, slot_flags);
        if saved != slot_flags {
            let flags_ptr = (a1 as *mut u8).add(0x20 + index * 0x40).cast::<u32>();
            ptr::write_unaligned(flags_ptr, saved);
        }
    }
    active
}

unsafe extern "thiscall" fn rust_model_clear_actions(_this: *mut c_void, state: u32, mask: i32) -> u32 {
    if state == 0 { return 0; }
    RUST_WEAPON_ACTIONS.with(|actions| {
        let mut actions = actions.borrow_mut();
        for index in 0..4 {
            let base = (state as *mut u8).add(0x14 + index * 0x40);
            let id = ptr::read_unaligned(base.cast::<u32>());
            let flags = ptr::read_unaligned(base.add(12).cast::<u32>());
            if let Some((new_id, new_flags)) = shine_launcher::renderer::formats::sma::cleared_action_slot(mask, index, id, flags) {
                actions.remove(&(state, index));
                if std::env::var_os("SHINE_TRACE_SMD_ACTIONS").is_some_and(|v| v == "1") {
                    log(&format!("Rust renderer: weapon action cleared state={state:#x} slot={} mask={mask:#x}", index + 1));
                }
                ptr::write_unaligned(base.cast::<u32>(), new_id);
                ptr::write_unaligned(base.add(12).cast::<u32>(), new_flags);
            }
        }
    });
    1
}

/// Walks the BSP node tree at `this + 0x16c` to locate the leaf containing `point`.
unsafe extern "thiscall" fn rust_model_point_in_leaf(
    this: *mut c_void,
    point: *const [f32; 3],
) -> *mut c_void {
    if this.is_null() || point.is_null() {
        return ptr::null_mut();
    }
    let mut node = ptr::read_unaligned(this.cast::<u8>().add(0x16c).cast::<*mut u8>());
    let pt = ptr::read_unaligned(point);
    while !node.is_null() && ptr::read_unaligned(node.cast::<i32>()) == -1 {
        let plane = ptr::read_unaligned(node.add(0x28).cast::<*const [f32; 4]>());
        if plane.is_null() {
            break;
        }
        let p = ptr::read_unaligned(plane);
        let dist = p[0] * pt[0] + p[1] * pt[1] + p[2] * pt[2] - p[3];
        let child_offset = if dist > 0.0 { 0x2c } else { 0x30 };
        node = ptr::read_unaligned(node.add(child_offset).cast::<*mut u8>());
    }
    node.cast::<c_void>()
}

unsafe fn fill_all_visible_bitset(this: *mut c_void, buf: &mut [u8; 32000]) -> *const u8 {
    let count = if this.is_null() {
        0
    } else {
        ptr::read_unaligned(this.cast::<u8>().add(0x154).cast::<i32>()).max(0) as usize
    };
    let bytes = ((count + 7) >> 3).min(buf.len());
    buf[..bytes].fill(0xff);
    buf.as_ptr()
}

/// Returns an all-visible PVS bitset for `cluster` until BSP visibility data is wired.
unsafe extern "thiscall" fn rust_model_cluster_pvs(this: *mut c_void, _cluster: i32) -> *const u8 {
    static mut PVS_BUF: [u8; 32000] = [0xff; 32000];
    fill_all_visible_bitset(this, &mut *ptr::addr_of_mut!(PVS_BUF))
}

/// Returns an all-hearable PHS bitset for `cluster` until BSP visibility data is wired.
unsafe extern "thiscall" fn rust_model_cluster_phs(this: *mut c_void, _cluster: i32) -> *const u8 {
    static mut PHS_BUF: [u8; 32000] = [0xff; 32000];
    fill_all_visible_bitset(this, &mut *ptr::addr_of_mut!(PHS_BUF))
}

static mut RUST_MODEL_VTABLE: [usize; 30] = [0; 30];
const MODEL_MISSING_SLOTS: [unsafe extern "C" fn() -> !; 30] = model_missing_slots![
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
    25, 26, 27, 28, 29,
];

unsafe fn model_vtable_ptr() -> u32 {
    let table = ptr::addr_of_mut!(RUST_MODEL_VTABLE).cast::<usize>();
    if *table == 0 {
        for (i, trap) in MODEL_MISSING_SLOTS.iter().enumerate() {
            table.add(i).write(*trap as usize);
        }
        table.add(0x00 / 4).write(rust_model_delete as *const () as usize);
        table.add(0x04 / 4).write(rust_model_noop_0 as *const () as usize);
        table.add(0x08 / 4).write(rust_model_noop_0 as *const () as usize);
        table.add(0x0c / 4).write(rust_model_noop_1 as *const () as usize);
        table.add(0x10 / 4).write(rust_model_start_action as *const () as usize);
        table.add(0x14 / 4).write(rust_model_update_actions_without_event_timing as *const () as usize);
        table.add(0x18 / 4).write(rust_model_update_actions as *const () as usize);
        table.add(0x1c / 4).write(rust_model_clear_actions as *const () as usize);
        table.add(0x20 / 4).write(rust_model_noop_4 as *const () as usize);
        table.add(0x24 / 4).write(rust_model_noop_3 as *const () as usize);
        table.add(0x28 / 4).write(rust_model_noop_2 as *const () as usize);
        table.add(0x2c / 4).write(rust_model_noop_3 as *const () as usize);
        table.add(0x30 / 4).write(rust_model_noop_2 as *const () as usize);
        table.add(0x34 / 4).write(rust_model_ret1_4 as *const () as usize);
        table.add(0x38 / 4).write(rust_model_ret1_4 as *const () as usize);
        table.add(0x3c / 4).write(rust_model_ret1_f32_1 as *const () as usize);
        table.add(0x48 / 4).write(rust_model_bone_group as *const () as usize);
        // The original returns -1 when the indexed bone/group is unavailable.
        // Group data is not yet exposed by our model, so report it absent.
        table.add(0x4c / 4).write(rust_model_find_neg1 as *const () as usize);
        table.add(0x5c / 4).write(rust_model_find_bone_alias as *const () as usize);
        table.add(0x64 / 4).write(rust_model_noop_1 as *const () as usize);
        table.add(0x6c / 4).write(rust_model_point_in_leaf as *const () as usize);
        table.add(0x70 / 4).write(rust_model_cluster_pvs as *const () as usize);
        table.add(0x74 / 4).write(rust_model_cluster_phs as *const () as usize);
    }
    table as u32
}

#[derive(Clone)]
struct OwnedRendererEffector {
    name: Vec<u8>,
    media_type: i32,
    selector: i32,
    record: Box<shine_launcher::rendogl_abi::registry::EffectorRecord32>,
    ui_state: shine_launcher::renderer::formats::effector::ParsedUiEffector,
    texture_gl_handle: u32,
    base_tex_width: i32,
    base_tex_height: i32,
    extra_layer_handles: Vec<(u32, i32, i32)>,
    texture_width: i32,
    texture_height: i32,
}

struct OwnedRendererTexture {
    name: Vec<u8>,
    record: Box<shine_launcher::rendogl_abi::registry::TextureRecord32>,
    _alpha: Option<Box<[u8]>>,
    rgba: Box<[u8]>,
    persistent: bool,
}

unsafe fn register_renderer_texture(
    context: &mut rust_renderer_window::WindowContext, name: &[u8],
    source: &shine_launcher::renderer::formats::resource::ArchivedTexture,
) -> Result<u32, String> {
    register_renderer_texture_with_persistence(context, name, source, false)
}

unsafe fn register_renderer_texture_with_persistence(
    context: &mut rust_renderer_window::WindowContext, name: &[u8],
    source: &shine_launcher::renderer::formats::resource::ArchivedTexture,
    persistent: bool,
) -> Result<u32, String> {
    RUST_OWNED_TEXTURES.with(|storage| {
        let mut storage = storage.try_borrow_mut().map_err(|_| "reentrant texture loading")?;
        if let Some(texture) = storage.iter_mut().flatten().find(|texture| texture.name.eq_ignore_ascii_case(name)) {
            if persistent {
                texture.persistent = true;
                texture.record.flags |= 0x4000;
            }
            return Ok(texture.record.index);
        }
        let index = storage.iter().position(Option::is_none).unwrap_or(storage.len());
        if index >= shine_launcher::rendogl_abi::registry::TEXTURE_SLOTS {
            return Err("texture registry full".into());
        }
        if !matches!(source.payload_format, 0 | 2 | 3) {
            return Err(format!("unsupported experimental payload format {}", source.payload_format));
        }
        let alpha_needed = source.payload_format == 3
            || source.pixels.iter().any(|pixel| pixel[3] != 255);
        let alpha = if alpha_needed {
            Some(source.pixels.iter().map(|pixel| pixel[3]).collect::<Vec<_>>().into_boxed_slice())
        } else { None };
        let flags = (if persistent { 0x4003 } else { 0x0003 }) | if alpha_needed { 4 } else { 0 };
        // Validate record fields before creating a GL object.
        let alpha_address = alpha.as_ref().map_or(0, |data| data.as_ptr() as u32);
        shine_launcher::rendogl_abi::registry::TextureRecord32::from_source(
            name, index as u32, 1, source.width, source.height, source.payload_format, flags, alpha_address)
            .map_err(str::to_string)?;
        let handle = context.upload_registry_texture(source)?;
        let record = Box::new(shine_launcher::rendogl_abi::registry::TextureRecord32::from_source(
            name, index as u32, handle, source.width, source.height, source.payload_format, flags, alpha_address)
            .map_err(str::to_string)?);
        let record_address = (&*record as *const shine_launcher::rendogl_abi::registry::TextureRecord32) as u32;
        let rgba = source
            .pixels
            .iter()
            .flat_map(|p| *p)
            .collect::<Vec<u8>>()
            .into_boxed_slice();
        let entry = Some(OwnedRendererTexture { name: name.to_vec(), record, _alpha: alpha, rgba, persistent });
        if index < storage.len() {
            storage[index] = entry;
        } else {
            storage.push(entry);
        }
        let registry = ptr::addr_of_mut!(RUST_TEXTURE_REGISTRY);
        (*registry).items[index] = record_address;
        (*registry).high_water = storage.len() as i32;
        log(&format!("Rust renderer: experimental texture {} index={} GL={} size={}x{}",
            String::from_utf8_lossy(name), index, handle, source.width, source.height));
        Ok(index as u32)
    })
}

fn unsafe_renderer_return_enabled() -> bool {
    shine_launcher::renderer::default_on_switch(std::env::var_os("SHINE_RUST_RENDERER_UNSAFE_RETURN").as_deref())
}

fn player_animation_enabled() -> bool {
    shine_launcher::renderer::default_on_switch(std::env::var_os("SHINE_SMD_PLAYER_ANIMATION").as_deref())
}
static mut RUST_FILTER_CVAR: shine_launcher::rendogl_abi::factory::CvarDescriptor32 =
    shine_launcher::rendogl_abi::factory::CvarDescriptor32 {
        name: 0, default_string: 0, flags: 0, float_value: 0.0, integer_value: 0,
        current_string: 0, engine_storage: [0; 4],
    };
static mut SYNTHETIC_FILTER_REGISTERED: bool = false;
static mut SYNTHETIC_RENDERER_CALLBACK_CALLED: bool = false;

unsafe extern "C" fn synthetic_renderer_callback() {
    SYNTHETIC_RENDERER_CALLBACK_CALLED = true;
}

unsafe fn register_renderer_filter(register_address: u32, find_address: u32) -> Result<String, String> {
    if register_address == 0 || find_address == 0 {
        return Err("missing cvar registration or lookup callback".into());
    }
    let register: unsafe extern "C" fn(*mut shine_launcher::rendogl_abi::factory::CvarDescriptor32) =
        std::mem::transmute(register_address as usize);
    let find: unsafe extern "C" fn(*const c_char) -> *const u8 =
        std::mem::transmute(find_address as usize);
    let descriptor = ptr::addr_of_mut!(RUST_FILTER_CVAR);
    let name = b"gl_TextureFilter\0";
    let existing = find(name.as_ptr().cast());
    if !existing.is_null() {
        if existing != descriptor.cast::<u8>() {
            return Err("gl_TextureFilter already registered; ownership unresolved".into());
        }
    } else {
        (*descriptor).name = name.as_ptr() as u32;
        (*descriptor).default_string = b"GL_LINEAR_MIPMAP_NEAREST\0".as_ptr() as u32;
        register(descriptor);
        if find(name.as_ptr().cast()) != descriptor.cast::<u8>() {
            return Err("gl_TextureFilter registration did not publish our descriptor".into());
        }
    }
    let address = renderer_read_word(descriptor.cast::<u8>().add(0x14).cast())? as *const u8;
    if address.is_null() { return Err("gl_TextureFilter has null string".into()); }
    let mut bytes = Vec::new();
    for offset in 0..128 {
        let mut byte = 0u8;
        let mut count = 0;
        if ReadProcessMemory(GetCurrentProcess(), address.wrapping_add(offset).cast(),
            (&mut byte as *mut u8).cast(), 1, &mut count) == 0 || count != 1 {
            return Err("unreadable gl_TextureFilter string".into());
        }
        if byte == 0 {
            let value = String::from_utf8(bytes).map_err(|_| "non-UTF8 gl_TextureFilter")?;
            if shine_launcher::rendogl_abi::gl_state::texture_filter(&value).is_none() {
                return Err(format!("unsupported gl_TextureFilter {value}"));
            }
            return Ok(value);
        }
        bytes.push(byte);
    }
    Err("gl_TextureFilter exceeds 127 bytes".into())
}

unsafe fn renderer_read_word(address: *const c_void) -> Result<u32, String> {
    let mut value = 0u32;
    let mut count = 0;
    if address.is_null() || ReadProcessMemory(GetCurrentProcess(), address,
        (&mut value as *mut u32).cast(), 4, &mut count) == 0 || count != 4 {
        return Err(format!("unreadable window input at {address:p}"));
    }
    Ok(value)
}

unsafe fn renderer_texture_directory(address: u32) -> Result<std::path::PathBuf, String> {
    if address == 0 { return Err("null texture directory".into()); }
    let mut bytes = Vec::new();
    for offset in 0..1024usize {
        let mut byte = 0u8;
        let mut count = 0;
        if ReadProcessMemory(GetCurrentProcess(), (address as *const u8).wrapping_add(offset).cast(),
            (&mut byte as *mut u8).cast(), 1, &mut count) == 0 || count != 1 {
            return Err("unreadable texture directory".into());
        }
        if byte == 0 {
            if bytes.is_empty() { return Err("empty texture directory".into()); }
            return Ok(std::path::PathBuf::from(String::from_utf8(bytes)
                .map_err(|_| "non-ASCII texture directory is unsupported")?));
        }
        if !byte.is_ascii() { return Err("non-ASCII texture directory is unsupported".into()); }
        bytes.push(byte);
    }
    Err("texture directory exceeds 1023 bytes".into())
}

unsafe fn renderer_engine_window(title: *const c_char, x: i32, y: i32) -> Result<rust_renderer_window::EngineWindow, String> {
    let [output, instance_ptr, proc_ptr] = RUST_WINDOW_INPUTS;
    let instance = renderer_read_word(instance_ptr as *const c_void)?;
    let procedure = renderer_read_word(proc_ptr as *const c_void)?;
    if output == 0 || instance == 0 || procedure == 0 || title.is_null() {
        return Err("null engine window input or title".into());
    }
    let mut bytes = Vec::new();
    for offset in 0..256 {
        let mut byte = 0u8;
        let mut count = 0;
        if ReadProcessMemory(GetCurrentProcess(), title.wrapping_add(offset).cast(),
            (&mut byte as *mut u8).cast(), 1, &mut count) == 0 || count != 1 {
            return Err("unreadable engine window title".into());
        }
        bytes.push(byte);
        if byte == 0 {
            return Ok(rust_renderer_window::EngineWindow {
                instance: instance as Handle, procedure: procedure as usize,
                output: output as *mut Handle, title: bytes, x, y,
            });
        }
    }
    Err("engine window title exceeds 255 bytes".into())
}

#[derive(Debug)]
struct RendererVideoSettings {
    width: i32,
    height: i32,
    fullscreen: i32,
    x: i32,
    y: i32,
    color: i32,
    depth: i32,
    alpha: i32,
    stencil: i32,
}

unsafe fn read_renderer_video_settings(find_address: u32) -> Result<RendererVideoSettings, String> {
    if find_address == 0 {
        return Err("null find_cvar callback".into());
    }
    let find: unsafe extern "C" fn(*const c_char) -> *const u8 =
        std::mem::transmute(find_address as usize);
    unsafe fn value(find: unsafe extern "C" fn(*const c_char) -> *const u8, name: &'static [u8]) -> Result<i32, String> {
        let cvar = find(name.as_ptr().cast());
        if cvar.is_null() {
            return Err(format!("missing cvar {}", String::from_utf8_lossy(&name[..name.len() - 1])));
        }
        let mut result = 0i32;
        let mut read = 0usize;
        if ReadProcessMemory(GetCurrentProcess(), cvar.wrapping_add(0x10).cast(),
            (&mut result as *mut i32).cast(), 4, &mut read) == 0 || read != 4 {
            return Err(format!("unreadable cvar {}", String::from_utf8_lossy(&name[..name.len() - 1])));
        }
        Ok(result)
    }
    let settings = RendererVideoSettings {
        fullscreen: value(find, b"vid_fullscreen\0")?,
        width: value(find, b"vid_width\0")?,
        height: value(find, b"vid_height\0")?,
        x: value(find, b"vid_xpos\0")?,
        y: value(find, b"vid_ypos\0")?,
        color: value(find, b"vid_colordepth\0")?,
        depth: value(find, b"vid_zdepth\0")?,
        alpha: value(find, b"vid_alphadepth\0")?,
        stencil: value(find, b"vid_stencildepth\0")?,
    };
    if !(1..=16384).contains(&settings.width) || !(1..=16384).contains(&settings.height)
        || [settings.color, settings.depth, settings.alpha, settings.stencil].iter().any(|v| !(0..=255).contains(v)) {
        return Err("invalid video dimensions or pixel depths".into());
    }
    Ok(settings)
}

// Isolated Wine test data has the same +0x10 integer field as engine cvars.
static SYNTHETIC_VIDEO_CVARS: [[i32; 5]; 9] = [
    [0, 0, 0, 0, 0], [0, 0, 0, 0, 800], [0, 0, 0, 0, 600],
    [0, 0, 0, 0, 20], [0, 0, 0, 0, 30], [0, 0, 0, 0, 32],
    [0, 0, 0, 0, 24], [0, 0, 0, 0, 8], [0, 0, 0, 0, 8],
];

unsafe extern "C" fn synthetic_find_video_cvar(name: *const c_char) -> *const u8 {
    let names: [&[u8]; 9] = [b"vid_fullscreen", b"vid_width", b"vid_height", b"vid_xpos",
        b"vid_ypos", b"vid_colordepth", b"vid_zdepth", b"vid_alphadepth", b"vid_stencildepth"];
    let name = CStr::from_ptr(name).to_bytes();
    if name == b"gl_TextureFilter" {
        if std::env::var_os("SHINE_TEST_RUST_RENDERER_DUPLICATE_FILTER").is_some() {
            return SYNTHETIC_VIDEO_CVARS[0].as_ptr().cast();
        }
        if SYNTHETIC_FILTER_REGISTERED {
            return ptr::addr_of!(RUST_FILTER_CVAR).cast();
        }
    }
    if std::env::var_os("SHINE_TEST_RUST_RENDERER_MISSING_CVAR").is_some() && name == b"vid_height" {
        return ptr::null();
    }
    names.iter().position(|candidate| *candidate == name)
        .map_or(ptr::null(), |i| SYNTHETIC_VIDEO_CVARS[i].as_ptr().cast())
}

unsafe extern "C" fn synthetic_register_cvar(cvar: *mut shine_launcher::rendogl_abi::factory::CvarDescriptor32) {
    (*cvar).current_string = if std::env::var_os("SHINE_TEST_RUST_RENDERER_BAD_FILTER").is_some() {
        b"invalid\0".as_ptr() as u32
    } else { (*cvar).default_string };
    SYNTHETIC_FILTER_REGISTERED = true;
}

unsafe extern "C" fn rust_renderer_unimplemented() -> ! {
    if unsafe_renderer_return_enabled() {
        log("Rust renderer: engine called an unimplemented virtual method; aborting unsafe experiment");
        std::process::abort();
    }
    log("Rust renderer: called unimplemented virtual method or model callback; terminating");
    ExitProcess(1)
}

// Each vtable entry needs a distinct target: a shared trap cannot recover the
// slot from the return address. These never return, so they do not guess the
// missing method's arguments or stack cleanup convention.
unsafe extern "C" fn rust_renderer_missing_slot<const SLOT: usize>() -> ! {
    log(&format!("Rust renderer: unimplemented virtual method slot +{:#05x}; aborting before returning to engine", SLOT * 4));
    std::process::abort()
}

macro_rules! renderer_missing_slots {
    ($($slot:literal),* $(,)?) => {
        [$(rust_renderer_missing_slot::<$slot> as unsafe extern "C" fn() -> !),*]
    };
}

const RENDERER_MISSING_SLOTS: [unsafe extern "C" fn() -> !; 0x15c / 4] = renderer_missing_slots![
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
    16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
    32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47,
    48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63,
    64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79,
    80, 81, 82, 83, 84, 85, 86,
];

// RendOGL 0x20049d80: MOV EAX,[ECX+0x4398]; RET. The experimental
// initializer must not set this flag merely because it retained a context:
// the original sets it only after its full initialization, including fonts.
unsafe extern "thiscall" fn rust_renderer_windows_gl_initialized(this: *mut c_void) -> u32 {
    ptr::read_unaligned(this.cast::<u8>().add(0x4398).cast::<u32>())
}

// RendOGL's factory writes 4 to a DLL global before returning the renderer;
// slot +0x38 reads it. Its semantic meaning is not established.
unsafe extern "thiscall" fn rust_renderer_factory_value(_this: *mut c_void) -> u32 {
    4
}

// Slot +0xdc is thiscall(width, height, bpp, out_width, out_height) -> i32, RET 0x14.
unsafe extern "thiscall" fn rust_renderer_create_dynamic_texture(
    _this: *mut c_void,
    width: i32,
    height: i32,
    _bpp: u32,
    out_width: *mut i32,
    out_height: *mut i32,
) -> i32 {
    if width <= 0 || height <= 0 {
        return 0;
    }
    let w = width as u32;
    let h = height as u32;
    if !out_width.is_null() {
        ptr::write_unaligned(out_width, width);
    }
    if !out_height.is_null() {
        ptr::write_unaligned(out_height, height);
    }
    let source = shine_launcher::renderer::formats::resource::ArchivedTexture {
        width: w,
        height: h,
        payload_format: 2,
        pixels: vec![[0, 0, 0, 255]; (w as usize) * (h as usize)],
        indexed: None,
        compressed: None,
    };
    let result = RUST_ENGINE_CONTEXT.with(|slot| {
        let mut slot = slot.try_borrow_mut().map_err(|_| "reentrant renderer context".to_string())?;
        let context = slot.as_mut().ok_or("no renderer context for dynamic texture")?;
        RUST_OWNED_TEXTURES.with(|storage| {
            let mut storage = storage.try_borrow_mut().map_err(|_| "reentrant texture storage".to_string())?;
            if storage.is_empty() {
                storage.push(None);
            }
            let index = storage
                .iter()
                .enumerate()
                .skip(1)
                .find(|(_, entry)| entry.is_none())
                .map(|(i, _)| i)
                .unwrap_or(storage.len());
            if index >= shine_launcher::rendogl_abi::registry::TEXTURE_SLOTS {
                return Err("texture registry full".to_string());
            }
            let name = format!("__dynamic_tex_{index}").into_bytes();
            let handle = context.upload_registry_texture(&source)?;
            let record = Box::new(
                shine_launcher::rendogl_abi::registry::TextureRecord32::from_source(
                    &name, index as u32, handle, w, h, 2, 0x0003, 0,
                )
                .map_err(str::to_string)?,
            );
            let record_address = (&*record as *const shine_launcher::rendogl_abi::registry::TextureRecord32) as u32;
            let rgba = vec![0u8; (w as usize) * (h as usize) * 4].into_boxed_slice();
            let entry = Some(OwnedRendererTexture {
                name,
                record,
                _alpha: None,
                rgba,
                persistent: false,
            });
            if index < storage.len() {
                storage[index] = entry;
            } else {
                storage.push(entry);
            }
            let registry = ptr::addr_of_mut!(RUST_TEXTURE_REGISTRY);
            (*registry).items[index] = record_address;
            (*registry).high_water = storage.len() as i32;
            Ok(index as i32)
        })
    });
    match result {
        Ok(idx) => {
            log(&format!("Rust renderer: +0x0dc create_dynamic_texture({width}x{height} bpp={_bpp}) -> index={idx}"));
            idx
        }
        Err(err) => {
            log(&format!("Rust renderer: +0x0dc create_dynamic_texture({width}x{height}) failed: {err}"));
            0
        }
    }
}

// Slot +0xe0 is thiscall(index) -> (), RET 4.
unsafe extern "thiscall" fn rust_renderer_destroy_dynamic_texture(
    _this: *mut c_void,
    index: i32,
) {
    if index <= 0 {
        return;
    }
    let idx = index as usize;
    let gl_handle = RUST_OWNED_TEXTURES.with(|storage| {
        let Ok(mut storage) = storage.try_borrow_mut() else {
            return 0;
        };
        if idx >= storage.len() {
            return 0;
        }
        let handle = storage[idx].as_ref().map_or(0, |t| t.record.gl_handle);
        storage[idx] = None;
        let registry = ptr::addr_of_mut!(RUST_TEXTURE_REGISTRY);
        if idx < (*registry).items.len() {
            (*registry).items[idx] = 0;
        }
        handle
    });
    if gl_handle != 0 {
        RUST_ENGINE_CONTEXT.with(|slot| {
            if let Ok(mut slot) = slot.try_borrow_mut() {
                if let Some(context) = slot.as_mut() {
                    context.delete_registry_texture(gl_handle);
                }
            }
        });
    }
}

// Slot +0xe4 is thiscall(index, bit_depth, pixels) -> (), RET 0xc.
unsafe extern "thiscall" fn rust_renderer_upload_dynamic_texture(
    _this: *mut c_void,
    index: i32,
    bit_depth: u32,
    pixels: *const u8,
) {
    static LOGGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !LOGGED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        log(&format!("Rust renderer: +0x0e4 upload_dynamic_texture(index={index}, bit_depth={bit_depth}, null={})", pixels.is_null()));
    }
    if index <= 0 || pixels.is_null() {
        return;
    }
    let idx = index as usize;
    RUST_OWNED_TEXTURES.with(|storage| {
        let Ok(mut storage) = storage.try_borrow_mut() else {
            return;
        };
        let Some(Some(texture)) = storage.get_mut(idx) else {
            return;
        };
        let w = texture.record.width as usize;
        let h = texture.record.height as usize;
        let handle = texture.record.gl_handle;
        if w == 0 || h == 0 || handle == 0 || texture.rgba.len() != w * h * 4 {
            return;
        }
        let bytes_per_pixel = match bit_depth {
            16 => 2usize,
            24 => 3usize,
            32 => 4usize,
            _ => return,
        };
        let src_stride = (w * bytes_per_pixel + 3) & !3;
        for dst_y in 0..h {
            let src_y = h - 1 - dst_y;
            let row = std::slice::from_raw_parts(pixels.add(src_y * src_stride), w * bytes_per_pixel);
            let dst_row = &mut texture.rgba[dst_y * w * 4..(dst_y + 1) * w * 4];
            match bit_depth {
                24 => {
                    for x in 0..w {
                        let s = x * 3;
                        let d = x * 4;
                        dst_row[d] = row[s + 2];
                        dst_row[d + 1] = row[s + 1];
                        dst_row[d + 2] = row[s];
                        dst_row[d + 3] = 255;
                    }
                }
                32 => {
                    for x in 0..w {
                        let s = x * 4;
                        let d = x * 4;
                        dst_row[d] = row[s + 2];
                        dst_row[d + 1] = row[s + 1];
                        dst_row[d + 2] = row[s];
                        dst_row[d + 3] = 255;
                    }
                }
                16 => {
                    for x in 0..w {
                        let px = u16::from_le_bytes([row[x * 2], row[x * 2 + 1]]);
                        let r = (((px >> 10) & 0x1f) * 255 / 31) as u8;
                        let g = (((px >> 5) & 0x1f) * 255 / 31) as u8;
                        let b = ((px & 0x1f) * 255 / 31) as u8;
                        let d = x * 4;
                        dst_row[d] = r;
                        dst_row[d + 1] = g;
                        dst_row[d + 2] = b;
                        dst_row[d + 3] = 255;
                    }
                }
                _ => {}
            }
        }
        RUST_ENGINE_CONTEXT.with(|slot| {
            if let Ok(mut slot) = slot.try_borrow_mut() {
                if let Some(context) = slot.as_mut() {
                    let _ = context.update_registry_texture(handle, w as u32, h as u32, &texture.rgba);
                }
            }
        });
    });
}

// Slot +0xf4 forwards four stack words and returns with RET 0x10.
unsafe extern "thiscall" fn rust_renderer_effector_pending(
    _this: *mut c_void, name: *const u8, selector: i32, media_type: i32, flags: u32,
) -> *mut c_void {
    let mut bytes = Vec::new();
    let mut status = if name.is_null() { "null" } else { "unterminated" };
    if !name.is_null() {
        for i in 0..64usize {
            let mut value = 0u8;
            let mut read = 0usize;
            if ReadProcessMemory(GetCurrentProcess(), name.wrapping_add(i).cast(),
                (&mut value as *mut u8).cast(), 1, &mut read) == 0 || read != 1 {
                status = "unreadable";
                break;
            }
            if value == 0 { status = "terminated"; break; }
            bytes.push(if value.is_ascii_graphic() || value == b' ' { value } else { b'?' });
        }
    }
    let synthetic_trap = std::env::var_os("SHINE_RUST_RENDERER_TRAP").as_deref()
        == Some(std::ffi::OsStr::new("1"));
    if !unsafe_renderer_return_enabled() || (synthetic_trap && RUST_TEXTURE_DIRECTORY == 0) {
        if status == "terminated" && bytes.eq_ignore_ascii_case(b"Cursor")
            && selector == -1 && media_type == 6 && flags == 0 {
            let prepared = renderer_texture_directory(RUST_TEXTURE_DIRECTORY)
                .and_then(|directory| shine_launcher::renderer::formats::effector::load_cursor_source(&directory))
                .and_then(|(material, source)| RUST_ENGINE_CONTEXT.with(|slot| {
                    let mut slot = slot.try_borrow_mut().map_err(|_| "reentrant renderer context".to_string())?;
                    let context = slot.as_mut().ok_or("no renderer context on effector thread")?;
                    register_renderer_texture(context, material.texture, &source)
                }));
            match prepared {
                Ok(index) => log(&format!("Rust renderer: Cursor script validated and texture registered at index {index}; effector object still unavailable")),
                Err(error) => log(&format!("Rust renderer: Cursor preparation failed: {error}")),
            }
        }
        log(&format!("Rust renderer: unimplemented effector slot +0x0f4 name=\"{}\" name_status={} selector={} media_type={} flags={:#x}; aborting before returning an invalid effector",
            String::from_utf8_lossy(&bytes), status, selector, media_type, flags));
        std::process::abort()
    }
    if status != "terminated" {
        log(&format!("Rust renderer: effector +0x0f4 invalid name status={status}; aborting"));
        std::process::abort();
    }
    let existing = RUST_OWNED_EFFECTORS.with(|slot| {
        let storage = slot.borrow();
        storage.iter().flatten().find(|entry| {
            entry.name.eq_ignore_ascii_case(&bytes)
                && entry.media_type == media_type
                && entry.selector == selector
        }).map(|entry| (&*entry.record as *const shine_launcher::rendogl_abi::registry::EffectorRecord32) as *mut c_void)
    });
    if let Some(ptr) = existing {
        return ptr;
    }
    let resolved = resolve_and_register_ui_effector(&bytes, selector, media_type);
    match resolved {
        Ok(ptr) => ptr,
        Err(error) => {
            log(&format!("Rust renderer: effector +0x0f4 name=\"{}\" selector={} media_type={} flags={:#x} failed: {error}; aborting",
                String::from_utf8_lossy(&bytes), selector, media_type, flags));
            std::process::abort();
        }
    }
}

unsafe fn resolve_and_register_ui_effector(
    name: &[u8], selector: i32, media_type: i32,
) -> Result<*mut c_void, String> {
    let tex_dir = renderer_texture_directory(RUST_TEXTURE_DIRECTORY)?;
    let data_dir = tex_dir.parent().ok_or("texture directory has no parent")?;
    let name_str = std::str::from_utf8(name).map_err(|_| "non-utf8 effector name".to_string())?;
    let script_tokens = RUST_EFFECTOR_SCRIPTS.with(|slot| -> Result<Option<Vec<String>>, String> {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            *slot = Some(shine_launcher::renderer::formats::effector::EffectorScriptIndex::scan_directory(data_dir)?);
        }
        Ok(slot.as_ref().and_then(|idx| idx.get(name_str).map(|s| s.to_vec())))
    })?;
    let (ui_state, flags) = if let Some(tokens) = script_tokens {
        let parsed = shine_launcher::renderer::formats::effector::parse_ui_effector_body(&tokens)
            .map_err(|e| format!("parse effector '{name_str}': {e}"))?;
        if !parsed.client_effects.is_empty() {
            log(&format!("Rust renderer: effector '{name_str}' retains {} ClientEffect sections but does not execute them",
                parsed.client_effects.len()));
        }
        (parsed, 0u32)
    } else {
        let fallback = shine_launcher::renderer::formats::effector::ParsedUiEffector {
            cull_mode: 2,
            no_mipmaps: true,
            sort_order: 3,
            texture_name: Some(name.to_vec()),
            blend_enabled: true,
            blend_src: 0x0302,
            blend_dst: 0x0303,
            no_depth_test: true,
            rgb_from_client: true,
            alpha_from_client: true,
            ..Default::default()
        };
        (fallback, 0x10000u32)
    };
    let (tex_handle, base_w, base_h, extra_handles, tex_w, tex_h) = RUST_ENGINE_CONTEXT.with(|slot| {
        let mut slot = slot.try_borrow_mut().map_err(|_| "reentrant renderer context".to_string())?;
        let context = slot.as_mut().ok_or("no renderer context on effector thread")?;
        let (h, bw, bh) = resolve_named_texture_for_context(context, ui_state.texture_name.as_ref(), flags)?;
        let (mut w, mut hh) = (bw, bh);
        let mut extras = Vec::with_capacity(ui_state.extra_layers.len());
        for layer in &ui_state.extra_layers {
            let (eh, ew, ehh) = resolve_named_texture_for_context(context, layer.texture_name.as_ref(), flags)?;
            w = w.max(ew);
            hh = hh.max(ehh);
            extras.push((eh, ew, ehh));
        }
        Ok::<_, String>((h, bw, bh, extras, w, hh))
    })?;
    RUST_OWNED_EFFECTORS.with(|slot| {
        let mut storage = slot.borrow_mut();
        let index = storage.iter().position(|e| e.is_none()).unwrap_or_else(|| {
            storage.push(None);
            storage.len() - 1
        });
        if index >= 0x5ff {
            return Err("normal effector limit reached".to_string());
        }
        let vtable = ptr::addr_of!(RUST_EFFECTOR_VTABLE) as u32;
        let record = Box::new(
            shine_launcher::rendogl_abi::registry::EffectorRecord32::new(
                vtable, index as i32, media_type, name, selector,
                ui_state.cull_mode, ui_state.sort_order, flags,
            ).map_err(str::to_string)?,
        );
        let record_addr = (&*record as *const shine_launcher::rendogl_abi::registry::EffectorRecord32) as u32;
        RUST_EFFECTOR_TABLE[index] = record_addr;
        if RUST_EFFECTOR_HEADER.count_candidate <= index as i32 {
            RUST_EFFECTOR_HEADER.count_candidate = (index + 1) as i32;
        }
        log(&format!(
            "Rust renderer: effector +0xf4 index={} name=\"{}\" flags={:#x} tex={}x{} gl={} blend={}({:#x},{:#x})",
            index,
            String::from_utf8_lossy(name),
            flags,
            tex_w,
            tex_h,
            tex_handle,
            ui_state.blend_enabled,
            ui_state.blend_src,
            ui_state.blend_dst,
        ));
        storage[index] = Some(OwnedRendererEffector {
            name: name.to_vec(),
            media_type,
            selector,
            record,
            ui_state,
            texture_gl_handle: tex_handle,
            base_tex_width: base_w,
            base_tex_height: base_h,
            extra_layer_handles: extra_handles,
            texture_width: tex_w,
            texture_height: tex_h,
        });
        Ok(record_addr as *mut c_void)
    })
}

unsafe fn lookup_registered_texture_info(name: &[u8]) -> Result<(u32, i32, i32), String> {
    RUST_OWNED_TEXTURES.with(|slot| {
        let storage = slot.borrow();
        let tex = storage.iter().flatten().find(|t| t.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| format!("missing registered texture {}", String::from_utf8_lossy(name)))?;
        Ok((tex.record.gl_handle, tex.record.width as i32, tex.record.height as i32))
    })
}

unsafe fn lookup_registered_texture_by_index(index: usize) -> Result<(u32, i32, i32), String> {
    RUST_OWNED_TEXTURES.with(|slot| {
        let storage = slot.borrow();
        let tex = storage.get(index).and_then(|t| t.as_ref()).ok_or("texture index out of bounds")?;
        Ok((tex.record.gl_handle, tex.record.width as i32, tex.record.height as i32))
    })
}

unsafe extern "thiscall" fn rust_renderer_prebind_registry_textures(_this: *mut c_void) {
    static LOGGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !LOGGED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        log("Rust renderer: entered +0x0f0 prebind_registry_textures");
    }
}

unsafe extern "thiscall" fn rust_renderer_queue_indexed_effector_triangle_fan(
    _this: *mut c_void,
    effector_index: i32,
    vertex_count: i32,
    vertices: *const u8,
) {
    static LOGGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !LOGGED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        log(&format!(
            "Rust renderer: entered +0x108 queue_indexed_effector_triangle_fan idx={effector_index} verts={vertex_count} ptr={:p}",
            vertices
        ));
    }
}

unsafe extern "C" fn rust_renderer_noop_draw_routine() {}

unsafe extern "thiscall" fn rust_renderer_get_effector_draw_routine_by_mode(
    _this: *mut c_void, mode: u32,
) -> *const c_void {
    if mode <= 6 {
        rust_renderer_noop_draw_routine as *const () as *const c_void
    } else {
        ptr::null()
    }
}

unsafe extern "thiscall" fn rust_renderer_get_global_pointer(_this: *mut c_void, id: i32) -> *mut c_void {
    static mut RUST_GLOBAL_7_STATE: [u32; 0x90 / 4] = [0; 0x90 / 4];
    match id {
        7 => ptr::addr_of_mut!(RUST_GLOBAL_7_STATE).cast::<c_void>(),
        _ => {
            log(&format!("Rust renderer: +0x148 get_global_pointer id={id} returning null"));
            ptr::null_mut()
        }
    }
}

unsafe extern "thiscall" fn rust_renderer_effector_clone(_this: *mut c_void, effector: *mut c_void) -> *mut c_void {
    if effector.is_null() {
        return ptr::null_mut();
    }
    let src_index = (*(effector as *const shine_launcher::rendogl_abi::registry::EffectorRecord32)).index;
    RUST_OWNED_EFFECTORS.with(|slot| {
        let mut storage = slot.borrow_mut();
        let Some(src) = storage.get(src_index as usize).and_then(|e| e.as_ref()).cloned() else {
            return ptr::null_mut();
        };
        let index = storage.iter().position(|e| e.is_none()).unwrap_or_else(|| {
            storage.push(None);
            storage.len() - 1
        });
        if index >= shine_launcher::rendogl_abi::registry::EFFECTOR_SLOTS {
            return ptr::null_mut();
        }
        let mut cloned = src;
        cloned.record.index = index as i32;
        let record_addr = (&*cloned.record as *const shine_launcher::rendogl_abi::registry::EffectorRecord32) as u32;
        RUST_EFFECTOR_TABLE[index] = record_addr;
        if RUST_EFFECTOR_HEADER.count_candidate <= index as i32 {
            RUST_EFFECTOR_HEADER.count_candidate = (index + 1) as i32;
        }
        storage[index] = Some(cloned);
        record_addr as *mut c_void
    })
}

unsafe extern "thiscall" fn rust_renderer_effector_delete(_this: *mut c_void, effector: *mut c_void) {
    if effector.is_null() {
        return;
    }
    let index = (*(effector as *const shine_launcher::rendogl_abi::registry::EffectorRecord32)).index;
    if (0..shine_launcher::rendogl_abi::registry::EFFECTOR_SLOTS as i32).contains(&index) {
        RUST_EFFECTOR_TABLE[index as usize] = 0;
        RUST_OWNED_EFFECTORS.with(|slot| {
            let mut storage = slot.borrow_mut();
            if let Some(entry) = storage.get_mut(index as usize) {
                *entry = None;
            }
        });
    }
}

unsafe extern "thiscall" fn rust_renderer_queue_effect_quad(
    this: *mut c_void,
    effector: *mut c_void,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    rgba: *const f32,
) -> u32 {
    if effector.is_null() || rgba.is_null() {
        return 0;
    }
    let dst = [x, y, width, height];
    let mut src = [0, 0, -1, -1];
    rust_renderer_queue_partial_effector_quad(
        this,
        effector,
        dst.as_ptr(),
        src.as_mut_ptr(),
        rgba,
        0.0,
        0.0,
    )
}

unsafe extern "thiscall" fn rust_renderer_draw_effector_quad_by_index(
    this: *mut c_void,
    index: i32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    rgba: *const f32,
) -> u32 {
    let effector = if (0..shine_launcher::rendogl_abi::registry::EFFECTOR_SLOTS as i32).contains(&index) {
        RUST_EFFECTOR_TABLE[index as usize] as *mut c_void
    } else {
        ptr::null_mut()
    };
    rust_renderer_queue_effect_quad(this, effector, x, y, width, height, rgba)
}

// RendOGL 0x2004bc30: resolve the name through +0xf4, then forward to +0x8c.
unsafe extern "thiscall" fn rust_renderer_draw_effector_quad_by_name(
    this: *mut c_void,
    name: *const u8,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    rgba: *const f32,
) -> u32 {
    let effector = rust_renderer_effector_pending(this, name, -1, 6, 0);
    rust_renderer_queue_effect_quad(this, effector, x, y, width, height, rgba)
}

unsafe extern "thiscall" fn rust_renderer_queue_partial_effector_quad_by_index(
    this: *mut c_void, index: i32, dst_rect: *const i32, src_rect: *mut i32, rgba: *const f32,
) {
    let effector = if (0..shine_launcher::rendogl_abi::registry::EFFECTOR_SLOTS as i32).contains(&index) {
        RUST_EFFECTOR_TABLE[index as usize] as *mut c_void
    } else {
        ptr::null_mut()
    };
    rust_renderer_queue_partial_effector_quad(this, effector, dst_rect, src_rect, rgba, 0.0, 0.0);
}

unsafe extern "thiscall" fn rust_renderer_queue_partial_effector_quad(
    _this: *mut c_void,
    effector: *mut c_void,
    dst_rect: *const i32,
    src_rect: *mut i32,
    rgba: *const f32,
    scale_u: f32,
    scale_v: f32,
) -> u32 {
    if effector.is_null() || dst_rect.is_null() || src_rect.is_null() || rgba.is_null() {
        return 0;
    }
    let rec = &*(effector as *const shine_launcher::rendogl_abi::registry::EffectorRecord32);
    let index = rec.index;
    let sort_key = rec.render_sort_key;
    let (tex_w, tex_h) = RUST_OWNED_EFFECTORS.with(|slot| {
        let storage = slot.borrow();
        storage.get(index as usize).and_then(|e| e.as_ref())
            .map_or((64, 64), |e| (e.texture_width, e.texture_height))
    });
    let dst = ptr::read_unaligned(dst_rect.cast::<[i32; 4]>());
    let mut src = ptr::read_unaligned(src_rect.cast::<[i32; 4]>());
    let color = ptr::read_unaligned(rgba.cast::<[f32; 4]>());
    static mut LOGGED_QUAD_INDICES: [bool; 0x600] = [false; 0x600];
    if (0..0x600).contains(&index) && !LOGGED_QUAD_INDICES[index as usize] {
        LOGGED_QUAD_INDICES[index as usize] = true;
        let name_str = String::from_utf8_lossy(&rec.name).trim_end_matches('\0').to_string();
        log(&format!(
            "Rust renderer: +0x98 first quad index={} name=\"{}\" dst={:?} src={:?} rgba={:?} scale=({},{})",
            index, name_str, dst, src, color, scale_u, scale_v
        ));
    }
    let queued = RUST_UI_QUAD_QUEUE.with(|slot| {
        slot.borrow_mut().push_effect_quad(
            index as usize, sort_key, tex_w, tex_h, dst, &mut src, color, scale_u, scale_v,
        )
    });
    if let Err(error) = queued {
        log(&format!("Rust renderer: queue partial effect quad failed: {error}"));
        return 1;
    }
    ptr::write_unaligned(src_rect.cast::<[i32; 4]>(), src);
    1
}

unsafe extern "thiscall" fn rust_renderer_reset_render_queue(_this: *mut c_void) {
    static LOGGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !LOGGED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        log("Rust renderer: entered +0x0a0 reset_render_queue");
    }
    RUST_UI_QUAD_QUEUE.with(|slot| slot.borrow_mut().clear());
}

unsafe fn resolve_named_texture_for_context(
    context: &mut rust_renderer_window::WindowContext,
    texture_name: Option<&Vec<u8>>,
    flags: u32,
) -> Result<(u32, i32, i32), String> {
    let tex_dir = renderer_texture_directory(RUST_TEXTURE_DIRECTORY)?;
    match texture_name {
        None => lookup_registered_texture_info(b"T00/white"),
        Some(tex_name) => {
            if let Some(normalized) = shine_launcher::renderer::formats::resource::normalize_archive_texture_name(tex_name) {
                match shine_launcher::renderer::formats::resource::load_named_texture_source(
                    &tex_dir, &normalized, 32 * 1024 * 1024, 32 * 1024 * 1024,
                ) {
                    Ok(source) => {
                        let idx = register_renderer_texture(context, &normalized, &source)?;
                        lookup_registered_texture_by_index(idx as usize)
                    }
                    Err(error) => {
                        if flags & 0x10000 == 0 {
                            log(&format!(
                                "Rust renderer: effector texture \"{}\" missing ({error}); falling back to T00/white",
                                String::from_utf8_lossy(tex_name)
                            ));
                        }
                        let (handle, _, _) = lookup_registered_texture_info(b"T00/white")?;
                        Ok((handle, 64, 64))
                    }
                }
            } else if flags & 0x10000 != 0 {
                let (handle, _, _) = lookup_registered_texture_info(b"T00/white")?;
                Ok((handle, 64, 64))
            } else {
                Err(format!("unsupported effector texture name {}", String::from_utf8_lossy(tex_name)))
            }
        }
    }
}

unsafe extern "thiscall" fn rust_renderer_sort_and_render_queued_effectors(
    this: *mut c_void, sort_flag: i32,
) {
    let items = RUST_UI_QUAD_QUEUE.with(|slot| slot.borrow_mut().drain(sort_flag));
    static LOGGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !LOGGED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        log(&format!("Rust renderer: entered +0x0a4 sort_and_render_queued_effectors items={}", items.len()));
    }
    if items.is_empty() {
        return;
    }
    let width = if this.is_null() { 800 } else { ptr::read_unaligned(this.cast::<u8>().add(4).cast::<i32>()) };
    let height = if this.is_null() { 600 } else { ptr::read_unaligned(this.cast::<u8>().add(8).cast::<i32>()) };
    let result = RUST_ENGINE_CONTEXT.with(|ctx_slot| {
        let mut ctx_slot = ctx_slot.borrow_mut();
        let context = ctx_slot.as_mut().ok_or_else(|| "no context on UI flush thread".to_string())?;
        context.set_orthographic_2d_viewport(width, height)?;
        let exact_layer_uv = std::env::var_os("SHINE_RUST_RENDERER_EXACT_LAYER_UV").as_deref()
            == Some(std::ffi::OsStr::new("1"));
        RUST_OWNED_EFFECTORS.with(|eff_slot| {
            let mut effectors = eff_slot.borrow_mut();
            static START_TIME: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
            let start = START_TIME.get_or_init(std::time::Instant::now);
            let time_secs = start.elapsed().as_secs_f32();
            for quad in &items {
                if let Some(Some(eff)) = effectors.get_mut(quad.effector_index) {
                    if eff.texture_gl_handle == 0 {
                        let (handle, bw, bh) = resolve_named_texture_for_context(
                            context,
                            eff.ui_state.texture_name.as_ref(),
                            eff.record.flags,
                        )?;
                        let (mut w, mut h) = (bw, bh);
                        let mut extras = Vec::with_capacity(eff.ui_state.extra_layers.len());
                        for layer in &eff.ui_state.extra_layers {
                            let (eh, ew, eh_h) = resolve_named_texture_for_context(
                                context,
                                layer.texture_name.as_ref(),
                                eff.record.flags,
                            )?;
                            w = w.max(ew);
                            h = h.max(eh_h);
                            extras.push((eh, ew, eh_h));
                        }
                        eff.texture_gl_handle = handle;
                        eff.base_tex_width = bw;
                        eff.base_tex_height = bh;
                        eff.extra_layer_handles = extras;
                        eff.texture_width = w;
                        eff.texture_height = h;
                    }
                    context.draw_ui_quad(
                        (eff.texture_gl_handle, eff.base_tex_width, eff.base_tex_height),
                        &eff.extra_layer_handles,
                        (eff.texture_width, eff.texture_height),
                        exact_layer_uv,
                        &eff.ui_state,
                        quad,
                        time_secs,
                    )?;
                }
            }
            Ok::<(), String>(())
        })
    });
    if let Err(error) = result {
        log(&format!("Rust renderer: UI quad flush failed: {error}; aborting"));
        std::process::abort();
    }
}

unsafe fn load_renderer_fonts(renderer: *mut c_void) -> Result<(), String> {
    if renderer.is_null() {
        return Err("null renderer in load_renderer_fonts".into());
    }
    let tex_dir = renderer_texture_directory(RUST_TEXTURE_DIRECTORY)?;
    let data_dir = tex_dir.parent().ok_or("texture directory has no parent")?;
    let system_dir = data_dir.join("System");
    let fonts: [(&[u8], &str); 4] = [
        (b"Font_medium", "font_medium.ofs"),
        (b"Font_large", "font_large.ofs"),
        (b"Font_Menu", "font_menu.ofs"),
        (b"Font_BoldMenu", "font_boldmenu.ofs"),
    ];
    let mut loaded = 0usize;
    for (slot_idx, (font_name, ofs_file)) in fonts.iter().enumerate() {
        let eff_ptr = resolve_and_register_ui_effector(font_name, -1, 6)?;
        let eff_rec = &*(eff_ptr as *const shine_launcher::rendogl_abi::registry::EffectorRecord32);
        let mut slot = shine_launcher::renderer::formats::font::FontSlot32::default();
        slot.slot_index = slot_idx as i32;
        slot.name[..font_name.len()].copy_from_slice(font_name);
        if eff_rec.flags & 0x10000 == 0 {
            slot.effector = eff_ptr as u32;
            let ofs_path = system_dir.join(ofs_file);
            if let Ok(bytes) = std::fs::read(&ofs_path) {
                if let Ok(metrics) = shine_launcher::renderer::formats::font::FontMetrics::parse(&bytes) {
                    let (tex_w, tex_h) = RUST_OWNED_EFFECTORS.with(|eff_slot| {
                        let storage = eff_slot.borrow();
                        storage.get(eff_rec.index as usize).and_then(|e| e.as_ref())
                            .map_or((256, 256), |e| (e.texture_width.max(1), e.texture_height.max(1)))
                    });
                    slot.inv_tex_width = 1.0 / tex_w as f32;
                    slot.inv_tex_height = 1.0 / tex_h as f32;
                    slot.line_height = metrics.first_metric_word_6().unwrap_or(0) as i32;
                    slot.glyph_count = metrics.glyphs.len() as i32;
                    for (i, g) in metrics.glyphs.iter().enumerate().take(255) {
                        slot.glyphs[i] = shine_launcher::renderer::formats::font::FontGlyph32 {
                            x: i16::from_le_bytes([g[0], g[1]]),
                            y: i16::from_le_bytes([g[2], g[3]]),
                            width: i16::from_le_bytes([g[4], g[5]]),
                            height: i16::from_le_bytes([g[6], g[7]]),
                        };
                    }
                    loaded += 1;
                }
            }
        }
        let dst = renderer.cast::<u8>().add(0x38 + slot_idx * std::mem::size_of::<shine_launcher::renderer::formats::font::FontSlot32>());
        ptr::write_unaligned(dst.cast::<shine_launcher::renderer::formats::font::FontSlot32>(), slot);
    }
    ptr::write_unaligned(renderer.cast::<u8>().add(0x42fc).cast::<i32>(), 0);
    if loaded == 0 {
        return Err("no .ofs font metrics loaded".into());
    }
    log(&format!("Rust renderer: loaded {loaded} font metric slots"));
    Ok(())
}

unsafe extern "thiscall" fn rust_renderer_select_font_index(this: *mut c_void, index: i32) {
    if this.is_null() {
        return;
    }
    let clamped = if (0..=3).contains(&index) { index } else { 0 };
    ptr::write_unaligned(this.cast::<u8>().add(0x42fc).cast::<i32>(), clamped);
}

unsafe extern "thiscall" fn rust_renderer_get_font_index(this: *mut c_void) -> i32 {
    if this.is_null() {
        return 0;
    }
    ptr::read_unaligned(this.cast::<u8>().add(0x42fc).cast::<i32>())
}

unsafe extern "thiscall" fn rust_renderer_get_selected_font_slot(this: *mut c_void) -> *mut c_void {
    let idx = rust_renderer_get_font_index(this).clamp(0, 3) as usize;
    this.cast::<u8>().add(0x38 + idx * std::mem::size_of::<shine_launcher::renderer::formats::font::FontSlot32>()).cast()
}

unsafe extern "thiscall" fn rust_renderer_get_font_glyph_size(
    this: *mut c_void, ch: i32, out_w: *mut i32, out_h: *mut i32,
) {
    if this.is_null() || out_w.is_null() || out_h.is_null() {
        return;
    }
    let slot_ptr = rust_renderer_get_selected_font_slot(this)
        .cast::<shine_launcher::renderer::formats::font::FontSlot32>();
    let slot = &*slot_ptr;
    let glyph_idx = (ch - 0x21).clamp(0, (slot.glyph_count - 1).max(0)) as usize;
    let glyph = slot.glyphs.get(glyph_idx).copied().unwrap_or_default();
    ptr::write_unaligned(out_w, glyph.width as i32);
    ptr::write_unaligned(out_h, glyph.height as i32);
}

unsafe extern "thiscall" fn rust_renderer_get_font_glyph_width(this: *mut c_void, ch: i32) -> i32 {
    if this.is_null() {
        return 0;
    }
    let slot_ptr = rust_renderer_get_selected_font_slot(this)
        .cast::<shine_launcher::renderer::formats::font::FontSlot32>();
    let slot = &*slot_ptr;
    let glyph_idx = (ch - 0x21).clamp(0, (slot.glyph_count - 1).max(0)) as usize;
    slot.glyphs.get(glyph_idx).map_or(0, |g| g.width as i32)
}

unsafe extern "thiscall" fn rust_renderer_get_font_glyph_height(this: *mut c_void, ch: i32) -> i32 {
    if this.is_null() {
        return 0;
    }
    let slot_ptr = rust_renderer_get_selected_font_slot(this)
        .cast::<shine_launcher::renderer::formats::font::FontSlot32>();
    let slot = &*slot_ptr;
    let glyph_idx = (ch - 0x21).clamp(0, (slot.glyph_count - 1).max(0)) as usize;
    slot.glyphs.get(glyph_idx).map_or(0, |g| g.height as i32)
}

static mut RUST_FONT_LINE_PTRS: [usize; 64] = [0; 64];
static mut RUST_FONT_LINE_BUF: [u8; 4096] = [0; 4096];
static mut RUST_WRAP_LINE_PTRS: [usize; 64] = [0; 64];
static mut RUST_WRAP_LINE_BUF: [u8; 4096] = [0; 4096];

unsafe fn wrap_font_text_into(
    this: *mut c_void,
    text: *const c_char,
    font_index: i32,
    start_x: i32,
    ptrs: &mut [usize; 64],
    buf: &mut [u8; 4096],
    out_width: *mut i32,
    out_height: *mut i32,
) -> *const *const c_char {
    ptrs.fill(0);
    if this.is_null() || text.is_null() {
        if !out_width.is_null() { ptr::write_unaligned(out_width, 0); }
        if !out_height.is_null() { ptr::write_unaligned(out_height, 0); }
        return ptrs.as_ptr().cast();
    }
    let font_idx = if (0..4).contains(&font_index) { font_index as usize } else { 0 };
    let font = &*this.cast::<u8>()
        .add(0x38 + font_idx * std::mem::size_of::<shine_launcher::renderer::formats::font::FontSlot32>())
        .cast::<shine_launcher::renderer::formats::font::FontSlot32>();
    let max_width = ptr::read_unaligned(this.cast::<u8>().add(4).cast::<i32>());
    let src = std::ffi::CStr::from_ptr(text).to_bytes();

    let mut line_count = 0usize;
    let mut buf_pos = 0usize;
    let mut line_start = 0usize;
    let mut i = 0usize;
    let mut x = start_x;
    let mut max_x = 0i32;
    let mut last_space_x = -1i32;
    let mut last_space_idx = 0usize;

    let mut emit_line = |start: usize, end: usize, line_count: &mut usize, buf_pos: &mut usize| {
        if *line_count + 1 >= ptrs.len() {
            return;
        }
        let len = end.saturating_sub(start);
        if *buf_pos + len + 1 > buf.len() {
            return;
        }
        let dst = buf.as_mut_ptr().add(*buf_pos);
        ptr::copy_nonoverlapping(src.as_ptr().add(start), dst, len);
        *dst.add(len) = 0;
        ptrs[*line_count] = dst as usize;
        *line_count += 1;
        *buf_pos += len + 1;
    };

    while i < src.len() {
        let ch = src[i];
        if ch == b'\n' {
            emit_line(line_start, i, &mut line_count, &mut buf_pos);
            last_space_x = -1;
            line_start = i + 1;
            x = start_x;
            i += 1;
            continue;
        }
        if ch != b'\r' {
            if ch == b'\\' && i + 1 < src.len() {
                let esc = src[i + 1];
                if esc == b't' {
                    let mut end = i + 2;
                    let mut val = 0i32;
                    while end < src.len() && src[end].is_ascii_digit() {
                        val = val.saturating_mul(10).saturating_add((src[end] - b'0') as i32);
                        end += 1;
                    }
                    if val > 0 {
                        x = val;
                    }
                    if max_x <= x {
                        max_x = x;
                    }
                    i = end;
                    continue;
                } else if esc == b'b' || esc == b'c' {
                    i += 2;
                    while i < src.len() && src[i] != b'|' {
                        if src[i] < 0x0b {
                            i -= 1;
                            break;
                        }
                        i += 1;
                    }
                    i += 1;
                    continue;
                }
            }
            if ch == b' ' {
                last_space_x = x;
                last_space_idx = i;
                x += font.space_advance;
            } else {
                let mut glyph_idx = ch.wrapping_sub(0x21) as usize;
                if font.glyph_count <= glyph_idx as i32 {
                    glyph_idx = 0;
                }
                let advance = font.glyphs.get(glyph_idx).map_or(0, |g| g.width as i32);
                x += advance + font.glyph_spacing;
                if max_x <= x {
                    max_x = x;
                }
                if max_width > 0 && x > max_width {
                    if last_space_x < 0 {
                        emit_line(line_start, i, &mut line_count, &mut buf_pos);
                    } else {
                        emit_line(line_start, last_space_idx, &mut line_count, &mut buf_pos);
                        i = last_space_idx;
                    }
                    line_start = i + 1;
                    x = start_x;
                    last_space_x = -1;
                }
            }
        }
        i += 1;
    }
    if i > line_start {
        emit_line(line_start, i, &mut line_count, &mut buf_pos);
    }
    ptrs[line_count] = 0;
    if !out_width.is_null() {
        ptr::write_unaligned(out_width, max_x);
    }
    if !out_height.is_null() {
        let height = if line_count == 0 { 0 } else { font.line_height * line_count as i32 };
        ptr::write_unaligned(out_height, height);
    }
    ptrs.as_ptr().cast()
}

unsafe extern "thiscall" fn rust_renderer_wrap_font_text_from_current_cursor(
    this: *mut c_void,
    text: *const c_char,
    font_index: i32,
    out_width: *mut i32,
) -> *const *const c_char {
    let start_x = if RUST_CURSOR_X_PTR.is_null() { 0 } else { ptr::read_unaligned(RUST_CURSOR_X_PTR) };
    wrap_font_text_into(
        this,
        text,
        font_index,
        start_x,
        &mut *ptr::addr_of_mut!(RUST_WRAP_LINE_PTRS),
        &mut *ptr::addr_of_mut!(RUST_WRAP_LINE_BUF),
        out_width,
        ptr::null_mut(),
    )
}

unsafe extern "thiscall" fn rust_renderer_measure_and_wrap_font_text(
    this: *mut c_void,
    text: *const c_char,
    font_index: i32,
    out_width: *mut i32,
    out_height: *mut i32,
) -> *const *const c_char {
    wrap_font_text_into(
        this,
        text,
        font_index,
        0,
        &mut *ptr::addr_of_mut!(RUST_FONT_LINE_PTRS),
        &mut *ptr::addr_of_mut!(RUST_FONT_LINE_BUF),
        out_width,
        out_height,
    )
}

fn trace_loading_render() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("SHINE_TRACE_LOADING_RENDER").as_deref()
        == Some(std::ffi::OsStr::new("1")))
}

unsafe extern "thiscall" fn rust_renderer_draw_formatted_font_text(
    this: *mut c_void,
    text: *const c_char,
    flags: u32,
    max_x: i32,
    flush: i32,
) -> u32 {
    static LOGGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !LOGGED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        log("Rust renderer: entered +0x004 draw_formatted_font_text");
    }
    if this.is_null() || text.is_null() {
        return 1;
    }
    if flush != 0 {
        rust_renderer_sort_and_render_queued_effectors(this, 0);
        rust_renderer_reset_render_queue(this);
    }
    let font_idx = rust_renderer_get_font_index(this).clamp(0, 3) as usize;
    let font = &*this.cast::<u8>()
        .add(0x38 + font_idx * std::mem::size_of::<shine_launcher::renderer::formats::font::FontSlot32>())
        .cast::<shine_launcher::renderer::formats::font::FontSlot32>();
    let mut total_width = 0i32;
    let lines = rust_renderer_wrap_font_text_from_current_cursor(this, text, font_idx as i32, &mut total_width);
    let mut line_count = 0usize;
    while !(*lines.add(line_count)).is_null() {
        line_count += 1;
    }
    if line_count == 0 {
        return 1;
    }
    let screen_w = ptr::read_unaligned(this.cast::<u8>().add(4).cast::<i32>());
    let screen_h = ptr::read_unaligned(this.cast::<u8>().add(8).cast::<i32>());
    let cur_x = if RUST_CURSOR_X_PTR.is_null() { 0 } else { ptr::read_unaligned(RUST_CURSOR_X_PTR) };
    let cur_y = if RUST_CURSOR_Y_PTR.is_null() { 0 } else { ptr::read_unaligned(RUST_CURSOR_Y_PTR) };
    if trace_loading_render() {
        log(&format!("Rust renderer: loading trace text={:?} cursor=({cur_x},{cur_y}) flags={flags:#x} max_x={max_x} flush={flush} font={font_idx}",
            std::ffi::CStr::from_ptr(text).to_string_lossy()));
    }

    let mut y = if (flags & 2) != 0 {
        let next_y = cur_y - font.line_height * line_count as i32;
        if !RUST_CURSOR_Y_PTR.is_null() {
            ptr::write_unaligned(RUST_CURSOR_Y_PTR, next_y);
        }
        next_y
    } else if (flags & 4) != 0 {
        if !RUST_CURSOR_X_PTR.is_null() {
            ptr::write_unaligned(RUST_CURSOR_X_PTR, (screen_w - cur_x) / 2 - total_width / 2);
        }
        (screen_h - cur_y) / 2 - (font.line_height * line_count as i32) / 2
    } else {
        cur_y
    };

    let mut rgba = [1.0f32; 4];
    let mut x = if RUST_CURSOR_X_PTR.is_null() { 0 } else { ptr::read_unaligned(RUST_CURSOR_X_PTR) };
    for line_idx in 0..line_count {
        let line_ptr = *lines.add(line_idx);
        if (flags & 8) != 0 {
            let mut line_w = 0i32;
            let mut line_h = 0i32;
            rust_renderer_measure_and_wrap_font_text(this, line_ptr, font_idx as i32, &mut line_w, &mut line_h);
            x = screen_w / 2 - line_w / 2;
            if !RUST_CURSOR_X_PTR.is_null() {
                ptr::write_unaligned(RUST_CURSOR_X_PTR, x);
            }
        } else {
            x = if RUST_CURSOR_X_PTR.is_null() { 0 } else { ptr::read_unaligned(RUST_CURSOR_X_PTR) };
        }
        let line_bytes = std::ffi::CStr::from_ptr(line_ptr).to_bytes();
        let mut i = 0usize;
        while i < line_bytes.len() {
            let ch = line_bytes[i];
            if ch == b'\\' && i + 1 < line_bytes.len() {
                let esc = line_bytes[i + 1];
                if esc == b'b' || esc == b'c' {
                    let start = i + 2;
                    let mut end = start;
                    while end < line_bytes.len() && line_bytes[end] != b'|' {
                        end += 1;
                    }
                    if let Some(color) = shine_launcher::renderer::formats::font::parse_color_escape(esc, &line_bytes[start..end]) {
                        rgba = color;
                    }
                    i = if end < line_bytes.len() { end + 1 } else { end };
                    continue;
                } else if esc == b't' {
                    let mut end = i + 2;
                    let mut val = 0i32;
                    while end < line_bytes.len() && line_bytes[end].is_ascii_digit() {
                        val = val.saturating_mul(10).saturating_add((line_bytes[end] - b'0') as i32);
                        end += 1;
                    }
                    if val > 0 {
                        x = val;
                    }
                    if end < line_bytes.len() && line_bytes[end] == b'|' {
                        end += 1;
                    }
                    i = end;
                    continue;
                }
            }
            if ch == b'\r' {
                i += 1;
                continue;
            }
            if ch == b' ' {
                x += font.space_advance;
            } else {
                let mut glyph_idx = ch.wrapping_sub(0x21) as usize;
                if font.glyph_count <= glyph_idx as i32 {
                    glyph_idx = 0;
                }
                if let Some(glyph) = font.glyphs.get(glyph_idx) {
                    let dst = [x, y, glyph.width as i32, glyph.height as i32];
                    let mut src = [glyph.x as i32, glyph.y as i32, glyph.width as i32, glyph.height as i32];
                    rust_renderer_queue_partial_effector_quad(
                        this,
                        font.effector as *mut c_void,
                        dst.as_ptr(),
                        src.as_mut_ptr(),
                        rgba.as_ptr(),
                        font.inv_tex_width,
                        font.inv_tex_height,
                    );
                    x += glyph.width as i32 + font.glyph_spacing;
                    if max_x > 0 && x >= max_x {
                        break;
                    }
                }
            }
            i += 1;
        }
        if max_x > 0 && x >= max_x {
            break;
        }
        y += font.line_height;
    }
    if flush != 0 {
        rust_renderer_sort_and_render_queued_effectors(this, 0);
    }
    if (flags & 2) == 0 && !RUST_CURSOR_Y_PTR.is_null() {
        ptr::write_unaligned(RUST_CURSOR_Y_PTR, y);
    }
    if !RUST_CURSOR_X_PTR.is_null() {
        ptr::write_unaligned(RUST_CURSOR_X_PTR, x);
    }
    1
}

unsafe extern "thiscall" fn rust_renderer_draw_scaled_font_glyph(
    this: *mut c_void, ch: i32, x: i32, y: i32, rgba: *const f32, scale_x: f32, scale_y: f32,
) -> i32 {
    if this.is_null() {
        return 0;
    }
    let slot_ptr = rust_renderer_get_selected_font_slot(this)
        .cast::<shine_launcher::renderer::formats::font::FontSlot32>();
    let slot = &*slot_ptr;
    let mut idx = ch - 0x21;
    if idx < 0 || idx >= slot.glyph_count {
        idx = 0;
    }
    let glyph = slot.glyphs.get(idx as usize).copied().unwrap_or_default();
    let w = if scale_x != 1.0 { (glyph.width as f32 * scale_x) as i32 } else { glyph.width as i32 };
    let h = if scale_y != 1.0 { (glyph.height as f32 * scale_y) as i32 } else { glyph.height as i32 };
    let dst_rect = [x, y, w, h];
    let mut src_rect = [glyph.x as i32, glyph.y as i32, glyph.width as i32, glyph.height as i32];
    rust_renderer_queue_partial_effector_quad(
        this,
        slot.effector as *mut c_void,
        dst_rect.as_ptr(),
        src_rect.as_mut_ptr(),
        rgba,
        slot.inv_tex_width,
        slot.inv_tex_height,
    );
    w
}

unsafe extern "thiscall" fn rust_renderer_handle_activation_change(
    this: *mut c_void, _active: i32,
) -> u32 {
    if this.is_null() {
        return 0;
    }
    let initialized = ptr::read_unaligned(this.cast::<u8>().add(0x4398).cast::<u32>());
    u32::from(initialized != 0)
}

unsafe extern "C" fn rust_model_load_callback(name: *const u8) -> u32 {
    let renderer = ptr::addr_of_mut!(RUST_RENDERER_OBJECT).cast::<c_void>();
    let model = rust_renderer_load_model_by_name(renderer, name, 1);
    if model.is_null() {
        0
    } else {
        (*(model as *const shine_launcher::rendogl_abi::registry::ModelRecord32)).registry_index as u32
    }
}

/// Validate actual SLV input without publishing an incomplete engine model.
unsafe fn inspect_slv_for_renderer(name: &[u8]) -> Result<(shine_launcher::renderer::formats::slv_runtime::OwnedLevel32, Vec<Vec<u8>>), String> {
    use std::io::Read;
    if name.len() < 5 || !name.iter().all(|b| b.is_ascii_alphanumeric() || matches!(*b, b'_' | b'-' | b'.'))
        || !name[name.len()-4..].eq_ignore_ascii_case(b".slv") {
        return Err("unsupported map name".into());
    }
    let texture_dir = renderer_texture_directory(RUST_TEXTURE_DIRECTORY)?;
    let data_dir = texture_dir.parent().ok_or("texture directory has no parent")?;
    let filename = std::str::from_utf8(name).map_err(|_| "invalid map name")?;
    let path = data_dir.join("Maps").join(filename);
    let file = std::fs::File::open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut bytes = Vec::new();
    const LIMIT: u64 = 128 * 1024 * 1024;
    file.take(LIMIT + 1).read_to_end(&mut bytes).map_err(|e| format!("map read: {e}"))?;
    if bytes.len() as u64 > LIMIT { return Err("map exceeds size limit".into()); }
    let lightmaps = if shine_launcher::renderer::formats::resource::lightmap_preview_enabled(
        std::env::var_os("SHINE_SLV_LIGHTMAP_PREVIEW").as_deref()) {
        let archive = shine_launcher::renderer::formats::resource::ResourceArchive::parse(&bytes)
            .map_err(|e| format!("lightmap archive: {e:?}"))?;
        match shine_launcher::renderer::formats::lightmap::load_static_lightmaps(&archive, 0, false, 32 * 1024 * 1024) {
            Ok(maps) => maps.unwrap_or_default(),
            Err(error) => {
                log(&format!("Rust renderer: lightmap preparation failed: {error:?}; using untextured preview"));
                Vec::new()
            }
        }
    } else { Vec::new() };
    let prepared = shine_launcher::renderer::formats::slv_runtime::PreparedLevel::parse(&bytes)?;
    let owned = shine_launcher::renderer::formats::slv_runtime::OwnedLevel32::new(prepared)
        .map_err(|e| format!("engine collision allocation: {e:?}"))?;
    Ok((owned, lightmaps))
}

unsafe extern "thiscall" fn rust_renderer_load_model_by_name(
    _this: *mut c_void, name: *const u8, flag: u8,
) -> *mut c_void {
    let mut bytes = Vec::new();
    if !name.is_null() {
        for i in 0..255usize {
            let mut value = 0u8;
            let mut read = 0usize;
            if ReadProcessMemory(GetCurrentProcess(), name.wrapping_add(i).cast(),
                (&mut value as *mut u8).cast(), 1, &mut read) == 0 || read != 1 || value == 0 {
                break;
            }
            bytes.push(if value.is_ascii_graphic() || value == b' ' { value } else { b'?' });
        }
    }
    RUST_OWNED_MODELS.with(|slot| {
        let mut storage = slot.borrow_mut();
        if storage.is_empty() {
            let model_vtable = model_vtable_ptr();
            let mut null_record = match shine_launcher::rendogl_abi::registry::ModelRecord32::new(
                model_vtable, 0, b"NULL model",
            ) {
                Ok(rec) => Box::new(rec),
                Err(error) => {
                    log(&format!("Rust renderer: NULL model record failed: {error}; aborting"));
                    std::process::abort();
                }
            };
            null_record.needs_load = 0;
            null_record.loaded = 0;
            null_record.model_type = 0;
            let null_addr = (&*null_record as *const shine_launcher::rendogl_abi::registry::ModelRecord32) as u32;
            RUST_MODEL_TABLE[0] = null_addr;
            RUST_MODEL_ITEMS = ptr::addr_of_mut!(RUST_MODEL_TABLE) as u32;
            RUST_MODEL_COUNT = 1;
            storage.push(OwnedRendererModel {
                name: b"NULL model".to_vec(),
                record: null_record,
                smd: None,
                sma_actions: Vec::new(),
                bone_aliases: Vec::new(),
                bone_groups: Vec::new(),
                bone_group_count: 0,
                smd_texture_gl: 0,
                smd_layer1_gl: 0,
                smd_player_materials: std::collections::HashMap::new(),
                smd_fire: None,
                slv: None,
                slv_preview: Vec::new(),
                slv_lightmaps: Vec::new(),
                slv_lightmap_handles: Vec::new(),
                slv_lightmap_upload_attempted: false,
                slv_material_handles: Vec::new(),
                slv_invisible_materials: Vec::new(),
                slv_lightflow: Vec::new(),
                slv_lightflow_maxima: Vec::new(),
                slv_lava: Vec::new(),
                slv_lava_procedure: None,
                slv_sequences: Vec::new(),
                slv_additive: Vec::new(),
                slv_material_upload_attempted: false,
                published_address: null_addr,
                _inline_storage: None,
            });
        }
        if let Some(existing) = storage.iter().find(|m| m.name.eq_ignore_ascii_case(&bytes)) {
            return existing.published_address as *mut c_void;
        }
        let index = storage.len();
        if index >= 1024 {
            log("Rust renderer: model table full; aborting");
            std::process::abort();
        }
        let model_vtable = model_vtable_ptr();
        let mut record = match shine_launcher::rendogl_abi::registry::ModelRecord32::new(model_vtable, index as i32, &bytes) {
            Ok(rec) => Box::new(rec),
            Err(error) => {
                log(&format!("Rust renderer: model record failed: {error}; aborting"));
                std::process::abort();
            }
        };
        let mut smd = None;
        let mut sma_actions = Vec::new();
        let mut bone_aliases = Vec::new();
        let mut alias_script = None;
        let mut bone_groups = Vec::new();
        let mut bone_group_count = 0;
        let mut slv = None;
        let mut slv_preview = Vec::new();
        let mut slv_lightmaps = Vec::new();
        if bytes.len() >= 4 && bytes[bytes.len() - 4..].eq_ignore_ascii_case(b".slv") {
            match inspect_slv_for_renderer(&bytes) {
                Ok((level, lightmaps)) => {
                    slv_lightmaps = lightmaps;
                    {
                        let geometry = &level.prepared().geometry;
                        let mut vertices = 0usize;
                        let mut indices = 0usize;
                        for i in 0..geometry.surfaces.len() {
                            match geometry.surface_mesh(i, 2) {
                                Ok(Some(mesh)) => {
                                    vertices = vertices.saturating_add(mesh.vertices.len());
                                    indices = indices.saturating_add(mesh.indices.len());
                                    if vertices > 2_000_000 || indices > 6_000_000 {
                                        log("Rust renderer: SLV preview mesh limit exceeded");
                                        slv_preview.clear();
                                        break;
                                    }
                                    slv_preview.push(mesh);
                                }
                                Ok(None) => {}
                                Err(e) => {
                                    log(&format!("Rust renderer: SLV preview surface {i}: {e:?}"));
                                    slv_preview.clear();
                                    break;
                                }
                            }
                        }
                    }
                    log(&format!("Rust renderer: SLV {:?} validated, {} preview surfaces; engine integration incomplete",
                        String::from_utf8_lossy(&bytes), slv_preview.len()));
                    record.model_type = 5;
                    slv = Some(level);
                }
                Err(error) => log(&format!("Rust renderer: SLV {:?} validation failed: {error}",
                    String::from_utf8_lossy(&bytes))),
            }
        }
        if bytes.len() >= 4 && bytes[bytes.len() - 4..].eq_ignore_ascii_case(b".smd") {
            if let Ok(tex_dir) = renderer_texture_directory(RUST_TEXTURE_DIRECTORY) {
                let rel = String::from_utf8_lossy(&bytes).replace('\\', "/");
                let candidates = vec![
                    tex_dir.parent().unwrap_or(&tex_dir).join("models").join(&rel),
                    tex_dir.parent().unwrap_or(&tex_dir).join("Models").join(&rel),
                ];
                if let Some(path) = candidates.into_iter().find(|p| p.is_file()) {
                    if shine_launcher::renderer::formats::skeleton::is_player_model(&bytes) {
                        if let Ok(descriptor) = std::fs::read_to_string(path.with_extension("txt")) {
                            if let Some(basename) = shine_launcher::renderer::formats::sms_animation::alias_basename(&descriptor) {
                                if let Some(parent) = path.parent() {
                                    let script = parent.join(format!("{basename}.sms"));
                                    if std::fs::metadata(&script).is_ok_and(|m| m.is_file() && m.len() <= 8 * 1024 * 1024) {
                                        if let Ok(text) = std::fs::read_to_string(&script) {
                                            match shine_launcher::renderer::formats::sms_animation::parse_named_bone_aliases(&text) {
                                                Ok(aliases) => bone_aliases = aliases,
                                                Err(error) => log(&format!("Rust renderer: player aliases {basename} unavailable: {error}")),
                                            }
                                            alias_script = Some(text);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if shine_launcher::renderer::formats::skeleton::is_first_person_weapon_model(&bytes)
                        || (shine_launcher::renderer::formats::skeleton::is_player_model(&bytes)
                            && player_animation_enabled()) {
                        if let Ok(data) = std::fs::read(path.with_extension("sma")) {
                            match shine_launcher::renderer::formats::sma::parse_actions(&data) {
                                Ok(actions) => sma_actions = actions,
                                Err(error) => log(&format!("Rust renderer: SMA {rel} unavailable: {error}")),
                            }
                        }
                        if sma_actions.is_empty() && shine_launcher::renderer::formats::skeleton::is_first_person_weapon_model(&bytes) {
                            if let Ok(descriptor) = std::fs::read_to_string(path.with_extension("txt")) {
                                let stem = path.file_stem().and_then(|s| s.to_str());
                                if stem.is_some_and(|s| shine_launcher::renderer::formats::sms_animation::uses_sibling_animation(&descriptor, s)) {
                                    let script = path.with_extension("sms");
                                    if std::fs::metadata(&script).is_ok_and(|m| m.is_file() && m.len() <= 8 * 1024 * 1024) {
                                        if let Ok(text) = std::fs::read_to_string(&script) {
                                            match shine_launcher::renderer::formats::sms_animation::parse_player_actions(&text) {
                                                Ok(actions) => {
                                                    log(&format!("Rust renderer: weapon SMD {rel} loaded sibling SMS ({} actions)", actions.len()));
                                                    sma_actions = actions;
                                                }
                                                Err(error) => log(&format!("Rust renderer: weapon SMS {rel} unavailable: {error}")),
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        if sma_actions.is_empty() && shine_launcher::renderer::formats::skeleton::is_player_model(&bytes) {
                            if let Ok(descriptor) = std::fs::read_to_string(path.with_extension("txt")) {
                                if let Some(basename) = shine_launcher::renderer::formats::sms_animation::animation_basename(&descriptor) {
                                    if let Some(parent) = path.parent() {
                                        let script = parent.join(format!("{basename}.sms"));
                                        if std::fs::metadata(&script).is_ok_and(|m| m.is_file() && m.len() <= 8 * 1024 * 1024) {
                                            if let Ok(text) = std::fs::read_to_string(&script) {
                                                match shine_launcher::renderer::formats::sms_animation::parse_player_actions(&text) {
                                                    Ok(actions) => {
                                                        log(&format!("Rust renderer: player SMD {rel} loaded shared SMS {basename} ({} actions)", actions.len()));
                                                        sma_actions = actions;
                                                    }
                                                    Err(error) => log(&format!("Rust renderer: player SMS {basename} unavailable: {error}")),
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    if let Ok(file_bytes) = std::fs::read(&path) {
                        match shine_launcher::renderer::formats::smd::SmdModelData::parse(&file_bytes) {
                            Ok(mut parsed) => {
                                if let (Some(text), Some(skeleton)) = (alias_script.as_deref(), parsed.skeleton.as_ref()) {
                                    match shine_launcher::renderer::formats::sms_animation::parse_bone_groups(text, &skeleton.bone_names) {
                                        Ok((count, groups)) => { bone_group_count = count; bone_groups = groups; }
                                        Err(error) => log(&format!("Rust renderer: SMD {rel} bone groups unavailable: {error}")),
                                    }
                                }
                                if shine_launcher::renderer::formats::skeleton::is_player_model(&bytes)
                                    || shine_launcher::renderer::formats::skeleton::is_hand_model(&bytes)
                                    || shine_launcher::renderer::formats::skeleton::is_first_person_weapon_model(&bytes) {
                                    if parsed.prepare_rigid_player_preview() {
                                        log(&format!("Rust renderer: SMD {rel} uses approximate rigid static pose; animation and joint weights omitted"));
                                    } else {
                                        log(&format!("Rust renderer: SMD {rel} rigid pose unsupported; using raw mesh"));
                                    }
                                }
                                record.model_type = 3;
                                (record.bounds_min, record.bounds_max) = parsed.render_bounds();
                                record.radius = parsed.radius;
                                if shine_launcher::renderer::formats::skeleton::is_player_model(&bytes)
                                    && std::env::var_os("SHINE_SMD_SKELETON").is_some_and(|v| v == "1") {
                                    match &parsed.skeleton {
                                        Some(skeleton) => log(&format!("Rust renderer: SMD {rel} static skeleton: {} bones, {} links (approximate, not animated)",
                                            skeleton.positions.len(), skeleton.edges.len())),
                                        None => log(&format!("Rust renderer: SMD {rel} skeleton unavailable; drawing mesh")),
                                    }
                                }
                                log(&format!(
                                    "Rust renderer: parsed SMD model \"{}\" verts={} faces={} bounds={:?}..{:?} r={}",
                                    rel,
                                    parsed.vertices.len(),
                                    parsed.faces.len(),
                                    parsed.bounds_min,
                                    parsed.bounds_max,
                                    parsed.radius,
                                ));
                                smd = Some(parsed);
                            }
                            Err(e) => {
                                log(&format!("Rust renderer: SMD parse failed for \"{}\": {e}", rel));
                            }
                        }
                    }
                }
            }
        }
        let mut inline_storage = if bytes.first() == Some(&b'*') {
            record.model_type = 5;
            let mut words = Box::new([0u32; 0x13c / 4]);
            ptr::copy_nonoverlapping((&*record as *const shine_launcher::rendogl_abi::registry::ModelRecord32).cast::<u8>(),
                words.as_mut_ptr().cast::<u8>(), std::mem::size_of::<shine_launcher::rendogl_abi::registry::ModelRecord32>());
            Some(words)
        } else { None };
        let addr = if let Some(level) = slv.as_mut() {
            log("Rust renderer: WARNING publishing incomplete SLV as loaded; crashes are expected");
            level.activate_incomplete(&record) as u32
        } else if let Some(words) = inline_storage.as_mut() {
            words.as_mut_ptr() as u32
        } else {
            (&*record as *const shine_launcher::rendogl_abi::registry::ModelRecord32) as u32
        };
        RUST_MODEL_TABLE[index] = addr;
        RUST_MODEL_ITEMS = ptr::addr_of_mut!(RUST_MODEL_TABLE) as u32;
        RUST_MODEL_COUNT = (index + 1) as u32;
        storage.push(OwnedRendererModel { name: bytes.clone(), record, smd, sma_actions, bone_aliases, bone_groups, bone_group_count, smd_texture_gl: 0, smd_layer1_gl: 0, smd_player_materials: std::collections::HashMap::new(), smd_fire: None, slv, slv_preview, slv_lightmaps,
            slv_lightmap_handles: Vec::new(), slv_lightmap_upload_attempted: false,
            slv_material_handles: Vec::new(), slv_invisible_materials: Vec::new(), slv_lightflow: Vec::new(), slv_lightflow_maxima: Vec::new(), slv_lava: Vec::new(), slv_lava_procedure: None, slv_sequences: Vec::new(), slv_additive: Vec::new(), slv_material_upload_attempted: false,
            published_address: addr, _inline_storage: inline_storage });
        log(&format!("Rust renderer: registered stub model +0x050 name=\"{}\" flag={} index={}",
            String::from_utf8_lossy(&bytes), flag, index));
        addr as *mut c_void
    })
}

unsafe extern "thiscall" fn rust_renderer_clear_buffers(
    _this: *mut c_void, r: f32, g: f32, b: f32, a: f32, mask: u32,
) {
    if trace_loading_render() {
        log(&format!("Rust renderer: loading trace clear mask={mask:#x} rgba={:?}", [r, g, b, a]));
    }
    let result = RUST_ENGINE_CONTEXT.with(|slot| {
        let mut slot = slot.borrow_mut();
        slot.as_mut().ok_or_else(|| "no context on clear_buffers thread".to_string())
            .and_then(|context| context.clear_buffers(r, g, b, a, mask))
    });
    if let Err(error) = result {
        log(&format!("Rust renderer: clear_buffers failed: {error}; aborting"));
        std::process::abort();
    }
}

// Slot +0xac is thiscall(name, unused), RET 8 in the original.
unsafe extern "thiscall" fn rust_renderer_texture_load(
    _this: *mut c_void, name: *const u8, unused: u32,
) -> u32 {
    let mut bytes = Vec::new();
    let mut status = "unterminated";
    if name.is_null() {
        status = "null";
    } else {
        for i in 0..128usize {
            let mut value = 0u8;
            let mut read = 0usize;
            if ReadProcessMemory(GetCurrentProcess(), name.wrapping_add(i).cast(),
                (&mut value as *mut u8).cast(), 1, &mut read) == 0 || read != 1 {
                status = "unreadable";
                break;
            }
            if value == 0 {
                status = "terminated";
                break;
            }
            if !value.is_ascii_graphic() {
                status = "unsupported characters";
                break;
            }
            bytes.push(value);
        }
    }
    if status != "terminated" {
        log(&format!("Rust renderer: texture name {status}; aborting"));
        std::process::abort();
    }
    let normalized = match shine_launcher::renderer::formats::resource::normalize_archive_texture_name(&bytes) {
        Some(name) => name,
        None => {
            log(&format!("Rust renderer: unsupported texture name \"{}\"; aborting",
                String::from_utf8_lossy(&bytes)));
            std::process::abort();
        }
    };
    let result = renderer_texture_directory(RUST_TEXTURE_DIRECTORY)
        .and_then(|directory| {
            let source = match shine_launcher::renderer::formats::resource::load_named_texture_source(
                &directory, &normalized, 32 * 1024 * 1024, 32 * 1024 * 1024,
            ) {
                Ok(source) => source,
                Err(error) => {
                    log(&format!(
                        "Rust renderer: texture load +0x0ac name=\"{}\" missing ({error}); using 2x2 transparent fallback",
                        String::from_utf8_lossy(&bytes)
                    ));
                    shine_launcher::renderer::formats::resource::ArchivedTexture {
                        width: 2,
                        height: 2,
                        payload_format: 3,
                        pixels: vec![[0, 0, 0, 0]; 4],
                        indexed: None,
                        compressed: None,
                    }
                }
            };
            RUST_ENGINE_CONTEXT.with(|slot| {
                let mut slot = slot.try_borrow_mut().map_err(|_| "reentrant renderer context".to_string())?;
                let context = slot.as_mut().ok_or("no renderer context on texture thread")?;
                register_renderer_texture_with_persistence(context, &normalized, &source, true)
            })
        });
    match result {
        Ok(index) => index,
        Err(error) => {
            log(&format!("Rust renderer: texture load +0x0ac name=\"{}\" second_arg={unused:#x} failed: {error}; aborting",
                String::from_utf8_lossy(&bytes)));
            std::process::abort()
        }
    }
}

// Slot +0xb0 is thiscall(index, out_pixels, out_width, out_height, out_gl_handle) -> u32, RET 0x14 in RendOGL.dll (0x200581a0).
unsafe extern "thiscall" fn rust_renderer_get_texture_info(
    _this: *mut c_void,
    index: u32,
    out_pixels: *mut *mut u8,
    out_width: *mut u32,
    out_height: *mut u32,
    out_gl_handle: *mut u32,
) -> u32 {
    RUST_OWNED_TEXTURES.with(|storage| {
        let Ok(storage) = storage.try_borrow() else {
            return 0;
        };
        let Some(Some(texture)) = storage.get(index as usize) else {
            return 0;
        };
        if !out_pixels.is_null() {
            let byte_len = texture.rgba.len();
            let buf = if byte_len > 0 {
                let allocator = RUST_ENGINE_ALLOCATOR as *mut c_void;
                if allocator.is_null() {
                    return 0;
                }
                let vtable = *(allocator as *const *const *const c_void);
                let allocate: unsafe extern "thiscall" fn(*mut c_void, i32, *const c_char) -> *mut u8 =
                    std::mem::transmute(*vtable);
                let ptr = allocate(
                    allocator,
                    byte_len as i32,
                    b"GetTextureInfo\0".as_ptr().cast(),
                );
                if ptr.is_null() {
                    return 0;
                }
                ptr::copy_nonoverlapping(texture.rgba.as_ptr(), ptr, byte_len);
                ptr
            } else {
                ptr::null_mut()
            };
            ptr::write_unaligned(out_pixels, buf);
        }
        if !out_width.is_null() {
            ptr::write_unaligned(out_width, texture.record.width as u32);
        }
        if !out_height.is_null() {
            ptr::write_unaligned(out_height, texture.record.height as u32);
        }
        if !out_gl_handle.is_null() {
            ptr::write_unaligned(out_gl_handle, texture.record.gl_handle);
        }
        1
    })
}

unsafe extern "thiscall" fn rust_renderer_clear_queued_polygon_counts(_this: *mut c_void) {
    static LOGGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !LOGGED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        log("Rust renderer: entered +0x104 clear_queued_polygon_counts");
    }
}

unsafe extern "thiscall" fn rust_renderer_clear_resources(this: *mut c_void, flags: u32) {
    log(&format!("Rust renderer: clear_resources +0x114 flags={flags:#x}"));
    if (flags & 1) == 0 {
        return;
    }
    RUST_WEAPON_ACTIONS.with(|slot| slot.borrow_mut().clear());
    RUST_UI_QUAD_QUEUE.with(|slot| slot.borrow_mut().clear());
    RUST_OWNED_MODELS.with(|slot| {
        if let Ok(mut guard) = slot.try_borrow_mut() {
            guard.clear();
        }
    });
    ptr::addr_of_mut!(RUST_MODEL_TABLE).write_bytes(0, 1);
    RUST_MODEL_COUNT = 0;
    RUST_OWNED_EFFECTORS.with(|slot| {
        if let Ok(mut guard) = slot.try_borrow_mut() {
            guard.clear();
        }
    });
    ptr::addr_of_mut!(RUST_EFFECTOR_TABLE).write_bytes(0, 1);
    RUST_EFFECTOR_HEADER.count_candidate = 0;
    let registry = ptr::addr_of_mut!(RUST_TEXTURE_REGISTRY);
    let clear_textures = RUST_OWNED_TEXTURES.with(|storage| -> Result<(), String> {
        let mut guard = storage.try_borrow_mut().map_err(|_| "reentrant texture cleanup")?;
        let preserve_persistent = flags & 2 != 0;
        let handles: Vec<u32> = guard.iter().flatten()
            .filter(|texture| !preserve_persistent || !texture.persistent)
            .map(|texture| texture.record.gl_handle)
            .collect();
        if !handles.is_empty() {
            RUST_ENGINE_CONTEXT.with(|context| -> Result<(), String> {
                let mut context = context.try_borrow_mut().map_err(|_| "reentrant renderer context")?;
                context.as_mut().ok_or("no renderer context on texture thread")?
                    .delete_registry_textures(&handles)
            })?;
        }
        for (i, slot) in guard.iter_mut().enumerate() {
            if slot.as_ref().is_some_and(|texture| !preserve_persistent || !texture.persistent) {
                *slot = None;
                (*registry).items[i] = 0;
            }
        }
        while guard.last().is_some_and(Option::is_none) {
            guard.pop();
        }
        (*registry).high_water = guard.len() as i32;
        Ok(())
    });
    if let Err(error) = clear_textures {
        log(&format!("Rust renderer: texture cleanup failed: {error}; aborting"));
        std::process::abort();
    }
    if this.is_null() {
        return;
    }
    let reload = renderer_texture_directory(RUST_TEXTURE_DIRECTORY)
        .and_then(|dir| shine_launcher::renderer::formats::resource::load_startup_texture_sources(&dir))
        .and_then(|sources| {
            RUST_ENGINE_CONTEXT.with(|slot| {
                let mut guard = slot.try_borrow_mut().map_err(|_| "reentrant context".to_string())?;
                let context = guard.as_mut().ok_or_else(|| "no context on clear_resources".to_string())?;
                for (offset, name, source) in [
                    (0x4378usize, &b"T00/notex"[..], &sources.notex),
                    (0x437cusize, &b"T00/white"[..], &sources.white),
                    (0x4380usize, &b"Lens/dot_r"[..], &sources.dot_r),
                ] {
                    let index = register_renderer_texture_with_persistence(context, name, source, true)?;
                    let address = (*ptr::addr_of!(RUST_TEXTURE_REGISTRY)).items[index as usize];
                    ptr::write_unaligned(this.cast::<u8>().add(offset).cast::<u32>(), address);
                }
                Ok::<(), String>(())
            })
        })
        .and_then(|()| load_renderer_fonts(this));
    if let Err(error) = reload {
        log(&format!("Rust renderer: +0x114 clear_resources reload failed: {error}; aborting"));
        std::process::abort();
    }
}

unsafe extern "thiscall" fn rust_renderer_get_selection(_this: *mut c_void) -> *const c_char {
    ptr::addr_of!(RUST_RENDERER_SELECTION).cast::<c_char>()
}

unsafe extern "thiscall" fn rust_renderer_set_selection(_this: *mut c_void, value: *const c_char) {
    if value.is_null() {
        return;
    }
    let dst = ptr::addr_of_mut!(RUST_RENDERER_SELECTION).cast::<u8>();
    let src = value.cast::<u8>();
    for i in 0..255 {
        let byte = src.add(i).read();
        dst.add(i).write(byte);
        if byte == 0 {
            return;
        }
    }
    dst.add(255).write(0);
}

unsafe extern "thiscall" fn rust_renderer_delete(this: *mut c_void, _flags: u32) -> *mut c_void {
    log("Rust renderer: delete +0x028");
    rust_renderer_shutdown(this, 0);
    this
}

unsafe extern "thiscall" fn rust_renderer_shutdown(this: *mut c_void, arg: i32) {
    log(&format!("Rust renderer: shutdown +0x034 arg={arg}"));
    if !this.is_null() {
        ptr::write_unaligned(this.cast::<u8>().add(0x4398).cast::<u32>(), 0);
    }
    RUST_OWNED_TEXTURES.with(|storage| {
        if let Ok(mut guard) = storage.try_borrow_mut() {
            guard.clear();
        }
    });
    RUST_OWNED_EFFECTORS.with(|eff_slot| {
        if let Ok(mut guard) = eff_slot.try_borrow_mut() {
            for eff in guard.iter_mut().flatten() {
                eff.texture_gl_handle = 0;
                eff.extra_layer_handles.clear();
            }
        }
    });
    RUST_OWNED_MODELS.with(|models_slot| {
        if let Ok(mut guard) = models_slot.try_borrow_mut() {
            for model in guard.iter_mut() {
                model.smd_texture_gl = 0;
                model.smd_layer1_gl = 0;
                model.smd_player_materials.clear();
            }
        }
    });
    let registry = ptr::addr_of_mut!(RUST_TEXTURE_REGISTRY);
    (*registry).items.fill(0);
    (*registry).high_water = 0;
    RUST_ENGINE_CONTEXT.with(|slot| {
        if let Ok(mut guard) = slot.try_borrow_mut() {
            *guard = None;
        }
    });
}

unsafe extern "thiscall" fn rust_renderer_draw_texture_quad_2d(
    _this: *mut c_void,
    texture: *const c_void,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    flags: u32,
) -> u32 {
    static LOGGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !LOGGED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        log("Rust renderer: entered +0x074 draw_texture_quad_2d");
    }
    if texture.is_null() {
        return 0;
    }
    let gl_handle = (*texture.cast::<shine_launcher::rendogl_abi::registry::TextureRecord32>()).gl_handle;
    let result = RUST_ENGINE_CONTEXT.with(|slot| {
        let mut slot = slot.borrow_mut();
        slot.as_mut().ok_or_else(|| "no context on quad draw thread".to_string())
            .and_then(|context| context.draw_texture_quad_2d(gl_handle, x, y, width, height, flags))
    });
    if let Err(error) = result {
        log(&format!("Rust renderer: +0x074 draw_texture_quad_2d failed: {error}; aborting"));
        std::process::abort();
    }
    1
}

// Slot +0x6c: thiscall(name, x, y, width, height, flags), RET 0x18.
// The original loads a record directly; our existing loader publishes an index.
unsafe extern "thiscall" fn rust_renderer_draw_texture_quad_by_name(
    this: *mut c_void, name: *const u8, x: i32, y: i32,
    width: i32, height: i32, flags: u32,
) {
    let index = rust_renderer_texture_load(this, name, 0);
    let registry = ptr::addr_of!(RUST_TEXTURE_REGISTRY);
    let Some(address) = shine_launcher::rendogl_abi::texture::published_texture(
        &(*registry).items, index,
    ) else {
        log(&format!("Rust renderer: +0x06c missing published texture index={index}; aborting"));
        std::process::abort();
    };
    rust_renderer_draw_texture_quad_2d(this, address as *const c_void, x, y, width, height, flags);
}

unsafe extern "thiscall" fn rust_renderer_draw_texture_quad_by_registry_index(
    this: *mut c_void,
    index: i32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    flags: u32,
) {
    static LOGGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !LOGGED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        log(&format!("Rust renderer: entered +0x070 draw_texture_quad_by_registry_index index={index}"));
    }
    let registry = ptr::addr_of!(RUST_TEXTURE_REGISTRY);
    if index < 0 || (index as usize) >= (*registry).items.len() {
        log(&format!("Rust renderer: +0x070 invalid texture index={index}; aborting"));
        std::process::abort();
    }
    let texture = (*registry).items[index as usize] as *const c_void;
    rust_renderer_draw_texture_quad_2d(this, texture, x, y, width, height, flags);
}

// Slot +0x78 uses the caller's current texture and preserves current color.
unsafe extern "thiscall" fn rust_renderer_draw_bound_texture_quad_2d(
    _this: *mut c_void, x: i32, y: i32, width: i32, height: i32, flags: u32,
) -> u32 {
    let result = RUST_ENGINE_CONTEXT.with(|slot| {
        let mut slot = slot.borrow_mut();
        slot.as_mut().ok_or_else(|| "no context on bound quad draw thread".to_string())
            .and_then(|context| context.draw_bound_texture_quad_2d(x, y, width, height, flags))
    });
    if let Err(error) = result {
        log(&format!("Rust renderer: +0x078 bound quad failed: {error}; aborting"));
        std::process::abort();
    }
    1
}

unsafe extern "thiscall" fn rust_renderer_draw_texture_subrect_2d(
    _this: *mut c_void,
    texture: *const c_void,
    screen_rect: *const [i32; 4],
    src_rect: *mut i32,
    rgba_color: *const [f32; 4],
    draw_flags: u32,
) -> u32 {
    if texture.is_null() || screen_rect.is_null() || src_rect.is_null() {
        return 0;
    }
    let rec = &*texture.cast::<shine_launcher::rendogl_abi::registry::TextureRecord32>();
    let sw = rec.width.max(1) as i32;
    let sh = rec.height.max(1) as i32;
    let dst = ptr::read_unaligned(screen_rect);
    let sx = ptr::read_unaligned(src_rect);
    let sy = ptr::read_unaligned(src_rect.add(1));
    let mut s_w = ptr::read_unaligned(src_rect.add(2));
    let mut s_h = ptr::read_unaligned(src_rect.add(3));
    if s_w < 0 {
        s_w = sw;
        ptr::write_unaligned(src_rect.add(2), s_w);
    }
    if s_h < 0 {
        s_h = sh;
        ptr::write_unaligned(src_rect.add(3), s_h);
    }
    let uv = [
        sx as f32 / sw as f32,
        sy as f32 / sh as f32,
        (sx + s_w) as f32 / sw as f32,
        (sy + s_h) as f32 / sh as f32,
    ];
    let (rgba, blend) = if draw_flags < 4 {
        let color = if (draw_flags & 2) != 0 && !rgba_color.is_null() {
            ptr::read_unaligned(rgba_color)
        } else {
            [1.0, 1.0, 1.0, 1.0]
        };
        (color, (draw_flags & 1) != 0)
    } else {
        let color = if !rgba_color.is_null() {
            ptr::read_unaligned(rgba_color)
        } else {
            [1.0, 1.0, 1.0, 1.0]
        };
        (color, (draw_flags & 0x65) != 0)
    };
    let result = RUST_ENGINE_CONTEXT.with(|slot| {
        let mut slot = slot.borrow_mut();
        slot.as_mut()
            .ok_or_else(|| "no context on subrect draw thread".to_string())
            .and_then(|context| context.draw_texture_subrect_2d(rec.gl_handle, dst, uv, rgba, blend))
    });
    if let Err(error) = result {
        log(&format!("Rust renderer: +0x07c draw_texture_subrect_2d failed: {error}; aborting"));
        std::process::abort();
    }
    1
}

unsafe extern "thiscall" fn rust_renderer_draw_texture_subrect_2d_by_index(
    this: *mut c_void,
    index: i32,
    screen_rect: *const [i32; 4],
    src_rect: *mut i32,
    rgba_color: *const [f32; 4],
    draw_flags: u32,
) -> u32 {
    let registry = ptr::addr_of!(RUST_TEXTURE_REGISTRY);
    if index < 0 || (index as usize) >= (*registry).items.len() {
        return 0;
    }
    let texture = (*registry).items[index as usize] as *const c_void;
    rust_renderer_draw_texture_subrect_2d(this, texture, screen_rect, src_rect, rgba_color, draw_flags)
}

unsafe extern "thiscall" fn rust_renderer_set_fog_parameters(
    this: *mut c_void,
    config: *const u32,
) {
    static LOGGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !LOGGED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        log("Rust renderer: entered +0x044 set_fog_parameters");
    }
    if this.is_null() || config.is_null() {
        return;
    }
    let obj = this.cast::<u8>();
    ptr::write_unaligned(obj.add(0x430c).cast::<i32>(), -1);
    ptr::write_unaligned(obj.add(0x4314).cast::<i32>(), -1);
    ptr::write_unaligned(obj.add(0x4330).cast::<u32>(), ptr::read_unaligned(config.add(1)));
    ptr::write_unaligned(obj.add(0x4334).cast::<u32>(), ptr::read_unaligned(config.add(2)));
    ptr::write_unaligned(obj.add(0x4338).cast::<u32>(), ptr::read_unaligned(config.add(3)));
    ptr::write_unaligned(obj.add(0x4340).cast::<u32>(), ptr::read_unaligned(config.add(4)));
}

unsafe extern "thiscall" fn rust_renderer_render_world_frame(
    this: *mut c_void,
    frame_input: *mut u32,
) {
    static LOGGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !LOGGED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        log("Rust renderer: entered +0x04c render_world_frame");
    }
    if !this.is_null() {
        let width = ptr::read_unaligned(this.cast::<u8>().add(4).cast::<i32>());
        let height = ptr::read_unaligned(this.cast::<u8>().add(8).cast::<i32>());
        let _ = RUST_ENGINE_CONTEXT.with(|slot| {
            let mut slot = slot.borrow_mut();
            slot.as_mut()
                .ok_or_else(|| "no context on world frame".to_string())
                .and_then(|context| context.set_orthographic_2d_viewport(width, height))
        });
        rust_renderer_reset_render_queue(this);
    }
    if !frame_input.is_null() && !this.is_null() {
        let width = ptr::read_unaligned(this.cast::<u8>().add(4).cast::<i32>());
        let height = ptr::read_unaligned(this.cast::<u8>().add(8).cast::<i32>());
        let vp_x = ptr::read_unaligned(frame_input.add(0)) as i32;
        let vp_y = ptr::read_unaligned(frame_input.add(1)) as i32;
        let vp_w = ptr::read_unaligned(frame_input.add(2)) as i32;
        let vp_h = ptr::read_unaligned(frame_input.add(3)) as i32;
        let fov_x = f32::from_bits(ptr::read_unaligned(frame_input.add(5)));
        let fov_y = f32::from_bits(ptr::read_unaligned(frame_input.add(6)));
        let cam_origin = [
            f32::from_bits(ptr::read_unaligned(frame_input.add(7))),
            f32::from_bits(ptr::read_unaligned(frame_input.add(8))),
            f32::from_bits(ptr::read_unaligned(frame_input.add(9))),
        ];
        let cam_angles = [
            f32::from_bits(ptr::read_unaligned(frame_input.add(10))),
            f32::from_bits(ptr::read_unaligned(frame_input.add(11))),
            f32::from_bits(ptr::read_unaligned(frame_input.add(12))),
        ];
        // RenderWorldFrame copies input +0x78 to the scene clock used by
        // BindSmdActionSlotsAndApplyPose (RendOGL 0x2001acaf).
        let render_time = f32::from_bits(ptr::read_unaligned(frame_input.add(0x1e)));
        let entity_count = ptr::read_unaligned(frame_input.add(0x23)) as usize;
        let entities_ptr = ptr::read_unaligned(frame_input.add(0x24)) as *const u32;
        static LOGGED_INPUT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if !LOGGED_INPUT.swap(true, std::sync::atomic::Ordering::Relaxed) {
            log(&format!(
                "Rust renderer: +0x04c vp=[{vp_x},{vp_y},{vp_w},{vp_h}] fov=({fov_x},{fov_y}) cam_origin={cam_origin:?} cam_angles={cam_angles:?} entity_count={entity_count}"
            ));
        }
        let mut cleared_depth = false;
        let mut has_slv = false;
        if vp_w > 0 && vp_h > 0 && cam_origin.iter().chain(cam_angles.iter()).all(|v| v.is_finite()) {
            RUST_OWNED_MODELS.with(|models_slot| {
                let mut models = models_slot.borrow_mut();
                if let Some(model) = models.iter_mut().rev().find(|m| m.slv.is_some() && !m.slv_preview.is_empty()) {
                    has_slv = true;
                    RUST_ENGINE_CONTEXT.with(|slot| {
                        if let Some(context) = slot.borrow_mut().as_mut() {
                            if !model.slv_material_upload_attempted {
                                model.slv_material_upload_attempted = true;
                                let geometry = &model.slv.as_ref().unwrap().prepared().geometry;
                                let result = renderer_texture_directory(RUST_TEXTURE_DIRECTORY).and_then(|directory| {
                                    let data = directory.parent().ok_or("texture directory has no parent")?;
                                    let scripts = shine_launcher::renderer::formats::effector::EffectorScriptIndex::scan_directory(data)?;
                                    let mut handles = Vec::with_capacity(geometry.texture_info.len());
                                    let mut invisible = Vec::with_capacity(geometry.texture_info.len());
                                    let mut sequences = Vec::with_capacity(geometry.texture_info.len());
                                    let mut additive = Vec::with_capacity(geometry.texture_info.len());
                                    let mut lightflow = Vec::with_capacity(geometry.texture_info.len());
                                    let mut lava = Vec::with_capacity(geometry.texture_info.len());
                                    let mut resolved = std::collections::HashMap::<Vec<u8>, Option<(u32, i32, i32)>>::new();
                                    let mut omitted_flares = 0usize;
                                    let mut frozen_sequences = 0usize;
                                    let mut fallback_scripts = 0usize;
                                    let mut missing_overlays = 0usize;
                                    let mut incomplete_sequences = 0usize;
                                    for info in &geometry.texture_info {
                                        let script = std::str::from_utf8(&info.name).ok().and_then(|name| scripts.get(name));
                                        let decay = if info.flags & 4 == 0 {
                                            script.and_then(shine_launcher::renderer::formats::resource::lightflow_wall_preview)
                                        } else { None };
                                        lightflow.push(decay.as_ref().map(|(_, decay)| *decay));
                                        let lava_material = if info.flags & 4 == 0 {
                                            script.and_then(shine_launcher::renderer::formats::resource::lava_wall_preview)
                                        } else { None };
                                        lava.push(lava_material.as_ref().map(|(_, tint)| *tint));
                                        let additive_sequence = if info.flags & 4 == 0 {
                                            script.and_then(shine_launcher::renderer::formats::resource::additive_wall_sequence)
                                        } else { None };
                                        let mut additive_blend = additive_sequence.as_ref().map(|_| shine_launcher::renderer::formats::resource::FallbackWallBlend::Additive);
                                        let is_invisible = info.flags & 4 == 0 && script.is_some_and(
                                            shine_launcher::renderer::formats::resource::invisible_clip_wall_script);
                                        invisible.push(is_invisible);
                                        if is_invisible {
                                            additive.push(None);
                                            handles.push(None);
                                            sequences.push(None);
                                            continue;
                                        }
                                        let material = if info.flags & 4 != 0 { None }
                                            else if let Some(script) = script {
                                                shine_launcher::renderer::formats::resource::wall_script_texture(script)
                                                    .map(|base| (base, None, false, None))
                                                    .or_else(|| shine_launcher::renderer::formats::resource::environment_wall_script(script)
                                                        .map(|(base, overlay)| (base, Some(overlay), false, None)))
                                                    .or_else(|| shine_launcher::renderer::formats::resource::cutout_wall_script(script)
                                                        .map(|base| (base, None, true, None)))
                                                    .or_else(|| shine_launcher::renderer::formats::resource::flare_wall_script_base(script)
                                                        .map(|base| { omitted_flares += 1; (base, None, false, None) }))
                                                    .or_else(|| shine_launcher::renderer::formats::resource::translucent_glass_wall_script(script)
                                                        .map(|(name, alpha)| (shine_launcher::renderer::formats::resource::WallScriptTexture { name, use_lightmap: false }, None, false, Some(alpha))))
                                                    .or_else(|| decay.as_ref().map(|(name, _)| (shine_launcher::renderer::formats::resource::WallScriptTexture {
                                                        name: name.clone(), use_lightmap: false }, None, false, Some(1.0))))
                                                    .or_else(|| lava_material.as_ref().map(|(name, tint)| (shine_launcher::renderer::formats::resource::WallScriptTexture {
                                                        name: name.clone(), use_lightmap: false }, None, false, Some(tint[3]))))
                                                    .or_else(|| shine_launcher::renderer::formats::resource::first_frame_wall_sequence(script)
                                                        .map(|base| { frozen_sequences += 1; (base, None, false, None) }))
                                                    .or_else(|| shine_launcher::renderer::formats::resource::first_frame_environment_wall_sequence(script)
                                                        .map(|(base, overlay)| { frozen_sequences += 1; (base, Some(overlay), false, None) }))
                                                    .or_else(|| additive_sequence.as_ref().map(|(frames, _)| {
                                                        (shine_launcher::renderer::formats::resource::WallScriptTexture { name: frames[0].clone(), use_lightmap: false }, None, false, None)
                                                    }))
                                                    .or_else(|| shine_launcher::renderer::formats::resource::fallback_wall_script_texture(script)
                                                        .map(|(name, blend)| {
                                                            fallback_scripts += 1;
                                                            use shine_launcher::renderer::formats::resource::FallbackWallBlend;
                                                            let alpha = match blend {
                                                                FallbackWallBlend::Alpha(alpha) => Some(alpha),
                                                                FallbackWallBlend::Additive | FallbackWallBlend::AdditiveAlpha => {
                                                                    additive_blend = Some(blend);
                                                                    None
                                                                }
                                                                FallbackWallBlend::Opaque => None,
                                                            };
                                                            let use_lightmap = blend == FallbackWallBlend::Opaque;
                                                            (shine_launcher::renderer::formats::resource::WallScriptTexture { name, use_lightmap }, None, false, alpha)
                                                        }))
                                            } else {
                                                shine_launcher::renderer::formats::resource::direct_wall_texture_name(&info.name, info.flags, false)
                                                    .map(|name| (shine_launcher::renderer::formats::resource::WallScriptTexture { name, use_lightmap: true }, None, false, None))
                                            };
                                        additive.push(additive_blend);
                                        let Some((material, overlay, cutout, alpha)) = material else {
                                            handles.push(None);
                                            sequences.push(None);
                                            continue;
                                        };
                                        let mut load = |name: &[u8]| {
                                            let key = name.iter().map(u8::to_ascii_lowercase).collect::<Vec<_>>();
                                            *resolved.entry(key).or_insert_with(|| {
                                            lookup_registered_texture_info(name).or_else(|_| {
                                                shine_launcher::renderer::formats::resource::load_named_texture_source(
                                                    &directory, name, 32 * 1024 * 1024, 32 * 1024 * 1024,
                                                ).and_then(|source| {
                                                    let index = register_renderer_texture(context, name, &source)?;
                                                    lookup_registered_texture_by_index(index as usize)
                                                })
                                            }).ok()
                                            })
                                        };
                                        let base_handle = load(&material.name);
                                        let sequence = script.and_then(shine_launcher::renderer::formats::resource::wall_texture_sequence).or(additive_sequence)
                                            .and_then(|(names, seconds)| {
                                                let frames = names.iter().map(|name| load(name)).collect::<Vec<_>>();
                                                if frames.iter().any(Option::is_none) { incomplete_sequences += 1; }
                                                frames.iter().any(Option::is_some).then_some((frames, seconds, base_handle))
                                            });
                                        let handle = base_handle.or_else(|| sequence.as_ref().and_then(|(frames, _, _)| frames.iter().flatten().copied().next()));
                                        sequences.push(sequence);
                                        let extra = match overlay {
                                            Some(overlay) => match load(&overlay.name) {
                                                Some((id, _, _)) => Some(Some((id, overlay.alpha, overlay.scale, overlay.additive, overlay.lighting_n04_turbulence))),
                                                None => { missing_overlays += 1; Some(None) },
                                            },
                                            None => Some(None),
                                        };
                                        handles.push(handle.zip(extra).map(|((id, w, h), extra)| (id, w, h, material.use_lightmap, extra, cutout, script.is_some(), alpha)));
                                    }
                                    Ok::<_, String>((handles, invisible, sequences, additive, lightflow, lava, omitted_flares, frozen_sequences, fallback_scripts, missing_overlays, incomplete_sequences))
                                });
                                match result {
                                    Ok((handles, invisible, sequences, additive, lightflow, lava, omitted_flares, frozen_sequences, fallback_scripts, missing_overlays, incomplete_sequences)) => {
                                        log(&format!("Rust renderer: SLV wall textures {}/{} resolved; {} invisible clip records omitted; complex materials skipped",
                                            handles.iter().flatten().count(), handles.len(), invisible.iter().filter(|&&value| value).count()));
                                        if omitted_flares != 0 {
                                            log(&format!("Rust renderer: {omitted_flares} wall material records omit unsupported flare effects"));
                                        }
                                        if frozen_sequences != 0 {
                                            log(&format!("Rust renderer: {frozen_sequences} sequence wall records recognized; {} have available frames, {incomplete_sequences} are incomplete", sequences.iter().flatten().count()));
                                        }
                                        if fallback_scripts != 0 || missing_overlays != 0 {
                                            log(&format!("Rust renderer: {fallback_scripts} wall scripts use approximate base-texture fallback; {missing_overlays} missing overlays omitted"));
                                        }
                                        model.slv_material_handles = handles;
                                        model.slv_invisible_materials = invisible;
                                        model.slv_lightflow_maxima = shine_launcher::renderer::formats::slv_geometry::lightflow_mesh_maxima(
                                            &model.slv_preview, &model.slv.as_ref().unwrap().prepared().geometry.texture_info, &lightflow);
                                        model.slv_lightflow = lightflow;
                                        model.slv_lava = lava;
                                        if model.slv_lava.iter().any(Option::is_some) {
                                            let procedure = (|| -> Result<_, String> {
                                                let directory = renderer_texture_directory(RUST_TEXTURE_DIRECTORY)?;
                                                let data = directory.parent().ok_or("texture directory has no parent")?;
                                                let source = shine_launcher::renderer::formats::resource::load_named_texture_source(
                                                    &directory, b"liquids/lava01", 64 * 1024 * 1024, 4 * 1024 * 1024)?;
                                                let script = std::fs::read(data.join("Effectors").join("basic").join("liquid_procedures.ses"))
                                                    .map_err(|error| format!("read lava procedure: {error}"))?;
                                                let mut lava = shine_launcher::renderer::lava::LavaPreview::from_script(
                                                    &script, source.width, source.height, &source.pixels).ok_or("unsupported lava procedure")?;
                                                let pixels = lava.advance(0.0).ok_or("lava initial frame unavailable")?.to_vec();
                                                let texture = shine_launcher::renderer::formats::resource::ArchivedTexture {
                                                    width: 128, height: 128, payload_format: 0, pixels, indexed: None, compressed: None,
                                                };
                                                let handle = context.upload_registry_texture(&texture)?;
                                                Ok((handle, lava))
                                            })();
                                            match procedure {
                                                Ok((handle, lava)) => {
                                                    for (material, is_lava) in model.slv_material_handles.iter_mut().zip(&model.slv_lava) {
                                                        if is_lava.is_some() {
                                                            if let Some(material) = material {
                                                                (material.0, material.1, material.2) = (handle, 128, 128);
                                                            }
                                                        }
                                                    }
                                                    model.slv_lava_procedure = Some((handle, lava));
                                                }
                                                Err(error) => log(&format!("Rust renderer: lava procedure unavailable; using static texture: {error}")),
                                            }
                                        }
                                        model.slv_sequences = sequences;
                                        model.slv_additive = additive;
                                    }
                                    Err(error) => log(&format!("Rust renderer: wall material preparation failed: {error}")),
                                }
                            }
                            if let Some((handle, lava)) = model.slv_lava_procedure.as_mut() {
                                if let Some(pixels) = lava.advance(render_time) {
                                    let rgba: Vec<u8> = pixels.iter().flat_map(|pixel| pixel.iter().copied()).collect();
                                    if let Err(error) = context.update_procedural_texture(*handle, 128, 128, &rgba) {
                                        log(&format!("Rust renderer: lava texture update failed: {error}"));
                                    }
                                }
                            }
                            if !model.slv_lightmap_upload_attempted {
                                model.slv_lightmap_upload_attempted = true;
                                for map in &model.slv_lightmaps {
                                    let source = shine_launcher::renderer::formats::resource::ArchivedTexture {
                                        width: 128, height: 128, payload_format: 0,
                                        pixels: map.chunks_exact(4).map(|p| [p[0], p[1], p[2], p[3]]).collect(),
                                        indexed: None,
                                        compressed: None,
                                    };
                                    match context.upload_registry_texture(&source) {
                                        Ok(handle) => model.slv_lightmap_handles.push(handle),
                                        Err(error) => {
                                            log(&format!("Rust renderer: lightmap upload failed: {error}"));
                                            if let Err(cleanup) = context.delete_registry_textures(&model.slv_lightmap_handles) {
                                                log(&format!("Rust renderer: lightmap cleanup failed: {cleanup}"));
                                            }
                                            model.slv_lightmap_handles.clear();
                                            break;
                                        }
                                    }
                                }
                                model.slv_lightmaps.clear();
                            }
                            for (material, sequence) in model.slv_material_handles.iter_mut().zip(&model.slv_sequences) {
                                if let (Some(material), Some((frames, seconds, base))) = (material, sequence) {
                                    if let Some((id, w, h)) = shine_launcher::renderer::formats::resource::available_wall_sequence_frame(*base, frames, render_time, *seconds) {
                                        if (material.0, material.1, material.2) != (id, w, h) {
                                            (material.0, material.1, material.2) = (id, w, h);
                                        }
                                    }
                                }
                            }
                            let animated = model.slv_sequences.iter().zip(&model.slv_material_handles)
                                .map(|(sequence, material)| shine_launcher::renderer::formats::slv_geometry::use_animated_wall_pass(material.is_some(), sequence.is_some()))
                                .collect::<Vec<_>>();
                            if let Err(error) = context.draw_slv_preview(height, [vp_x, vp_y, vp_w, vp_h],
                                fov_x, fov_y, cam_origin, cam_angles, render_time, &model.slv_preview, &model.slv_material_handles, &model.slv_invisible_materials, &animated, &model.slv_additive, &model.slv_lightflow, &model.slv_lightflow_maxima, &model.slv_lava,
                                &model.slv_lightmap_handles) {
                                log(&format!("Rust renderer: SLV preview failed: {error}"));
                            } else {
                                cleared_depth = true;
                            }
                        }
                    });
                }
            });
        }
        if entity_count > 1 && !entities_ptr.is_null() && vp_w > 0 && vp_h > 0 {
            let draw_self = if !this.is_null() {
                ptr::read_unaligned(this.cast::<u8>().add(0x4348).cast::<i32>()) != 0
            } else {
                false
            };
            for i in 1..entity_count {
                let entity = *entities_ptr.add(i) as *const u8;
                if entity.is_null() {
                    continue;
                }
                let ent_flags = ptr::read_unaligned(entity.add(0x20).cast::<u32>());
                if shine_launcher::renderer::formats::skeleton::preview_entity_pass(ent_flags, draw_self).is_none() {
                    continue;
                }
                let entity_model = *entity.add(0x94) as usize;
                for model_index in [entity_model, if ent_flags & 0x1000 != 0 { *entity.add(0x3b3) as usize } else { 0 }] {
                if model_index == 0 {
                    continue;
                }
                let selection = if model_index == entity_model { *entity.add(0x97) } else { 0 };
                let pending_eff: Option<(Vec<u8>, bool)> = RUST_OWNED_MODELS.with(|models_slot| {
                    let models = models_slot.borrow();
                    models.get(model_index).and_then(|m| {
                        let s = m.smd.as_ref()?;
                        let player = s.rigid_player_preview;
                        let name = if player { s.preview_effector(selection) } else { &s.default_effector };
                        let pending = if player { !m.smd_player_materials.contains_key(name) }
                            else { m.smd_texture_gl == 0 };
                        if pending && !name.is_empty() { Some((name.to_vec(), player)) } else { None }
                    })
                });
                if let Some((mut c_name, player)) = pending_eff {
                    let cache_name = c_name.clone();
                    let eff_ptr = if player {
                        let existing = RUST_OWNED_EFFECTORS.with(|slot| {
                            slot.borrow().iter().flatten().find(|e|
                                e.name.eq_ignore_ascii_case(&c_name) && e.selector == -1 && e.media_type == 5)
                                .map(|e| (&*e.record as *const shine_launcher::rendogl_abi::registry::EffectorRecord32) as *mut c_void)
                        });
                        match existing.map(Ok).unwrap_or_else(|| resolve_and_register_ui_effector(&c_name, -1, 5)) {
                            Ok(ptr) => ptr,
                            Err(error) => {
                                log(&format!("Rust renderer: player effector {:?} unavailable: {error}",
                                    String::from_utf8_lossy(&c_name)));
                                continue;
                            }
                        }
                    } else {
                        c_name.push(0);
                        rust_renderer_effector_pending(this, c_name.as_ptr(), -1, 5, 0)
                    };
                    if !eff_ptr.is_null() {
                        let eff_idx = (*(eff_ptr as *const shine_launcher::rendogl_abi::registry::EffectorRecord32)).index as usize;
                        let handles = RUST_ENGINE_CONTEXT.with(|ctx_slot| {
                            let mut ctx_slot = ctx_slot.borrow_mut();
                            let context = ctx_slot.as_mut().ok_or("no context for SMD effector")?;
                            RUST_OWNED_EFFECTORS.with(|es| {
                                let mut effectors = es.borrow_mut();
                                let e = effectors.get_mut(eff_idx).and_then(Option::as_mut)
                                    .ok_or("missing SMD effector")?;
                                if e.texture_gl_handle == 0 {
                                    let (handle, bw, bh) = resolve_named_texture_for_context(
                                        context, e.ui_state.texture_name.as_ref(), e.record.flags,
                                    )?;
                                    let mut extras = Vec::with_capacity(e.ui_state.extra_layers.len());
                                    let (mut w, mut h) = (bw, bh);
                                    for layer in &e.ui_state.extra_layers {
                                        let (eh, ew, eh_h) = resolve_named_texture_for_context(
                                            context, layer.texture_name.as_ref(), e.record.flags,
                                        )?;
                                        w = w.max(ew);
                                        h = h.max(eh_h);
                                        extras.push((eh, ew, eh_h));
                                    }
                                    e.texture_gl_handle = handle;
                                    e.base_tex_width = bw;
                                    e.base_tex_height = bh;
                                    e.extra_layer_handles = extras;
                                    e.texture_width = w;
                                    e.texture_height = h;
                                }
                                let mut fire = None;
                                let base = if e.name.eq_ignore_ascii_case(b"desk_modef") {
                                    // Fire3 is procedural; do not overwrite the shared archive texture.
                                    let directory = renderer_texture_directory(RUST_TEXTURE_DIRECTORY)?;
                                    let name = e.ui_state.texture_name.as_ref().ok_or("Fire3 missing texture")?;
                                    let original = shine_launcher::renderer::formats::resource::load_named_texture_source(
                                        &directory, name, 32 * 1024 * 1024, 32 * 1024 * 1024,
                                    )?;
                                    let colors = original.indexed.ok_or("Fire3 requires an indexed palette")?.palette;
                                    let script = std::fs::read(
                                        directory.parent().ok_or("texture directory has no parent")?
                                            .join("Effectors").join("RudyBear").join("Procedures4.ses")
                                    ).map_err(|error| format!("read Fire3 script: {error}"))?;
                                    let mut procedure = shine_launcher::renderer::fire::DeskFire::from_script(&script, colors)?;
                                    let source = shine_launcher::renderer::formats::resource::ArchivedTexture {
                                        width: 128,
                                        height: 128,
                                        payload_format: 0,
                                        pixels: procedure.advance(0).to_vec(),
                                        indexed: None,
                                        compressed: None,
                                    };
                                    fire = Some(procedure);
                                    context.upload_registry_texture(&source)?
                                } else {
                                    e.texture_gl_handle
                                };
                                Ok::<_, String>((base, e.extra_layer_handles.first().map_or(0, |l| l.0), fire))
                            })
                        });
                        let (gl_h, gl_h1, fire) = match handles {
                            Ok(handles) => handles,
                            Err(error) => {
                                log(&format!("Rust renderer: SMD effector texture reload failed: {error}"));
                                continue;
                            }
                        };
                        RUST_OWNED_MODELS.with(|models_slot| {
                            if let Some(m) = models_slot.borrow_mut().get_mut(model_index) {
                                if player {
                                    m.smd_player_materials.insert(cache_name, (gl_h, gl_h1));
                                } else {
                                    m.smd_texture_gl = gl_h;
                                    m.smd_layer1_gl = gl_h1;
                                    m.smd_fire = fire;
                                }
                            }
                        });
                    }
                }
                }
            }
            let _ = RUST_ENGINE_CONTEXT.with(|slot| {
                let mut slot = slot.borrow_mut();
                let context = slot.as_mut().ok_or_else(|| "no context on 3D frame".to_string())?;
                RUST_OWNED_MODELS.with(|models_slot| {
                    let mut models = models_slot.borrow_mut();
                    for pass in 0..2 {
                    let mut cleared_hand_depth = false;
                    for i in 1..entity_count {
                        let entity = *entities_ptr.add(i) as *const u8;
                        if entity.is_null() {
                            continue;
                        }
                        let ent_flags = ptr::read_unaligned(entity.add(0x20).cast::<u32>());
                        if shine_launcher::renderer::formats::skeleton::preview_entity_pass(ent_flags, draw_self) != Some(pass) {
                            continue;
                        }
                        let model_index = *entity.add(0x94) as usize;
                        if model_index == 0 {
                            continue;
                        }
                        let mut attachment_pose = None;
                        if let Some(model) = models.get_mut(model_index) {
                            if let Some(smd) = model.smd.as_ref() {
                                // Raw skeletal weapon vertices are bone-local and can surround
                                // the camera. Do not draw them as a single first-person mesh.
                                if pass == 1
                                    && shine_launcher::renderer::formats::skeleton::is_first_person_weapon_model(&model.name)
                                    && !smd.rigid_player_preview {
                                    continue;
                                }
                                let ent_origin = ptr::read_unaligned(entity.add(0x160).cast::<[f32; 3]>());
                                let ent_pitch = ptr::read_unaligned(entity.add(0x190).cast::<f32>());
                                let ent_yaw = ptr::read_unaligned(entity.add(0x194).cast::<f32>());
                                let ent_roll = ptr::read_unaligned(entity.add(0x198).cast::<f32>());
                                thread_local! {
                                    static LOGGED_SMD_TRANSFORMS: std::cell::RefCell<Vec<usize>> =
                                        const { std::cell::RefCell::new(Vec::new()) };
                                }
                                LOGGED_SMD_TRANSFORMS.with(|seen| {
                                    let mut seen = seen.borrow_mut();
                                    if !seen.contains(&model_index) {
                                        seen.push(model_index);
                                        log(&format!(
                                            "Rust renderer: SMD transform model_idx={model_index} name={:?} origin={ent_origin:?} angles={:?} bounds={:?}..{:?} camera={cam_origin:?} camera_angles={cam_angles:?} flags={ent_flags:#x} group0={:#x} selection={:#x}",
                                            String::from_utf8_lossy(&model.name),
                                            [ent_pitch, ent_yaw, ent_roll],
                                            smd.bounds_min, smd.bounds_max,
                                            *entity.add(0x8c), *entity.add(0x97),
                                        ));
                                    }
                                });
                                let clear_depth = if pass == 1 {
                                    let first = !cleared_hand_depth;
                                    cleared_hand_depth = true;
                                    first
                                } else { !cleared_depth };
                                cleared_depth = true;
                                let (texture, layer1) = if smd.rigid_player_preview {
                                    model.smd_player_materials.get(smd.preview_effector(*entity.add(0x97)))
                                        .copied().unwrap_or((0, 0))
                                } else { (model.smd_texture_gl, model.smd_layer1_gl) };
                                // Player preview also supports the observed running transition.
                                let animated_model = (pass == 1
                                    && shine_launcher::renderer::formats::skeleton::is_first_person_weapon_model(&model.name))
                                    || (pass == 0 && shine_launcher::renderer::formats::skeleton::is_player_model(&model.name)
                                        && player_animation_enabled());
                                let rotations = if pass == 0 && model.bone_group_count > 0 {
                                    smd.skeleton.as_ref().and_then(|s| {
                                        let records = std::slice::from_raw_parts(entity.add(0x2b0), model.bone_group_count * 20);
                                        shine_launcher::renderer::formats::skeleton::parse_bone_rotations(
                                            records, model.bone_group_count, s.bone_names.len()).ok()
                                    }).unwrap_or_default()
                                } else { Vec::new() };
                                let mut posed_vertices = if animated_model
                                    && !model.sma_actions.is_empty()
                                {
                                    let state = std::slice::from_raw_parts(entity.add(0x19c), 0x114);
                                    let result = shine_launcher::renderer::formats::sma::parse_pose_slots_at(state, model.sma_actions.len(), Some(render_time))
                                        .and_then(|slots| {
                                            if pass == 1 && slots.len() >= 2 {
                                                shine_launcher::renderer::formats::sma::validate_weapon_preview_slots(&slots)?;
                                                let skeleton = smd.skeleton.as_ref().ok_or("missing skeleton")?;
                                                return skeleton.layered_pose_matrices_with_rotations(&model.sma_actions, &slots, false, &rotations);
                                            }
                                            if pass == 0 && slots.len() >= 2 && slots.iter().skip(1).all(|slot| {
                                                model.sma_actions.get(slot.action_index).is_some_and(|a|
                                                    shine_launcher::renderer::formats::sma::supported_player_preview_layer(
                                                        slot, a, shine_launcher::renderer::formats::sma::player_action_enabled(std::env::var_os("SHINE_EXPERIMENT_PLAYER_FIRE").as_deref())))
                                            })
                                            {
                                                let skeleton = smd.skeleton.as_ref().ok_or("missing skeleton")?;
                                                return skeleton.layered_pose_matrices_with_rotations(&model.sma_actions, &slots, ent_flags & 0x800 == 0, &rotations);
                                            }
                                             let slot = if pass == 0 {
                                                 *shine_launcher::renderer::formats::sma::player_preview_slot(&slots, &model.sma_actions)?
                                             } else {
                                                 *shine_launcher::renderer::formats::sma::single_weapon_preview_slot(&slots)?
                                            };
                                            if pass == 0 && std::env::var_os("SHINE_TRACE_SMD_ACTIONS").is_some_and(|v| v == "1") {
                                                static POSE_SAMPLES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
                                                let sample = POSE_SAMPLES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                                if sample % 60 == 0 && sample < 7680 {
                                                    log(&format!("Rust renderer: player pose sample model={:?} entity={entity:p} action={} frame={} next={} fraction={} render_time={render_time}",
                                                        String::from_utf8_lossy(&model.name), slot.action_index + 1, slot.frame, slot.next_frame, slot.fraction));
                                                }
                                            }
                                            let skeleton = smd.skeleton.as_ref().ok_or("missing skeleton")?;
                                             skeleton.layered_pose_matrices_with_rotations(&model.sma_actions, &[slot], ent_flags & 0x800 == 0, &rotations)
                                         })
                                         .and_then(|matrices| {
                                             let skeleton = smd.skeleton.as_ref().ok_or("missing skeleton")?;
                                             let vertices = smd.rigid_source_vertices.as_deref().ok_or("missing rigid vertices")?;
                                             let posed = skeleton.rigid_vertices_from_matrices(vertices, &matrices)?;
                                             if pass == 0 && shine_launcher::renderer::formats::skeleton::is_player_model(&model.name) {
                                                 attachment_pose = Some(matrices);
                                             }
                                             Ok(posed)
                                         });
                                    if pass == 0 && std::env::var_os("SHINE_TRACE_SMD_ACTIONS").is_some_and(|v| v == "1") {
                                        if let Err(reason) = result.as_ref() {
                                            thread_local! {
                                                static LOGGED_PLAYER_POSE_FAILURES: std::cell::RefCell<Vec<(usize, &'static str)>> =
                                                    const { std::cell::RefCell::new(Vec::new()) };
                                            }
                                            LOGGED_PLAYER_POSE_FAILURES.with(|seen| {
                                                let mut seen = seen.borrow_mut();
                                                if !seen.contains(&(model_index, *reason)) && seen.len() < 128 {
                                                    seen.push((model_index, *reason));
                                                    log(&format!("Rust renderer: player pose {:?} static fallback: {reason}", String::from_utf8_lossy(&model.name)));
                                                }
                                            });
                                        }
                                    }
                                    result.ok()
                                } else {
                                    if animated_model && pass == 0 && model.sma_actions.is_empty()
                                        && std::env::var_os("SHINE_TRACE_SMD_ACTIONS").is_some_and(|v| v == "1") {
                                        thread_local! {
                                            static LOGGED_MISSING_PLAYER_SMA: std::cell::RefCell<Vec<usize>> =
                                                const { std::cell::RefCell::new(Vec::new()) };
                                        }
                                        LOGGED_MISSING_PLAYER_SMA.with(|seen| {
                                            let mut seen = seen.borrow_mut();
                                            if !seen.contains(&model_index) && seen.len() < 128 {
                                                seen.push(model_index);
                                                log(&format!("Rust renderer: player pose {:?} static fallback: no SMA actions", String::from_utf8_lossy(&model.name)));
                                            }
                                        });
                                    }
                                    None
                                };
                                if posed_vertices.is_none() && animated_model && pass == 0 && !rotations.is_empty()
                                    && smd.rigid_player_preview
                                    && shine_launcher::renderer::formats::skeleton::is_player_model(&model.name)
                                {
                                    if let (Some(skeleton), Some(vertices)) = (smd.skeleton.as_ref(), smd.rigid_source_vertices.as_deref()) {
                                        if let Ok(matrices) = skeleton.static_preview_matrices_with_rotations(&rotations) {
                                            if let Ok(posed) = skeleton.rigid_vertices_from_matrices(vertices, &matrices) {
                                                posed_vertices = Some(posed);
                                                attachment_pose = Some(matrices);
                                            }
                                        }
                                    }
                                }
                                if attachment_pose.is_none() && pass == 0 && ent_flags & 0x1000 != 0
                                    && smd.rigid_player_preview
                                    && shine_launcher::renderer::formats::skeleton::is_player_model(&model.name)
                                {
                                    attachment_pose = smd.skeleton.as_ref()
                                        .and_then(|s| s.static_preview_matrices().ok());
                                }
                                if posed_vertices.is_some() {
                                    thread_local! {
                                        static LOGGED_ANIMATED_MODELS: std::cell::RefCell<Vec<usize>> =
                                            const { std::cell::RefCell::new(Vec::new()) };
                                    }
                                    LOGGED_ANIMATED_MODELS.with(|seen| {
                                        let mut seen = seen.borrow_mut();
                                        if !seen.contains(&model_index) {
                                            seen.push(model_index);
                                            log(&format!("Rust renderer: SMD {:?} using experimental rigid animation", String::from_utf8_lossy(&model.name)));
                                        }
                                    });
                                }
                                let draw_res = context.draw_smd_3d(
                                    height,
                                    [vp_x, vp_y, vp_w, vp_h],
                                    fov_x,
                                    fov_y,
                                    cam_origin,
                                    cam_angles,
                                    ent_origin,
                                    [ent_pitch, ent_yaw, ent_roll],
                                    smd,
                                    texture,
                                    layer1,
                                    model.smd_fire.as_mut(),
                                    clear_depth,
                                    shine_launcher::renderer::formats::skeleton::is_player_model(&model.name),
                                    smd.skeleton.as_ref().and_then(|s| s.shipped_hand_flash_range(&model.name)),
                                    if pass == 1 && smd.rigid_player_preview && posed_vertices.is_none() {
                                        shine_launcher::renderer::formats::skeleton::first_person_preview_offset(&model.name, smd.bounds_max)
                                    } else { [0.0; 3] },
                                    posed_vertices.as_deref(),
                                    None,
                                );
                                static FRAME_CTR: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
                                let fnum = FRAME_CTR.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                if fnum == 0 || fnum == 30 {
                                    log(&format!(
                                        "Rust renderer: +0x04c f={fnum} draw_smd_3d model_idx={model_index} ent_origin={ent_origin:?} ent_angles=[{ent_pitch},{ent_yaw},{ent_roll}] gl_tex={} gl_l1={} scale={} res={draw_res:?}",
                                        model.smd_texture_gl,
                                        model.smd_layer1_gl,
                                        smd.scale
                                    ));
                                }
                            }
                        }
                        if let Some(matrices) = attachment_pose.as_deref() {
                            if let Some((attached_index, matrix)) =
                                shine_launcher::renderer::formats::skeleton::attachment_matrix(
                                    ent_flags, *entity.add(0x3b2), *entity.add(0x3b3), models.len(), matrices)
                            {
                                if let Some(attached) = models.get_mut(attached_index) {
                                    if shine_launcher::renderer::formats::skeleton::is_hand_model(&attached.name) {
                                        if let Some(smd) = attached.smd.as_ref().filter(|s| s.rigid_player_preview) {
                                            let (texture, layer1) = attached.smd_player_materials
                                                .get(smd.preview_effector(0)).copied().unwrap_or((0, 0));
                                            let origin = ptr::read_unaligned(entity.add(0x160).cast::<[f32; 3]>());
                                            let angles = [
                                                ptr::read_unaligned(entity.add(0x190).cast::<f32>()),
                                                ptr::read_unaligned(entity.add(0x194).cast::<f32>()),
                                                ptr::read_unaligned(entity.add(0x198).cast::<f32>()),
                                            ];
                                            let _ = context.draw_smd_3d(height, [vp_x, vp_y, vp_w, vp_h],
                                                fov_x, fov_y, cam_origin, cam_angles, origin, angles, smd,
                                                texture, layer1, attached.smd_fire.as_mut(), false, false,
                                                smd.skeleton.as_ref().and_then(|s|
                                                    s.hidden_attachment_flash_range(&attached.name, ent_flags)),
                                                [0.; 3], None, Some(&matrix));
                                        }
                                    }
                                }
                            }
                        }
                    }
                    }
                    Ok::<(), String>(())
                })?;
                context.set_orthographic_2d_viewport(width, height)
            });
        }
        let _ = RUST_ENGINE_CONTEXT.with(|slot| {
            if let Some(context) = slot.borrow_mut().as_mut() {
                context.set_orthographic_2d_viewport(width, height)
            } else { Ok(()) }
        });
        ptr::write_unaligned(frame_input.add(0x1f), 0);
        ptr::write_unaligned(frame_input.add(0x2f), 0);
    }
}

unsafe extern "thiscall" fn rust_renderer_begin_frame(
    _this: *mut c_void, _arg1: u32, separation: f32, _arg3: u32, _arg4: u32,
) -> u32 {
    if trace_loading_render() {
        log(&format!("Rust renderer: loading trace begin_frame separation={separation}"));
    }
    static LOGGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !LOGGED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        log("Rust renderer: entered +0x03c begin_frame");
    }
    let result = RUST_ENGINE_CONTEXT.with(|slot| {
        let mut slot = slot.borrow_mut();
        slot.as_mut().ok_or_else(|| "no context on frame thread".to_string())
            .and_then(|context| context.experimental_begin_frame(separation))
    });
    if let Err(error) = result { log(&format!("Rust renderer: {error}")); std::process::abort(); }
    1
}

unsafe extern "thiscall" fn rust_renderer_end_frame(_this: *mut c_void) {
    if trace_loading_render() {
        log("Rust renderer: loading trace end_frame");
    }
    static LOGGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !LOGGED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        log("Rust renderer: entered +0x040 end_frame");
    }
    let result = RUST_ENGINE_CONTEXT.with(|slot| {
        let mut slot = slot.borrow_mut();
        slot.as_mut().ok_or_else(|| "no context on frame thread".to_string())
            .and_then(|context| context.experimental_end_frame())
    });
    if let Err(error) = result { log(&format!("Rust renderer: {error}")); std::process::abort(); }
}

// An owned reference, not a borrowed module handle. Both partial failures and
// the intentional stop release it before the process terminates.
struct RendererLibrary(Handle);

impl Drop for RendererLibrary {
    fn drop(&mut self) {
        unsafe { FreeLibrary(self.0); }
    }
}

unsafe fn probe_default_gl_driver() -> Result<(), String> {
    let gl = LoadLibraryA(b"opengl32.dll\0".as_ptr().cast());
    if gl.is_null() {
        return Err("LoadLibraryA(opengl32.dll) failed".into());
    }
    let gl = RendererLibrary(gl);
    let gdi = LoadLibraryA(b"gdi32.dll\0".as_ptr().cast());
    if gdi.is_null() {
        return Err("LoadLibraryA(gdi32.dll) failed".into());
    }
    let gdi = RendererLibrary(gdi);
    // Only the functions required by the next context-creation milestone are
    // checked here; this is not the original complete GL function resolver.
    for (library, symbol) in [
        (gl.0, &b"wglCreateContext\0"[..]),
        (gl.0, &b"wglMakeCurrent\0"[..]),
        (gl.0, &b"wglDeleteContext\0"[..]),
        (gl.0, &b"glGetString\0"[..]),
        (gdi.0, &b"ChoosePixelFormat\0"[..]),
        (gdi.0, &b"SetPixelFormat\0"[..]),
        (gdi.0, &b"DescribePixelFormat\0"[..]),
    ] {
        if GetProcAddress(library, symbol.as_ptr().cast()).is_null() {
            return Err(format!("missing driver export {}", String::from_utf8_lossy(&symbol[..symbol.len() - 1])));
        }
    }
    if std::env::var_os("SHINE_TEST_RUST_RENDERER_MISSING_EXPORT").as_deref()
        == Some(std::ffi::OsStr::new("1")) {
        let missing = b"shine_test_missing_gl_export\0";
        if GetProcAddress(gl.0, missing.as_ptr().cast()).is_null() {
            return Err("missing driver export shine_test_missing_gl_export".into());
        }
        return Err("synthetic missing export unexpectedly exists".into());
    }
    Ok(())
}

unsafe extern "thiscall" fn rust_renderer_initialize(_this: *mut c_void, title: *const c_char) -> u32 {
    match probe_default_gl_driver() {
        Ok(()) => log("Rust renderer: default OpenGL and GDI libraries loaded; context-creation exports resolved and libraries released"),
        Err(error) => {
            log(&format!("Rust renderer: driver probe failed: {error}; libraries released; terminating"));
            ExitProcess(1);
        }
    }
    let mut settings = match read_renderer_video_settings(RUST_FIND_CVAR) {
        Ok(settings) => {
            log(&format!("Rust renderer: video settings {}x{} fullscreen={} position={},{} color={} depth={} alpha={} stencil={}",
            settings.width, settings.height, settings.fullscreen, settings.x, settings.y,
            settings.color, settings.depth, settings.alpha, settings.stencil));
            settings
        },
        Err(error) => {
            log(&format!("Rust renderer: video settings failed: {error}; terminating"));
            ExitProcess(1);
        }
    };
    let borderless = settings.fullscreen != 0
        && std::env::var_os("SHINE_RUST_RENDERER_BORDERLESS").as_deref() == Some(std::ffi::OsStr::new("1"))
        && std::env::var_os("SHINE_TEST_RUST_RENDERER_TRAP").as_deref() != Some(std::ffi::OsStr::new("1"));
    if borderless {
        match rust_renderer_window::desktop_dimensions() {
            Ok((width, height)) => {
                log(&format!("Rust renderer: borderless desktop dimensions {width}x{height}"));
                settings.width = width;
                settings.height = height;
            }
            Err(error) => {
                log(&format!("Rust renderer: borderless desktop query failed: {error}; terminating"));
                ExitProcess(1);
            }
        }
    }
    if unsafe_renderer_return_enabled() && !_this.is_null() {
        let object = _this.cast::<u8>();
        ptr::write_unaligned(object.add(4).cast::<i32>(), settings.width);
        ptr::write_unaligned(object.add(8).cast::<i32>(), settings.height);
        ptr::write_unaligned(object.add(0x14).cast::<i32>(), settings.stencil);
    }
    let filter = match register_renderer_filter(RUST_REGISTER_CVAR, RUST_FIND_CVAR) {
        Ok(filter) => {
            log(&format!("Rust renderer: registered gl_TextureFilter={filter}"));
            filter
        }
        Err(error) => {
            log(&format!("Rust renderer: texture filter registration failed: {error}; terminating"));
            ExitProcess(1);
        }
    };
    let synthetic = std::env::var_os("SHINE_TEST_RUST_RENDERER_TRAP").as_deref()
        == Some(std::ffi::OsStr::new("1"));
    let startup_sources = if !synthetic || std::env::var_os("SHINE_TEST_RUST_RENDERER_ASSET_DIRECTORY").is_some() {
        let sources = renderer_texture_directory(RUST_TEXTURE_DIRECTORY)
            .and_then(|directory| shine_launcher::renderer::formats::resource::load_startup_texture_sources(&directory));
        match sources {
            Ok(sources) => {
                log(&format!("Rust renderer: startup texture sources loaded from engine directory: notex={}x{} white={}x{} dot_r={}x{} (source data only; registry pending)",
                    sources.notex.width, sources.notex.height, sources.white.width, sources.white.height,
                    sources.dot_r.width, sources.dot_r.height));
                Some(sources)
            }
            Err(error) => {
                log(&format!("Rust renderer: startup texture sources failed: {error}; terminating"));
                ExitProcess(1);
            }
        }
    } else { None };
    if synthetic && unsafe_renderer_return_enabled()
        && std::env::var_os("SHINE_TEST_RUST_RENDERER_RETURN").is_some() {
        log("Rust renderer: synthetic-only initializer return without a window");
        return 1;
    }
    if std::env::var_os("SHINE_TEST_RUST_RENDERER_TRAP").as_deref() != Some(std::ffi::OsStr::new("1"))
        || std::env::var_os("SHINE_TEST_RUST_RENDERER_WINDOW").is_some() {
        let synthetic = std::env::var_os("SHINE_TEST_RUST_RENDERER_TRAP").as_deref() == Some(std::ffi::OsStr::new("1"));
        let visible = (synthetic
            && std::env::var_os("SHINE_TEST_RUST_RENDERER_VISIBLE").as_deref() == Some(std::ffi::OsStr::new("1")))
            || (!synthetic && unsafe_renderer_return_enabled());
        let mut synthetic_output = ptr::null_mut();
        let engine_window = if synthetic {
            if std::env::var_os("SHINE_TEST_RUST_RENDERER_ENGINE_WINDOW").is_some() {
                Some(rust_renderer_window::synthetic_engine_window(&mut synthetic_output))
            } else { None }
        } else {
            match renderer_engine_window(title, settings.x, settings.y) {
                Ok(window) => Some(window),
                Err(error) => {
                    log(&format!("Rust renderer: engine window inputs failed: {error}; terminating"));
                    ExitProcess(1);
                }
            }
        };
        let result = rust_renderer_window::probe(settings.width, settings.height, settings.color as u8,
            settings.depth as u8, settings.alpha as u8, settings.stencil as u8, engine_window, &filter, visible,
            !synthetic && settings.fullscreen != 0, borderless,
            startup_sources.as_ref());
        let result = result.and_then(|(mut context, renderer)| {
            if !synthetic && unsafe_renderer_return_enabled() {
                let sources = startup_sources.as_ref().ok_or("missing startup texture sources")?;
                for (offset, name, source) in [
                    (0x4378usize, &b"T00/notex"[..], &sources.notex),
                    (0x437cusize, &b"T00/white"[..], &sources.white),
                    (0x4380usize, &b"Lens/dot_r"[..], &sources.dot_r),
                ] {
                    let index = register_renderer_texture_with_persistence(&mut context, name, source, true)?;
                    let address = (*ptr::addr_of!(RUST_TEXTURE_REGISTRY)).items[index as usize];
                    ptr::write_unaligned(_this.cast::<u8>().add(offset).cast::<u32>(), address);
                }
                RUST_ENGINE_CONTEXT.with(|slot| *slot.borrow_mut() = Some(context));
                load_renderer_fonts(_this)?;
                ptr::write_unaligned(_this.cast::<u8>().add(0x4398).cast::<u32>(), 1);
                log("Rust renderer: UNSAFE engine-return mode retains window/context on initializer thread");
                return Ok(renderer);
            }
            let presented = if visible {
                context.test_nested_context_restore(&filter)
                    .and_then(|()| context.present_diagnostic(3000))
            } else { Ok(()) };
            drop(context);
            presented.map(|()| renderer)
        });
        if synthetic && !synthetic_output.is_null() {
            log("Rust renderer: synthetic HWND output was not restored; terminating");
            ExitProcess(1);
        }
        match result {
            Ok(renderer) if !synthetic && unsafe_renderer_return_enabled() =>
                log(&format!("Rust renderer: retained experimental WGL context; GL_RENDERER={renderer}")),
            Ok(renderer) => log(&format!("Rust renderer: temporary WGL context created; GL_RENDERER={renderer}; temporary resource cleanup attempted")),
            Err(error) => {
                log(&format!("Rust renderer: temporary WGL context failed: {error}; temporary resource cleanup attempted; terminating"));
                ExitProcess(1);
            }
        }
        if !synthetic && unsafe_renderer_return_enabled() {
            log("Rust renderer: UNSAFE initialization returns with incomplete registries and methods");
            return 1;
        }
        log("Rust renderer: UNIMPLEMENTED default/fog textures, fonts and persistent engine window; terminating");
    } else {
        log("Rust renderer: UNIMPLEMENTED window/context creation; terminating (synthetic test skips graphical probe)");
    }
    ExitProcess(1)
}

// Two renderer selection paths call the same MSVC thiscall method with six
// stack arguments. Their meanings beyond selector and interface are unknown.
unsafe extern "thiscall" fn rust_render_load(
    _this: *mut c_void,
    _arg1: u32,
    _arg2: u32,
    _selector: *mut c_char,
    interface: *mut c_void,
    _arg5: u32,
    _callback: *mut c_void,
) -> *mut c_void {
    debug_assert!(!shine_launcher::renderer::renderer_available());
    if std::env::var_os("SHINE_RUST_RENDERER_TRAP").as_deref()
        == Some(std::ffi::OsStr::new("1")) || unsafe_renderer_return_enabled() {
        if interface.is_null() {
            log("Rust renderer: null factory interface; terminating");
            ExitProcess(1);
        }
        let table = ptr::addr_of_mut!(RUST_RENDERER_VTABLE).cast::<usize>();
        for (i, trap) in RENDERER_MISSING_SLOTS.iter().enumerate() {
            table.add(i).write(*trap as usize);
        }
        table.add(0x2c / 4).write(rust_renderer_initialize as *const () as usize);
        table.add(0x38 / 4).write(rust_renderer_factory_value as *const () as usize);
        table.add(0x54 / 4).write(rust_renderer_windows_gl_initialized as *const () as usize);
        table.add(0xac / 4).write(rust_renderer_texture_load as *const () as usize);
        table.add(0xb0 / 4).write(rust_renderer_get_texture_info as *const () as usize);
        table.add(0xf4 / 4).write(rust_renderer_effector_pending as *const () as usize);
        if unsafe_renderer_return_enabled() {
            table.add(0x00 / 4).write(rust_renderer_wrap_font_text_from_current_cursor as *const () as usize);
            table.add(0x04 / 4).write(rust_renderer_draw_formatted_font_text as *const () as usize);
            table.add(0x08 / 4).write(rust_renderer_measure_and_wrap_font_text as *const () as usize);
            table.add(0x0c / 4).write(rust_renderer_draw_scaled_font_glyph as *const () as usize);
            table.add(0x10 / 4).write(rust_renderer_select_font_index as *const () as usize);
            table.add(0x14 / 4).write(rust_renderer_get_font_index as *const () as usize);
            table.add(0x18 / 4).write(rust_renderer_get_selected_font_slot as *const () as usize);
            table.add(0x1c / 4).write(rust_renderer_get_font_glyph_size as *const () as usize);
            table.add(0x20 / 4).write(rust_renderer_get_font_glyph_width as *const () as usize);
            table.add(0x24 / 4).write(rust_renderer_get_font_glyph_height as *const () as usize);
            table.add(0x28 / 4).write(rust_renderer_delete as *const () as usize);
            table.add(0x30 / 4).write(rust_renderer_handle_activation_change as *const () as usize);
            table.add(0x34 / 4).write(rust_renderer_shutdown as *const () as usize);
            table.add(0x3c / 4).write(rust_renderer_begin_frame as *const () as usize);
            table.add(0x40 / 4).write(rust_renderer_end_frame as *const () as usize);
            table.add(0x44 / 4).write(rust_renderer_set_fog_parameters as *const () as usize);
            table.add(0x4c / 4).write(rust_renderer_render_world_frame as *const () as usize);
            table.add(0x50 / 4).write(rust_renderer_load_model_by_name as *const () as usize);
            table.add(0x58 / 4).write(rust_renderer_clear_buffers as *const () as usize);
            table.add(0x6c / 4).write(rust_renderer_draw_texture_quad_by_name as *const () as usize);
            table.add(0x70 / 4).write(rust_renderer_draw_texture_quad_by_registry_index as *const () as usize);
            table.add(0x74 / 4).write(rust_renderer_draw_texture_quad_2d as *const () as usize);
            table.add(0x78 / 4).write(rust_renderer_draw_bound_texture_quad_2d as *const () as usize);
            table.add(0x7c / 4).write(rust_renderer_draw_texture_subrect_2d as *const () as usize);
            table.add(0x80 / 4).write(rust_renderer_draw_texture_subrect_2d_by_index as *const () as usize);
            table.add(0x84 / 4).write(rust_renderer_draw_effector_quad_by_name as *const () as usize);
            table.add(0x88 / 4).write(rust_renderer_draw_effector_quad_by_index as *const () as usize);
            table.add(0x8c / 4).write(rust_renderer_queue_effect_quad as *const () as usize);
            table.add(0x94 / 4).write(rust_renderer_queue_partial_effector_quad_by_index as *const () as usize);
            table.add(0x98 / 4).write(rust_renderer_queue_partial_effector_quad as *const () as usize);
            table.add(0xa0 / 4).write(rust_renderer_reset_render_queue as *const () as usize);
            table.add(0xa4 / 4).write(rust_renderer_sort_and_render_queued_effectors as *const () as usize);
            table.add(0xdc / 4).write(rust_renderer_create_dynamic_texture as *const () as usize);
            table.add(0xe0 / 4).write(rust_renderer_destroy_dynamic_texture as *const () as usize);
            table.add(0xe4 / 4).write(rust_renderer_upload_dynamic_texture as *const () as usize);
            table.add(0xf0 / 4).write(rust_renderer_prebind_registry_textures as *const () as usize);
            table.add(0xf8 / 4).write(rust_renderer_effector_clone as *const () as usize);
            table.add(0xfc / 4).write(rust_renderer_effector_delete as *const () as usize);
            table.add(0x104 / 4).write(rust_renderer_clear_queued_polygon_counts as *const () as usize);
            table.add(0x108 / 4).write(rust_renderer_queue_indexed_effector_triangle_fan as *const () as usize);
            table.add(0x10c / 4).write(rust_renderer_get_effector_draw_routine_by_mode as *const () as usize);
            table.add(0x114 / 4).write(rust_renderer_clear_resources as *const () as usize);
            table.add(0x118 / 4).write(rust_renderer_get_selection as *const () as usize);
            table.add(0x11c / 4).write(rust_renderer_set_selection as *const () as usize);
            table.add(0x148 / 4).write(rust_renderer_get_global_pointer as *const () as usize);
        }
        let object = ptr::addr_of_mut!(RUST_RENDERER_OBJECT).cast::<u32>();
        ptr::write_bytes(object, 0, 0x4cc4 / 4);
        object.write(table as u32);
        ptr::write_unaligned(object.cast::<u8>().add(0x4300).cast::<u32>(), 0x40);
        let effector_header = ptr::addr_of_mut!(RUST_EFFECTOR_HEADER);
        if (*effector_header).items_address == 0 {
            (*effector_header).items_address = ptr::addr_of_mut!(RUST_EFFECTOR_TABLE).cast::<u32>() as u32;
            (*effector_header).capacity = shine_launcher::rendogl_abi::registry::EFFECTOR_SLOTS as i32;
        }
        let outputs = shine_launcher::rendogl_abi::factory::PublishedRegistryAddresses32 {
            model_load_callback: rust_model_load_callback as *const () as u32,
            model_items_address: ptr::addr_of_mut!(RUST_MODEL_ITEMS) as u32,
            model_count_address: ptr::addr_of_mut!(RUST_MODEL_COUNT) as u32,
            texture_registry_address: ptr::addr_of_mut!(RUST_TEXTURE_REGISTRY.items) as u32,
            effector_items_address: ptr::addr_of_mut!((*effector_header).items_address) as u32,
            effector_registry_count_address: ptr::addr_of_mut!((*effector_header).count_candidate) as u32,
        };
        let mut exchange = shine_launcher::rendogl_abi::factory::FactoryInterface32::default();
        if exchange.publish(outputs).is_err() {
            log("Rust renderer: invalid registry publication; terminating");
            ExitProcess(1);
        }
        // The real engine loader creates the object, publishes registry
        // addresses, then invokes +0x2c. Invoke it here because our hook
        // replaces that loader, not merely its factory.
        // The incoming stack structure can contain uninitialized words; write
        // only the six factory outputs, never copy or read the rest.
        let bytes = interface.cast::<u8>();
        RUST_ENGINE_ALLOCATOR = ptr::read_unaligned(bytes.cast::<u32>());
        RUST_FIND_CVAR = ptr::read_unaligned(bytes.add(0x84).cast::<u32>());
        RUST_REGISTER_CVAR = ptr::read_unaligned(bytes.add(0x7c).cast::<u32>());
        RUST_TEXTURE_DIRECTORY = ptr::read_unaligned(bytes.add(0x14).cast::<u32>());
        RUST_CURSOR_X_PTR = ptr::read_unaligned(bytes.add(0x48).cast::<u32>()) as *mut i32;
        RUST_CURSOR_Y_PTR = ptr::read_unaligned(bytes.add(0x4c).cast::<u32>()) as *mut i32;
        RUST_WINDOW_INPUTS = [
            ptr::read_unaligned(bytes.add(0x9c).cast::<u32>()),
            ptr::read_unaligned(bytes.add(0xa0).cast::<u32>()),
            ptr::read_unaligned(bytes.add(0xa4).cast::<u32>()),
        ];
        for (offset, value) in [
            (0xac, exchange.model_load_callback), (0xb0, exchange.model_items_address),
            (0xb4, exchange.model_count_address), (0xb8, exchange.texture_registry_address),
            (0xc0, exchange.effector_items_address), (0xc4, exchange.effector_registry_count_address),
        ] {
            ptr::write_unaligned(bytes.add(offset).cast::<u32>(), value);
        }
        if unsafe_renderer_return_enabled() {
            let base = ENGINE_BASE.load(Ordering::Acquire) as usize;
            if base == 0 { log("Rust renderer: missing engine base"); ExitProcess(1); }
            if !_selector.is_null() {
                let selection = ptr::addr_of_mut!(RUST_RENDERER_SELECTION).cast::<u8>();
                let mut terminated = false;
                for i in 0..256 {
                    let mut byte = 0u8;
                    let mut read = 0usize;
                    if ReadProcessMemory(GetCurrentProcess(), _selector.wrapping_add(i).cast(),
                        (&mut byte as *mut u8).cast(), 1, &mut read) == 0 || read != 1 {
                        log("Rust renderer: unreadable renderer selection"); ExitProcess(1);
                    }
                    selection.add(i).write(byte);
                    if byte == 0 { terminated = true; break; }
                }
                if !terminated { log("Rust renderer: renderer selection too long"); ExitProcess(1); }
                ptr::write_unaligned(bytes.add(0x2c).cast::<u32>(), selection as u32);
            }
            if !_callback.is_null() {
                let callback: unsafe extern "C" fn() = std::mem::transmute(_callback);
                callback();
            }
            for (offset, value) in [
                (0x460ad0, exchange.model_load_callback), (0x460acc, exchange.model_items_address),
                (0x460ac8, exchange.model_count_address), (0x460abc, exchange.texture_registry_address),
                (0x460ac4, exchange.effector_items_address), (0x460ac0, exchange.effector_registry_count_address),
            ] { ptr::write_unaligned((base + offset) as *mut u32, value); }
        }
        log("Rust renderer: experimental factory published placeholder registries; invoking vtable +0x2c");
        let initialize: unsafe extern "thiscall" fn(*mut c_void, *const c_char) -> u32 =
            std::mem::transmute(table.add(0x2c / 4).read());
        let initialized = initialize(object.cast(), _arg5 as *const c_char);
        if unsafe_renderer_return_enabled() && initialized != 0 {
            log("Rust renderer: UNSAFE returning incomplete renderer object to engine; crash or corruption likely");
            return object.cast();
        }
        log("Rust renderer: initializer unexpectedly returned; terminating");
        ExitProcess(1);
    }
    log("Rust renderer scaffold cannot initialize a renderer yet");
    ptr::null_mut()
}

// Snapshot only: do not call unknown callbacks or keep pointers past this hook.
unsafe fn trace_renderer_words(label: &str, address: *const c_void, words: usize) {
    let mut values = vec![0u32; words];
    let mut read = 0usize;
    if address.is_null() || ReadProcessMemory(
        GetCurrentProcess(), address, values.as_mut_ptr().cast(), words * 4, &mut read,
    ) == 0 || read != words * 4 {
        log(&format!("renderer snapshot {label} address={address:p} unavailable bytes_read={read}"));
        return;
    }
    for (row, chunk) in values.chunks(4).enumerate() {
        let fields = chunk.iter().enumerate()
            .map(|(i, value)| format!("+{:#05x}={:#010x}", (row * 4 + i) * 4, value))
            .collect::<Vec<_>>().join(" ");
        log(&format!("renderer snapshot {label} {fields}"));
    }
}

unsafe extern "thiscall" fn trace_render_load(
    this: *mut c_void,
    arg1: u32,
    arg2: u32,
    selector: *mut c_char,
    interface: *mut c_void,
    arg5: u32,
    callback: *mut c_void,
) -> *mut c_void {
    let saved_error = GetLastError();
    let name = if selector.is_null() {
        "<null>".into()
    } else {
        CStr::from_ptr(selector).to_string_lossy().into_owned()
    };
    log(&format!("renderer load enter this={:p} arg1={:#x} arg2={:#x} selector={:?} interface={:p} arg5={:#x} callback={:p}",
        this, arg1, arg2, name, interface, arg5, callback));
    let detail = std::env::var_os("SHINE_TRACE_RENDER_DETAIL").as_deref()
        == Some(std::ffi::OsStr::new("1"));
    if detail {
        trace_renderer_words("interface-before", interface, 0xc8 / 4);
    }
    let original = ORIGINAL_RENDER_LOAD.load(Ordering::Acquire);
    let load: unsafe extern "thiscall" fn(*mut c_void, u32, u32, *mut c_char, *mut c_void, u32, *mut c_void) -> *mut c_void =
        std::mem::transmute(original);
    SetLastError(saved_error);
    let result = load(this, arg1, arg2, selector, interface, arg5, callback);
    let result_error = GetLastError();
    log(&format!("renderer load returned object={:p} last_error={} (not necessarily an error)", result, result_error));
    if detail {
        trace_renderer_words("interface-after", interface, 0xc8 / 4);
        trace_renderer_words("returned-object", result, 4);
    }
    let module = GetModuleHandleA(b"RendOGL.dll\0".as_ptr().cast());
    if !module.is_null() {
        log(&format!("RendOGL loaded base={:p} path={:?}", module, module_path(module)));
    } else {
        log("RendOGL.dll not currently loaded");
    }
    SetLastError(result_error);
    result
}

unsafe fn verify_engine(engine: Handle) -> Result<(), String> {
    const EXPECTED_HASH: &str = "0af5bdf65b516c451fe93e87a78e8c7d044fc6f68ed62f309a55e269ea7d0a70";

    let mut path = vec![0u16; 32768];
    let len = GetModuleFileNameW(engine, path.as_mut_ptr(), path.len() as u32) as usize;
    if len == 0 || len >= path.len() {
        return Err(format!("cannot resolve loaded DLL path, Win32 error {}", GetLastError()));
    }
    let filename = std::path::PathBuf::from(std::ffi::OsString::from_wide(&path[..len]));
    let bytes = std::fs::read(&filename).map_err(|e| format!("cannot read {:?}: {}", filename, e))?;
    let hash = format!("{:x}", Sha256::digest(&bytes));
    log(&format!("engine disk SHA-256={} path={:?}", hash, filename));
    if hash != EXPECTED_HASH {
        return Err("engine hash does not match the selected 2.20 baseline".into());
    }
    Ok(())
}

// EAX at the guarded dispatch site is a live 0x70-byte sound registry entry.
// Its first 64 bytes contain the name; do not scan beyond that fixed field.
unsafe extern "C" fn trace_sound_dispatch(entry: *const u8, index: u32) {
    let saved_error = GetLastError();
    if !entry.is_null() {
        let name = std::slice::from_raw_parts(entry, 64);
        let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
        let escaped: String = String::from_utf8_lossy(&name[..end]).escape_default().collect();
        log(&format!("sound dispatch: index={index} name=\"{escaped}\""));
    }
    SetLastError(saved_error);
}

unsafe fn install_sound_trace(engine: Handle) -> Result<(), String> {
    use self::sound_trace::{bridge_code, EXPECTED, SITE_RVA};
    verify_engine(engine)?;
    if std::arch::x86::__cpuid(1).edx & (1 << 24) == 0 {
        return Err("CPU does not support FXSAVE".into());
    }
    let base = engine.cast::<u8>();
    let site = base.add(SITE_RVA);
    if std::slice::from_raw_parts(site, EXPECTED.len()) != EXPECTED {
        return Err("sound dispatch instructions differ from baseline".into());
    }
    let bridge = VirtualAlloc(ptr::null_mut(), 128, 0x3000, 0x40).cast::<u8>();
    if bridge.is_null() {
        return Err(format!("sound trace bridge allocation failed: {}", GetLastError()));
    }
    let code = bridge_code(bridge as u32, trace_sound_dispatch as usize as u32,
        base.add(0x48230) as u32, site.add(EXPECTED.len()) as u32);
    ptr::copy_nonoverlapping(code.as_ptr(), bridge, code.len());
    let mut old = 0;
    if VirtualProtect(bridge.cast(), code.len(), 0x20, &mut old) == 0 ||
        FlushInstructionCache(GetCurrentProcess(), bridge.cast(), code.len()) == 0 {
        let error = GetLastError();
        VirtualFree(bridge.cast(), 0, 0x8000);
        return Err(format!("sound trace bridge setup failed: {error}"));
    }
    if VirtualProtect(site.cast(), EXPECTED.len(), 0x40, &mut old) == 0 {
        let error = GetLastError();
        VirtualFree(bridge.cast(), 0, 0x8000);
        return Err(format!("sound trace page protection failed: {error}"));
    }
    let mut patch = [0xe9, 0, 0, 0, 0, 0x90, 0x90, 0x90];
    patch[1..5].copy_from_slice(&(bridge as u32).wrapping_sub(site.add(5) as u32).to_le_bytes());
    ptr::copy_nonoverlapping(patch.as_ptr(), site, patch.len());
    let mut ignored = 0;
    if VirtualProtect(site.cast(), patch.len(), old, &mut ignored) == 0 ||
        FlushInstructionCache(GetCurrentProcess(), site.cast(), patch.len()) == 0 {
        log("fatal: could not finalize sound trace hook");
        std::process::exit(1);
    }
    log("sound trace hook installed: ShineEng dispatch RVA=0x4831d");
    Ok(())
}

// Disposable Wine test only: dispatch a fake loaded entry through the real
// patched DLL function and a fake backend, restoring its two globals.
unsafe extern "thiscall" fn sound_trace_test_backend(
    _this: *mut u32, index: u32, a: u32, b: u32, c: u32, d: u32,
    e: u32, f: u32, g: u32, h: u32,
) -> u32 {
    if [index, a, b, c, d, e, f, g, h] == [1, 2, 3, 4, 5, 6, 7, 8, 9] {
        0x1234_5678
    } else { 0 }
}

unsafe fn test_sound_trace_dispatch(engine: Handle) -> Result<(), String> {
    let base = engine.cast::<u8>();
    let registry = base.add(0x29f458).cast::<u32>();
    let suppressed = base.add(0x172cb0).cast::<u32>();
    let (old_registry, old_suppressed) = (*registry, *suppressed);
    let mut entry = [0u32; 0x70 / 4];
    ptr::copy_nonoverlapping(b"test/trace.wav\0".as_ptr(), entry.as_mut_ptr().cast(), 15);
    entry[0x68 / 4] = 1;
    let table = [0u32, entry.as_mut_ptr() as u32];
    let vtable = [0u32, 0, sound_trace_test_backend as usize as u32];
    let mut backend = [vtable.as_ptr() as u32];
    let mut sound = [0u32; 0x14];
    sound[0] = backend.as_mut_ptr() as u32;
    sound[0x13] = 1;
    *registry = table.as_ptr() as u32;
    *suppressed = 0;
    let dispatch: unsafe extern "thiscall" fn(*mut u32, u32, u32, u32, u32, u32, u32, u32, u32, u32) -> u32 =
        std::mem::transmute(base.add(0x482c0));
    let result = dispatch(sound.as_mut_ptr(), 1, 2, 3, 4, 5, 6, 7, 8, 9);
    *registry = old_registry;
    *suppressed = old_suppressed;
    if result != 0x1234_5678 { return Err(format!("synthetic backend returned {result:#x}")); }
    log("sound trace synthetic dispatch passed");
    Ok(())
}

// Replaces only the unsafe logging loop, not the driver's extension string or
// the renderer's pointer to it. The original loop splits on ASCII spaces.
unsafe extern "C" fn log_gl_extensions(extensions: *const c_char, logger_slot: *const Handle) {
    if extensions.is_null() || logger_slot.is_null() || (*logger_slot).is_null() {
        return;
    }
    let logger = *logger_slot;
    let vtable = *(logger as *const *const usize);
    let write: unsafe extern "C" fn(Handle, u32, *const c_char, ...) =
        std::mem::transmute(*vtable.add(0x3c / 4));
    for token in shine_launcher::renderer::gl_extensions::tokens(CStr::from_ptr(extensions).to_bytes()) {
        if let Ok(token) = std::ffi::CString::new(token) {
            write(logger, 4, b"  %s\n\0".as_ptr().cast(), token.as_ptr());
        }
    }
    write(logger, 4, b"\n\0".as_ptr().cast());
}

unsafe fn verify_renderer(renderer: Handle) -> Result<(), String> {
    const HASH: &str = "24aea8b78d580fd190ab4ae786e0ad879e88ed648dbd0d74259a0f9bb6cae493";
    let mut path = vec![0u16; 32768];
    let len = GetModuleFileNameW(renderer, path.as_mut_ptr(), path.len() as u32) as usize;
    if len == 0 || len >= path.len() {
        return Err("cannot resolve renderer path".into());
    }
    let filename = std::path::PathBuf::from(std::ffi::OsString::from_wide(&path[..len]));
    let bytes = std::fs::read(&filename).map_err(|e| format!("cannot read renderer: {e}"))?;
    if format!("{:x}", Sha256::digest(&bytes)) != HASH {
        return Err("renderer SHA-256 does not match the selected baseline".into());
    }
    Ok(())
}

// Explicit test mode only: compare the pure texture helper against the DLL.
// The mode global is restored even if a comparison fails.
unsafe fn compare_renderer_texture_rounding(renderer: Handle) -> Result<(), String> {
    verify_renderer(renderer)?;
    let base = renderer.cast::<u8>();
    let code = std::slice::from_raw_parts(base.add(0x7d1d0), 9);
    if code[0] != 0xa1 || code[5..] != [0x85, 0xc0, 0x74, 0x2b]
        || u32::from_le_bytes(code[1..5].try_into().unwrap()) != base.add(0xa5f88) as u32 {
        return Err("texture rounding entry differs from selected baseline".into());
    }
    let mode = base.add(0xa5f88).cast::<u32>();
    let saved = ptr::read_volatile(mode);
    let original: unsafe extern "C" fn(i32) -> u32 =
        std::mem::transmute(base.add(0x7d1d0));
    let result = (|| {
        let boundaries = [
            i32::MIN, -1, 0, 1, 2, 3, 0x3fff_ffff, 0x4000_0000,
            0x4000_0001, i32::MAX,
        ];
        let mut count = 0;
        for flag in [0u32, 1, 2, u32::MAX] {
            ptr::write_volatile(mode, flag);
            for value in (-16..=4096).chain(boundaries) {
                let expected = shine_launcher::rendogl_abi::texture::round_dimension(value, flag != 0);
                // The original loops forever here; do not invoke it.
                if let Some(expected) = expected {
                    let actual = original(value);
                    if actual != expected {
                        return Err(format!("rounding differs mode={flag:#x} input={value}: DLL={actual:#x} Rust={expected:#x}"));
                    }
                    count += 1;
                }
            }
        }
        log(&format!("renderer texture rounding DLL comparison passed: {count} terminating cases"));
        Ok(())
    })();
    ptr::write_volatile(mode, saved);
    result
}

// Exercise only the DLL's nearest-neighbor branch and four-pixel-aligned
// destination rows; unaligned DLL rows write beyond their logical allocation.
unsafe fn compare_renderer_nearest_resample(renderer: Handle) -> Result<(), String> {
    verify_renderer(renderer)?;
    let base = renderer.cast::<u8>();
    let mode = base.add(0xa49f8).cast::<u32>();
    let ipl_pointer = base.add(0x542800).cast::<*mut u32>();
    let saved_mode = ptr::read_volatile(mode);
    let saved_pointer = ptr::read_volatile(ipl_pointer);
    let mut no_ipl = 0u32;
    ptr::write_volatile(mode, 0);
    ptr::write_volatile(ipl_pointer, &mut no_ipl);
    let original: unsafe extern "C" fn(*mut [u8; 4], i32, i32, *const [u8; 4], i32, i32) =
        std::mem::transmute(base.add(0x59300));
    let result = (|| {
        let mut cases = 0;
        for sw in 1..=16usize {
            for sh in 1..=12usize {
                let source: Vec<[u8; 4]> = (0..sw * sh).map(|i|
                    [(i * 13) as u8, (i * 47) as u8, (i * 89) as u8, (i * 7) as u8]).collect();
                for width in [4usize, 8, 12, 16, 20] {
                    for height in 1..=8usize {
                        let expected = shine_launcher::rendogl_abi::texture::resample_nearest_rgba(
                            &source, sw, sh, width, height)?;
                        let mut actual = vec![[0u8; 4]; width * height];
                        original(actual.as_mut_ptr(), width as i32, height as i32,
                            source.as_ptr(), sw as i32, sh as i32);
                        if actual != expected {
                            return Err(format!("nearest resample differs for {sw}x{sh} -> {width}x{height}"));
                        }
                        cases += 1;
                    }
                }
            }
        }
        log(&format!("renderer nearest resample DLL comparison passed: {cases} aligned cases"));
        Ok(())
    })();
    ptr::write_volatile(ipl_pointer, saved_pointer);
    ptr::write_volatile(mode, saved_mode);
    result
}

// Only used in the isolated, single-threaded DLL oracle process.
static mut MIP_ORACLE_CAPTURE: *mut Vec<(i32, i32, i32, Vec<[u8; 4]>)> = ptr::null_mut();

unsafe extern "system" fn mip_oracle_tex_image(
    _target: u32, level: i32, _internal: i32, width: i32, height: i32,
    _border: i32, _format: u32, _kind: u32, pixels: *const [u8; 4],
) {
    let capture = MIP_ORACLE_CAPTURE;
    if !capture.is_null() && width > 0 && height > 0 && !pixels.is_null() {
        let pixels = std::slice::from_raw_parts(pixels, width as usize * height as usize);
        (*capture).push((level, width, height, pixels.to_vec()));
    }
}

unsafe fn compare_renderer_box_mipmaps(renderer: Handle) -> Result<(), String> {
    verify_renderer(renderer)?;
    let base = renderer.cast::<u8>();
    let mode = base.add(0xa4570).cast::<u32>();
    let gl_image = base.add(0x4be6f8).cast::<usize>();
    let saved_mode = ptr::read_volatile(mode);
    let saved_image = ptr::read_volatile(gl_image);
    ptr::write_volatile(mode, 1); // Select the box-filter branch.
    ptr::write_volatile(gl_image, mip_oracle_tex_image as *const () as usize);
    let original: unsafe extern "C" fn(u32, *mut [u8; 4], i32, i32, i32, *const u8) =
        std::mem::transmute(base.add(0x7c9b0));
    let result = (|| {
        let mut cases = 0;
        for width in [1usize, 2, 4, 8, 16, 32, 64] {
            for height in [1usize, 2, 4, 8, 16, 32, 64] {
                for seed in [0usize, 17, 103] {
                    let mut pixels: Vec<[u8; 4]> = (0..width * height).map(|i|
                        [(i * 13 + seed) as u8, (i * 47 + seed) as u8,
                         (i * 89 + seed) as u8, (i * 7 + seed) as u8]).collect();
                    let expected = shine_launcher::rendogl_abi::texture::box_mip_chain(&pixels, width, height)?;
                    let mut captured = Vec::new();
                    MIP_ORACLE_CAPTURE = &mut captured;
                    let info = [0u8; 0xe4];
                    original(0x0de1, pixels.as_mut_ptr(), width as i32, height as i32,
                        0x1908, info.as_ptr());
                    MIP_ORACLE_CAPTURE = ptr::null_mut();
                    if captured.len() != expected.len() {
                        return Err(format!("mipmap level count differs for {width}x{height}"));
                    }
                    for (level, ((actual_level, w, h, actual), expected)) in
                        captured.iter().zip(&expected).enumerate() {
                        if *actual_level != level as i32 || *w != expected.width as i32
                            || *h != expected.height as i32 || *actual != expected.pixels {
                            return Err(format!("box mipmap differs for {width}x{height} level {level}"));
                        }
                    }
                    cases += 1;
                }
            }
        }
        log(&format!("renderer box mipmap DLL comparison passed: {cases} cases"));
        Ok(())
    })();
    MIP_ORACLE_CAPTURE = ptr::null_mut();
    ptr::write_volatile(gl_image, saved_image);
    ptr::write_volatile(mode, saved_mode);
    result
}

// Engine LZSS uses process-global scratch storage; invoke only in this isolated
// single-threaded oracle process, with bounded output plus a guard region.
unsafe fn compare_engine_resource_lzss(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let base = engine.cast::<u8>();
    let original: unsafe extern "C" fn(*const u8, *mut u8, i32) =
        std::mem::transmute(base.add(0x14dd70));
    let mut cases = vec![
        vec![0x01, b'A', 0xee, 0xf0],
        vec![0x00, 0x00, 0x00],
        vec![0xff, 0xff, 0, 1, 2, 3, 4, 5, 6],
        vec![0x03, b'A', b'B', 0xee, 0xf5],
    ];
    for seed in 0..=255u8 {
        let mut input = vec![0xff];
        input.extend((0..8u8).map(|i| seed.wrapping_add(i.wrapping_mul(37))));
        input.extend([0x00, 0xee, 0xf7]); // Repeat the first 10 dictionary bytes.
        cases.push(input);
    }
    for input in &cases {
        // Generated cases are deliberately valid and bounded. The engine
        // writes without an output-size argument, so reserve a guard as well.
        let expected_len = if input.len() == 3 { 3 }
            else if input.len() == 4 { 4 }
            else if input.len() == 5 { 10 }
            else if input.len() == 9 { 8 } else { 18 };
        let expected = shine_launcher::renderer::formats::resource::decode_lzss(input, expected_len, 64)
            .map_err(|error| format!("LZSS test vector invalid: {error:?}"))?;
        let mut actual = vec![0xa5; expected_len + 32];
        // Last 18 dictionary bytes survive the DLL's reset; the test inputs
        // never read them before writing, as required by the Rust decoder.
        original(input.as_ptr(), actual.as_mut_ptr(), input.len() as i32);
        if actual[..expected_len] != expected || actual[expected_len..].iter().any(|&v| v != 0xa5) {
            return Err(format!("engine LZSS differs for {input:02x?}"));
        }
    }
    log(&format!("engine resource LZSS DLL comparison passed: {} cases", cases.len()));
    Ok(())
}

// Isolated oracle reproducing the table builder's x87 instructions, including
// the DLL's imported _CIpow. The original constructor around that loop has
// unrelated side effects, so call its exact arithmetic in a small cdecl bridge.
unsafe fn original_fog_table(base: *mut u8) -> Result<[f32; 256], String> {
    let mut code = vec![0x55, 0x89, 0xe5, 0xdb, 0x45, 0x08, 0xdc, 0x0d];
    code.extend_from_slice(&(base.add(0x95478) as u32).to_le_bytes()); // fmul qword [1/255]
    code.extend_from_slice(&[0xdd, 0x05]);
    code.extend_from_slice(&(base.add(0x8f228) as u32).to_le_bytes()); // fld qword [0.5]
    code.push(0xb8);
    code.extend_from_slice(&(base.add(0x8b826) as u32).to_le_bytes()); // _CIpow
    code.extend_from_slice(&[0xff, 0xd0, 0x8b, 0x45, 0x0c, 0xd9, 0x18, 0x5d, 0xc3]);
    let executable = VirtualAlloc(ptr::null_mut(), code.len(), 0x3000, 0x40);
    if executable.is_null() { return Err(format!("fog oracle allocation failed: {}", GetLastError())); }
    ptr::copy_nonoverlapping(code.as_ptr(), executable.cast::<u8>(), code.len());
    if FlushInstructionCache(GetCurrentProcess(), executable, code.len()) == 0 {
        VirtualFree(executable, 0, 0x8000);
        return Err("fog oracle instruction cache flush failed".into());
    }
    let calculate: unsafe extern "C" fn(i32, *mut f32) = std::mem::transmute(executable);
    let mut table = [0f32; 256];
    for (i, value) in table.iter_mut().enumerate() { calculate(i as i32, value); }
    VirtualFree(executable, 0, 0x8000);
    Ok(table)
}

// Compare all texture coordinates with the original DLL's x87 lookup, using
// its own pow-based table arithmetic. The full texture upload path is separate.
unsafe fn compare_renderer_fog(renderer: Handle) -> Result<(), String> {
    verify_renderer(renderer)?;
    let base = renderer.cast::<u8>();
    let entry = base.add(0x44900);
    if std::slice::from_raw_parts(entry, 4) != [0xd9, 0x44, 0x24, 0x04] {
        return Err("fog lookup entry differs from selected baseline".into());
    }
    let table = base.add(0x4af044).cast::<f32>();
    let original_table: Vec<f32> = (0..256).map(|i| ptr::read_volatile(table.add(i))).collect();
    let dll_table = original_fog_table(base)?;
    for (i, &value) in dll_table.iter().enumerate() {
        let candidate = ((i as f64 / 255.0).sqrt()) as f32;
        if candidate.to_bits() != value.to_bits() {
            return Err(format!("fog lookup table differs at {i}: DLL={value:?}, Rust={candidate:?}"));
        }
    }
    for (i, &value) in dll_table.iter().enumerate() { ptr::write_volatile(table.add(i), value); }
    let result = (|| {
        let lookup: unsafe extern "C" fn(f32, f32) -> f64 = std::mem::transmute(entry);
        let pixels = shine_launcher::renderer::fog::generate_fog_rgba();
        let mut differences = 0;
        let mut first = String::new();
        for y in 0..32 {
            for x in 0..256 {
                let s = ((x as f64 + 0.5) / 256.0) as f32;
                let t = ((y as f64 + 0.5) / 32.0) as f32;
                let expected = (lookup(s, t) * 255.0) as u8;
                let actual = pixels[(y * 256 + x) * 4 + 3];
                if expected != actual {
                    if differences == 0 { first = format!("x={x} y={y} DLL={expected} Rust={actual}"); }
                    differences += 1;
                }
            }
        }
        if differences != 0 { return Err(format!("{differences} fog alpha mismatches; first {first}")); }
        log("renderer fog lookup DLL comparison passed: 8192 alpha values and 256 original x87 table values");
        Ok(())
    })();
    for (i, value) in original_table.into_iter().enumerate() {
        ptr::write_volatile(table.add(i), value);
    }
    result
}

unsafe fn install_sparks_page_fix(renderer: Handle) -> Result<(), String> {
    verify_renderer(renderer)?;
    let base = renderer.cast::<u8>();
    // Both loops and their runtime-patched operands reside in this one page.
    // Absolute operands can be relocated, so check only relocation-free bytes.
    for (rva, prefix, offset, suffix) in [
        (0x5909e0usize, &[0x3e, 0x8b, 0x0d][..], 7usize, &[0x31, 0xdb, 0x01, 0xe9, 0x31, 0xc0][..]),
        (0x590ac3usize, &[0x8b, 0x0d][..], 6usize, &[0x31, 0xdb, 0x01, 0xe9, 0x31, 0xc0][..]),
    ] {
        let site = base.add(rva);
        if std::slice::from_raw_parts(site, prefix.len()) != prefix ||
            std::slice::from_raw_parts(site.add(offset), suffix.len()) != suffix {
            return Err(format!("sparks filter instructions differ at RVA {rva:#x}"));
        }
    }
    let page = base.add(0x590000);
    let mut old = 0;
    if VirtualProtect(page.cast(), 0x1000, 0x40, &mut old) == 0 {
        return Err(format!("sparks page protection change failed: {}", GetLastError()));
    }
    // The DLL modifies its own instruction operands while rendering, so this
    // page must remain writable as well as executable for the process lifetime.
    log(&format!("RendOGL sparks executable-page fix installed: RVA=0x590000 size=0x1000 old={old:#x} new=0x40"));
    Ok(())
}

unsafe fn bounded_cstr(ptr: *const u8, max_len: usize) -> String {
    if ptr.is_null() {
        return "<null>".into();
    }
    let slice = std::slice::from_raw_parts(ptr, max_len);
    let end = slice.iter().position(|&b| b == 0).unwrap_or(max_len);
    String::from_utf8_lossy(&slice[..end]).into_owned()
}

// Logs missing water-procedure source textures once per distinct key so the
// diagnostic output captures the failing procedure/texture without flooding.
unsafe extern "C" fn log_missing_water_source(proc_ptr: *const u8) {
    static SEEN: std::sync::Mutex<Vec<(String, String, u32, i32)>> = std::sync::Mutex::new(Vec::new());
    const MAX_LOGGED: usize = 32;
    if proc_ptr.is_null() {
        log("RendOGL water source guard skipped call: procedure=null");
        return;
    }
    let proc_type = ptr::read_unaligned(proc_ptr.add(0x08) as *const i32);
    let proc_name = bounded_cstr(proc_ptr.add(0x0c), 64);
    let width = ptr::read_unaligned(proc_ptr.add(0x6c) as *const i32);
    let height = ptr::read_unaligned(proc_ptr.add(0x70) as *const i32);
    let texture = ptr::read_unaligned(proc_ptr.add(0x7c) as *const *const u8);
    let pixel_data = ptr::read_unaligned(proc_ptr.add(0x80) as *const usize);
    let (tex_name, tex_state, tex_index, tex_flags, tex_handle, palette, indexed) = if texture.is_null() {
        ("<null>".into(), -1, -1, 0u32, 0u32, 0usize, 0usize)
    } else {
        (
            bounded_cstr(texture.add(0x50), 64),
            ptr::read_unaligned(texture.add(0x00) as *const i32),
            ptr::read_unaligned(texture.add(0x04) as *const i32),
            ptr::read_unaligned(texture.add(0x48) as *const u32),
            ptr::read_unaligned(texture.add(0xb4) as *const u32),
            ptr::read_unaligned(texture.add(0xcc) as *const usize),
            ptr::read_unaligned(texture.add(0xd0) as *const usize),
        )
    };
    if let Ok(mut seen) = SEEN.lock() {
        let key = (proc_name.clone(), tex_name.clone(), tex_flags, tex_state);
        if seen.len() >= MAX_LOGGED || seen.contains(&key) {
            return;
        }
        seen.push(key);
    }
    log(&format!(
        "RendOGL water source guard skipped warp (TexProcs.cpp:1491): proc={proc_name:?} type={proc_type} size={width}x{height} pixel_data={pixel_data:#x} tex={texture:p} tex_name={tex_name:?} state={tex_state} index={tex_index} flags={tex_flags:#x} handle={tex_handle:#x} palette={palette:#x} indexed={indexed:#x}"
    ));
}

unsafe extern "C" fn log_upgraded_indexed_texture(texture: *const u8) {
    static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    if COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) >= 32 {
        return;
    }
    if texture.is_null() {
        return;
    }
    let tex_name = bounded_cstr(texture.add(0x50), 64);
    let tex_state = ptr::read_unaligned(texture.add(0x00) as *const i32);
    let tex_index = ptr::read_unaligned(texture.add(0x04) as *const i32);
    let tex_flags = ptr::read_unaligned(texture.add(0x48) as *const u32);
    let palette = ptr::read_unaligned(texture.add(0xcc) as *const usize);
    let indexed = ptr::read_unaligned(texture.add(0xd0) as *const usize);
    log(&format!(
        "RendOGL reloading cached texture as indexed (0x2000): tex_name={tex_name:?} state={tex_state} index={tex_index} flags={tex_flags:#x} palette={palette:#x} indexed={indexed:#x}"
    ));
}

unsafe fn install_indexed_texture_upgrade_fix(base: *mut u8) -> Result<(), String> {
    // LoadIndexedTextureFromArchive (0x2007ee90) returns immediately whenever
    // info->state != 0, even if the texture was previously loaded without flag
    // 0x2000 (e.g. liquids/lava01 loaded by a non-procedural effector first),
    // leaving palette_rgba (+0xcc) and indexed_pixels (+0xd0) null. That later
    // asserts in WarpWaterSourceTexture (TexProcs.cpp:1491) and crashes in
    // UploadOrBindProcedureTexture (0x20003265). Reload when either is null.
    let site = base.add(0x7eedc);
    if std::slice::from_raw_parts(site, 6) != [0x39, 0x1e, 0x74, 0x07, 0x8b, 0xc6] {
        return Err("renderer indexed texture cache-check instructions differ from baseline".into());
    }
    let bridge = VirtualAlloc(ptr::null_mut(), 64, 0x3000, 0x40).cast::<u8>();
    if bridge.is_null() {
        return Err(format!("renderer indexed texture bridge allocation failed: {}", GetLastError()));
    }
    let mut code = vec![
        0x39, 0x1e, // cmp [esi], ebx (info->state == 0?)
        0x0f, 0x84, // je base+0x7eee7 (fresh load)
    ];
    let je_fresh_end = code.len() + 4;
    code.extend_from_slice(
        &(base.add(0x7eee7) as u32)
            .wrapping_sub(bridge.add(je_fresh_end) as u32)
            .to_le_bytes(),
    );
    code.extend_from_slice(&[
        0x39, 0x9e, 0xd0, 0x00, 0x00, 0x00, // cmp [esi+0xd0], ebx (indexed_pixels == null?)
        0x74, 0x00,                         // je .upgrade (patch jz1)
    ]);
    let jz1_imm = code.len() - 1;
    code.extend_from_slice(&[
        0x39, 0x9e, 0xcc, 0x00, 0x00, 0x00, // cmp [esi+0xcc], ebx (palette_rgba == null?)
        0x74, 0x00,                         // je .upgrade (patch jz2)
    ]);
    let jz2_imm = code.len() - 1;
    code.extend_from_slice(&[
        0x8b, 0xc6, // mov eax, esi
        0xe9,       // jmp base+0x7f4f5 (cache hit return)
    ]);
    let ret_jmp_end = code.len() + 4;
    code.extend_from_slice(
        &(base.add(0x7f4f5) as u32)
            .wrapping_sub(bridge.add(ret_jmp_end) as u32)
            .to_le_bytes(),
    );
    let upgrade_off = code.len();
    code[jz1_imm] = (upgrade_off - (jz1_imm + 1)) as u8;
    code[jz2_imm] = (upgrade_off - (jz2_imm + 1)) as u8;
    code.extend_from_slice(&[
        0x9c, // pushfd
        0x60, // pushad
        0x56, // push esi
        0xe8, // call log_upgraded_indexed_texture
    ]);
    let call_end = code.len() + 4;
    code.extend_from_slice(
        &(log_upgraded_indexed_texture as usize as u32)
            .wrapping_sub(bridge.add(call_end) as u32)
            .to_le_bytes(),
    );
    code.extend_from_slice(&[
        0x83, 0xc4, 0x04, // add esp, 4
        0x61,             // popad
        0x9d,             // popfd
        0xe9,             // jmp base+0x7eee7 (reload as indexed)
    ]);
    let reload_jmp_end = code.len() + 4;
    code.extend_from_slice(
        &(base.add(0x7eee7) as u32)
            .wrapping_sub(bridge.add(reload_jmp_end) as u32)
            .to_le_bytes(),
    );
    ptr::copy_nonoverlapping(code.as_ptr(), bridge, code.len());
    let mut old = 0;
    if VirtualProtect(bridge.cast(), code.len(), 0x20, &mut old) == 0
        || FlushInstructionCache(GetCurrentProcess(), bridge.cast(), code.len()) == 0
    {
        return Err(format!("renderer indexed texture bridge setup failed: {}", GetLastError()));
    }
    if VirtualProtect(site.cast(), 6, 0x40, &mut old) == 0 {
        return Err(format!("renderer indexed texture protection failed: {}", GetLastError()));
    }
    let mut patch = [0xe9, 0, 0, 0, 0, 0x90];
    patch[1..5].copy_from_slice(&(bridge as u32).wrapping_sub(site.add(5) as u32).to_le_bytes());
    ptr::copy_nonoverlapping(patch.as_ptr(), site, patch.len());
    let mut ignored = 0;
    if VirtualProtect(site.cast(), 6, old, &mut ignored) == 0
        || FlushInstructionCache(GetCurrentProcess(), site.cast(), 6) == 0
    {
        log("fatal: could not finalize renderer indexed texture fix");
        std::process::exit(1);
    }
    log("RendOGL indexed texture upgrade fix installed");
    Ok(())
}

unsafe fn install_procedure_palette_guard(base: *mut u8) -> Result<(), String> {
    // UploadOrBindProcedureTexture (CTexProcedure::mfSetTexture, 0x200031c0)
    // expands pixel_data through texture->palette_rgba (+0xcc) without a null
    // check, crashing at 0x20003265. Fall back to direct handle bind if null.
    let site = base.add(0x322f);
    if std::slice::from_raw_parts(site, 6) != [0x8b, 0x90, 0x94, 0x00, 0x00, 0x00] {
        return Err("renderer procedure palette-check instructions differ from baseline".into());
    }
    let bridge = VirtualAlloc(ptr::null_mut(), 64, 0x3000, 0x40).cast::<u8>();
    if bridge.is_null() {
        return Err(format!("renderer procedure palette bridge allocation failed: {}", GetLastError()));
    }
    let mut code = vec![
        0x85, 0xc0, // test eax, eax (this->texture == null?)
        0x74, 0x00, // je .ret (patch jz_ret)
    ];
    let jz_ret_imm = code.len() - 1;
    code.extend_from_slice(&[
        0x83, 0xb8, 0xcc, 0x00, 0x00, 0x00, 0x00, // cmp dword ptr [eax+0xcc], 0 (palette_rgba == null?)
        0x74, 0x00,                               // je .direct_bind (patch jz_bind)
    ]);
    let jz_bind_imm = code.len() - 1;
    code.extend_from_slice(&[
        0x8b, 0x90, 0x94, 0x00, 0x00, 0x00, // mov edx, [eax+0x94]
        0xe9,                               // jmp base+0x3235
    ]);
    let happy_jmp_end = code.len() + 4;
    code.extend_from_slice(
        &(base.add(0x3235) as u32)
            .wrapping_sub(bridge.add(happy_jmp_end) as u32)
            .to_le_bytes(),
    );
    let direct_bind_off = code.len();
    code[jz_bind_imm] = (direct_bind_off - (jz_bind_imm + 1)) as u8;
    code.extend_from_slice(&[
        0x8b, 0x45, 0xec, // mov eax, [ebp-0x14] (this)
        0xe9,             // jmp base+0x32c3 (direct bind texture_handle)
    ]);
    let bind_jmp_end = code.len() + 4;
    code.extend_from_slice(
        &(base.add(0x32c3) as u32)
            .wrapping_sub(bridge.add(bind_jmp_end) as u32)
            .to_le_bytes(),
    );
    let ret_off = code.len();
    code[jz_ret_imm] = (ret_off - (jz_ret_imm + 1)) as u8;
    code.push(0xe9); // jmp base+0x32df (epilogue)
    let ret_jmp_end = code.len() + 4;
    code.extend_from_slice(
        &(base.add(0x32df) as u32)
            .wrapping_sub(bridge.add(ret_jmp_end) as u32)
            .to_le_bytes(),
    );
    ptr::copy_nonoverlapping(code.as_ptr(), bridge, code.len());
    let mut old = 0;
    if VirtualProtect(bridge.cast(), code.len(), 0x20, &mut old) == 0
        || FlushInstructionCache(GetCurrentProcess(), bridge.cast(), code.len()) == 0
    {
        return Err(format!("renderer procedure palette bridge setup failed: {}", GetLastError()));
    }
    if VirtualProtect(site.cast(), 6, 0x40, &mut old) == 0 {
        return Err(format!("renderer procedure palette protection failed: {}", GetLastError()));
    }
    let mut patch = [0xe9, 0, 0, 0, 0, 0x90];
    patch[1..5].copy_from_slice(&(bridge as u32).wrapping_sub(site.add(5) as u32).to_le_bytes());
    ptr::copy_nonoverlapping(patch.as_ptr(), site, patch.len());
    let mut ignored = 0;
    if VirtualProtect(site.cast(), 6, old, &mut ignored) == 0
        || FlushInstructionCache(GetCurrentProcess(), site.cast(), 6) == 0
    {
        log("fatal: could not finalize renderer procedure palette guard");
        std::process::exit(1);
    }
    log("RendOGL procedure palette null guard installed");
    Ok(())
}

unsafe fn install_water_source_fix(renderer: Handle) -> Result<(), String> {
    verify_renderer(renderer)?;
    let base = renderer.cast::<u8>();
    let site = base.add(0x5766);
    // WarpWaterSourceTexture (TexProcs.cpp:1491) dereferences mSource (+0x7c)
    // before its null check and fatally asserts when mSource->Data (+0xd0) is
    // null. Replace `mov eax, [esi+0x7c]; test eax, eax` with a guard that
    // validates both pointers before entering the warp loop.
    if std::slice::from_raw_parts(site, 5) != [0x8b, 0x46, 0x7c, 0x85, 0xc0] {
        return Err("renderer water source check instructions differ from baseline".into());
    }
    let bridge = VirtualAlloc(ptr::null_mut(), 64, 0x3000, 0x40).cast::<u8>();
    if bridge.is_null() {
        return Err(format!("renderer water source bridge allocation failed: {}", GetLastError()));
    }
    let mut code = vec![
        0x8b, 0x46, 0x7c, // mov eax, [esi+0x7c]
        0x85, 0xc0,       // test eax, eax
        0x74, 0x00,       // jz .missing
    ];
    let jz1_imm = code.len() - 1;
    code.extend_from_slice(&[
        0x8b, 0x88, 0xd0, 0x00, 0x00, 0x00, // mov ecx, [eax+0xd0]
        0x85, 0xc9,                         // test ecx, ecx
        0x74, 0x00,                         // jz .missing
    ]);
    let jz2_imm = code.len() - 1;
    code.extend_from_slice(&[
        0x89, 0x4d, 0xe0, // mov [ebp-0x20], ecx
        0xe9,             // jmp base+0x57c7
    ]);
    let happy_jmp_end = code.len() + 4;
    code.extend_from_slice(
        &(base.add(0x57c7) as u32)
            .wrapping_sub(bridge.add(happy_jmp_end) as u32)
            .to_le_bytes(),
    );
    let missing_off = code.len();
    code[jz1_imm] = (missing_off - (jz1_imm + 1)) as u8;
    code[jz2_imm] = (missing_off - (jz2_imm + 1)) as u8;
    code.extend_from_slice(&[
        0x9c, // pushfd
        0x60, // pushad
        0x56, // push esi
        0xe8, // call log_missing_water_source
    ]);
    let call_end = code.len() + 4;
    code.extend_from_slice(
        &(log_missing_water_source as usize as u32)
            .wrapping_sub(bridge.add(call_end) as u32)
            .to_le_bytes(),
    );
    code.extend_from_slice(&[
        0x83, 0xc4, 0x04, // add esp, 4
        0x61,             // popad
        0x9d,             // popfd
        0xe9,             // jmp base+0x589d (epilogue)
    ]);
    let epilogue_jmp_end = code.len() + 4;
    code.extend_from_slice(
        &(base.add(0x589d) as u32)
            .wrapping_sub(bridge.add(epilogue_jmp_end) as u32)
            .to_le_bytes(),
    );
    ptr::copy_nonoverlapping(code.as_ptr(), bridge, code.len());
    let mut old = 0;
    if VirtualProtect(bridge.cast(), code.len(), 0x20, &mut old) == 0
        || FlushInstructionCache(GetCurrentProcess(), bridge.cast(), code.len()) == 0
    {
        return Err(format!("renderer water source bridge setup failed: {}", GetLastError()));
    }
    if VirtualProtect(site.cast(), 5, 0x40, &mut old) == 0 {
        return Err(format!("renderer water source protection failed: {}", GetLastError()));
    }
    let mut patch = [0xe9, 0, 0, 0, 0];
    patch[1..5].copy_from_slice(&(bridge as u32).wrapping_sub(site.add(5) as u32).to_le_bytes());
    ptr::copy_nonoverlapping(patch.as_ptr(), site, patch.len());
    let mut ignored = 0;
    if VirtualProtect(site.cast(), 5, old, &mut ignored) == 0
        || FlushInstructionCache(GetCurrentProcess(), site.cast(), 5) == 0
    {
        log("fatal: could not finalize renderer water source fix");
        std::process::exit(1);
    }
    log("RendOGL water source null guard installed");
    install_indexed_texture_upgrade_fix(base)?;
    install_procedure_palette_guard(base)?;
    Ok(())
}

unsafe fn install_gl_extensions_fix(renderer: Handle) -> Result<(), String> {
    verify_renderer(renderer)?;
    let base = renderer.cast::<u8>();
    let site = base.add(0x7b942);
    if std::slice::from_raw_parts(site, 6) != [0x8b, 0xbb, 0x1c, 0x44, 0, 0] {
        return Err("renderer extension instructions differ from baseline".into());
    }
    // At this point the logger's three arguments are still on the stack.
    // Preserve all registers and flags, then resume at its original cleanup.
    let bridge = VirtualAlloc(ptr::null_mut(), 64, 0x3000, 0x40).cast::<u8>();
    if bridge.is_null() {
        return Err(format!("renderer bridge allocation failed: {}", GetLastError()));
    }
    let mut code = vec![0x9c, 0x60, 0x68]; // pushfd; pushad; push logger_slot
    code.extend_from_slice(&(base.add(0x552a50) as u32).to_le_bytes());
    code.extend_from_slice(&[0xff, 0xb3, 0x1c, 0x44, 0, 0, 0xe8]); // push [ebx+441c]; call
    let call_end = code.len() + 4;
    code.extend_from_slice(&(log_gl_extensions as usize as u32).wrapping_sub(bridge.add(call_end) as u32).to_le_bytes());
    code.extend_from_slice(&[0x83, 0xc4, 8, 0x61, 0x9d, 0xe9]); // cleanup; popad; popfd; jmp
    let jump_end = code.len() + 4;
    code.extend_from_slice(&(base.add(0x7b9bb) as u32).wrapping_sub(bridge.add(jump_end) as u32).to_le_bytes());
    ptr::copy_nonoverlapping(code.as_ptr(), bridge, code.len());
    let mut old = 0;
    if VirtualProtect(bridge.cast(), code.len(), 0x20, &mut old) == 0 ||
        FlushInstructionCache(GetCurrentProcess(), bridge.cast(), code.len()) == 0 {
        return Err(format!("renderer bridge setup failed: {}", GetLastError()));
    }
    if VirtualProtect(site.cast(), 6, 0x40, &mut old) == 0 {
        return Err(format!("renderer code protection failed: {}", GetLastError()));
    }
    let mut patch = [0xe9, 0, 0, 0, 0, 0x90];
    patch[1..5].copy_from_slice(&(bridge as u32).wrapping_sub(site.add(5) as u32).to_le_bytes());
    ptr::copy_nonoverlapping(patch.as_ptr(), site, patch.len());
    let mut ignored = 0;
    if VirtualProtect(site.cast(), 6, old, &mut ignored) == 0 ||
        FlushInstructionCache(GetCurrentProcess(), site.cast(), 6) == 0 {
        log("fatal: could not finalize renderer extension fix");
        std::process::exit(1);
    }
    log("RendOGL extension buffer fix installed");
    Ok(())
}

unsafe fn install_bump_guard(renderer: Handle) -> Result<(), String> {
    verify_renderer(renderer)?;
    let base = renderer.cast::<u8>();
    let site = base.add(0x7284b);
    let expected = [0x8b, 0x47, 0x04, 0x83, 0xf8, 0x03, 0x75, 0x0b];
    if std::slice::from_raw_parts(site, expected.len()) != expected {
        return Err("renderer bump dispatch instructions differ from baseline".into());
    }
    // EffectorDrawCb_20072800 dispatches texture_layer_count == 3 straight to
    // OpenGLRenderBumpMappedSurface even when OGL_FEATURE_BUMP_DOT3 (0x2) is off
    // (e.g. NV_register_combiners=1 with UseBumpmap=0) and g_apBump_tangent_light_vecs[0]
    // is NULL, causing an access violation at 0x20075bcd. Fall back to the single-texture
    // path (layer 0) when bump mapping is disabled or its tangent buffers are unallocated.
    let bridge = VirtualAlloc(ptr::null_mut(), 64, 0x3000, 0x40).cast::<u8>();
    if bridge.is_null() {
        return Err(format!("renderer bump guard bridge allocation failed: {}", GetLastError()));
    }
    let bump_vecs0 = base.add(0x4ff560) as u32;
    let mut code = vec![
        0x8b, 0x47, 0x04,                   // 0x00: mov eax, [edi + 4]
        0x83, 0xf8, 0x03,                   // 0x03: cmp eax, 3
        0x75, 0x17,                         // 0x06: jne not_bump (0x1f)
        0xf6, 0x86, 0x00, 0x43, 0x00, 0x00, 0x02, // 0x08: test byte ptr [esi + 0x4300], 2
        0x74, 0x13,                         // 0x0f: jz fallback_single (0x24)
        0x83, 0x3d,                         // 0x11: cmp dword ptr [g_apBump_tangent_light_vecs], 0
    ];
    code.extend_from_slice(&bump_vecs0.to_le_bytes());
    code.extend_from_slice(&[
        0x00,                               // (imm8 0)
        0x74, 0x0a,                         // 0x18: jz fallback_single (0x24)
        0xe9,                               // 0x1a: jmp bump_path (base + 0x72853)
    ]);
    let bump_jmp_end = code.len() + 4;
    code.extend_from_slice(&(base.add(0x72853) as u32).wrapping_sub(bridge.add(bump_jmp_end) as u32).to_le_bytes());
    code.push(0xe9);                        // 0x1f: not_bump: jmp dual_tex_check (base + 0x7285e)
    let dual_jmp_end = code.len() + 4;
    code.extend_from_slice(&(base.add(0x7285e) as u32).wrapping_sub(bridge.add(dual_jmp_end) as u32).to_le_bytes());
    code.push(0xe9);                        // 0x24: fallback_single: jmp single_tex (base + 0x7286e)
    let single_jmp_end = code.len() + 4;
    code.extend_from_slice(&(base.add(0x7286e) as u32).wrapping_sub(bridge.add(single_jmp_end) as u32).to_le_bytes());
    debug_assert_eq!(code.len(), 0x29);

    ptr::copy_nonoverlapping(code.as_ptr(), bridge, code.len());
    let mut old = 0;
    if VirtualProtect(bridge.cast(), code.len(), 0x20, &mut old) == 0
        || FlushInstructionCache(GetCurrentProcess(), bridge.cast(), code.len()) == 0
    {
        return Err(format!("renderer bump guard bridge setup failed: {}", GetLastError()));
    }
    if VirtualProtect(site.cast(), 6, 0x40, &mut old) == 0 {
        return Err(format!("renderer bump guard protection failed: {}", GetLastError()));
    }
    let mut patch = [0xe9, 0, 0, 0, 0, 0x90];
    patch[1..5].copy_from_slice(&(bridge as u32).wrapping_sub(site.add(5) as u32).to_le_bytes());
    ptr::copy_nonoverlapping(patch.as_ptr(), site, patch.len());
    let mut ignored = 0;
    if VirtualProtect(site.cast(), 6, old, &mut ignored) == 0
        || FlushInstructionCache(GetCurrentProcess(), site.cast(), 6) == 0
    {
        log("fatal: could not finalize renderer bump guard fix");
        std::process::exit(1);
    }
    log("RendOGL bump mapping null guard installed");
    Ok(())
}

unsafe fn install_master_host_patch(engine: Handle) -> Result<(), String> {
    use shine_launcher::engine::network::{master_host_patch, DEFAULT_MASTER_HOST, LEGACY_MASTER_HOST};
    verify_engine(engine)?;
    let patch = master_host_patch(DEFAULT_MASTER_HOST)
        .ok_or_else(|| "replacement master hostname does not fit".to_string())?;
    let site = (engine as usize + 0x169968) as *mut u8;
    if std::slice::from_raw_parts(site, LEGACY_MASTER_HOST.len()) != LEGACY_MASTER_HOST {
        return Err("master hostname bytes do not match baseline".into());
    }
    let mut old = 0;
    if VirtualProtect(site.cast(), patch.len(), 0x04, &mut old) == 0 {
        return Err(format!("VirtualProtect failed: {}", GetLastError()));
    }
    ptr::copy_nonoverlapping(patch.as_ptr(), site, patch.len());
    let mut ignored = 0;
    if VirtualProtect(site.cast(), patch.len(), old, &mut ignored) == 0 {
        log(&format!("fatal: could not restore master hostname page protection: {}", GetLastError()));
        std::process::exit(1);
    }
    log(&format!("master hostname redirected in memory to {}", DEFAULT_MASTER_HOST));
    Ok(())
}

unsafe fn install_call_hook(
    engine: Handle,
    site_rva: usize,
    expected: [u8; 5],
    replacement: *const (),
) -> Result<(), String> {
    verify_engine(engine)?;
    let site = (engine as usize + site_rva) as *mut u8;
    if std::slice::from_raw_parts(site, 5) != expected {
        return Err("call-site bytes differ from expected baseline".into());
    }
    let displacement = (replacement as usize as u32).wrapping_sub((site as usize as u32).wrapping_add(5));
    let mut patch = [0xe8, 0, 0, 0, 0];
    patch[1..].copy_from_slice(&displacement.to_le_bytes());
    let mut old = 0;
    if VirtualProtect(site.cast(), 5, 0x40, &mut old) == 0 {
        return Err(format!("VirtualProtect failed: {}", GetLastError()));
    }
    ptr::copy_nonoverlapping(patch.as_ptr(), site, patch.len());
    let mut ignored = 0;
    if VirtualProtect(site.cast(), 5, old, &mut ignored) == 0 {
        log(&format!("fatal: could not restore code page protection: {}", GetLastError()));
        std::process::exit(1);
    }
    if FlushInstructionCache(GetCurrentProcess(), site.cast(), 5) == 0 {
        log(&format!("fatal: FlushInstructionCache failed: {}", GetLastError()));
        std::process::exit(1);
    }
    log(&format!("call hook installed: call RVA={:#x} replacement={:p}", site_rva, replacement));
    Ok(())
}

/// Skip the engine's fixed fullscreen resolution table during video restarts.
/// The original clamp otherwise changes 2560x1600 to 1600x1200.
unsafe fn install_rust_renderer_fullscreen_size_fix(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let site = (engine as usize + 0x13dd86) as *mut u8;
    let expected = [0x0f, 0x84, 0x8b, 0x00, 0x00, 0x00]; // JZ 0x1013de17
    let patch = [0xe9, 0x8c, 0x00, 0x00, 0x00, 0x90]; // JMP same target; NOP
    if std::slice::from_raw_parts(site, expected.len()) != expected {
        return Err("fullscreen resolution clamp bytes differ from expected baseline".into());
    }
    let mut old = 0;
    if VirtualProtect(site.cast(), patch.len(), 0x40, &mut old) == 0 {
        return Err(format!("VirtualProtect failed: {}", GetLastError()));
    }
    ptr::copy_nonoverlapping(patch.as_ptr(), site, patch.len());
    let mut ignored = 0;
    if VirtualProtect(site.cast(), patch.len(), old, &mut ignored) == 0
        || FlushInstructionCache(GetCurrentProcess(), site.cast(), patch.len()) == 0 {
        log("fatal: fullscreen resolution patch protection/cache restoration failed");
        std::process::exit(1);
    }
    log("Rust renderer: legacy fullscreen resolution clamp bypassed");
    Ok(())
}

// ToggleRotatingBrushMotion (RVA 0x717f0) starts a TR_LINEAR rotation
// trajectory (nRot_tr_type = 3, flRot_tr_time = g_flServer_game_time) but sets
// only SVF_NO_NET_ORIGIN_SYNC (0x08), omitting SVF_NO_NET_ANGLES_SYNC (0x10).
// Once unpaused (g_nLevel_freeze_players == 0), snapshot collection copies
// integrated aAngles into aNet_angles every frame without updating flRot_tr_time,
// doubling client rotation speed (e.g. 500 -> 1000 deg/s on Enter's fan).
unsafe fn install_rotating_brush_speed_fix(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let base = engine.cast::<u8>();
    const SET_FLAGS_RVA: usize = 0x7197f;
    const EXPECTED_SET_FLAGS: [u8; 14] = [
        0x8b, 0x86, 0x60, 0x03, 0x00, 0x00, // mov eax, [esi+0x360]
        0x0c, 0x08,                         // or  al, 0x08
        0x89, 0x86, 0x60, 0x03, 0x00, 0x00, // mov [esi+0x360], eax
    ];
    const SNAPSHOT_GUARD_RVA: usize = 0x54999;
    const EXPECTED_SNAPSHOT_GUARD: [u8; 7] = [
        0xf6, 0x85, 0x60, 0x03, 0x00, 0x00, 0x10, // test byte ptr [ebp+0x360], 0x10
    ];
    if std::slice::from_raw_parts(base.add(SET_FLAGS_RVA), EXPECTED_SET_FLAGS.len()) != EXPECTED_SET_FLAGS {
        return Err("rotating brush angle-sync instructions differ from baseline".into());
    }
    if std::slice::from_raw_parts(base.add(SNAPSHOT_GUARD_RVA), EXPECTED_SNAPSHOT_GUARD.len()) != EXPECTED_SNAPSHOT_GUARD {
        return Err("snapshot angle-sync guard instructions differ from baseline".into());
    }
    let patch_site = base.add(0x71986);
    let mut old = 0;
    if VirtualProtect(patch_site.cast(), 1, 0x40, &mut old) == 0 {
        return Err(format!("VirtualProtect failed: {}", GetLastError()));
    }
    ptr::write(patch_site, 0x18u8);
    let mut ignored = 0;
    if VirtualProtect(patch_site.cast(), 1, old, &mut ignored) == 0
        || FlushInstructionCache(GetCurrentProcess(), patch_site.cast(), 1) == 0 {
        return Err(format!("code protection restore failed: {}", GetLastError()));
    }
    log("rotating brush angle-sync fix installed: ShineEng RVA=0x71985 (0x08 -> 0x18)");
    Ok(())
}

unsafe fn test_rotating_brush_speed_fix(engine: Handle, expected_flags: u32) -> Result<(), String> {
    let base = engine.cast::<u8>();
    let mut ent = vec![0u8; 0x600];
    let p = ent.as_mut_ptr();
    let origin = [-256.0f32, -336.0, 394.0];
    let angles = [15.0f32, 30.0, 45.0];
    let move_dir = [0.0f32, -1.0, 0.0];
    for i in 0..3 {
        ptr::write_unaligned(p.add(0x1c + i * 4).cast::<f32>(), origin[i]);
        ptr::write_unaligned(p.add(0x50 + i * 4).cast::<f32>(), 0.0f32);
        ptr::write_unaligned(p.add(0x5c + i * 4).cast::<f32>(), angles[i]);
        ptr::write_unaligned(p.add(0x46c + i * 4).cast::<f32>(), move_dir[i]);
    }
    ptr::write_unaligned(p.add(0x88).cast::<f32>(), 500.0f32);
    ptr::write_unaligned(p.add(0x360).cast::<u32>(), 0u32);
    ptr::write_unaligned(p.add(0x548).cast::<u32>(), 0u32); // runSound
    ptr::write_unaligned(p.add(0x550).cast::<u32>(), 0u32); // startSound

    let game_time = base.add(0x29f908).cast::<f32>();
    let saved_time = ptr::read_volatile(game_time);
    ptr::write_volatile(game_time, 12.5f32);
    let toggle: unsafe extern "thiscall" fn(*mut u8, *mut u8, *mut u8) =
        std::mem::transmute(base.add(0x717f0));
    toggle(p, ptr::null_mut(), ptr::null_mut());
    ptr::write_volatile(game_time, saved_time);

    let read_vec3 = |off: usize| -> [f32; 3] {
        [
            ptr::read_unaligned(p.add(off).cast::<f32>()),
            ptr::read_unaligned(p.add(off + 4).cast::<f32>()),
            ptr::read_unaligned(p.add(off + 8).cast::<f32>()),
        ]
    };
    let avelocity = read_vec3(0x50);
    let pos_tr_type = ptr::read_unaligned(p.add(0x2e4).cast::<u32>());
    let net_origin = read_vec3(0x2f0);
    let rot_tr_type = ptr::read_unaligned(p.add(0x30c).cast::<u32>());
    let rot_tr_time = ptr::read_unaligned(p.add(0x310).cast::<f32>());
    let net_angles = read_vec3(0x318);
    let net_avelocity = read_vec3(0x324);
    let flags = ptr::read_unaligned(p.add(0x360).cast::<u32>());

    let expected_avel = [0.0f32, -500.0, 0.0];
    if avelocity != expected_avel
        || pos_tr_type != 1
        || net_origin != origin
        || rot_tr_type != 3
        || rot_tr_time != 12.5f32
        || net_angles != angles
        || net_avelocity != expected_avel
        || flags != expected_flags
    {
        return Err(format!(
            "unexpected rotating brush state: avel={avelocity:?} pos_tr={pos_tr_type} net_org={net_origin:?} rot_tr={rot_tr_type} rot_t={rot_tr_time} net_ang={net_angles:?} net_avel={net_avelocity:?} flags={flags:#x} (expected {expected_flags:#x})"
        ));
    }
    Ok(())
}

// Correct three independent calling mistakes in the original status command.
// The DLL remains unchanged on disk; all sites are checked before patching.
unsafe fn install_status_fix(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let base = engine.cast::<u8>();
    let active_push = base.add(0x13e390);
    let row1 = base.add(0x13e42e);
    let row2 = base.add(0x13e443);
    let cleanup = base.add(0x13e449);
    let local_forward = base.add(0x13e2ec);
    let mut expected = vec![0x68];
    expected.extend_from_slice(&(base.add(0x140cb0) as u32).to_le_bytes());
    for (site, bytes) in [
        (active_push, expected.as_slice()),
        (row1, &[0x6a, 0x05, 0x6a, 0x00][..]),
        (row2, &[0x6a, 0x05, 0x6a, 0x00][..]),
        (cleanup, &[0x83, 0xc4, 0x30][..]),
        (local_forward, &[0x52, 0x6a, 0x05, 0x50, 0xff, 0x51, 0x3c][..]),
    ] {
        if std::slice::from_raw_parts(site, bytes.len()) != bytes {
            return Err(format!("status instructions differ at RVA {:#x}", site as usize - base as usize));
        }
    }

    // CALL here pushes its return address. Exchange it with the active
    // connection count and jump back, leaving the count as the original arg.
    let count_bridge = VirtualAlloc(ptr::null_mut(), 64, 0x3000, 0x40).cast::<u8>();
    let print_bridge = VirtualAlloc(ptr::null_mut(), 64, 0x3000, 0x40).cast::<u8>();
    if count_bridge.is_null() || print_bridge.is_null() {
        return Err("status bridge allocation failed".into());
    }
    let mut count_code = vec![0xa1];
    count_code.extend_from_slice(&(base.add(0x19c6d8) as u32).to_le_bytes());
    count_code.extend_from_slice(&[0x87, 0x04, 0x24, 0xff, 0xe0]);
    ptr::copy_nonoverlapping(count_code.as_ptr(), count_bridge, count_code.len());

    // EDX points to the previously formatted status line, EAX to the system,
    // ECX to its vtable. Leave three args for the original cleanup.
    let mut print_code = vec![0x52, 0x68];
    print_code.extend_from_slice(&1023u32.to_le_bytes());
    print_code.push(0x68);
    print_code.extend_from_slice(&(b"%.*s\0".as_ptr() as u32).to_le_bytes());
    print_code.extend_from_slice(&[0x6a, 0x05, 0x50, 0xff, 0x51, 0x3c, 0x83, 0xc4, 0x08, 0xe9]);
    let end = print_code.len() + 4;
    print_code.extend_from_slice(&(local_forward.add(7) as u32).wrapping_sub(print_bridge.add(end) as u32).to_le_bytes());
    ptr::copy_nonoverlapping(print_code.as_ptr(), print_bridge, print_code.len());
    let mut old = 0;
    for (bridge, size) in [(count_bridge, count_code.len()), (print_bridge, print_code.len())] {
        if VirtualProtect(bridge.cast(), size, 0x20, &mut old) == 0 ||
            FlushInstructionCache(GetCurrentProcess(), bridge.cast(), size) == 0 {
            return Err("status bridge setup failed".into());
        }
    }
    let mut call = [0xe8, 0, 0, 0, 0];
    call[1..].copy_from_slice(&(count_bridge as u32).wrapping_sub(active_push.add(5) as u32).to_le_bytes());
    let mut jump = [0xe9, 0, 0, 0, 0, 0x90, 0x90];
    jump[1..5].copy_from_slice(&(print_bridge as u32).wrapping_sub(local_forward.add(5) as u32).to_le_bytes());
    for (site, bytes) in [
        (active_push, call.as_slice()),
        (row1, &[0x90; 4][..]),
        (row2, &[0x90; 4][..]),
        (cleanup, &[0x83, 0xc4, 0x20][..]),
        (local_forward, jump.as_slice()),
    ] {
        if VirtualProtect(site.cast(), bytes.len(), 0x40, &mut old) == 0 {
            return Err("status code page protection failed".into());
        }
        ptr::copy_nonoverlapping(bytes.as_ptr(), site, bytes.len());
        let mut ignored = 0;
        if VirtualProtect(site.cast(), bytes.len(), old, &mut ignored) == 0 ||
            FlushInstructionCache(GetCurrentProcess(), site.cast(), bytes.len()) == 0 {
            return Err("status code finalization failed".into());
        }
    }
    log("status command fix installed");
    Ok(())
}

static STATUS_TEST_LINES: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

unsafe extern "C" fn mock_status_logger(
    _object: *mut c_void, level: u32, format: *const c_char, limit: i32, text: *const c_char,
) {
    if level == 5 && limit == 1023 && !format.is_null() && !text.is_null() &&
        CStr::from_ptr(format).to_bytes() == b"%.*s" {
        STATUS_TEST_LINES.lock().unwrap().push(CStr::from_ptr(text).to_string_lossy().into_owned());
    }
}

// Runs the actual status handler with real DLL formatters and message writers,
// substituting only engine globals, one player, and the local output driver.
unsafe fn test_status_fix(engine: Handle) -> Result<(), String> {
    let base = engine.cast::<u8>();
    let slots = [0x348d98usize, 0x3379f8, 0x2a7b90, 0x2a7b98, 0x19c6d8,
                 0x460ad8, 0x46cbe0, 0x19c5cc, 0x19c5d0, 0x3a98d4];
    let saved: Vec<u32> = slots.iter().map(|&rva| *base.add(rva).cast::<u32>()).collect();
    let mut player_slot = vec![0u32; 0xf6f8 / 4];
    let mut player_info = vec![0u32; 0x200 / 4];
    let mut socket = vec![0u32; 0x6200 / 4];
    let mut packet = vec![0u8; 8192];
    let mut logger_vtable = [0usize; 16];
    logger_vtable[15] = mock_status_logger as *const () as usize;
    let mut logger = logger_vtable.as_mut_ptr();
    player_info[0] = 7;
    ptr::copy_nonoverlapping(b"Player%n\0".as_ptr(), player_info.as_mut_ptr().cast::<u8>().add(0x24), 9);
    ptr::copy_nonoverlapping(b"127.0.0.1:1234\0".as_ptr(), socket.as_mut_ptr().cast::<u8>().add(0x4064), 15);
    player_slot[0x20 / 4] = socket.as_mut_ptr() as u32;
    player_slot[0x2048 / 4] = player_info.as_mut_ptr() as u32;
    let message = &mut socket[0x4114 / 4..0x4134 / 4];
    message[2] = packet.as_mut_ptr() as u32;
    message[3] = packet.len() as u32;
    *base.add(0x3379f8).cast::<u32>() = 1;
    *base.add(0x2a7b90).cast::<u32>() = 1;
    *base.add(0x2a7b98).cast::<u32>() = player_slot.as_mut_ptr() as u32;
    *base.add(0x460ad8).cast::<u32>() = player_slot.as_mut_ptr() as u32;
    *base.add(0x46cbe0).cast::<u32>() = (&mut logger as *mut *mut usize) as u32;
    *base.add(0x19c5cc).cast::<u32>() = 0;
    *base.add(0x19c5d0).cast::<u32>() = 0;
    *base.add(0x3a98d4).cast::<u32>() = base.add(0x3a98d0) as u32;
    let status: unsafe extern "C" fn() = std::mem::transmute(base.add(0x13e300));
    let mut failures = Vec::new();
    for local in [true, false] {
        for active in [0u32, 1] {
            STATUS_TEST_LINES.lock().unwrap().clear();
            *base.add(0x348d98).cast::<u32>() = if local { 1 } else { 0 };
            *base.add(0x19c6d8).cast::<u32>() = active;
            player_slot[0] = active;
            socket[0x4114 / 4 + 4] = 0; // used
            socket[0x4114 / 4 + 6] = 0; // bit offset
            status();
            let output = if local {
                STATUS_TEST_LINES.lock().unwrap().join("")
            } else {
                let used = socket[0x4114 / 4 + 4] as usize;
                String::from_utf8_lossy(&packet[..used.min(packet.len())]).into_owned()
            };
            if !output.contains(&format!("players: {active} active (1 max)")) ||
                (active == 1 && (!output.contains("Player%n") || !output.contains("127.0.0.1:1234"))) ||
                (active == 0 && output.contains("Player%n")) {
                failures.push(format!("local={local} active={active} output={output:?}"));
            }
        }
    }
    for (&rva, value) in slots.iter().zip(saved) {
        *base.add(rva).cast::<u32>() = value;
    }
    if !failures.is_empty() {
        return Err(failures.join("; "));
    }
    log("status DLL integration test passed: local and remote, zero and one player");
    Ok(())
}

static FORMAT_FIX_ENGINE: AtomicUsize = AtomicUsize::new(0);

// These call sites pass already formatted text, not a printf format. Retain the
// engine's output paths but prevent a second interpretation of that text.
unsafe extern "C" fn literal_console(object: *mut c_void, text: *const c_char) {
    let target: unsafe extern "C" fn(*mut c_void, *const c_char, ...) =
        std::mem::transmute(FORMAT_FIX_ENGINE.load(Ordering::Acquire) + 0x145530);
    target(object, b"%.*s\0".as_ptr().cast(), 1023i32, text);
}

unsafe extern "C" fn literal_notification(object: *mut c_void, text: *const c_char) {
    let target: unsafe extern "C" fn(*mut c_void, *const c_char, ...) =
        std::mem::transmute(FORMAT_FIX_ENGINE.load(Ordering::Acquire) + 0x145420);
    target(object, b"%.*s\0".as_ptr().cast(), 511i32, text);
}

unsafe extern "C" fn literal_aux_output(object: *mut c_void, text: *const c_char) {
    let target: unsafe extern "C" fn(*mut c_void, *const c_char, ...) =
        std::mem::transmute(FORMAT_FIX_ENGINE.load(Ordering::Acquire) + 0x27590);
    target(object, b"%.*s\0".as_ptr().cast(), 1023i32, text);
}

unsafe extern "C" fn literal_log(flush: u32, text: *const c_char) {
    let target: unsafe extern "C" fn(u32, *const c_char, ...) =
        std::mem::transmute(FORMAT_FIX_ENGINE.load(Ordering::Acquire) + 0x148ab0);
    target(flush, b"%.*s\0".as_ptr().cast(), 1023i32, text);
}

unsafe extern "C" fn literal_chat(kind: u32, level: u32, text: *const c_char) {
    let target: unsafe extern "C" fn(u32, u32, *const c_char, ...) =
        std::mem::transmute(FORMAT_FIX_ENGINE.load(Ordering::Acquire) + 0x536d0);
    target(kind, level, b"%.*s\0".as_ptr().cast(), 1023i32, text);
}

unsafe extern "C" fn literal_fatal(text: *const c_char) {
    let target: unsafe extern "C" fn(*const c_char, ...) =
        std::mem::transmute(FORMAT_FIX_ENGINE.load(Ordering::Acquire) + 0x148050);
    target(b"%.*s\0".as_ptr().cast(), 1023i32, text);
}

static FORMAT_TEST_OK: AtomicUsize = AtomicUsize::new(0);

unsafe fn check_literal_format(format: *const c_char, limit: i32, text: *const c_char) {
    if format.is_null() || text.is_null() || CStr::from_ptr(format).to_bytes() != b"%.*s" {
        return;
    }
    let mut output = [0u8; 1024];
    let count = _snprintf(output.as_mut_ptr().cast(), output.len(), format, limit, text);
    let input = CStr::from_ptr(text).to_bytes();
    let expected = input.len().min(limit as usize);
    if count == expected as i32 && output[..expected] == input[..expected] && output[expected] == 0 {
        FORMAT_TEST_OK.fetch_add(1, Ordering::Relaxed);
    }
}

unsafe extern "C" fn mock_literal_two(_first: usize, format: *const c_char, limit: i32, text: *const c_char) {
    check_literal_format(format, limit, text);
}
unsafe extern "C" fn mock_literal_chat(_kind: u32, _level: u32, format: *const c_char, limit: i32, text: *const c_char) {
    check_literal_format(format, limit, text);
}
unsafe extern "C" fn mock_literal_fatal(format: *const c_char, limit: i32, text: *const c_char) {
    check_literal_format(format, limit, text);
}
unsafe extern "C" fn mock_logger(_object: *mut c_void, level: u32, format: *const c_char, limit: i32, text: *const c_char) {
    if level == 2 {
        check_literal_format(format, limit, text);
    }
}

static PARSER_TEST_EXPECTED: AtomicPtr<c_char> = AtomicPtr::new(ptr::null_mut());
static PARSER_TEST_COUNT: AtomicUsize = AtomicUsize::new(0);

unsafe extern "thiscall" fn mock_client_message_kind(_object: *mut c_void, _kind: u32) {}

unsafe extern "C" fn mock_client_message_logger(
    _object: *mut c_void, level: u32, format: *const c_char, limit: i32, text: *const c_char,
) {
    let expected = PARSER_TEST_EXPECTED.load(Ordering::Relaxed);
    if level == 5 && limit == 1023 && !expected.is_null() && !text.is_null() &&
        !format.is_null() && CStr::from_ptr(format).to_bytes() == b"%.*s" &&
        CStr::from_ptr(text).to_bytes() == CStr::from_ptr(expected).to_bytes() {
        PARSER_TEST_COUNT.fetch_add(1, Ordering::Relaxed);
    }
}

// Invoke the actual patched DLL parser against an isolated type-4 incoming
// message buffer and mocked driver objects; no game or network is started.
unsafe fn test_client_message_parser(engine: Handle) -> Result<(), String> {
    let base = engine.cast::<u8>();
    let connection_slot = base.add(0x1ec5e8).cast::<usize>();
    let logger_slot = base.add(0x46cbe0).cast::<usize>();
    let message_driver_slot = base.add(0x46cbe8).cast::<usize>();
    let debug_float = base.add(0x16e7f4).cast::<u32>();
    let debug_messages = base.add(0x16e7f8).cast::<u32>();
    let saved = (*connection_slot, *logger_slot, *message_driver_slot, *debug_float, *debug_messages);
    let mut connection = vec![0u32; 0x8174 / 4];
    let mut logger_vtable = [0usize; 16];
    logger_vtable[15] = mock_client_message_logger as *const () as usize;
    let mut logger = logger_vtable.as_mut_ptr();
    let mut driver_vtable = [0usize; 5];
    driver_vtable[4] = mock_client_message_kind as *const () as usize;
    let mut driver = driver_vtable.as_mut_ptr();
    *connection_slot = connection.as_mut_ptr() as usize;
    *logger_slot = (&mut logger as *mut *mut usize) as usize;
    *message_driver_slot = (&mut driver as *mut *mut usize) as usize;
    *debug_float = f32::NAN.to_bits();
    *debug_messages = 0;
    PARSER_TEST_COUNT.store(0, Ordering::Relaxed);
    let parse: unsafe extern "thiscall" fn(*mut u32) = std::mem::transmute(base.add(0x1edd0));
    let mut parser_state = 0u32;
    for text in [b"%n%n%n\0".as_slice(), b"%x %% %s\0", b"normal message\0", b"\0"] {
        let mut message = vec![4u8, 0, 5];
        message.extend_from_slice(text);
        let buffer = &mut connection[0x8154 / 4..0x8174 / 4];
        buffer.fill(0);
        buffer[2] = message.as_mut_ptr() as u32;
        buffer[3] = message.len() as u32;
        buffer[4] = message.len() as u32;
        PARSER_TEST_EXPECTED.store(text.as_ptr() as *mut c_char, Ordering::Relaxed);
        parse(&mut parser_state);
    }
    PARSER_TEST_EXPECTED.store(ptr::null_mut(), Ordering::Relaxed);
    *connection_slot = saved.0;
    *logger_slot = saved.1;
    *message_driver_slot = saved.2;
    *debug_float = saved.3;
    *debug_messages = saved.4;
    if PARSER_TEST_COUNT.load(Ordering::Relaxed) != 4 {
        return Err(format!("client parser literal output mismatch: {}", PARSER_TEST_COUNT.load(Ordering::Relaxed)));
    }
    log("client parser literal message test passed: 4 cases");
    Ok(())
}

// Exercise the real compiled wrappers and Windows C varargs ABI with mock
// targets at the same RVAs. No engine state or network is needed.
unsafe fn test_format_wrappers() -> Result<(), String> {
    if FORMAT_FIX_ENGINE.load(Ordering::Acquire) == 0 {
        return Err("format fix is not installed".into());
    }
    let fake = VirtualAlloc(ptr::null_mut(), 0x149000, 0x3000, 0x40).cast::<u8>();
    if fake.is_null() {
        return Err("format test allocation failed".into());
    }
    for (rva, callback) in [
        (0x145530usize, mock_literal_two as *const ()),
        (0x145420, mock_literal_two as *const ()),
        (0x27590, mock_literal_two as *const ()),
        (0x148ab0, mock_literal_two as *const ()),
        (0x536d0, mock_literal_chat as *const ()),
        (0x148050, mock_literal_fatal as *const ()),
    ] {
        let at = fake.add(rva);
        *at = 0xe9;
        ptr::copy_nonoverlapping(&(callback as u32).wrapping_sub(at.add(5) as u32).to_le_bytes()[0], at.add(1), 4);
    }
    if FlushInstructionCache(GetCurrentProcess(), fake.cast(), 0x149000) == 0 {
        VirtualFree(fake.cast(), 0, 0x8000);
        return Err("format test cache flush failed".into());
    }
    let saved = FORMAT_FIX_ENGINE.swap(fake as usize, Ordering::AcqRel);
    FORMAT_TEST_OK.store(0, Ordering::Relaxed);
    for input in [b"%n%n%n\0".as_slice(), b"%x %% %s\0", b"normal text\0", b"\0"] {
        let text = input.as_ptr().cast();
        literal_console(ptr::null_mut(), text);
        literal_notification(ptr::null_mut(), text);
        literal_aux_output(ptr::null_mut(), text);
        literal_log(1, text);
        literal_chat(0, 5, text);
        literal_fatal(text);
    }
    let long = std::ffi::CString::new(vec![b'x'; 1500]).unwrap();
    literal_console(ptr::null_mut(), long.as_ptr());
    literal_notification(ptr::null_mut(), long.as_ptr());
    literal_aux_output(ptr::null_mut(), long.as_ptr());
    literal_log(1, long.as_ptr());
    literal_chat(0, 5, long.as_ptr());
    literal_fatal(long.as_ptr());
    FORMAT_FIX_ENGINE.store(saved, Ordering::Release);
    VirtualFree(fake.cast(), 0, 0x8000);
    let mut vtable = [0usize; 16];
    vtable[0x3c / 4] = mock_logger as *const () as usize;
    let mut object = vtable.as_mut_ptr();
    let forward: unsafe extern "C" fn(*mut c_void, *const c_char, ...) =
        std::mem::transmute(saved + 0x148600);
    forward((&mut object as *mut *mut usize).cast(), b"%s\0".as_ptr().cast(), b"%n%n%n\0".as_ptr());
    if FORMAT_TEST_OK.load(Ordering::Relaxed) != 31 {
        return Err("format wrapper ABI/output test failed".into());
    }
    log("format wrapper ABI/output test passed: 31 cases");
    Ok(())
}

// A foreign source address is an ignored datagram, not a socket failure.
unsafe fn install_datagram_source_guard(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let site = engine.cast::<u8>().add(0x454b);
    if std::slice::from_raw_parts(site, 5) != [0x0b, 0xc0, 0x5e, 0x83, 0xc4] {
        return Err("datagram source mismatch instructions differ".into());
    }
    let mut old = 0;
    if VirtualProtect(site.cast(), 2, 0x40, &mut old) == 0 {
        return Err("datagram guard page protection failed".into());
    }
    ptr::copy_nonoverlapping([0x33u8, 0xc0].as_ptr(), site, 2);
    let mut ignored = 0;
    if VirtualProtect(site.cast(), 2, old, &mut ignored) == 0 ||
        FlushInstructionCache(GetCurrentProcess(), site.cast(), 2) == 0 {
        return Err("datagram guard finalization failed".into());
    }
    log("datagram source mismatch guard installed");
    Ok(())
}

static DATAGRAM_TEST_SIZE: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(1);

unsafe extern "stdcall" fn datagram_test_receive(
    _socket: u32, data: *mut u8, _capacity: u32, address: *mut u8,
) -> i32 {
    let size = DATAGRAM_TEST_SIZE.load(Ordering::Relaxed);
    if size > 0 {
        *data = 0;
        ptr::write_bytes(address, 0, 16);
        *address = 2;
        *address.add(4) = 127;
        *address.add(7) = 2;
    }
    size
}

unsafe fn test_datagram_source_guard(engine: Handle, expected: i32) -> Result<(), String> {
    let base = engine.cast::<u8>();
    let driver_slot = base.add(0x193b2c).cast::<u32>();
    let network_enabled = base.add(0x3b1a60).cast::<u32>();
    let saved = (*driver_slot, *network_enabled);
    let mut vtable = [0usize; 16];
    vtable[7] = datagram_test_receive as *const () as usize;
    vtable[15] = base.add(0x12df30) as usize;
    let mut driver = vtable.as_mut_ptr();
    let mut socket = vec![0u32; 0x2a1a0 / 4];
    let addr = socket.as_mut_ptr().cast::<u8>().add(0x4054);
    *addr = 2;
    *addr.add(4) = 127;
    *addr.add(7) = 1;
    *driver_slot = (&mut driver as *mut *mut usize) as u32;
    *network_enabled = 1;
    DATAGRAM_TEST_SIZE.store(1, Ordering::Relaxed);
    let receive: unsafe extern "stdcall" fn(*mut u32) -> i32 = std::mem::transmute(base.add(0x44c0));
    let result = receive(socket.as_mut_ptr());
    DATAGRAM_TEST_SIZE.store(0, Ordering::Relaxed);
    let empty = receive(socket.as_mut_ptr());
    *driver_slot = saved.0;
    *network_enabled = saved.1;
    if result != expected || empty != 0 {
        return Err(format!("datagram receive returned {result} (expected {expected}), empty={empty}"));
    }
    Ok(())
}

unsafe fn install_format_string_fix(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let sites: &[(usize, usize, *const ())] = &[
        (0x13f57b, 0x536d0, literal_chat as *const ()),
        (0xf816e, 0x536d0, literal_chat as *const ()),
        (0x145671, 0x145420, literal_notification as *const ()),
        (0x145564, 0x27590, literal_aux_output as *const ()),
        (0x148876, 0x145530, literal_console as *const ()),
        (0x1488ed, 0x145530, literal_console as *const ()),
        (0x148960, 0x145530, literal_console as *const ()),
        (0x14808b, 0x148ab0, literal_log as *const ()),
        (0x1480c7, 0x148ab0, literal_log as *const ()),
        (0x148776, 0x148050, literal_fatal as *const ()),
        (0x1486ae, 0x148ab0, literal_log as *const ()),
        (0x14872b, 0x148ab0, literal_log as *const ()),
        (0x1487a6, 0x148ab0, literal_log as *const ()),
        (0x1488b4, 0x148ab0, literal_log as *const ()),
        (0x1489a4, 0x148ab0, literal_log as *const ()),
        (0x1489cb, 0x148ab0, literal_log as *const ()),
        (0x1489ee, 0x148ab0, literal_log as *const ()),
        (0x148a08, 0x148ab0, literal_log as *const ()),
        (0x148a2b, 0x148ab0, literal_log as *const ()),
        (0x148a4e, 0x148ab0, literal_log as *const ()),
    ];
    let expected_call = |site: usize, target: usize| {
        let mut bytes = [0xe8, 0, 0, 0, 0];
        bytes[1..].copy_from_slice(&(target as u32).wrapping_sub(site as u32 + 5).to_le_bytes());
        bytes
    };
    // Validate all sites before changing any; fail closed if installation fails.
    for &(site, target, _) in sites {
        if std::slice::from_raw_parts((engine as usize + site) as *const u8, 5) != expected_call(site, target) {
            return Err(format!("format fix call bytes differ at RVA {site:#x}"));
        }
    }
    let forward = (engine as usize + 0x14862e) as *mut u8;
    if std::slice::from_raw_parts(forward, 7) != [0x52, 0x6a, 0x02, 0x50, 0xff, 0x51, 0x3c] {
        return Err("format fix logger forwarding bytes differ".into());
    }
    let client_site = (engine as usize + 0x1f153) as *mut u8;
    if std::slice::from_raw_parts(client_site, 7) != [0x8b, 0x08, 0x52, 0x50, 0xff, 0x51, 0x3c] {
        return Err("format fix client message instructions differ".into());
    }
    // At the original site EDX is the formatted text, EAX the logger and
    // ECX its vtable. Leave three arguments for the original stack cleanup.
    let bridge = VirtualAlloc(ptr::null_mut(), 64, 0x3000, 0x40).cast::<u8>();
    if bridge.is_null() {
        return Err("format fix bridge allocation failed".into());
    }
    let mut code = vec![0x52, 0x68]; // text; precision
    code.extend_from_slice(&1023u32.to_le_bytes());
    code.push(0x68);
    code.extend_from_slice(&(b"%.*s\0".as_ptr() as u32).to_le_bytes());
    code.extend_from_slice(&[0x6a, 0x02, 0x50, 0xff, 0x51, 0x3c, 0x83, 0xc4, 0x08, 0xe9]);
    let end = code.len() + 4;
    code.extend_from_slice(&(forward.add(7) as u32).wrapping_sub(bridge.add(end) as u32).to_le_bytes());
    ptr::copy_nonoverlapping(code.as_ptr(), bridge, code.len());
    let mut old = 0;
    if VirtualProtect(bridge.cast(), code.len(), 0x20, &mut old) == 0 ||
        FlushInstructionCache(GetCurrentProcess(), bridge.cast(), code.len()) == 0 {
        return Err("format fix bridge setup failed".into());
    }
    FORMAT_FIX_ENGINE.store(engine as usize, Ordering::Release);
    for &(site, target, replacement) in sites {
        install_call_hook(engine, site, expected_call(site, target), replacement)?;
    }
    if VirtualProtect(forward.cast(), 7, 0x40, &mut old) == 0 {
        return Err("format fix forwarding page protection failed".into());
    }
    let mut jump = [0xe9, 0, 0, 0, 0, 0x90, 0x90];
    jump[1..5].copy_from_slice(&(bridge as u32).wrapping_sub(forward.add(5) as u32).to_le_bytes());
    ptr::copy_nonoverlapping(jump.as_ptr(), forward, jump.len());
    let mut ignored = 0;
    if VirtualProtect(forward.cast(), 7, old, &mut ignored) == 0 ||
        FlushInstructionCache(GetCurrentProcess(), forward.cast(), 7) == 0 {
        return Err("format fix forwarding finalization failed".into());
    }
    // Text is already on the stack; EAX is the logger, EDX the message level.
    // The original continuation removes three arguments, so remove only the
    // two extra arguments introduced by this bridge.
    let client_bridge = VirtualAlloc(ptr::null_mut(), 64, 0x3000, 0x40).cast::<u8>();
    if client_bridge.is_null() {
        return Err("client format bridge allocation failed".into());
    }
    let mut code = vec![0x8b, 0x08, 0x68];
    code.extend_from_slice(&1023u32.to_le_bytes());
    code.push(0x68);
    code.extend_from_slice(&(b"%.*s\0".as_ptr() as u32).to_le_bytes());
    code.extend_from_slice(&[0x52, 0x50, 0xff, 0x51, 0x3c, 0x83, 0xc4, 0x08, 0xe9]);
    let end = code.len() + 4;
    code.extend_from_slice(&(client_site.add(7) as u32).wrapping_sub(client_bridge.add(end) as u32).to_le_bytes());
    ptr::copy_nonoverlapping(code.as_ptr(), client_bridge, code.len());
    if VirtualProtect(client_bridge.cast(), code.len(), 0x20, &mut old) == 0 ||
        FlushInstructionCache(GetCurrentProcess(), client_bridge.cast(), code.len()) == 0 ||
        VirtualProtect(client_site.cast(), 7, 0x40, &mut old) == 0 {
        return Err("client format bridge setup failed".into());
    }
    jump[1..5].copy_from_slice(&(client_bridge as u32).wrapping_sub(client_site.add(5) as u32).to_le_bytes());
    ptr::copy_nonoverlapping(jump.as_ptr(), client_site, jump.len());
    if VirtualProtect(client_site.cast(), 7, old, &mut ignored) == 0 ||
        FlushInstructionCache(GetCurrentProcess(), client_site.cast(), 7) == 0 {
        return Err("client format bridge finalization failed".into());
    }
    log("client server-message literal format guard installed: RVA=0x1f153");
    log("console and chat format-string call-site fixes installed");
    Ok(())
}

// Preserve the original update/draw implementation but intercept the returned
// frame before either branch uses it. The bridge lives for the process lifetime.
unsafe fn install_avi_null_frame_guard(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let base = engine.cast::<u8>();
    let site = base.add(0x19274);
    if std::slice::from_raw_parts(site, 5) != [0x39, 0x5e, 0x4c, 0x74, 0x3a] ||
        std::slice::from_raw_parts(base.add(0x1923a), 3) != [0x33, 0xc0, 0x8b] ||
        std::slice::from_raw_parts(base.add(0x1926f), 5) != [0xe8, 0x96, 0x35, 0x13, 0x00] {
        return Err("AVI update instructions differ from baseline".into());
    }
    // test eax,eax; jz return_zero; cmp [esi+4c],ebx;
    // jz original_direct; jmp original_stretch.
    let bridge = VirtualAlloc(ptr::null_mut(), 22, 0x3000, 0x40).cast::<u8>();
    if bridge.is_null() {
        return Err(format!("AVI guard allocation failed: {}", GetLastError()));
    }
    let mut code = [0x85, 0xc0, 0x0f, 0x84, 0, 0, 0, 0,
                    0x39, 0x5e, 0x4c, 0x0f, 0x84, 0, 0, 0, 0,
                    0xe9, 0, 0, 0, 0];
    for (offset, end, target) in [
        (4usize, 8usize, base.add(0x1923a)),
        (13, 17, base.add(0x192b3)),
        (18, 22, base.add(0x19279)),
    ] {
        let rel = (target as u32).wrapping_sub((bridge.add(end)) as u32);
        code[offset..offset + 4].copy_from_slice(&rel.to_le_bytes());
    }
    ptr::copy_nonoverlapping(code.as_ptr(), bridge, code.len());
    let mut old = 0;
    if VirtualProtect(bridge.cast(), code.len(), 0x20, &mut old) == 0 {
        return Err(format!("AVI guard bridge protection failed: {}", GetLastError()));
    }
    if FlushInstructionCache(GetCurrentProcess(), bridge.cast(), code.len()) == 0 {
        return Err(format!("AVI guard bridge cache flush failed: {}", GetLastError()));
    }
    let rel = (bridge as u32).wrapping_sub((site.add(5)) as u32);
    let mut jump = [0xe9, 0, 0, 0, 0];
    jump[1..].copy_from_slice(&rel.to_le_bytes());
    if VirtualProtect(site.cast(), 5, 0x40, &mut old) == 0 {
        return Err(format!("AVI guard site protection failed: {}", GetLastError()));
    }
    ptr::copy_nonoverlapping(jump.as_ptr(), site, 5);
    let mut ignored = 0;
    if VirtualProtect(site.cast(), 5, old, &mut ignored) == 0 ||
        FlushInstructionCache(GetCurrentProcess(), site.cast(), 5) == 0 {
        log("fatal: AVI guard page protection or instruction cache restoration failed");
        std::process::exit(1);
    }
    log("AVI null-frame guard installed: update RVA=0x19274; null ends playback");
    Ok(())
}

static AVI_TEST_UPLOADS: AtomicUsize = AtomicUsize::new(0);
static AVI_TEST_DRAWS: AtomicUsize = AtomicUsize::new(0);

unsafe extern "thiscall" fn avi_test_upload(_: *mut u32, _: u32, _: u32, _: *const u8) {
    AVI_TEST_UPLOADS.fetch_add(1, Ordering::Relaxed);
}

unsafe extern "thiscall" fn avi_test_draw(_: *mut u32, _: u32, _: *const u32,
                                          _: *const u32, _: *const u32, _: u32) {
    AVI_TEST_DRAWS.fetch_add(1, Ordering::Relaxed);
}

unsafe fn test_avi_null_frame_guard(engine: Handle, path: &CStr) -> Result<(), String> {
    AVIFileInit();
    let mut file: Handle = ptr::null_mut();
    let mut stream: Handle = ptr::null_mut();
    let mut decoder: Handle = ptr::null_mut();
    let mut result = Err("AVI guard test could not open stream".to_string());
    if AVIFileOpenA(&mut file, path.as_ptr(), 0x20, ptr::null_mut()) == 0 &&
        AVIFileGetStream(file, &mut stream, 0x7364_6976, 0) == 0 {
        decoder = AVIStreamGetFrameOpen(stream, ptr::null_mut());
        if !decoder.is_null() {
            let end = AVIStreamSampleToTime(stream, AVIStreamStart(stream).wrapping_add(AVIStreamLength(stream)));
            if end >= 0 && end < i32::MAX - 1000 &&
                AVIStreamGetFrame(decoder, AVIStreamTimeToSample(stream, end + 100)).is_null() {
                let mut player = [0u32; 0x1b8 / 4];
                player[0] = decoder as u32;
                player[2] = stream as u32;
                player[10] = timeGetTime().wrapping_sub((end as u32).wrapping_add(100));
                player[11] = (end + 1000) as u32;
                player[0x4c / 4] = 1;
                result = install_avi_null_frame_guard(engine).and_then(|_| {
                    let update: unsafe extern "fastcall" fn(*mut u32) -> u32 =
                        std::mem::transmute((engine as usize + 0x19200) as *const u8);
                    if update(player.as_mut_ptr()) == 0 && {
                        player[0x4c / 4] = 0;
                        update(player.as_mut_ptr()) == 0
                    } {
                        // A mock renderer verifies the non-null direct path continues
                        // through the original upload and fullscreen draw calls.
                        let mut vtable = [0usize; 0xe8 / 4];
                        vtable[0xe4 / 4] = avi_test_upload as *const () as usize;
                        vtable[0x80 / 4] = avi_test_draw as *const () as usize;
                        let mut renderer = [vtable.as_mut_ptr() as usize, 640, 480];
                        let renderer_global = (engine as usize + 0x46cbe8) as *mut usize;
                        let saved_renderer = ptr::read_volatile(renderer_global);
                        ptr::write_volatile(renderer_global, renderer.as_mut_ptr() as usize);
                        AVI_TEST_UPLOADS.store(0, Ordering::Relaxed);
                        AVI_TEST_DRAWS.store(0, Ordering::Relaxed);
                        player[10] = timeGetTime();
                        player[11] = (end + 1000) as u32;
                        player[0x80 / 4] = 1;
                        let status = update(player.as_mut_ptr());
                        ptr::write_volatile(renderer_global, saved_renderer);
                        if status == 1 && AVI_TEST_UPLOADS.load(Ordering::Relaxed) == 1 &&
                            AVI_TEST_DRAWS.load(Ordering::Relaxed) == 1 {
                            log("AVI null-frame guard test passed: null in both branches; valid direct frame uploaded and drawn");
                            Ok(())
                        } else {
                            Err("AVI guard did not preserve valid direct upload/draw".into())
                        }
                    } else {
                        Err("AVI guard did not return end-of-movie".into())
                    }
                });
            }
        }
    }
    if !decoder.is_null() { AVIStreamGetFrameClose(decoder); }
    if !stream.is_null() { AVIStreamRelease(stream); }
    if !file.is_null() { AVIFileRelease(file); }
    AVIFileExit();
    result
}

unsafe fn install_app_init_hook(engine: Handle) -> Result<(), String> {
    verify_engine(engine)?;
    let base = engine as usize;
    let slot = (base + 0x15c88c) as *mut *mut c_void;
    let expected = (base + 0x13cc30) as *mut c_void;
    if ptr::read_volatile(slot) != expected {
        return Err("application initializer vtable slot does not match baseline".into());
    }
    ORIGINAL_APP_INIT.store(expected, Ordering::Release);
    ENGINE_BASE.store(engine, Ordering::Release);
    let mut old = 0;
    if VirtualProtect(slot.cast(), std::mem::size_of::<Handle>(), 0x04, &mut old) == 0 {
        return Err(format!("VirtualProtect failed: {}", GetLastError()));
    }
    ptr::write_volatile(slot, trace_app_initialize as *const () as *mut c_void);
    let mut ignored = 0;
    if VirtualProtect(slot.cast(), std::mem::size_of::<Handle>(), old, &mut ignored) == 0 {
        log(&format!("fatal: could not restore vtable page protection: {}", GetLastError()));
        std::process::exit(1);
    }
    log(&format!("application initializer hook installed: vtable slot RVA=0x15c88c original RVA=0x13cc30 wrapper={:p}", trace_app_initialize as *const ()));
    Ok(())
}

// These callbacks are cdecl, as shown by their plain `ret` instructions.
// Avoid I/O here: the engine may call them while the Windows loader lock is held.
#[unsafe(no_mangle)]
pub extern "C" fn EXEget_hInstance() -> Handle {
    INSTANCE_CALLS.fetch_add(1, Ordering::Relaxed);
    INSTANCE.load(Ordering::Acquire)
}

#[unsafe(no_mangle)]
pub extern "C" fn EXEget_lpCmdLine() -> *mut c_char {
    COMMAND_CALLS.fetch_add(1, Ordering::Relaxed);
    COMMAND_LINE.load(Ordering::Acquire)
}

#[unsafe(no_mangle)]
pub extern "C" fn EXEget_nCmdShow() -> i32 {
    SHOW_CALLS.fetch_add(1, Ordering::Relaxed);
    SHOW.load(Ordering::Acquire)
}

fn log(message: &str) {
    let mut time = SystemTime::default();
    unsafe { GetLocalTime(&mut time) };
    let line = format!(
        "[{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03} local pid={}] {}\r\n",
        time.year, time.month, time.day, time.hour, time.minute, time.second,
        time.milliseconds, std::process::id(), message
    );
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open("shine-rust.log") {
        let _ = file.write_all(line.as_bytes());
        let _ = file.flush();
    }
}

// Unrecognized values remain off, matching the existing parser guard.
fn replacement_enabled(name: &str) -> bool {
    match std::env::var_os(name) {
        None => true,
        Some(value) => value == std::ffi::OsStr::new("1"),
    }
}

fn avi_oracle_path() -> Result<std::ffi::CString, String> {
    if let Some(value) = std::env::var_os("SHINE_AVI_ORACLE_PATH") {
        let path = value.into_string().map_err(|_| "AVI oracle path is not Unicode".to_string())?;
        return std::ffi::CString::new(path).map_err(|_| "AVI oracle path contains NUL".to_string());
    }
    // Both the game's Bin working directory and game-root launches are used.
    for path in ["..\\Data\\Video\\intronmg.avi", "Data\\Video\\intronmg.avi",
                 "..\\Data\\Video\\introhtt.avi", "Data\\Video\\introhtt.avi"] {
        if std::path::Path::new(path).is_file() {
            return std::ffi::CString::new(path).map_err(|_| "AVI oracle path contains NUL".to_string());
        }
    }
    Err("no intro AVI found; set SHINE_AVI_ORACLE_PATH to a test video".to_string())
}

// Reproduce the original MSVC startup's WinMain lpCmdLine calculation.
// The returned pointer stays in the process-owned GetCommandLineA buffer.
unsafe fn winmain_command_line(mut p: *mut c_char) -> *mut c_char {
    if p.is_null() {
        return p;
    }
    if *p as u8 == b'"' {
        p = p.add(1);
        while *p != 0 && *p as u8 != b'"' {
            p = p.add(1);
        }
        if *p as u8 == b'"' {
            p = p.add(1);
        }
    } else {
        while (*p as u8) > b' ' {
            p = p.add(1);
        }
    }
    while *p != 0 && (*p as u8) <= b' ' {
        p = p.add(1);
    }
    p
}

unsafe fn module_path(module: Handle) -> String {
    let mut buffer = vec![0u8; 32768];
    let n = GetModuleFileNameA(module, buffer.as_mut_ptr(), buffer.len() as u32) as usize;
    if n == 0 || n >= buffer.len() {
        return format!("<unavailable, win32={}>", GetLastError());
    }
    String::from_utf8_lossy(&buffer[..n]).into_owned()
}

pub fn main() {
    unsafe {
        let instance = GetModuleHandleA(ptr::null());
        let command = winmain_command_line(GetCommandLineA());
        let mut startup: StartupInfoA = std::mem::zeroed();
        startup.cb = std::mem::size_of::<StartupInfoA>() as u32;
        GetStartupInfoA(&mut startup);
        let show = if startup.flags & 1 != 0 { startup.show_window as i32 } else { 10 };
        INSTANCE.store(instance, Ordering::Release);
        COMMAND_LINE.store(command, Ordering::Release);
        SHOW.store(show, Ordering::Release);

        log("=== launcher start; timestamps are local time ===");
        log(&format!("exe={:?} instance={:p} cwd={:?} show={} startup_flags={:#x}",
            module_path(instance), instance, std::env::current_dir(), show, startup.flags));
        if !command.is_null() {
            // Windows ANSI command-line bytes need not be UTF-8.
            log(&format!("WinMain lpCmdLine bytes={:02x?} (lossy={:?})",
                CStr::from_ptr(command).to_bytes(), CStr::from_ptr(command).to_string_lossy()));
        }
        if std::env::var_os("SHINE_RUST_ENGINE").as_deref() == Some(std::ffi::OsStr::new("1")) {
            log("experimental Rust engine selected; ShineEng.dll and DLL hooks will not be loaded");
            log("Rust engine: RunShineEngine startup: allocating 0x9c bytes for profile storage");
            let args = if command.is_null() { Vec::new() } else {
                shine_launcher::engine::runtime::split_winmain_command_line(CStr::from_ptr(command).to_bytes())
            };
            match shine_launcher::engine::runtime::attempt(&args) {
                Err(error) => {
                    log(&format!("Rust engine: fatal: {error}; aborting"));
                    std::process::abort();
                }
                Ok(()) => {
                    log("Rust engine: fatal: startup returned unexpectedly; aborting");
                    std::process::abort();
                }
            }
        }
        if std::env::var_os("SHINE_TEST_RENDERER_TEXTURES").as_deref() == Some(std::ffi::OsStr::new("1")) {
            let renderer = LoadLibraryA(b"RendOGL.dll\0".as_ptr().cast());
            if renderer.is_null() {
                log(&format!("renderer texture oracle LoadLibraryA failed: {}", GetLastError()));
                std::process::exit(1);
            }
            match compare_renderer_texture_rounding(renderer)
                .and_then(|_| compare_renderer_nearest_resample(renderer))
                .and_then(|_| compare_renderer_box_mipmaps(renderer))
                .and_then(|_| compare_renderer_fog(renderer)) {
                Ok(()) => std::process::exit(0),
                Err(error) => {
                    log(&format!("renderer texture DLL comparison FAILED: {error}"));
                    std::process::exit(1);
                }
            }
        }
        log("loading ShineEng.dll using normal Windows DLL search order");
        let engine = LoadLibraryA(b"ShineEng.dll\0".as_ptr().cast());
        if engine.is_null() {
            let error = GetLastError();
            log(&format!("LoadLibraryA failed: Win32 error {}", error));
            std::process::exit(1);
        }
        log(&format!("loaded engine={:p} path={:?}", engine, module_path(engine)));
        if std::env::var_os("SHINE_TEST_RESOURCE_LZSS").as_deref() == Some(std::ffi::OsStr::new("1")) {
            match compare_engine_resource_lzss(engine) {
                Ok(()) => std::process::exit(0),
                Err(error) => {
                    log(&format!("engine resource LZSS DLL comparison FAILED: {error}"));
                    std::process::exit(1);
                }
            }
        }
        if std::env::var_os("SHINE_TEST_NETWORK_CHANNEL").as_deref() == Some(std::ffi::OsStr::new("1")) {
            match compare_network_channel_helpers(engine)
                .and_then(|_| compare_network_datagram_wrappers(engine))
                .and_then(|_| compare_network_socket_open(engine)) {
                Ok(()) => std::process::exit(0),
                Err(error) => {
                    log(&format!("network channel DLL comparison FAILED: {error}"));
                    std::process::exit(1);
                }
            }
        }
        if replacement_enabled("SHINE_FOLDER_MUSIC") {
            if let Err(error) = music_windows::install(engine) {
                log(&format!("folder music unavailable: {error}"));
            }
        }
        if replacement_enabled("SHINE_FIX_FORMAT_STRINGS") {
            if let Err(error) = install_format_string_fix(engine) {
                log(&format!("fatal: format-string fixes not installed: {error}"));
                std::process::exit(1);
            }
        } else {
            log("WARNING: format-string fixes disabled; console and server chat are unsafe");
        }
        let test_datagram = std::env::var_os("SHINE_TEST_DATAGRAM_GUARD").as_deref() == Some(std::ffi::OsStr::new("1"));
        if test_datagram {
            if let Err(error) = test_datagram_source_guard(engine, -1) {
                log(&format!("original datagram test FAILED: {error}"));
                std::process::exit(1);
            }
        }
        if replacement_enabled("SHINE_FIX_DATAGRAM_SOURCE") {
            if let Err(error) = install_datagram_source_guard(engine) {
                log(&format!("fatal: datagram source guard not installed: {error}"));
                std::process::exit(1);
            }
        } else {
            log("datagram source guard disabled");
        }
        if test_datagram {
            if !replacement_enabled("SHINE_FIX_DATAGRAM_SOURCE") {
                log("datagram test requires the guard");
                std::process::exit(1);
            }
            if let Err(error) = test_datagram_source_guard(engine, 0) {
                log(&format!("patched datagram test FAILED: {error}"));
                std::process::exit(1);
            }
            log("datagram DLL source guard test passed: original -1, patched 0, empty 0");
            std::process::exit(0);
        }
        if replacement_enabled("SHINE_FIX_STATUS") {
            if let Err(error) = install_status_fix(engine) {
                log(&format!("fatal: status command fix not installed: {error}"));
                std::process::exit(1);
            }
        } else {
            log("status command fix disabled");
        }
        if std::env::var_os("SHINE_TEST_STATUS_FIX").as_deref() == Some(std::ffi::OsStr::new("1")) {
            if !replacement_enabled("SHINE_FIX_STATUS") {
                log("status test requires the status fix");
                std::process::exit(1);
            }
            if let Err(error) = test_status_fix(engine) {
                log(&format!("status test FAILED: {error}"));
                std::process::exit(1);
            }
            std::process::exit(0);
        }
        if std::env::var_os("SHINE_TEST_FORMAT_FIX").as_deref() == Some(std::ffi::OsStr::new("1")) {
            if let Err(error) = test_format_wrappers().and_then(|_| test_client_message_parser(engine)) {
                log(&format!("format wrapper test FAILED: {error}"));
                std::process::exit(1);
            }
            std::process::exit(0);
        }
        let hooks_only = std::env::var_os("SHINE_TEST_HOOKS_ONLY").as_deref()
            == Some(std::ffi::OsStr::new("1"));
        if replacement_enabled("SHINE_FIX_ROTATING_BRUSH_SPEED") {
            let saved_error = GetLastError();
            if hooks_only {
                if let Err(error) = test_rotating_brush_speed_fix(engine, 0x08) {
                    log(&format!("original rotating brush angle-sync test FAILED: {error}"));
                    std::process::exit(1);
                }
            }
            match install_rotating_brush_speed_fix(engine) {
                Ok(()) if hooks_only => {
                    if let Err(error) = test_rotating_brush_speed_fix(engine, 0x18) {
                        log(&format!("patched rotating brush angle-sync test FAILED: {error}"));
                        std::process::exit(1);
                    }
                    log("rotating brush angle-sync test passed: original 0x08, patched 0x18");
                }
                Ok(()) => {}
                Err(error) => {
                    log(&format!("rotating brush angle-sync fix not installed: {error}; original rotation sync remains active"));
                }
            }
            SetLastError(saved_error);
        } else {
            log("rotating brush angle-sync fix disabled; original rotation sync remains active");
        }
        let rust_renderer = std::env::var_os("SHINE_RUST_RENDERER").as_deref()
            == Some(std::ffi::OsStr::new("1"));
        let fix_gl_extensions = !rust_renderer && replacement_enabled("SHINE_FIX_GL_EXTENSIONS");
        let fix_sparks_page = !rust_renderer && replacement_enabled("SHINE_FIX_SPARKS_DEP");
        let fix_water_source = !rust_renderer && replacement_enabled("SHINE_FIX_WATER_SOURCE");
        let fix_bump_guard = !rust_renderer && replacement_enabled("SHINE_FIX_BUMP_GUARD");
        let fix_bump_stride = !rust_renderer && replacement_enabled("SHINE_FIX_BUMP_STRIDE");
        let fix_bump_layers = !rust_renderer && replacement_enabled("SHINE_FIX_BUMP_LAYERS");
        let fix_bump_state = !rust_renderer && replacement_enabled("SHINE_FIX_BUMP_STATE");
        let fix_bump_format = !rust_renderer && replacement_enabled("SHINE_FIX_BUMP_FORMAT");
        let fix_bump_height = !rust_renderer && replacement_enabled("SHINE_FIX_BUMP_HEIGHT");
        let fix_video_blink = !rust_renderer && replacement_enabled("SHINE_FIX_VIDEO_BLINK");
        let base_only = !rust_renderer && std::env::var("SHINE_BUMP_BASE_ONLY").as_deref() == Ok("1");
        if rust_renderer {
            log("experimental Rust renderer selected; original renderer fixes skipped");
        }
        if fix_gl_extensions || fix_sparks_page || fix_water_source || fix_bump_guard
            || fix_bump_stride || fix_bump_layers || fix_bump_state || fix_bump_format
            || fix_bump_height || fix_video_blink || base_only {
            let saved_error = GetLastError();
            let renderer = LoadLibraryA(b"RendOGL.dll\0".as_ptr().cast());
            if renderer.is_null() {
                log(&format!("RendOGL fixes unavailable: LoadLibraryA error {}", GetLastError()));
            } else {
                if fix_gl_extensions {
                    if let Err(error) = install_gl_extensions_fix(renderer) {
                        log(&format!("RendOGL extension fix not installed: {}; original renderer remains active", error));
                    }
                }
                if fix_video_blink {
                    video_fix::install_renderer(renderer);
                }
                if fix_sparks_page {
                    if let Err(error) = install_sparks_page_fix(renderer) {
                        log(&format!("RendOGL sparks executable-page fix not installed: {}; original protection remains active", error));
                    }
                }
                if fix_water_source {
                    if let Err(error) = install_water_source_fix(renderer) {
                        log(&format!("RendOGL water source null guard not installed: {}; original renderer remains active", error));
                    }
                }
                if fix_bump_guard {
                    if let Err(error) = install_bump_guard(renderer) {
                        log(&format!("RendOGL bump mapping null guard not installed: {}; original renderer remains active", error));
                    }
                }
                if fix_bump_stride {
                    if let Err(error) = bump_stride::install(renderer) {
                        log(&format!("RendOGL bump UV stride fix not installed: {error}"));
                    } else if std::env::var_os("SHINE_TEST_HOOKS_ONLY").as_deref() == Some(std::ffi::OsStr::new("1")) {
                        bump_stride::test_draw(renderer);
                    }
                }
                if fix_bump_layers {
                    if let Err(error) = bump_layers::install(renderer) {
                        log(&format!("RendOGL bump layer fix not installed: {error}"));
                    } else if std::env::var_os("SHINE_TEST_HOOKS_ONLY").as_deref() == Some(std::ffi::OsStr::new("1")) {
                        bump_layers::test_generation(renderer);
                    }
                }
                if fix_bump_height {
                    if let Err(error) = bump_height::install(renderer) {
                        log(&format!("RendOGL bump height fix not installed: {error}"));
                    }
                }
                if base_only {
                    if let Err(error) = bump_format::base_only(renderer) {
                        log(&format!("RendOGL bump diagnostic unavailable: {error}"));
                    }
                }
                if fix_bump_format {
                    if let Err(error) = bump_format::install(renderer) {
                        log(&format!("RendOGL bump format fix not installed: {error}"));
                    }
                }
                if fix_bump_state {
                    if let Err(error) = bump_state::install(renderer) {
                        log(&format!("RendOGL bump state fix not installed: {error}"));
                    } else if std::env::var_os("SHINE_TEST_HOOKS_ONLY").as_deref() == Some(std::ffi::OsStr::new("1")) {
                        bump_state::test_state(renderer);
                    }
                }
            }
            SetLastError(saved_error);
        }
        if !fix_gl_extensions {
            log("RendOGL extension fix disabled");
        }
        if !fix_sparks_page {
            log("RendOGL sparks executable-page fix disabled");
        }
        if !fix_water_source {
            log("RendOGL water source null guard disabled");
        }
        if !fix_bump_guard {
            log("RendOGL bump mapping null guard disabled");
        }
        if !fix_bump_stride {
            log("RendOGL bump UV stride fix disabled");
        }
        if !fix_bump_layers {
            log("RendOGL bump layer fix disabled");
        }
        if !fix_bump_state {
            log("RendOGL bump state fix disabled");
        }
        if std::env::var_os("SHINE_TEST_RENDER_PARSER").as_deref() == Some(std::ffi::OsStr::new("1")) {
            if std::env::var_os("SHINE_TEST_DEBUG_READY").as_deref() == Some(std::ffi::OsStr::new("1")) {
                log("oracle debugger-ready breakpoint");
                DebugBreak();
            }
            let comparisons = compare_renderer_parser(engine)
                .and_then(|_| compare_global_reset(engine))
                .and_then(|_| compare_object_fields(engine))
                .and_then(|_| compare_startup_clear_helpers(engine))
                .and_then(|_| compare_input_tokens(engine))
                .and_then(|_| compare_script_skip_chars(engine))
                .and_then(|_| compare_vector_record(engine))
                .and_then(|_| compare_record_5c(engine))
                .and_then(|_| compare_avi_invalidate_clock(engine));
            let comparisons = comparisons.and_then(|_| {
                if let Ok(path) = std::env::var("SHINE_AVI_ORACLE_PATH") {
                    let path = std::ffi::CString::new(path).map_err(|_| "AVI oracle path contains NUL".to_string())?;
                    compare_avi_start_clock(engine, &path)
                        .and_then(|_| compare_avi_file_functions(engine, &path))
                        .and_then(|_| test_avi_null_frame_guard(engine, &path))
                } else {
                    Ok(())
                }
            });
            match comparisons {
                Ok(()) => std::process::exit(0),
                Err(error) => {
                    log(&format!("oracle test FAILED: {}", error));
                    std::process::exit(1);
                }
            }
        }
        if std::env::var_os("SHINE_TRACE_SOUND").as_deref() == Some(std::ffi::OsStr::new("1")) {
            let saved_error = GetLastError();
            match install_sound_trace(engine) {
                Ok(()) if std::env::var_os("SHINE_TEST_HOOKS_ONLY").as_deref() == Some(std::ffi::OsStr::new("1"))
                    && std::env::var_os("SHINE_TEST_SOUND_TRACE").as_deref() == Some(std::ffi::OsStr::new("1")) => {
                    if let Err(error) = test_sound_trace_dispatch(engine) {
                        log(&format!("sound trace synthetic dispatch FAILED: {error}"));
                        std::process::exit(1);
                    }
                }
                Ok(()) => {}
                Err(error) => log(&format!("sound trace hook not installed: {error}; continuing unmodified")),
            }
            SetLastError(saved_error);
        }
        if replacement_enabled("SHINE_REPLACE_MASTER_HOST") {
            let saved_error = GetLastError();
            if let Err(error) = install_master_host_patch(engine) {
                log(&format!("master hostname replacement not installed: {}; original hostname remains active", error));
            }
            SetLastError(saved_error);
        } else {
            log("master hostname replacement disabled; original hostname remains active");
        }
        if replacement_enabled("SHINE_REPLACE_NETWORK_HELPERS") {
            let saved_error = GetLastError();
            match compare_network_channel_helpers(engine) {
                Ok(()) => {
                    for (site, target, replacement) in [
                        (0x3af5, 0x3e50, network_no_pending_bridge as *const ()),
                        (0x3f08, 0x3e70, network_pending_bridge as *const ()),
                        (0x1a83e, 0x3e70, network_pending_bridge as *const ()),
                        (0x556b6, 0x3ec0, network_queued_bridge as *const ()),
                        (0x12da2b, 0x41e0, network_client_port_base_bridge as *const ()),
                    ] {
                        let mut expected = [0xe8, 0, 0, 0, 0];
                        expected[1..].copy_from_slice(&(target as u32).wrapping_sub(site as u32 + 5).to_le_bytes());
                        if let Err(error) = install_call_hook(engine, site, expected, replacement) {
                            log(&format!("network helper call RVA={site:#x} not replaced: {error}"));
                        }
                    }
                }
                Err(error) => log(&format!("network helper comparison FAILED or skipped: {error}; replacements disabled")),
            }
            SetLastError(saved_error);
        } else {
            log("network helper replacements disabled");
        }
        if replacement_enabled("SHINE_REPLACE_NETWORK_PORT_SCAN") {
            let saved_error = GetLastError();
            match compare_network_channel_helpers(engine) {
                Ok(()) => if let Err(error) = install_network_port_scan(engine) {
                    log(&format!("network port scanner not replaced: {error}"));
                },
                Err(error) => log(&format!("network port scanner comparison FAILED or skipped: {error}; replacement disabled")),
            }
            SetLastError(saved_error);
        } else {
            log("network port scanner replacement disabled");
        }
        if std::env::var_os("SHINE_TEST_NETWORK_HOOKS").as_deref() == Some(std::ffi::OsStr::new("1")) {
            match test_network_helper_installation(engine, replacement_enabled("SHINE_REPLACE_NETWORK_HELPERS")) {
                Ok(()) => std::process::exit(0),
                Err(error) => {
                    log(&format!("network helper installed-call test FAILED: {error}"));
                    std::process::exit(1);
                }
            }
        }
        let avi_guard = replacement_enabled("SHINE_FIX_AVI_NULL_FRAME");
        if avi_guard {
            let saved_error = GetLastError();
            if let Err(error) = install_avi_null_frame_guard(engine) {
                log(&format!("AVI null-frame guard not installed: {}; original update remains active", error));
            }
            SetLastError(saved_error);
        } else {
            log("AVI null-frame guard disabled; original update remains active");
        }
        if replacement_enabled("SHINE_REPLACE_AVI_CLOCK") {
            let saved_error = GetLastError();
            match compare_avi_invalidate_clock(engine) {
                Ok(()) => {
                    if let Err(error) = install_call_hook(engine, 0x191e2, [0xe8, 0x29, 0x02, 0x00, 0x00], avi_invalidate_clock as *const ()) {
                        log(&format!("AVI clock replacement not installed: {}", error));
                    }
                }
                Err(error) => log(&format!("AVI clock comparison FAILED or skipped: {}; replacement disabled", error)),
            }
            SetLastError(saved_error);
        } else {
            log("AVI clock replacement disabled");
        }
        if replacement_enabled("SHINE_REPLACE_AVI_START_CLOCK") {
            let saved_error = GetLastError();
            let comparison = avi_oracle_path().and_then(|path| compare_avi_start_clock(engine, &path));
            match comparison {
                Ok(()) => if let Err(error) = install_call_hook(engine, 0x191bb, [0xe8, 0x10, 0x04, 0x00, 0x00], avi_start_video_clock as *const ()) {
                    log(&format!("AVI start clock replacement not installed: {}", error));
                },
                Err(error) => log(&format!("AVI start clock comparison FAILED or skipped: {}; replacement disabled", error)),
            }
            SetLastError(saved_error);
        } else {
            log("AVI start clock replacement disabled");
        }
        if replacement_enabled("SHINE_REPLACE_AVI_FILE") {
            let saved_error = GetLastError();
            let comparison = avi_oracle_path().and_then(|path| compare_avi_file_functions(engine, &path));
            match comparison {
                Ok(()) => {
                    if let Err(error) = install_call_hook(engine, 0x19cb0, [0xe8, 0xdb, 0xf2, 0xff, 0xff], avi_open_file as *const ()) {
                        log(&format!("AVI file open replacement not installed: {}", error));
                    }
                    if let Err(error) = install_call_hook(engine, 0x18f7a, [0xe8, 0x61, 0x00, 0x00, 0x00], avi_close_file as *const ()) {
                        log(&format!("AVI file close replacement not installed: {}", error));
                    }
                }
                Err(error) => log(&format!("AVI file comparison FAILED or skipped: {}; replacement disabled", error)),
            }
            SetLastError(saved_error);
        } else {
            log("AVI file replacement disabled");
        }
        // The match-tested parser replacement is on by default. Explicit "0"
        // (or any unrecognized value) keeps the original call site.
        let replace_parser = replacement_enabled("SHINE_REPLACE_RENDER_PARSER");
        if !replace_parser {
            log("renderer parser replacement disabled; original call remains active");
        }
        if replace_parser || std::env::var_os("SHINE_COMPARE_RENDER_PARSER").as_deref() == Some(std::ffi::OsStr::new("1")) {
            let saved_error = GetLastError();
            match compare_renderer_parser(engine) {
                Ok(()) if replace_parser => {
                    ORIGINAL_RENDER_PARSER.store((engine as usize + 0x263f0) as *mut c_void, Ordering::Release);
                    if let Err(error) = install_call_hook(engine, 0x263c3, [0xe8, 0x28, 0x00, 0x00, 0x00], replace_renderer_parser as *const ()) {
                        log(&format!("renderer parser replacement not installed: {}", error));
                    }
                }
                Err(error) => log(&format!("renderer parser comparison FAILED or skipped: {}; replacement disabled", error)),
                _ => {}
            }
            SetLastError(saved_error);
        }
        if replacement_enabled("SHINE_REPLACE_CONSOLE_LINK_CHECK") {
            let saved_error = GetLastError();
            match compare_object_fields(engine) {
                Ok(()) => {
                    if let Err(error) = install_call_hook(engine, 0x125bf0, [0xe8, 0x9b, 0xff, 0xff, 0xff], replace_object_fields_nonzero as *const ()) {
                        log(&format!("console variable link replacement not installed: {}", error));
                    }
                }
                Err(error) => log(&format!("console variable link comparison FAILED or skipped: {}; replacement disabled", error)),
            }
            SetLastError(saved_error);
        } else {
            log("console variable link replacement disabled");
        }
        if replacement_enabled("SHINE_REPLACE_STARTUP_OPTIONS") {
            let saved_error = GetLastError();
            match compare_startup_option_lookup(engine) {
                Ok(()) => {
                    OPTION_ENGINE_BASE.store(engine, Ordering::Release);
                    for (site, bytes) in [
                        (0x13e096, [0xe8, 0x85, 0x69, 0xfe, 0xff]),
                        (0x3b1a, [0xe8, 0x01, 0x0f, 0x12, 0x00]),
                        (0x3b36, [0xe8, 0xe5, 0x0e, 0x12, 0x00]),
                        (0x13c8e0, [0xe8, 0x3b, 0x81, 0xfe, 0xff]),
                        (0x13c93a, [0xe8, 0xe1, 0x80, 0xfe, 0xff]),
                        (0x48b1, [0xe8, 0x6a, 0x01, 0x12, 0x00]),
                        (0x12d554, [0xe8, 0xc7, 0x74, 0xff, 0xff]),
                        (0x12ca9c, [0xe8, 0x7f, 0x7f, 0xff, 0xff]),
                        (0x132194, [0xe8, 0x87, 0x28, 0xff, 0xff]),
                        (0x13469e, [0xe8, 0x7d, 0x03, 0xff, 0xff]),
                        (0x13470d, [0xe8, 0x0e, 0x03, 0xff, 0xff]),
                    ] {
                        if let Err(error) = install_call_hook(engine, site, bytes, startup_find_option as *const ()) {
                            log(&format!("startup option replacement at {site:#x} not installed: {error}"));
                        }
                    }
                }
                Err(error) => log(&format!("startup option comparison FAILED or skipped: {error}")),
            }
            SetLastError(saved_error);
        } else {
            log("startup option replacements disabled");
        }
        if replacement_enabled("SHINE_REPLACE_CONFIG_SECTION") {
            let saved_error = GetLastError();
            match compare_config_find_section(engine) {
                Ok(()) => {
                    CONFIG_SECTION_ENGINE.store(engine, Ordering::Release);
                    for (site, bytes) in [
                        (0x14ec99, [0xe8,0x82,0xff,0xff,0xff]),
                        (0x14ea26, [0xe8,0xf5,0x01,0x00,0x00]),
                        (0x14ed41, [0xe8,0xda,0xfe,0xff,0xff]),
                        (0x14ef36, [0xe8,0xe5,0xfc,0xff,0xff]),
                        (0x14ea96, [0xe8,0x85,0x01,0x00,0x00]),
                        (0x14eb11, [0xe8,0x0a,0x01,0x00,0x00]),
                    ] {
                        if let Err(error) = install_call_hook(engine, site, bytes, config_find_section as *const ()) {
                            log(&format!("config section lookup replacement at {site:#x} not installed: {error}"));
                        }
                    }
                }
                Err(error) => log(&format!("config section lookup comparison FAILED or skipped: {error}")),
            }
            SetLastError(saved_error);
        } else {
            log("config section lookup replacements disabled");
        }
        if replacement_enabled("SHINE_REPLACE_CONFIG_ENUM") {
            let saved_error = GetLastError();
            match compare_config_enumerate_keys(engine) {
                Ok(()) => {
                    CONFIG_ENUM_ENGINE.store(engine, Ordering::Release);
                    for (site, bytes) in [
                        (0x1265ce, [0xe8,0xbd,0x84,0x02,0x00]),
                        (0x127a64, [0xe8,0x27,0x70,0x02,0x00]),
                        (0x13cc22, [0xe8,0x69,0x1e,0x01,0x00]),
                        (0x147892, [0xe8,0xf9,0x71,0x00,0x00]),
                    ] {
                        if let Err(error) = install_call_hook(engine, site, bytes, config_enumerate_keys as *const ()) {
                            log(&format!("config enumeration replacement at {site:#x} not installed: {error}"));
                        }
                    }
                }
                Err(error) => log(&format!("config enumeration comparison FAILED or skipped: {error}")),
            }
            SetLastError(saved_error);
        } else {
            log("config enumeration replacements disabled");
        }
        if replacement_enabled("SHINE_REPLACE_CONFIG_KEY") {
            let saved_error = GetLastError();
            match compare_config_find_key(engine) {
                Ok(()) => {
                    CONFIG_KEY_ENGINE.store(engine, Ordering::Release);
                    if let Err(error) = install_call_hook(engine, 0x14f0c4,
                        [0xe8,0xc7,0xfb,0xff,0xff], config_find_key as *const ()) {
                        log(&format!("config key lookup replacement not installed: {error}"));
                    }
                }
                Err(error) => log(&format!("config key lookup comparison FAILED or skipped: {error}")),
            }
            SetLastError(saved_error);
        } else {
            log("config key lookup replacement disabled");
        }
        if replacement_enabled("SHINE_REPLACE_CONFIG_SECTION_ENUM") {
            let saved_error = GetLastError();
            match compare_config_enumerate_sections(engine) {
                Ok(()) => {
                    CONFIG_SECTION_ENUM_ENGINE.store(engine, Ordering::Release);
                    if let Err(error) = install_call_hook(engine, 0x14e9cc,
                        [0xe8,0x4f,0x00,0x00,0x00], config_enumerate_sections as *const ()) {
                        log(&format!("config section enumeration replacement not installed: {error}"));
                    }
                }
                Err(error) => log(&format!("config section enumeration comparison FAILED or skipped: {error}")),
            }
            SetLastError(saved_error);
        } else {
            log("config section enumeration replacement disabled");
        }
        if replacement_enabled("SHINE_REPLACE_CVAR_FIND") {
            let saved_error = GetLastError();
            match compare_cvar_find(engine) {
                Ok(()) => {
                    CVAR_FIND_ENGINE.store(engine, Ordering::Release);
                    for (site, bytes) in [
                        (0x125c00, [0xe8,0xbb,0xf5,0xff,0xff]),
                        (0x125335, [0xe8,0x86,0xfe,0xff,0xff]),
                    ] {
                        if let Err(error) = install_call_hook(engine, site, bytes, cvar_find as *const ()) {
                            log(&format!("cvar find replacement at {site:#x} not installed: {error}"));
                        }
                    }
                }
                Err(error) => log(&format!("cvar find comparison FAILED or skipped: {error}")),
            }
            SetLastError(saved_error);
        } else {
            log("cvar find replacements disabled");
        }
        if replacement_enabled("SHINE_REPLACE_COMMAND_LOOKUP") {
            let saved_error = GetLastError();
            match compare_command_name_exists(engine) {
                Ok(()) => {
                    COMMAND_LOOKUP_ENGINE.store(engine, Ordering::Release);
                    if let Err(error) = install_call_hook(engine, 0x125c34,
                        [0xe8,0xa7,0xe8,0xff,0xff], command_name_exists as *const ()) {
                        log(&format!("command lookup replacement not installed: {error}"));
                    }
                }
                Err(error) => log(&format!("command lookup comparison FAILED or skipped: {error}")),
            }
            SetLastError(saved_error);
        } else {
            log("command lookup replacement disabled");
        }
        if replacement_enabled("SHINE_REPLACE_CVAR_STRING") {
            let saved_error = GetLastError();
            match compare_cvar_get_string(engine) {
                Ok(()) => {
                    CVAR_STRING_ENGINE.store(engine, Ordering::Release);
                    if let Err(error) = install_call_hook(engine, 0x124438,
                        [0xe8,0xf3,0x0e,0x00,0x00], cvar_get_string as *const ()) {
                        log(&format!("cvar string replacement not installed: {error}"));
                    }
                }
                Err(error) => log(&format!("cvar string comparison FAILED or skipped: {error}")),
            }
            SetLastError(saved_error);
        } else {
            log("cvar string replacement disabled");
        }
        if replacement_enabled("SHINE_REPLACE_CONFIG_FLOAT") {
            let saved_error = GetLastError();
            match compare_config_get_float(engine) {
                Ok(()) => {
                    CONFIG_FLOAT_ENGINE.store(engine, Ordering::Release);
                    if let Err(error) = install_call_hook(engine, 0x1450ba,
                        [0xe8,0x21,0xa0,0x00,0x00], config_get_float as *const ()) {
                        log(&format!("config float replacement not installed: {error}"));
                    }
                }
                Err(error) => log(&format!("config float comparison FAILED or skipped: {error}")),
            }
            SetLastError(saved_error);
        } else {
            log("config float replacement disabled");
        }
        if replacement_enabled("SHINE_REPLACE_CONFIG_INTEGER") {
            let saved_error = GetLastError();
            match compare_config_get_integer(engine) {
                Ok(()) => {
                    CONFIG_INTEGER_ENGINE.store(engine, Ordering::Release);
                    for (site, bytes) in [
                        (0x144fde, [0xe8,0x3d,0xa1,0x00,0x00]),
                        (0x144ff8, [0xe8,0x23,0xa1,0x00,0x00]),
                        (0x145019, [0xe8,0x02,0xa1,0x00,0x00]),
                        (0x1450d7, [0xe8,0x44,0xa0,0x00,0x00]),
                        (0x145122, [0xe8,0xf9,0x9f,0x00,0x00]),
                    ] {
                        if let Err(error) = install_call_hook(engine, site, bytes, config_get_integer as *const ()) {
                            log(&format!("config integer replacement at {site:#x} not installed: {error}"));
                        }
                    }
                }
                Err(error) => log(&format!("config integer comparison FAILED or skipped: {error}")),
            }
            SetLastError(saved_error);
        } else {
            log("config integer replacements disabled");
        }
        if replacement_enabled("SHINE_REPLACE_STARTUP_CONFIG_STRING") {
            let saved_error = GetLastError();
            match compare_config_get_string(engine) {
                Ok(()) => {
                    CONFIG_LOOKUP_ENGINE.store(engine, Ordering::Release);
                    for (site, bytes) in [
                        (0x13dfd8, [0xe8,0xd3,0x10,0x01,0x00]),
                        (0x14798d, [0xe8,0x1e,0x77,0x00,0x00]),
                        (0x127a55, [0xe8,0x56,0x76,0x02,0x00]),
                        (0x147a67, [0xe8,0x44,0x76,0x00,0x00]),
                    ] {
                        if let Err(error) = install_call_hook(engine, site, bytes, config_get_string as *const ()) {
                            log(&format!("config string getter replacement at {site:#x} not installed: {error}"));
                        }
                    }
                }
                Err(error) => log(&format!("config string getter comparison FAILED or skipped: {error}")),
            }
            SetLastError(saved_error);
        } else {
            log("startup config string replacements disabled");
        }
        if replacement_enabled("SHINE_REPLACE_POINTER_ARRAY_CONSTRUCT") {
            let saved_error = GetLastError();
            match compare_pointer_array_construct(engine) {
                Ok(()) => {
                    POINTER_ARRAY_ENGINE.store(engine, Ordering::Release);
                    for (site, bytes) in [
                        (0x14de75, [0xe8,0x26,0x29,0x00,0x00]),
                        (0x14e30a, [0xe8,0x91,0x24,0x00,0x00]),
                        (0x14e602, [0xe8,0x99,0x21,0x00,0x00]),
                        (0x14ed8b, [0xe8,0x10,0x1a,0x00,0x00]),
                        (0x14f00f, [0xe8,0x8c,0x17,0x00,0x00]),
                    ] {
                        if let Err(error) = install_call_hook(engine, site, bytes, pointer_array_construct as *const ()) {
                            log(&format!("pointer array constructor replacement at {site:#x} not installed: {error}"));
                        }
                    }
                }
                Err(error) => log(&format!("pointer array constructor comparison FAILED or skipped: {error}")),
            }
            SetLastError(saved_error);
        } else {
            log("pointer array constructor replacements disabled");
        }
        if replacement_enabled("SHINE_REPLACE_SIZE_BUFFER_INIT") {
            let saved_error = GetLastError();
            match compare_size_buffer_initialize(engine) {
                Ok(()) => {
                    SIZE_BUFFER_ENGINE.store(engine, Ordering::Release);
                    for (site, bytes) in [
                        (0x3bb8, [0xe8,0x83,0x10,0x12,0x00]),
                        (0x1a08f, [0xe8,0xac,0xab,0x10,0x00]),
                        (0x12427f, [0xe8,0xbc,0x09,0x00,0x00]),
                        (0x4a0fa, [0xe8,0x41,0xab,0x0d,0x00]),
                    ] {
                        if let Err(error) = install_call_hook(engine, site, bytes, size_buffer_initialize as *const ()) {
                            log(&format!("size buffer initializer replacement at {site:#x} not installed: {error}"));
                        }
                    }
                }
                Err(error) => log(&format!("size buffer initializer comparison FAILED or skipped: {error}")),
            }
            SetLastError(saved_error);
        } else {
            log("size buffer initializer replacements disabled");
        }
        if replacement_enabled("SHINE_REPLACE_STARTUP_CLEARS") {
            let saved_error = GetLastError();
            match compare_startup_clear_helpers(engine) {
                Ok(()) => {
                    for (site, bytes, target) in [
                        (0x4a10e, [0xe8, 0x7d, 0xab, 0x0d, 0x00], size_buffer_clear as *const ()),
                        (0x4a161, [0xe8, 0x2a, 0xab, 0x0d, 0x00], size_buffer_clear as *const ()),
                        (0x13c416, [0xe8, 0x95, 0x08, 0xf2, 0xff], clear_object_fields_4_and_8 as *const ()),
                        (0x13f165, [0xe8, 0x46, 0xdb, 0xf1, 0xff], clear_object_fields_4_and_8 as *const ()),
                    ] {
                        if let Err(error) = install_call_hook(engine, site, bytes, target) {
                            log(&format!("startup clear replacement at {site:#x} not installed: {error}"));
                        }
                    }
                }
                Err(error) => log(&format!("startup clear comparison FAILED or skipped: {}; replacements disabled", error)),
            }
            SetLastError(saved_error);
        } else {
            log("startup clear replacements disabled");
        }
        if replacement_enabled("SHINE_REPLACE_INPUT_TOKENS") {
            let saved_error = GetLastError();
            match compare_input_tokens(engine) {
                Ok(()) => for (site, bytes, target) in [
                    (0x1475a0, [0xe8,0x7b,0x02,0x00,0x00], input_skip_to_token as *const ()),
                    (0x1475f2, [0xe8,0x29,0x02,0x00,0x00], input_skip_to_token as *const ()),
                    (0x14775b, [0xe8,0xc0,0x00,0x00,0x00], input_skip_to_token as *const ()),
                    (0x1475ba, [0xe8,0x31,0x02,0x00,0x00], input_measure_token as *const ()),
                    (0x14760a, [0xe8,0xe1,0x01,0x00,0x00], input_measure_token as *const ()),
                    (0x147773, [0xe8,0x78,0x00,0x00,0x00], input_measure_token as *const ()),
                ] {
                    if let Err(error) = install_call_hook(engine, site, bytes, target) {
                        log(&format!("input token replacement at {site:#x} not installed: {error}"));
                    }
                },
                Err(error) => log(&format!("input token comparison FAILED or skipped: {}; replacements disabled", error)),
            }
            SetLastError(saved_error);
        } else {
            log("input token replacements disabled");
        }
        if replacement_enabled("SHINE_REPLACE_SCRIPT_SKIP") {
            let saved_error = GetLastError();
            match compare_script_skip_chars(engine) {
                Ok(()) => for (site, bytes) in [
                    (0x14f2a2, [0xe8,0x89,0x01,0x00,0x00]),
                    (0x14f3b6, [0xe8,0x75,0x00,0x00,0x00]),
                    (0x14f3d3, [0xe8,0x58,0x00,0x00,0x00]),
                    (0x14f23b, [0xe8,0xf0,0x01,0x00,0x00]),
                    (0x14f256, [0xe8,0xd5,0x01,0x00,0x00]),
                    (0x14f272, [0xe8,0xb9,0x01,0x00,0x00]),
                    (0x14f4f2, [0xe8,0x39,0xff,0xff,0xff]),
                    (0x4e7ed, [0xe8,0x3e,0x0c,0x10,0x00]),
                    (0x4e881, [0xe8,0xaa,0x0b,0x10,0x00]),
                ] {
                    if let Err(error) = install_call_hook(engine, site, bytes, script_skip_chars as *const ()) {
                        log(&format!("script skip replacement at {site:#x} not installed: {error}"));
                    }
                },
                Err(error) => log(&format!("script skip comparison FAILED or skipped: {}; replacement disabled", error)),
            }
            SetLastError(saved_error);
        } else {
            log("script skip replacement disabled");
        }
        if replacement_enabled("SHINE_REPLACE_VECTOR_RECORD") {
            let saved_error = GetLastError();
            match compare_vector_record(engine) {
                Ok(()) => for (site, bytes) in [
                    (0x1c063, [0xe8,0xe8,0xfc,0xff,0xff]),
                    (0x1c06e, [0xe8,0xdd,0xfc,0xff,0xff]),
                ] {
                    if let Err(error) = install_call_hook(engine, site, bytes, initialize_vector_record as *const ()) {
                        log(&format!("vector record replacement at {site:#x} not installed: {error}"));
                    }
                },
                Err(error) => log(&format!("vector record comparison FAILED or skipped: {}; replacement disabled", error)),
            }
            SetLastError(saved_error);
        } else {
            log("vector record replacement disabled");
        }
        if replacement_enabled("SHINE_REPLACE_RECORD_5C") {
            let saved_error = GetLastError();
            match compare_record_5c(engine) {
                Ok(()) => for (site, bytes) in [
                    (0xfadab, [0xe8,0x40,0xd5,0xff,0xff]),
                    (0xfad49, [0xe8,0xa2,0xd5,0xff,0xff]),
                    (0xfb3fd, [0xe8,0xee,0xce,0xff,0xff]),
                    (0xfae62, [0xe8,0x89,0xd4,0xff,0xff]),
                ] {
                    if let Err(error) = install_call_hook(engine, site, bytes, initialize_record_5c_hook as *const ()) {
                        log(&format!("record 5c replacement at {site:#x} not installed: {error}"));
                    }
                },
                Err(error) => log(&format!("record 5c comparison FAILED or skipped: {}; replacement disabled", error)),
            }
            SetLastError(saved_error);
        } else {
            log("record 5c replacement disabled");
        }
        if std::env::var_os("SHINE_TRACE_INIT").as_deref() == Some(std::ffi::OsStr::new("1")) {
            ORIGINAL_STARTUP.store((engine as usize + 0x13df70) as *mut c_void, Ordering::Release);
            if let Err(error) = install_call_hook(engine, 0x14996e, [0xe8, 0xfd, 0x45, 0xff, 0xff], trace_startup as *const ()) {
                log(&format!("startup hook not installed: {}; continuing unmodified", error));
            }
            if let Err(error) = install_app_init_hook(engine) {
                log(&format!("application initializer hook not installed: {}; continuing unmodified", error));
            }
        } else {
            log("startup hook disabled; set SHINE_TRACE_INIT=1 to enable");
        }
        if rust_renderer {
            if let Err(error) = verify_engine(engine) {
                log(&format!("fatal: Rust renderer requires the selected engine: {error}"));
                std::process::exit(1);
            }
            if let Err(error) = install_rust_renderer_fullscreen_size_fix(engine) {
                log(&format!("fatal: Rust renderer fullscreen size fix not installed: {error}"));
                std::process::exit(1);
            }
            ENGINE_BASE.store(engine, Ordering::Release);
            for (site, bytes) in [
                (0x13be04, [0xe8, 0x07, 0xfc, 0xff, 0xff]),
                (0x13bec6, [0xe8, 0x45, 0xfb, 0xff, 0xff]),
            ] {
                if let Err(error) = install_call_hook(engine, site, bytes, rust_render_load as *const ()) {
                    log(&format!("fatal: Rust renderer hook at RVA={site:#x} not installed: {error}"));
                    std::process::exit(1);
                }
            }
            log("Rust renderer scaffold installed at both known loader call sites; rendering is not implemented");
        } else if std::env::var_os("SHINE_TRACE_RENDER").as_deref() == Some(std::ffi::OsStr::new("1")) {
            ORIGINAL_RENDER_LOAD.store((engine as usize + 0x13ba10) as *mut c_void, Ordering::Release);
            for (site, bytes) in [
                (0x13be04, [0xe8, 0x07, 0xfc, 0xff, 0xff]),
                (0x13bec6, [0xe8, 0x45, 0xfb, 0xff, 0xff]),
            ] {
                if let Err(error) = install_call_hook(engine, site, bytes, trace_render_load as *const ()) {
                    log(&format!("renderer hook at RVA={:#x} not installed: {}; that call remains unmodified", site, error));
                }
            }
        } else {
            log("renderer tracing disabled; set SHINE_TRACE_RENDER=1 to enable");
        }
        if replacement_enabled("SHINE_SKIP_CD_CHECK") {
            if let Err(error) = install_call_hook(engine, 0x13ce6f, [0xe8, 0xfc, 0x04, 0x00, 0x00], skip_cd_check as *const ()) {
                log(&format!("CD check replacement not installed: {}; original check remains active", error));
            }
        } else {
            log("CD check replacement disabled; original check remains active");
        }
        deterministic::install_from_env(engine);
        savegame_fix::install(engine);
        video_fix::install(engine);
        if std::env::var_os("SHINE_TEST_RUST_RENDERER_TRAP").as_deref() == Some(std::ffi::OsStr::new("1"))
            && rust_renderer && std::env::var_os("SHINE_RUST_RENDERER_TRAP").as_deref() == Some(std::ffi::OsStr::new("1")) {
            let mut interface = shine_launcher::rendogl_abi::factory::FactoryInterface32::default();
            interface.find_cvar = synthetic_find_video_cvar as *const () as u32;
            interface.register_cvar = synthetic_register_cvar as *const () as u32;
            let asset_directory = std::env::var("SHINE_TEST_RUST_RENDERER_ASSET_DIRECTORY").ok()
                .and_then(|path| std::ffi::CString::new(path).ok());
            if let Some(ref path) = asset_directory {
                interface.unknown_10[1] = path.as_ptr() as u32;
            }
            log("renderer trap synthetic test: invoking loader with isolated interface");
            let callback = if unsafe_renderer_return_enabled() && std::env::var_os("SHINE_TEST_RUST_RENDERER_RETURN").is_some() {
                synthetic_renderer_callback as *const () as *mut c_void
            } else { ptr::null_mut() };
            let result = rust_render_load(ptr::null_mut(), 0, 0, ptr::null_mut(), (&mut interface as *mut shine_launcher::rendogl_abi::factory::FactoryInterface32).cast(), 0, callback);
            if unsafe_renderer_return_enabled() && std::env::var_os("SHINE_TEST_RUST_RENDERER_RETURN").is_some() {
                if result != ptr::addr_of_mut!(RUST_RENDERER_OBJECT).cast()
                    || interface.texture_registry_address != ptr::addr_of_mut!(RUST_TEXTURE_REGISTRY.items) as u32
                    || !SYNTHETIC_RENDERER_CALLBACK_CALLED
                    || ptr::read_unaligned((engine as usize + 0x460abc) as *const u32) != interface.texture_registry_address {
                    log("renderer trap synthetic test: unsafe return mismatch");
                    std::process::exit(2);
                }
                log("renderer trap synthetic test: unsafe object and registry output returned");
                let header = interface.effector_items_address as *const shine_launcher::rendogl_abi::registry::EffectorArrayHeader32;
                if header.is_null()
                    || interface.effector_registry_count_address != interface.effector_items_address + 4
                    || (*header).items_address != ptr::addr_of_mut!(RUST_EFFECTOR_TABLE).cast::<u32>() as u32
                    || (*header).count_candidate != 0
                    || (*header).capacity != shine_launcher::rendogl_abi::registry::EFFECTOR_SLOTS as i32
                    || (*(ptr::addr_of!(RUST_EFFECTOR_TABLE))).iter().any(|&entry| entry != 0) {
                    log("renderer trap synthetic test: effector registry header mismatch");
                    std::process::exit(2);
                }
                log("renderer trap synthetic test: empty effector registry header and table verified");
                if std::env::var_os("SHINE_TEST_RUST_RENDERER_INITIALIZED_GETTER").is_some() {
                    let table = ptr::read(result.cast::<*const usize>());
                    let get: unsafe extern "thiscall" fn(*mut c_void) -> u32 =
                        std::mem::transmute(ptr::read(table.add(0x54 / 4)));
                    let factory_value: unsafe extern "thiscall" fn(*mut c_void) -> u32 =
                        std::mem::transmute(ptr::read(table.add(0x38 / 4)));
                    let flag = result.cast::<u8>().add(0x4398).cast::<u32>();
                    if get(result) != 0 {
                        log("renderer trap synthetic test: initial initialized flag was nonzero");
                        std::process::exit(2);
                    }
                    if factory_value(result) != 4 {
                        log("renderer trap synthetic test: factory value getter mismatch");
                        std::process::exit(2);
                    }
                    ptr::write_unaligned(flag, 0x12345678);
                    if get(result) != 0x12345678 {
                        log("renderer trap synthetic test: initialized getter mismatch");
                        std::process::exit(2);
                    }
                    ptr::write_unaligned(flag, 0);
                    log("renderer trap synthetic test: initialized getter reads object field");
                    log("renderer trap synthetic test: factory value getter returns 4");
                }
                if std::env::var_os("SHINE_TEST_RUST_RENDERER_TEXTURE_TRAP").is_some() {
                    let table = ptr::read(result.cast::<*const usize>());
                    let load: unsafe extern "thiscall" fn(*mut c_void, *const u8, u32) -> u32 =
                        std::mem::transmute(ptr::read(table.add(0xac / 4)));
                    load(result, b"T00/white\0".as_ptr(), 0x1234);
                    log("renderer trap synthetic test: missing texture context unexpectedly succeeded");
                    std::process::exit(2);
                }
                if std::env::var_os("SHINE_TEST_RUST_RENDERER_EFFECTOR_TRAP").is_some() {
                    let table = ptr::read(result.cast::<*const usize>());
                    let find: unsafe extern "thiscall" fn(*mut c_void, *const u8, i32, i32, u32) -> ! =
                        std::mem::transmute(ptr::read(table.add(0xf4 / 4)));
                    if std::env::var_os("SHINE_TEST_RUST_RENDERER_EFFECTOR_TRAP").as_deref()
                        == Some(std::ffi::OsStr::new("cursor")) {
                        find(result, b"Cursor\0".as_ptr(), -1, 6, 0);
                    }
                    find(result, b"Interface\0".as_ptr(), -1, 6, 0x1234);
                }
                if let Ok(value) = std::env::var("SHINE_TEST_RUST_RENDERER_MISSING_SLOT") {
                    let slot = value.parse::<usize>().ok().filter(|&v| v < 0x118 / 4 && ![11, 14, 15, 16, 21, 43, 61].contains(&v));
                    if let Some(slot) = slot {
                        let table = ptr::read(result.cast::<*const usize>());
                        let function: unsafe extern "thiscall" fn(*mut c_void) -> ! =
                            std::mem::transmute(ptr::read(table.add(slot)));
                        function(result);
                    }
                    log("renderer trap synthetic test: invalid missing slot");
                    std::process::exit(2);
                }
                std::process::exit(0);
            }
            log("renderer trap synthetic test unexpectedly returned");
            std::process::exit(2);
        }
        if std::env::var_os("SHINE_TEST_HOOKS_ONLY").as_deref() == Some(std::ffi::OsStr::new("1")) {
            log("hook installation test complete; ShineRun not called");
            std::process::exit(0);
        }
        let address = GetProcAddress(engine, b"ShineRun\0".as_ptr().cast());
        if address.is_null() {
            let error = GetLastError();
            log(&format!("GetProcAddress ShineRun failed: Win32 error {}", error));
            std::process::exit(1);
        }
        if std::env::var_os("SHINE_DEBUG_GAME_READY").as_deref() == Some(std::ffi::OsStr::new("1")) {
            if let Err(error) = verify_engine(engine) {
                log(&format!("game debugger breakpoint refused: {}", error));
                std::process::exit(1);
            }
            log("game debugger-ready breakpoint");
            DebugBreak();
        }
        log(&format!("calling ShineRun at {:p}, RVA={:#x}; callbacks since startup: instance={} command={} show={}",
            address, (address as usize).wrapping_sub(engine as usize),
            INSTANCE_CALLS.load(Ordering::Relaxed), COMMAND_CALLS.load(Ordering::Relaxed), SHOW_CALLS.load(Ordering::Relaxed)));
        // The original calls ShineRun with no arguments, ignores its result,
        // then returns 1 from WinMain. The function uses the cdecl ABI.
        let run: unsafe extern "C" fn() = std::mem::transmute(address);
        run();
        log(&format!("ShineRun returned; callbacks: instance={} command={} show={}",
            INSTANCE_CALLS.load(Ordering::Relaxed), COMMAND_CALLS.load(Ordering::Relaxed), SHOW_CALLS.load(Ordering::Relaxed)));
        // Do not unload the engine; the original leaves it loaded until process exit.
        std::process::exit(1);
    }
}
