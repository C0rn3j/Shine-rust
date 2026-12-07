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
}
