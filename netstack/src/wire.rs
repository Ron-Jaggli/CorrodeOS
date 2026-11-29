//! What goes on the wire: Ethernet, ARP, IPv4, ICMP, UDP and the TCP
//! header, each as a parse that checks what it reads and a build that
//! writes it out.
//!
//! A parse returns `None` for anything that is not exactly what it says it
//! is -- short, the wrong version, a checksum that does not add up -- and
//! never panics on bytes from the network. Everything off the wire is
//! somebody else's bytes.

use alloc::vec::Vec;

use crate::{Ip, Mac};

pub const ETH_IP: u16 = 0x0800;
pub const ETH_ARP: u16 = 0x0806;
pub const BROADCAST: Mac = [0xff; 6];

pub const PROTO_ICMP: u8 = 1;
pub const PROTO_TCP: u8 = 6;
pub const PROTO_UDP: u8 = 17;

pub const ICMP_ECHO_REPLY: u8 = 0;
pub const ICMP_ECHO: u8 = 8;

pub const ARP_REQUEST: u16 = 1;
pub const ARP_REPLY: u16 = 2;

/// TCP's flag bits.
pub mod flag {
    pub const FIN: u8 = 0x01;
    pub const SYN: u8 = 0x02;
    pub const RST: u8 = 0x04;
    pub const PSH: u8 = 0x08;
    pub const ACK: u8 = 0x10;
}

/// Add `data` to a running Internet checksum (RFC 1071): sixteen-bit words,
/// an odd last byte padded with a zero.
pub fn checksum_add(mut sum: u32, data: &[u8]) -> u32 {
    let mut words = data.chunks_exact(2);
    for word in &mut words {
        sum += u16::from_be_bytes([word[0], word[1]]) as u32;
    }
    if let [last] = words.remainder() {
        sum += (*last as u32) << 8;
    }
    sum
}

/// Fold the carries back in and complement.
pub fn checksum_finish(mut sum: u32) -> u16 {
    while sum >> 16 != 0 {
        sum = (sum & 0xffff) + (sum >> 16);
    }
    !(sum as u16)
}

/// The checksum of `data` alone.
pub fn checksum(data: &[u8]) -> u16 {
    checksum_finish(checksum_add(0, data))
}

/// The pseudo-header TCP and UDP checksums cover as well as their own bytes.
fn pseudo(src: Ip, dst: Ip, proto: u8, len: usize) -> [u8; 12] {
    let mut p = [0u8; 12];
    p[0..4].copy_from_slice(&src);
    p[4..8].copy_from_slice(&dst);
    p[9] = proto;
    p[10..12].copy_from_slice(&(len as u16).to_be_bytes());
    p
}

fn transport_checksum(src: Ip, dst: Ip, proto: u8, segment: &[u8]) -> u16 {
    let sum = checksum_add(0, &pseudo(src, dst, proto, segment.len()));
    checksum_finish(checksum_add(sum, segment))
}

// ---- Ethernet ----------------------------------------------------------

pub struct Frame<'a> {
    pub dst: Mac,
    pub src: Mac,
    pub ethertype: u16,
    pub payload: &'a [u8],
}

pub fn parse_frame(bytes: &[u8]) -> Option<Frame<'_>> {
    if bytes.len() < 14 {
        return None;
    }
    Some(Frame {
        dst: bytes[0..6].try_into().ok()?,
        src: bytes[6..12].try_into().ok()?,
        ethertype: u16::from_be_bytes([bytes[12], bytes[13]]),
        payload: &bytes[14..],
    })
}

pub fn frame(dst: Mac, src: Mac, ethertype: u16, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(14 + payload.len());
    out.extend_from_slice(&dst);
    out.extend_from_slice(&src);
    out.extend_from_slice(&ethertype.to_be_bytes());
    out.extend_from_slice(payload);
    out
}

// ---- ARP ---------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arp {
    pub op: u16,
    pub sha: Mac,
    pub spa: Ip,
    pub tha: Mac,
    pub tpa: Ip,
}

pub fn parse_arp(bytes: &[u8]) -> Option<Arp> {
    // Ethernet and IPv4 only: hardware type 1, protocol 0x0800, 6 and 4.
    if bytes.len() < 28 || bytes[0..8] != [0, 1, 8, 0, 6, 4, 0, bytes[7]] {
        return None;
    }
    Some(Arp {
        op: u16::from_be_bytes([bytes[6], bytes[7]]),
        sha: bytes[8..14].try_into().ok()?,
        spa: bytes[14..18].try_into().ok()?,
        tha: bytes[18..24].try_into().ok()?,
        tpa: bytes[24..28].try_into().ok()?,
    })
}

pub fn arp(packet: &Arp) -> Vec<u8> {
    let mut out = Vec::with_capacity(28);
    out.extend_from_slice(&[0, 1, 8, 0, 6, 4]);
    out.extend_from_slice(&packet.op.to_be_bytes());
    out.extend_from_slice(&packet.sha);
    out.extend_from_slice(&packet.spa);
    out.extend_from_slice(&packet.tha);
    out.extend_from_slice(&packet.tpa);
    out
}

// ---- IPv4 --------------------------------------------------------------

pub struct Ipv4<'a> {
    pub proto: u8,
    pub src: Ip,
    pub dst: Ip,
    pub payload: &'a [u8],
}

/// An IPv4 packet whose header checksums, whose length fits what arrived
/// (Ethernet pads short frames, so the payload is cut to the header's
/// length, not the frame's), and that is all of one datagram: a fragment is
/// not parsed, since nothing here reassembles.
pub fn parse_ipv4(bytes: &[u8]) -> Option<Ipv4<'_>> {
    if bytes.len() < 20 || bytes[0] >> 4 != 4 {
        return None;
    }
    let header = (bytes[0] & 15) as usize * 4;
    let total = u16::from_be_bytes([bytes[2], bytes[3]]) as usize;
    if header < 20 || header > total || total > bytes.len() {
        return None;
    }
    if checksum(&bytes[..header]) != 0 {
        return None;
    }
    let fragment = u16::from_be_bytes([bytes[6], bytes[7]]);
    if fragment & 0x3fff != 0 {
        return None;
    }
    Some(Ipv4 {
        proto: bytes[9],
        src: bytes[12..16].try_into().ok()?,
        dst: bytes[16..20].try_into().ok()?,
        payload: &bytes[header..total],
    })
}

pub fn ipv4(proto: u8, src: Ip, dst: Ip, id: u16, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(20 + payload.len());
    out.extend_from_slice(&[0x45, 0]);
    out.extend_from_slice(&((20 + payload.len()) as u16).to_be_bytes());
    out.extend_from_slice(&id.to_be_bytes());
    // Don't fragment; time to live 64.
    out.extend_from_slice(&[0x40, 0, 64, proto, 0, 0]);
    out.extend_from_slice(&src);
    out.extend_from_slice(&dst);
    let sum = checksum(&out[..20]);
    out[10..12].copy_from_slice(&sum.to_be_bytes());
    out.extend_from_slice(payload);
    out
}

// ---- ICMP --------------------------------------------------------------

pub struct Icmp<'a> {
    pub kind: u8,
    pub code: u8,
    pub id: u16,
    pub seq: u16,
    pub data: &'a [u8],
}

pub fn parse_icmp(bytes: &[u8]) -> Option<Icmp<'_>> {
    if bytes.len() < 8 || checksum(bytes) != 0 {
        return None;
    }
    Some(Icmp {
        kind: bytes[0],
        code: bytes[1],
        id: u16::from_be_bytes([bytes[4], bytes[5]]),
        seq: u16::from_be_bytes([bytes[6], bytes[7]]),
        data: &bytes[8..],
    })
}

pub fn icmp(kind: u8, code: u8, id: u16, seq: u16, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + data.len());
    out.extend_from_slice(&[kind, code, 0, 0]);
    out.extend_from_slice(&id.to_be_bytes());
    out.extend_from_slice(&seq.to_be_bytes());
    out.extend_from_slice(data);
    let sum = checksum(&out);
    out[2..4].copy_from_slice(&sum.to_be_bytes());
    out
}

// ---- UDP ---------------------------------------------------------------

pub struct Udp<'a> {
    pub sport: u16,
    pub dport: u16,
    pub payload: &'a [u8],
}

pub fn parse_udp(src: Ip, dst: Ip, bytes: &[u8]) -> Option<Udp<'_>> {
    if bytes.len() < 8 {
        return None;
    }
    let len = u16::from_be_bytes([bytes[4], bytes[5]]) as usize;
    if len < 8 || len > bytes.len() {
        return None;
    }
    let bytes = &bytes[..len];
    // A zero checksum means the sender did not make one.
    if u16::from_be_bytes([bytes[6], bytes[7]]) != 0 && transport_checksum(src, dst, PROTO_UDP, bytes) != 0 {
        return None;
    }
    Some(Udp {
        sport: u16::from_be_bytes([bytes[0], bytes[1]]),
        dport: u16::from_be_bytes([bytes[2], bytes[3]]),
        payload: &bytes[8..],
    })
}

pub fn udp(src: Ip, dst: Ip, sport: u16, dport: u16, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + payload.len());
    out.extend_from_slice(&sport.to_be_bytes());
    out.extend_from_slice(&dport.to_be_bytes());
    out.extend_from_slice(&((8 + payload.len()) as u16).to_be_bytes());
    out.extend_from_slice(&[0, 0]);
    out.extend_from_slice(payload);
    let mut sum = transport_checksum(src, dst, PROTO_UDP, &out);
    // A computed zero goes out as all ones: zero means "no checksum".
    if sum == 0 {
        sum = 0xffff;
    }
    out[6..8].copy_from_slice(&sum.to_be_bytes());
    out
}

// ---- TCP ---------------------------------------------------------------

/// A TCP segment's header and data. `mss` is the one option read or
/// written: the largest segment the sender will take.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TcpSegment<'a> {
    pub sport: u16,
    pub dport: u16,
    pub seq: u32,
    pub ack: u32,
    pub flags: u8,
    pub window: u16,
    pub mss: Option<u16>,
    pub payload: &'a [u8],
}

pub fn parse_tcp(src: Ip, dst: Ip, bytes: &[u8]) -> Option<TcpSegment<'_>> {
    if bytes.len() < 20 {
        return None;
    }
    let header = (bytes[12] >> 4) as usize * 4;
    if header < 20 || header > bytes.len() {
        return None;
    }
    if transport_checksum(src, dst, PROTO_TCP, bytes) != 0 {
        return None;
    }
    // Options: walk them for the MSS and ignore the rest.
    let mut mss = None;
    let mut options = &bytes[20..header];
    while let Some((&kind, rest)) = options.split_first() {
        match kind {
            0 => break,
            1 => options = rest,
            _ => {
                let len = *rest.first()? as usize;
                if len < 2 || len - 1 > rest.len() {
                    return None;
                }
                if kind == 2 && len == 4 {
                    mss = Some(u16::from_be_bytes([rest[1], rest[2]]));
                }
                options = &rest[len - 1..];
            }
        }
    }
    Some(TcpSegment {
        sport: u16::from_be_bytes([bytes[0], bytes[1]]),
        dport: u16::from_be_bytes([bytes[2], bytes[3]]),
        seq: u32::from_be_bytes(bytes[4..8].try_into().ok()?),
        ack: u32::from_be_bytes(bytes[8..12].try_into().ok()?),
        flags: bytes[13],
        window: u16::from_be_bytes([bytes[14], bytes[15]]),
        mss,
        payload: &bytes[header..],
    })
}

pub fn tcp(src: Ip, dst: Ip, segment: &TcpSegment) -> Vec<u8> {
    let options = if segment.mss.is_some() { 4 } else { 0 };
    let mut out = Vec::with_capacity(20 + options + segment.payload.len());
    out.extend_from_slice(&segment.sport.to_be_bytes());
    out.extend_from_slice(&segment.dport.to_be_bytes());
    out.extend_from_slice(&segment.seq.to_be_bytes());
    out.extend_from_slice(&segment.ack.to_be_bytes());
    out.push(((20 + options) as u8 / 4) << 4);
    out.push(segment.flags);
    out.extend_from_slice(&segment.window.to_be_bytes());
    out.extend_from_slice(&[0, 0, 0, 0]);
    if let Some(mss) = segment.mss {
        out.extend_from_slice(&[2, 4]);
        out.extend_from_slice(&mss.to_be_bytes());
    }
    out.extend_from_slice(segment.payload);
    let sum = transport_checksum(src, dst, PROTO_TCP, &out);
    out[16..18].copy_from_slice(&sum.to_be_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Ip = [10, 0, 2, 15];
    const B: Ip = [93, 184, 216, 34];

    #[test]
    fn the_checksum_is_the_one_in_rfc_1071() {
        // The RFC's own example: 00 01 f2 03 f4 f5 f6 f7 sums to ddf2, and
        // so the checksum is its complement.
        let data = [0x00, 0x01, 0xf2, 0x03, 0xf4, 0xf5, 0xf6, 0xf7];
        assert_eq!(checksum(&data), !0xddf2);
        // An odd length pads with a zero on the right.
        assert_eq!(checksum(&[0x12]), !0x1200);
        // A packet that carries its own checksum adds to zero.
        let mut with = data.to_vec();
        with.extend_from_slice(&checksum(&data).to_be_bytes());
        assert_eq!(checksum(&with), 0);
    }

    #[test]
    fn an_ethernet_frame_round_trips_and_a_short_one_is_refused() {
        let bytes = frame([1; 6], [2; 6], ETH_IP, b"hello");
        let parsed = parse_frame(&bytes).unwrap();
        assert_eq!((parsed.dst, parsed.src, parsed.ethertype), ([1; 6], [2; 6], ETH_IP));
        assert_eq!(parsed.payload, b"hello");
        assert!(parse_frame(&bytes[..13]).is_none());
    }

    #[test]
    fn arp_round_trips_and_only_ethernet_ipv4_is_read() {
        let packet = Arp { op: ARP_REQUEST, sha: [2; 6], spa: A, tha: [0; 6], tpa: [10, 0, 2, 2] };
        let bytes = arp(&packet);
        assert_eq!(bytes.len(), 28);
        assert_eq!(parse_arp(&bytes), Some(packet));
        let mut other = bytes.clone();
        other[4] = 8; // a hardware address eight long
        assert_eq!(parse_arp(&other), None);
        assert_eq!(parse_arp(&bytes[..27]), None);
    }

    #[test]
    fn an_ip_packet_round_trips_with_a_good_header_checksum() {
        let bytes = ipv4(PROTO_UDP, A, B, 7, b"data");
        assert_eq!(checksum(&bytes[..20]), 0);
        let parsed = parse_ipv4(&bytes).unwrap();
        assert_eq!((parsed.proto, parsed.src, parsed.dst, parsed.payload), (PROTO_UDP, A, B, &b"data"[..]));
    }

    #[test]
    fn ip_refuses_a_bad_checksum_a_fragment_a_lie_about_length_and_other_versions() {
        let good = ipv4(PROTO_UDP, A, B, 7, b"data");
        let mut bad = good.clone();
        bad[8] ^= 1; // the time to live, so the checksum no longer holds
        assert!(parse_ipv4(&bad).is_none());
        let mut fragment = good.clone();
        fragment[6] = 0x20; // more fragments
        let sum = {
            fragment[10] = 0;
            fragment[11] = 0;
            checksum(&fragment[..20])
        };
        fragment[10..12].copy_from_slice(&sum.to_be_bytes());
        assert!(parse_ipv4(&fragment).is_none());
        assert!(parse_ipv4(&good[..good.len() - 1]).is_none());
        let mut six = good.clone();
        six[0] = 0x65;
        assert!(parse_ipv4(&six).is_none());
    }

    #[test]
    fn ethernet_padding_after_the_packet_is_not_payload() {
        let mut bytes = ipv4(PROTO_UDP, A, B, 1, b"hi");
        bytes.extend_from_slice(&[0; 20]);
        assert_eq!(parse_ipv4(&bytes).unwrap().payload, b"hi");
    }

    #[test]
    fn icmp_echo_round_trips_and_a_flipped_bit_is_caught() {
        let bytes = icmp(ICMP_ECHO, 0, 0xc0de, 3, b"abcd");
        let parsed = parse_icmp(&bytes).unwrap();
        assert_eq!((parsed.kind, parsed.id, parsed.seq, parsed.data), (ICMP_ECHO, 0xc0de, 3, &b"abcd"[..]));
        let mut bad = bytes;
        bad[9] ^= 0x10;
        assert!(parse_icmp(&bad).is_none());
    }

    #[test]
    fn udp_round_trips_and_checks_its_pseudo_header() {
        let bytes = udp(A, B, 5000, 53, b"query");
        let parsed = parse_udp(A, B, &bytes).unwrap();
        assert_eq!((parsed.sport, parsed.dport, parsed.payload), (5000, 53, &b"query"[..]));
        // The same bytes from another address do not check out.
        assert!(parse_udp(A, [1, 1, 1, 1], &bytes).is_none());
        // A zero checksum is accepted: the sender made none.
        let mut none = bytes.clone();
        none[6] = 0;
        none[7] = 0;
        assert!(parse_udp(A, B, &none).is_some());
        // A length longer than the datagram is not.
        let mut long = bytes;
        long[4] = 1;
        assert!(parse_udp(A, B, &long).is_none());
    }

    #[test]
    fn tcp_round_trips_with_and_without_the_mss_option() {
        let syn = TcpSegment {
            sport: 49152,
            dport: 80,
            seq: 0xffff_fff0,
            ack: 0,
            flags: flag::SYN,
            window: 8192,
            mss: Some(1460),
            payload: &[],
        };
        let bytes = tcp(A, B, &syn);
        assert_eq!(bytes.len(), 24);
        assert_eq!(parse_tcp(A, B, &bytes), Some(syn));
        let data = TcpSegment {
            sport: 49152,
            dport: 80,
            seq: 5,
            ack: 9,
            flags: flag::ACK | flag::PSH,
            window: 100,
            mss: None,
            payload: b"GET /",
        };
        let bytes = tcp(A, B, &data);
        assert_eq!(bytes.len(), 25);
        assert_eq!(parse_tcp(A, B, &bytes), Some(data));
        let mut bad = bytes;
        bad[24] ^= 1;
        assert!(parse_tcp(A, B, &bad).is_none());
    }

    #[test]
    fn tcp_options_that_lie_are_refused_not_followed() {
        let syn = TcpSegment { sport: 1, dport: 2, seq: 0, ack: 0, flags: flag::SYN, window: 1, mss: Some(536), payload: &[] };
        let mut bytes = tcp(A, B, &syn);
        // An option that claims to be longer than the header.
        bytes[21] = 40;
        bytes[16] = 0;
        bytes[17] = 0;
        let sum = transport_checksum(A, B, PROTO_TCP, &bytes);
        bytes[16..18].copy_from_slice(&sum.to_be_bytes());
        assert!(parse_tcp(A, B, &bytes).is_none());
        // A data offset past the end of the segment.
        let mut bytes = tcp(A, B, &syn);
        bytes[12] = 15 << 4;
        assert!(parse_tcp(A, B, &bytes).is_none());
    }
}
