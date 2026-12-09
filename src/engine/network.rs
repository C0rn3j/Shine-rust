//! Portable networking policy for the eventual engine rewrite.
//!
//! The launcher applies the default to the loaded baseline DLL in memory.

/// Default replacement for the legacy master hostname.
///
/// TODO: Make this configurable once network configuration and its lifetime
/// are implemented; do not make a hardcoded hostname the permanent interface.
pub const DEFAULT_MASTER_HOST: &str = "htt.rys.rs";

/// Exact baseline string, including its terminator; also the replacement space.
pub const LEGACY_MASTER_HOST: &[u8; 16] = b"hiredteam.cm.ru\0";

/// Return a zero-padded replacement only when it fits the original string.
pub fn master_host_patch(host: &str) -> Option<[u8; 16]> {
    let bytes = host.as_bytes();
    if bytes.is_empty() || bytes.len() >= LEGACY_MASTER_HOST.len() || bytes.contains(&0) {
        return None;
    }
    let mut patch = [0; 16];
    patch[..bytes.len()].copy_from_slice(bytes);
    Some(patch)
}

/// First port scanned for a client or server per-peer UDP socket.
///
/// Portable equivalent of `NetworkGetClientPortBase` (RVA 0x41e0). This is
/// independent of the configured listener port.
pub fn client_port_base() -> u16 {
    29200
}

/// The legacy Winsock driver attempts exactly 256 consecutive ports.
pub fn client_port_candidates() -> impl Iterator<Item = u16> {
    client_port_base()..=client_port_base() + 255
}

/// Original port scanner, parameterized over the driver's bind callback.
/// A socket handle of zero is valid; only -1 causes the next attempt.
pub fn open_client_port_range(mut open: impl FnMut(u16) -> i32) -> i32 {
    for port in client_port_candidates() {
        let socket = open(port);
        if socket != -1 {
            return socket;
        }
    }
    -1
}

/// Operations performed by the original Winsock UDP bind routine. The raw
/// `network_port` is the u16 returned by Winsock htons, not host-order port.
/// The legacy routine leaves sockaddr padding uninitialized; it is deliberately
/// not represented here and callers must not depend on its contents.
pub trait UdpSocketOpenOps {
    fn socket(&mut self, family: i32, kind: i32, protocol: i32) -> i32;
    fn ioctl_nonblocking(&mut self, socket: i32, command: u32, enabled: &mut u32) -> i32;
    fn htons(&mut self, port: u16) -> u16;
    fn bind(&mut self, socket: i32, family: u16, network_port: u16, address: u32, length: i32) -> i32;
    fn close(&mut self, socket: i32);
}

/// `WinsockOpenBoundUdpSocket` (RVA 0x12d990), with OS calls supplied by the
/// caller. Only -1 indicates an ioctl failure; any nonzero bind result fails.
/// Both post-allocation failures close the socket exactly once.
pub fn open_bound_udp_socket(ops: &mut impl UdpSocketOpenOps, port: i32) -> i32 {
    let socket = ops.socket(2, 2, 17);
    if socket == -1 {
        return -1;
    }
    let mut enabled = 1u32;
    if ops.ioctl_nonblocking(socket, 0x8004_667e, &mut enabled) == -1 {
        ops.close(socket);
        return -1;
    }
    let network_port = ops.htons(port as u16);
    if ops.bind(socket, 2, network_port, 0, 16) != 0 {
        ops.close(socket);
        return -1;
    }
    socket
}

/// Original receive wrapper (RVA 0x12dad0). The callback represents
/// `recvfrom` with flags 0 and a caller-provided 16-byte address buffer. Its
/// address-length argument starts at 16; changes remain local to the wrapper.
/// The error callback is invoked only when recvfrom returns -1.
pub fn receive_datagram(
    recvfrom: impl FnOnce(i32, &mut i32) -> i32,
    last_error: impl FnOnce() -> i32,
) -> i32 {
    let mut address_len = 16;
    let result = recvfrom(0, &mut address_len);
    if result == -1 {
        let error = last_error();
        if error == 10035 || error == 10061 {
            return 0;
        }
    }
    result
}

/// Original send wrapper (RVA 0x12dc00). The callback represents `sendto`
/// with flags 0 and a 16-byte destination. Unlike receive, connection
/// refused is not mapped to zero.
pub fn send_datagram(
    sendto: impl FnOnce(i32, i32) -> i32,
    last_error: impl FnOnce() -> i32,
) -> i32 {
    let result = sendto(0, 16);
    if result == -1 && last_error() == 10035 {
        return 0;
    }
    result
}

/// Relevant fields of the legacy channel, separated from its 32-bit DLL ABI.
/// All comparisons and nonzero tests intentionally preserve the DLL's integer
/// behavior even for unusual values rather than normalizing to booleans.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReliableChannelState {
    pub incoming_acknowledged_sequence: u32,
    pub incoming_reliable_ack_bit: u32,
    pub outgoing_reliable_sequence_bit: u32,
    pub last_reliable_send_sequence: u32,
    pub queued_reliable_used: i32,
    pub outgoing_used: i32,
    pub unacknowledged_reliable_size: u32,
}

/// `NetworkSocketHasNoPendingReliableBytes` (RVA 0x3e50).
pub fn socket_has_no_pending_reliable_bytes(state: &ReliableChannelState) -> bool {
    state.unacknowledged_reliable_size == 0
}

/// `NetworkHasPendingReliableData` (RVA 0x3e70). Sequence comparison is signed,
/// as in the original x86 `jle`; it is not a wraparound-aware comparison.
pub fn has_pending_reliable_data(state: &ReliableChannelState) -> bool {
    ((state.last_reliable_send_sequence as i32) < (state.incoming_acknowledged_sequence as i32)
        && state.incoming_reliable_ack_bit != state.outgoing_reliable_sequence_bit)
        || (state.unacknowledged_reliable_size == 0 && state.queued_reliable_used != 0)
}

/// `NetworkSocketHasQueuedOrPendingData` (RVA 0x3ec0).
pub fn socket_has_queued_or_pending_data(state: &ReliableChannelState) -> bool {
    state.queued_reliable_used != 0
        || state.outgoing_used != 0
        || state.unacknowledged_reliable_size != 0
}

/// Address fields compared by the legacy IPv4 transport. `family` is the
/// native address-family value; the port here is represented in host order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Ipv4Endpoint {
    pub family: u16,
    pub address: [u8; 4],
    pub port: u16,
}

/// Equivalent of `WinsockCompareIpv4Address` (RVA 0x12df30): -1 for a
/// family/address mismatch, 0 for an exact match, 1 for a different port.
/// The eight padding bytes in sockaddr_in are intentionally ignored.
pub fn compare_ipv4_addresses(left: Ipv4Endpoint, right: Ipv4Endpoint) -> i32 {
    if left.family != right.family || left.address != right.address {
        -1
    } else if left.port == right.port {
        0
    } else {
        1
    }
}

/// Encode the connection request emitted by the original datagram driver.
/// `connection_port` is the local socket port stored as a little-endian word
/// in the message, not necessarily the public NAT-mapped port.
pub fn encode_connect_request(connection_port: u16) -> [u8; 14] {
    let mut packet = *b"\xff\xff\xff\xff\x01SHINE\0\x03\0\0";
    packet[12..14].copy_from_slice(&connection_port.to_le_bytes());
    packet
}

/// Encode the server's original seven-byte acceptance message.
pub fn encode_connect_accept(connection_port: u16) -> [u8; 7] {
    let mut packet = [0xff, 0xff, 0xff, 0xff, 0x81, 0, 0];
    packet[5..7].copy_from_slice(&connection_port.to_le_bytes());
    packet
}

/// Decode a complete, well-formed legacy request. This deliberately rejects
/// malformed input rather than reproducing the DLL's unchecked read behavior.
/// It is a packet helper, not a replacement for the listener dispatcher.
pub fn decode_connect_request(packet: &[u8]) -> Option<u16> {
    if packet.len() < 14 || &packet[..12] != b"\xff\xff\xff\xff\x01SHINE\0\x03" {
        return None;
    }
    Some(u16::from_le_bytes([packet[12], packet[13]]))
}

/// Decode a complete, well-formed legacy acceptance. This strict helper
/// checks the sentinel and length; the original DLL's malformed-input
/// behavior has not been established equivalent.
pub fn decode_connect_accept(packet: &[u8]) -> Option<u16> {
    if packet.len() < 7 || packet[..5] != [0xff, 0xff, 0xff, 0xff, 0x81] {
        return None;
    }
    Some(u16::from_le_bytes([packet[5], packet[6]]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewritten_master_default() {
        assert_eq!(DEFAULT_MASTER_HOST, "htt.rys.rs");
        assert_eq!(&master_host_patch(DEFAULT_MASTER_HOST).unwrap(), b"htt.rys.rs\0\0\0\0\0\0");
        assert!(master_host_patch("").is_none());
        assert!(master_host_patch("1234567890123456").is_none());
        assert!(master_host_patch("bad\0host").is_none());
        assert!(master_host_patch("123456789012345").is_some());
    }

    #[test]
    fn captured_handshake_packets() {
        // Captured client local port 29201; server per-peer port 29202.
        let request = b"\xff\xff\xff\xff\x01SHINE\0\x03\x11\x72";
        let accept = b"\xff\xff\xff\xff\x81\x12\x72";
        assert_eq!(&encode_connect_request(29201), request);
        assert_eq!(&encode_connect_accept(29202), accept);
        assert_eq!(decode_connect_request(request), Some(29201));
        assert_eq!(decode_connect_accept(accept), Some(29202));
        for n in 0..request.len() {
            assert_eq!(decode_connect_request(&request[..n]), None);
        }
        for n in 0..accept.len() {
            assert_eq!(decode_connect_accept(&accept[..n]), None);
        }
        let mut bad = *accept;
        bad[0] = 0;
        assert_eq!(decode_connect_accept(&bad), None);
        let mut bad = *request;
        bad[11] = 4;
        assert_eq!(decode_connect_request(&bad), None);
    }

    #[test]
    fn handshake_ports_and_address_comparison() {
        let ports: Vec<_> = client_port_candidates().collect();
        assert_eq!(ports.len(), 256);
        assert_eq!((ports[0], ports[255]), (29200, 29455));
        let endpoint = Ipv4Endpoint { family: 2, address: [192, 0, 2, 1], port: 29199 };
        assert_eq!(compare_ipv4_addresses(endpoint, endpoint), 0);
        assert_eq!(compare_ipv4_addresses(endpoint, Ipv4Endpoint { port: 29202, ..endpoint }), 1);
        assert_eq!(compare_ipv4_addresses(endpoint, Ipv4Endpoint { family: 10, ..endpoint }), -1);
        assert_eq!(compare_ipv4_addresses(endpoint, Ipv4Endpoint { address: [1, 2, 3, 4], ..endpoint }), -1);
        for port in [0, 1, 29201, u16::MAX] {
            assert_eq!(decode_connect_request(&encode_connect_request(port)), Some(port));
            assert_eq!(decode_connect_accept(&encode_connect_accept(port)), Some(port));
        }
    }

    #[test]
    fn port_scan_stops_at_first_success_including_zero() {
        let mut visited = Vec::new();
        assert_eq!(open_client_port_range(|port| {
            visited.push(port);
            if port == 29202 { 0 } else { -1 }
        }), 0);
        assert_eq!(visited, [29200, 29201, 29202]);
        let mut count = 0;
        assert_eq!(open_client_port_range(|_| { count += 1; -1 }), -1);
        assert_eq!(count, 256);
        assert_eq!(open_client_port_range(|port| if port == 29455 { 42 } else { -1 }), 42);
    }

    #[test]
    fn reliable_channel_original_conditions() {
        let mut state = ReliableChannelState::default();
        assert!(socket_has_no_pending_reliable_bytes(&state));
        assert!(!has_pending_reliable_data(&state));
        assert!(!socket_has_queued_or_pending_data(&state));
        state.queued_reliable_used = -1;
        assert!(has_pending_reliable_data(&state));
        assert!(socket_has_queued_or_pending_data(&state));
        state.unacknowledged_reliable_size = 1;
        assert!(!has_pending_reliable_data(&state));
        assert!(!socket_has_no_pending_reliable_bytes(&state));
        state.incoming_acknowledged_sequence = 1;
        state.incoming_reliable_ack_bit = 1;
        assert!(has_pending_reliable_data(&state));
        state.last_reliable_send_sequence = 0x7fff_ffff;
        state.incoming_acknowledged_sequence = 0x8000_0000;
        assert!(!has_pending_reliable_data(&state));
        state.last_reliable_send_sequence = 0x8000_0000;
        state.incoming_acknowledged_sequence = 0x7fff_ffff;
        assert!(has_pending_reliable_data(&state));
    }

    #[test]
    fn winsock_datagram_error_and_callback_semantics() {
        use std::cell::Cell;
        for result in [-2, -1, 0, 1, 123] {
            for error in [0, 10035, 10061, 10054] {
                let errors = Cell::new(0);
                let receive = receive_datagram(|flags, length| {
                    assert_eq!((flags, *length), (0, 16));
                    *length = 4;
                    result
                }, || { errors.set(errors.get() + 1); error });
                assert_eq!(errors.get(), (result == -1) as i32);
                assert_eq!(receive, if result == -1 && (error == 10035 || error == 10061) { 0 } else { result });
                errors.set(0);
                let send = send_datagram(|flags, length| {
                    assert_eq!((flags, length), (0, 16));
                    result
                }, || { errors.set(errors.get() + 1); error });
                assert_eq!(errors.get(), (result == -1) as i32);
                assert_eq!(send, if result == -1 && error == 10035 { 0 } else { result });
            }
        }
    }

    #[test]
    fn socket_open_handles_each_failure_and_cleanup() {
        struct Mock { socket: i32, ioctl: i32, bind: i32, calls: Vec<&'static str> }
        impl UdpSocketOpenOps for Mock {
            fn socket(&mut self, family: i32, kind: i32, protocol: i32) -> i32 {
                self.calls.push("socket");
                assert_eq!((family, kind, protocol), (2, 2, 17));
                self.socket
            }
            fn ioctl_nonblocking(&mut self, socket: i32, command: u32, enabled: &mut u32) -> i32 {
                self.calls.push("ioctl");
                assert_eq!((socket, command, *enabled), (self.socket, 0x8004_667e, 1));
                self.ioctl
            }
            fn htons(&mut self, port: u16) -> u16 {
                self.calls.push("htons");
                assert_eq!(port, 29202);
                port.swap_bytes()
            }
            fn bind(&mut self, socket: i32, family: u16, port: u16, address: u32, length: i32) -> i32 {
                self.calls.push("bind");
                assert_eq!((socket, family, port, address, length), (self.socket, 2, 29202u16.swap_bytes(), 0, 16));
                self.bind
            }
            fn close(&mut self, socket: i32) {
                self.calls.push("close");
                assert_eq!(socket, self.socket);
            }
        }
        for (socket, ioctl, bind, expected, calls) in [
            (-1, 0, 0, -1, &["socket"][..]),
            (0, -1, 0, -1, &["socket", "ioctl", "close"][..]),
            (42, -2, 1, -1, &["socket", "ioctl", "htons", "bind", "close"][..]),
            (42, 0, -1, -1, &["socket", "ioctl", "htons", "bind", "close"][..]),
            (0, 0, 0, 0, &["socket", "ioctl", "htons", "bind"][..]),
        ] {
            let mut mock = Mock { socket, ioctl, bind, calls: Vec::new() };
            assert_eq!(open_bound_udp_socket(&mut mock, 29202), expected);
            assert_eq!(mock.calls, calls);
        }
    }
}
