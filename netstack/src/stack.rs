//! The stack: every layer of the other modules joined into one thing a
//! driver can feed frames to and take frames from.
//!
//! It is driven from outside, never by itself. [`Stack::input`] takes a
//! frame the card received, [`Stack::poll`] takes the time, and
//! [`Stack::next_frame`] gives what is to be sent -- and the things a
//! client does (get an address, ping, look a name up, open a connection) are
//! started with one call and finished by later ones that say how it went.
//! One of each at a time: a person at a terminal asks one question and
//! waits for the answer.
//!
//! Time is in milliseconds, whatever the clock's zero.

use alloc::collections::VecDeque;
use alloc::vec::Vec;

use crate::wire::{self, TcpSegment};
use crate::{dhcp, dns, tcp, Ip, Mac};

/// How long to wait for an echo reply.
const PING_TIMEOUT_MS: u64 = 3000;
/// How long between asking again, and how many times to ask, for each thing
/// that is asked of the network and may go unanswered.
const ARP_RETRY_MS: u64 = 1000;
const ARP_TRIES: u32 = 3;
const DHCP_RETRY_MS: u64 = 2000;
const DHCP_TRIES: u32 = 5;
const DNS_RETRY_MS: u64 = 1500;
const DNS_TRIES: u32 = 3;
/// Addresses remembered.
const ARP_TABLE: usize = 16;
/// The id every echo request carries; the replies are matched on it.
const PING_ID: u16 = 0xc0de;
/// Where this host's ports start.
const FIRST_PORT: u16 = 49152;

const UNSPECIFIED: Ip = [0; 4];
const LIMITED_BROADCAST: Ip = [255; 4];

/// What the network said this host is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lease {
    pub ip: Ip,
    pub mask: Ip,
    pub gateway: Ip,
    pub dns: Ip,
    pub seconds: u32,
}

/// Why a name was not turned into an address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DnsError {
    /// Not a name that can be asked, or there is no address to ask from.
    Unaskable,
    NotFound,
    /// The server did not answer, or answered nonsense, however often.
    Failed,
}

enum Dhcp {
    Idle,
    Failed,
    Discovering { xid: u32, sent: u64, tries: u32 },
    Requesting { xid: u32, ip: Ip, server: Ip, sent: u64, tries: u32 },
    Bound,
}

struct Waiting {
    next_hop: Ip,
    /// The IP packet, ready to go in a frame once the hop's address is known.
    packet: Vec<u8>,
    asked: u64,
    tries: u32,
}

struct Ping {
    dst: Ip,
    seq: u16,
    sent: u64,
    result: Option<Option<u32>>,
}

struct Lookup {
    id: u16,
    port: u16,
    query: Vec<u8>,
    sent: u64,
    tries: u32,
    result: Option<Result<Ip, DnsError>>,
}

pub struct Stack {
    mac: Mac,
    lease: Option<Lease>,
    dhcp: Dhcp,
    out: VecDeque<Vec<u8>>,
    arp: Vec<(Ip, Mac)>,
    waiting: Vec<Waiting>,
    rng: u64,
    ip_id: u16,
    port: u16,
    ping: Option<Ping>,
    lookup: Option<Lookup>,
    tcp: Option<tcp::Tcp>,
}

impl Stack {
    /// A stack for the card with hardware address `mac`. `seed` should be
    /// something no other boot has: it picks the transaction numbers and the
    /// sequence numbers that make a guess at them hard.
    pub fn new(mac: Mac, seed: u64) -> Stack {
        let mut stack = Stack {
            mac,
            lease: None,
            dhcp: Dhcp::Idle,
            out: VecDeque::new(),
            arp: Vec::new(),
            waiting: Vec::new(),
            rng: seed | 1,
            ip_id: 1,
            port: FIRST_PORT,
            ping: None,
            lookup: None,
            tcp: None,
        };
        // Mix the seed in so that a small one is not a small first answer.
        for _ in 0..4 {
            stack.random();
        }
        stack
    }

    pub fn mac(&self) -> Mac {
        self.mac
    }

    pub fn lease(&self) -> Option<&Lease> {
        self.lease.as_ref()
    }

    /// xorshift64*: not for secrets, but not guessable from the last one by
    /// eye either.
    fn random(&mut self) -> u64 {
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    pub fn next_frame(&mut self) -> Option<Vec<u8>> {
        self.out.pop_front()
    }

    // ---- Getting an address -------------------------------------------

    /// Ask the network for an address. Does nothing if there is one, or an
    /// ask is under way.
    pub fn dhcp_start(&mut self, now: u64) {
        if matches!(self.dhcp, Dhcp::Idle | Dhcp::Failed) && self.lease.is_none() {
            let xid = self.random() as u32;
            self.dhcp = Dhcp::Discovering { xid, sent: now, tries: 1 };
            self.send_dhcp(dhcp::discover(xid, self.mac));
        }
    }

    /// Whether asking for an address was given up on.
    pub fn dhcp_failed(&self) -> bool {
        matches!(self.dhcp, Dhcp::Failed)
    }

    fn send_dhcp(&mut self, payload: Vec<u8>) {
        let datagram = wire::udp(UNSPECIFIED, LIMITED_BROADCAST, dhcp::CLIENT_PORT, dhcp::SERVER_PORT, &payload);
        let packet = self.ip_packet(wire::PROTO_UDP, UNSPECIFIED, LIMITED_BROADCAST, &datagram);
        self.out.push_back(wire::frame(wire::BROADCAST, self.mac, wire::ETH_IP, &packet));
    }

    fn on_dhcp(&mut self, now: u64, payload: &[u8]) {
        let Some(reply) = dhcp::parse(payload, self.mac) else { return };
        match (&self.dhcp, reply.kind) {
            (Dhcp::Discovering { xid, .. }, dhcp::OFFER) if *xid == reply.xid => {
                let Some(server) = reply.server else { return };
                let xid = reply.xid;
                self.dhcp = Dhcp::Requesting { xid, ip: reply.ip, server, sent: now, tries: 1 };
                self.send_dhcp(dhcp::request(xid, self.mac, reply.ip, server));
            }
            (Dhcp::Requesting { xid, ip, .. }, dhcp::ACK) if *xid == reply.xid && reply.ip == *ip => {
                let gateway = reply.router.or(reply.server).unwrap_or(UNSPECIFIED);
                self.lease = Some(Lease {
                    ip: reply.ip,
                    mask: reply.mask.unwrap_or([255, 255, 255, 0]),
                    gateway,
                    dns: reply.dns.unwrap_or(gateway),
                    seconds: reply.lease_s.unwrap_or(0),
                });
                self.dhcp = Dhcp::Bound;
            }
            (Dhcp::Requesting { xid, .. }, dhcp::NAK) if *xid == reply.xid => {
                // Start over.
                self.dhcp = Dhcp::Idle;
                self.dhcp_start(now);
            }
            _ => {}
        }
    }

    // ---- Sending ---------------------------------------------------------

    fn ip_packet(&mut self, proto: u8, src: Ip, dst: Ip, payload: &[u8]) -> Vec<u8> {
        self.ip_id = self.ip_id.wrapping_add(1);
        wire::ipv4(proto, src, dst, self.ip_id, payload)
    }

    /// Whether `ip` is on the same network as this host.
    fn on_link(&self, ip: Ip) -> bool {
        self.lease.is_some_and(|lease| (0..4).all(|i| ip[i] & lease.mask[i] == lease.ip[i] & lease.mask[i]))
    }

    /// Send `payload` as IP protocol `proto` to `dst`, by way of the gateway
    /// if `dst` is not near. Needs an address.
    fn send_ip(&mut self, now: u64, proto: u8, dst: Ip, payload: &[u8]) {
        let Some(lease) = self.lease else { return };
        let packet = self.ip_packet(proto, lease.ip, dst, payload);
        let next_hop = if self.on_link(dst) { dst } else { lease.gateway };
        match self.arp.iter().find(|(ip, _)| *ip == next_hop) {
            Some((_, mac)) => {
                let frame = wire::frame(*mac, self.mac, wire::ETH_IP, &packet);
                self.out.push_back(frame);
            }
            None => {
                // Ask who it is -- once, however many packets wait for it.
                let asked = self.waiting.iter().any(|w| w.next_hop == next_hop);
                self.waiting.push(Waiting { next_hop, packet, asked: now, tries: 1 });
                if !asked {
                    self.ask_arp(next_hop);
                }
            }
        }
    }

    fn ask_arp(&mut self, hop: Ip) {
        let Some(lease) = self.lease else { return };
        let request = wire::arp(&wire::Arp {
            op: wire::ARP_REQUEST,
            sha: self.mac,
            spa: lease.ip,
            tha: [0; 6],
            tpa: hop,
        });
        self.out.push_back(wire::frame(wire::BROADCAST, self.mac, wire::ETH_ARP, &request));
    }

    fn learn(&mut self, ip: Ip, mac: Mac) {
        if ip == UNSPECIFIED {
            return;
        }
        match self.arp.iter_mut().find(|(known, _)| *known == ip) {
            Some(entry) => entry.1 = mac,
            None => {
                if self.arp.len() >= ARP_TABLE {
                    self.arp.remove(0);
                }
                self.arp.push((ip, mac));
            }
        }
        // Whoever was waiting to know can go.
        let mut i = 0;
        while i < self.waiting.len() {
            if self.waiting[i].next_hop == ip {
                let waiting = self.waiting.remove(i);
                self.out.push_back(wire::frame(mac, self.mac, wire::ETH_IP, &waiting.packet));
            } else {
                i += 1;
            }
        }
    }

    fn send_tcp(&mut self, now: u64, outs: Vec<tcp::Out>) {
        let Some((local, remote_ip, remote_port)) = self.tcp.as_ref().map(|t| (t.local_port, t.remote_ip, t.remote_port)) else {
            return;
        };
        let Some(lease) = self.lease else { return };
        for out in outs {
            let segment = wire::tcp(
                lease.ip,
                remote_ip,
                &TcpSegment {
                    sport: local,
                    dport: remote_port,
                    seq: out.seq,
                    ack: out.ack,
                    flags: out.flags,
                    window: out.window,
                    mss: out.mss,
                    payload: &out.payload,
                },
            );
            self.send_ip(now, wire::PROTO_TCP, remote_ip, &segment);
        }
    }

    // ---- Receiving -------------------------------------------------------

    /// A frame the card received.
    pub fn input(&mut self, now: u64, bytes: &[u8]) {
        let Some(frame) = wire::parse_frame(bytes) else { return };
        if frame.dst != self.mac && frame.dst != wire::BROADCAST {
            return;
        }
        match frame.ethertype {
            wire::ETH_ARP => self.on_arp(frame.payload),
            wire::ETH_IP => self.on_ip(now, frame.src, frame.payload),
            _ => {}
        }
    }

    fn on_arp(&mut self, bytes: &[u8]) {
        let Some(packet) = wire::parse_arp(bytes) else { return };
        self.learn(packet.spa, packet.sha);
        let Some(lease) = self.lease else { return };
        if packet.op == wire::ARP_REQUEST && packet.tpa == lease.ip {
            let reply = wire::arp(&wire::Arp {
                op: wire::ARP_REPLY,
                sha: self.mac,
                spa: lease.ip,
                tha: packet.sha,
                tpa: packet.spa,
            });
            self.out.push_back(wire::frame(packet.sha, self.mac, wire::ETH_ARP, &reply));
        }
    }

    fn on_ip(&mut self, now: u64, from: Mac, bytes: &[u8]) {
        let Some(ip) = wire::parse_ipv4(bytes) else { return };
        // Ours, or everyone's -- or, with no address yet, whatever the
        // address server sends to the one it is about to give.
        let mine = match &self.lease {
            Some(lease) => ip.dst == lease.ip || ip.dst == LIMITED_BROADCAST,
            None => true,
        };
        if !mine {
            return;
        }
        // A neighbour that speaks to us has told us its hardware address as
        // well as ARP would, and a reply need not wait to ask.
        if from != wire::BROADCAST && self.on_link(ip.src) {
            self.learn(ip.src, from);
        }
        match ip.proto {
            wire::PROTO_ICMP => self.on_icmp(now, ip.src, ip.payload),
            wire::PROTO_UDP => {
                let Some(udp) = wire::parse_udp(ip.src, ip.dst, ip.payload) else { return };
                if udp.dport == dhcp::CLIENT_PORT && udp.sport == dhcp::SERVER_PORT {
                    self.on_dhcp(now, udp.payload);
                } else if self.lookup.as_ref().is_some_and(|l| l.port == udp.dport)
                    && self.lease.is_some_and(|lease| udp.sport == dns::PORT && ip.src == lease.dns)
                {
                    self.on_dns(udp.payload);
                }
            }
            wire::PROTO_TCP => self.on_tcp(now, ip.src, ip.dst, ip.payload),
            _ => {}
        }
    }

    fn on_icmp(&mut self, now: u64, src: Ip, bytes: &[u8]) {
        let Some(icmp) = wire::parse_icmp(bytes) else { return };
        match icmp.kind {
            // Answer a ping, as a host does.
            wire::ICMP_ECHO => {
                let reply = wire::icmp(wire::ICMP_ECHO_REPLY, 0, icmp.id, icmp.seq, icmp.data);
                self.send_ip(now, wire::PROTO_ICMP, src, &reply);
            }
            wire::ICMP_ECHO_REPLY if icmp.id == PING_ID => {
                if let Some(ping) = &mut self.ping {
                    if ping.result.is_none() && ping.dst == src && ping.seq == icmp.seq {
                        ping.result = Some(Some(now.saturating_sub(ping.sent) as u32));
                    }
                }
            }
            _ => {}
        }
    }

    fn on_tcp(&mut self, now: u64, src: Ip, dst: Ip, bytes: &[u8]) {
        let Some(segment) = wire::parse_tcp(src, dst, bytes) else { return };
        let Some(connection) = &mut self.tcp else { return };
        if connection.remote_ip != src || connection.remote_port != segment.sport || connection.local_port != segment.dport {
            return;
        }
        let outs = connection.on_segment(now, &segment);
        self.send_tcp(now, outs);
    }

    // ---- Ping ------------------------------------------------------------

    /// Send one echo request. False if there is no address to send from.
    pub fn ping_start(&mut self, now: u64, dst: Ip, seq: u16) -> bool {
        if self.lease.is_none() {
            return false;
        }
        self.ping = Some(Ping { dst, seq, sent: now, result: None });
        let request = wire::icmp(wire::ICMP_ECHO, 0, PING_ID, seq, b"corrodeos ping 0123456789abcdef");
        self.send_ip(now, wire::PROTO_ICMP, dst, &request);
        true
    }

    /// How the ping went, once it has: the round trip in milliseconds, or
    /// `None` if nothing came back in time. Takes the answer.
    pub fn ping_result(&mut self) -> Option<Option<u32>> {
        let done = self.ping.as_ref()?.result?;
        self.ping = None;
        Some(done)
    }

    // ---- Names -----------------------------------------------------------

    /// Ask the network's name server for `name`'s address.
    pub fn dns_start(&mut self, now: u64, name: &str) -> Result<(), DnsError> {
        let Some(lease) = self.lease else { return Err(DnsError::Unaskable) };
        let id = self.random() as u16;
        let Some(query) = dns::query(id, name) else { return Err(DnsError::Unaskable) };
        let port = self.next_port();
        let datagram = wire::udp(lease.ip, lease.dns, port, dns::PORT, &query);
        self.lookup = Some(Lookup { id, port, query, sent: now, tries: 1, result: None });
        self.send_ip(now, wire::PROTO_UDP, lease.dns, &datagram);
        Ok(())
    }

    /// The address, once the server has said. Takes the answer.
    pub fn dns_result(&mut self) -> Option<Result<Ip, DnsError>> {
        let done = self.lookup.as_ref()?.result?;
        self.lookup = None;
        Some(done)
    }

    fn on_dns(&mut self, payload: &[u8]) {
        let Some(lookup) = &mut self.lookup else { return };
        if lookup.result.is_some() {
            return;
        }
        match dns::parse(lookup.id, payload) {
            Ok(ip) => lookup.result = Some(Ok(ip)),
            Err(dns::Failure::NotFound) => lookup.result = Some(Err(DnsError::NotFound)),
            Err(dns::Failure::Server) => lookup.result = Some(Err(DnsError::Failed)),
            // Not an answer to this: keep waiting for one that is.
            Err(dns::Failure::Garbled) => {}
        }
    }

    fn next_port(&mut self) -> u16 {
        let port = self.port;
        self.port = if self.port == u16::MAX { FIRST_PORT } else { self.port + 1 };
        port
    }

    // ---- Connections -----------------------------------------------------

    /// Start a connection to `ip:port`, dropping any earlier one. False if
    /// there is no address to open it from.
    pub fn tcp_open(&mut self, now: u64, ip: Ip, port: u16) -> bool {
        self.tcp_drop(now);
        if self.lease.is_none() {
            return false;
        }
        let iss = self.random() as u32;
        let local = self.next_port();
        self.tcp = Some(tcp::Tcp::connect(local, ip, port, iss));
        true
    }

    pub fn tcp(&mut self) -> Option<&mut tcp::Tcp> {
        self.tcp.as_mut()
    }

    /// Let go of the connection, telling the other end if it is live.
    pub fn tcp_drop(&mut self, now: u64) {
        if let Some(mut connection) = self.tcp.take() {
            if let Some(reset) = connection.abort() {
                self.tcp = Some(connection);
                self.send_tcp(now, alloc::vec![reset]);
                self.tcp = None;
            }
        }
    }

    // ---- Time ------------------------------------------------------------

    /// Do what is due: send again what went unanswered, give up on what
    /// will never be, and let the connection send what it has.
    pub fn poll(&mut self, now: u64) {
        match self.dhcp {
            Dhcp::Discovering { xid, sent, tries } if now >= sent + DHCP_RETRY_MS => {
                if tries >= DHCP_TRIES {
                    self.dhcp = Dhcp::Failed;
                } else {
                    self.dhcp = Dhcp::Discovering { xid, sent: now, tries: tries + 1 };
                    self.send_dhcp(dhcp::discover(xid, self.mac));
                }
            }
            Dhcp::Requesting { xid, ip, server, sent, tries } if now >= sent + DHCP_RETRY_MS => {
                if tries >= DHCP_TRIES {
                    self.dhcp = Dhcp::Failed;
                } else {
                    self.dhcp = Dhcp::Requesting { xid, ip, server, sent: now, tries: tries + 1 };
                    self.send_dhcp(dhcp::request(xid, self.mac, ip, server));
                }
            }
            _ => {}
        }

        // Neighbours who have not answered: ask again, then forget the
        // packets that were waiting for them.
        let mut again = Vec::new();
        self.waiting.retain_mut(|waiting| {
            if now < waiting.asked + ARP_RETRY_MS {
                return true;
            }
            if waiting.tries >= ARP_TRIES {
                return false;
            }
            waiting.tries += 1;
            waiting.asked = now;
            if !again.contains(&waiting.next_hop) {
                again.push(waiting.next_hop);
            }
            true
        });
        for hop in again {
            self.ask_arp(hop);
        }

        if let Some(ping) = &mut self.ping {
            if ping.result.is_none() && now >= ping.sent + PING_TIMEOUT_MS {
                ping.result = Some(None);
            }
        }

        let resend = match &mut self.lookup {
            Some(lookup) if lookup.result.is_none() && now >= lookup.sent + DNS_RETRY_MS => {
                if lookup.tries >= DNS_TRIES {
                    lookup.result = Some(Err(DnsError::Failed));
                    None
                } else {
                    lookup.tries += 1;
                    lookup.sent = now;
                    Some((lookup.port, lookup.query.clone()))
                }
            }
            _ => None,
        };
        if let (Some((port, query)), Some(lease)) = (resend, self.lease) {
            let datagram = wire::udp(lease.ip, lease.dns, port, dns::PORT, &query);
            self.send_ip(now, wire::PROTO_UDP, lease.dns, &datagram);
        }

        if let Some(connection) = &mut self.tcp {
            let outs = connection.poll(now);
            self.send_tcp(now, outs);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http;
    use crate::wire::flag;

    const US: Mac = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];
    const GATEWAY_MAC: Mac = [0x52, 0x55, 0x0a, 0x00, 0x02, 0x02];
    const GATEWAY: Ip = [10, 0, 2, 2];
    const DNS: Ip = [10, 0, 2, 3];
    const MY_IP: Ip = [10, 0, 2, 15];
    const SITE: Ip = [93, 184, 216, 34];

    /// The network, played by hand: a gateway that answers ARP and pings, a
    /// DHCP server, a name server that knows one name, and a web server that
    /// answers one request. What it does not have, it does not answer.
    struct World {
        /// Frames to drop on the way out, to test sending again.
        lose: usize,
        peer_seq: u32,
        request_seen: Vec<u8>,
        /// The server has sent its answer and FIN.
        answered: bool,
        /// A lost frame count, for tests that want to see it used.
        lost: usize,
        silent_dns: bool,
        chunked: bool,
    }

    const PAGE: &[u8] = b"<html><body>hello from the world</body></html>";

    impl World {
        fn new() -> World {
            World { lose: 0, peer_seq: 7000, request_seen: Vec::new(), answered: false, lost: 0, silent_dns: false, chunked: false }
        }

        fn ip(&self, proto: u8, src: Ip, dst: Ip, payload: &[u8]) -> Vec<u8> {
            wire::frame(US, GATEWAY_MAC, wire::ETH_IP, &wire::ipv4(proto, src, dst, 1, payload))
        }

        /// What the network sends back for one frame the stack sent.
        fn answer(&mut self, frame: &[u8]) -> Vec<Vec<u8>> {
            let f = wire::parse_frame(frame).unwrap();
            if self.lose > 0 {
                self.lose -= 1;
                self.lost += 1;
                return Vec::new();
            }
            match f.ethertype {
                wire::ETH_ARP => {
                    let a = wire::parse_arp(f.payload).unwrap();
                    if a.op == wire::ARP_REQUEST && (a.tpa == GATEWAY || a.tpa == DNS) {
                        let reply = wire::arp(&wire::Arp { op: wire::ARP_REPLY, sha: GATEWAY_MAC, spa: a.tpa, tha: a.sha, tpa: a.spa });
                        return alloc::vec![wire::frame(US, GATEWAY_MAC, wire::ETH_ARP, &reply)];
                    }
                    Vec::new()
                }
                wire::ETH_IP => {
                    let ip = wire::parse_ipv4(f.payload).expect("the stack sends good packets");
                    match ip.proto {
                        wire::PROTO_UDP => {
                            let udp = wire::parse_udp(ip.src, ip.dst, ip.payload).expect("and good datagrams");
                            if udp.dport == dhcp::SERVER_PORT {
                                self.dhcp(udp.payload)
                            } else if udp.dport == dns::PORT && !self.silent_dns {
                                self.dns(ip.src, udp.sport, udp.payload)
                            } else {
                                Vec::new()
                            }
                        }
                        wire::PROTO_ICMP => {
                            let icmp = wire::parse_icmp(ip.payload).unwrap();
                            let reply = wire::icmp(wire::ICMP_ECHO_REPLY, 0, icmp.id, icmp.seq, icmp.data);
                            alloc::vec![self.ip(wire::PROTO_ICMP, ip.dst, ip.src, &reply)]
                        }
                        wire::PROTO_TCP => self.tcp(ip.src, ip.dst, ip.payload),
                        _ => Vec::new(),
                    }
                }
                _ => Vec::new(),
            }
        }

        fn dhcp(&mut self, payload: &[u8]) -> Vec<Vec<u8>> {
            let xid = u32::from_be_bytes(payload[4..8].try_into().unwrap());
            let kind = if payload[242] == dhcp::DISCOVER { dhcp::OFFER } else { dhcp::ACK };
            let mut out = alloc::vec![0u8; 236];
            out[0] = 2;
            out[1] = 1;
            out[2] = 6;
            out[4..8].copy_from_slice(&xid.to_be_bytes());
            out[16..20].copy_from_slice(&MY_IP);
            out[28..34].copy_from_slice(&US);
            out.extend_from_slice(&[99, 130, 83, 99, 53, 1, kind, 54, 4, 10, 0, 2, 2, 51, 4, 0, 0, 14, 16]);
            out.extend_from_slice(&[1, 4, 255, 255, 255, 0, 3, 4, 10, 0, 2, 2, 6, 4, 10, 0, 2, 3, 255]);
            let datagram = wire::udp(GATEWAY, [255; 4], 67, 68, &out);
            let packet = wire::ipv4(wire::PROTO_UDP, GATEWAY, [255; 4], 1, &datagram);
            alloc::vec![wire::frame(wire::BROADCAST, GATEWAY_MAC, wire::ETH_IP, &packet)]
        }

        fn dns(&mut self, client: Ip, port: u16, payload: &[u8]) -> Vec<Vec<u8>> {
            let id = u16::from_be_bytes([payload[0], payload[1]]);
            let mut answer = payload.to_vec();
            answer[2] = 0x81;
            let known = payload[12..].starts_with(b"\x07example\x03com\x00");
            answer[3] = if known { 0x80 } else { 0x83 };
            if known {
                answer[6..8].copy_from_slice(&[0, 1]);
                answer.extend_from_slice(&[0xc0, 12, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 93, 184, 216, 34]);
            }
            assert_eq!(id, u16::from_be_bytes([answer[0], answer[1]]));
            let datagram = wire::udp(DNS, client, 53, port, &answer);
            alloc::vec![self.ip(wire::PROTO_UDP, DNS, client, &datagram)]
        }

        fn tcp(&mut self, client: Ip, server: Ip, bytes: &[u8]) -> Vec<Vec<u8>> {
            let seg = wire::parse_tcp(client, server, bytes).expect("and good segments");
            let reply = |me: &World, seq: u32, ack: u32, flags: u8, payload: &[u8]| {
                let segment = wire::tcp(
                    server,
                    client,
                    &TcpSegment { sport: seg.dport, dport: seg.sport, seq, ack, flags, window: 65535, mss: None, payload },
                );
                me.ip(wire::PROTO_TCP, server, client, &segment)
            };
            if seg.flags & flag::SYN != 0 {
                let mut synack = TcpSegment { sport: seg.dport, dport: seg.sport, seq: self.peer_seq, ack: seg.seq.wrapping_add(1), flags: flag::SYN | flag::ACK, window: 65535, mss: Some(1460), payload: &[] };
                synack.mss = Some(1460);
                let segment = wire::tcp(server, client, &synack);
                return alloc::vec![self.ip(wire::PROTO_TCP, server, client, &segment)];
            }
            if !seg.payload.is_empty() {
                self.request_seen.extend_from_slice(seg.payload);
                let ack = seg.seq.wrapping_add(seg.payload.len() as u32);
                if !self.request_seen.ends_with(b"\r\n\r\n") || self.answered {
                    return alloc::vec![reply(self, self.peer_seq.wrapping_add(1), ack, flag::ACK, &[])];
                }
                self.answered = true;
                let mut response = Vec::new();
                if self.chunked {
                    response.extend_from_slice(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n");
                    for part in PAGE.chunks(20) {
                        response.extend_from_slice(alloc::format!("{:x}\r\n", part.len()).as_bytes());
                        response.extend_from_slice(part);
                        response.extend_from_slice(b"\r\n");
                    }
                    response.extend_from_slice(b"0\r\n\r\n");
                } else {
                    response.extend_from_slice(alloc::format!("HTTP/1.0 200 OK\r\nContent-Length: {}\r\n\r\n", PAGE.len()).as_bytes());
                    response.extend_from_slice(PAGE);
                }
                // The answer in two pieces, then the FIN.
                let (first, second) = response.split_at(40);
                let mut seq = self.peer_seq.wrapping_add(1);
                let mut out = alloc::vec![reply(self, seq, ack, flag::ACK, first)];
                seq = seq.wrapping_add(first.len() as u32);
                out.push(reply(self, seq, ack, flag::ACK | flag::PSH, second));
                seq = seq.wrapping_add(second.len() as u32);
                out.push(reply(self, seq, ack, flag::FIN | flag::ACK, &[]));
                return out;
            }
            if seg.flags & flag::FIN != 0 {
                // Our FIN: acknowledged.
                let ack = seg.seq.wrapping_add(1);
                return alloc::vec![reply(self, self.peer_seq.wrapping_add(1), ack, flag::ACK, &[])];
            }
            // A bare ACK: nothing more to say.
            Vec::new()
        }
    }

    /// Run the stack against the world until `done`, or for `limit` ms.
    fn run(stack: &mut Stack, world: &mut World, now: &mut u64, limit: u64, mut done: impl FnMut(&mut Stack) -> bool) -> bool {
        let end = *now + limit;
        while *now < end {
            stack.poll(*now);
            let mut quiet = true;
            while let Some(frame) = stack.next_frame() {
                quiet = false;
                for answer in world.answer(&frame) {
                    stack.input(*now, &answer);
                }
            }
            if done(stack) {
                return true;
            }
            if quiet {
                *now += 10;
            }
        }
        false
    }

    fn bound() -> (Stack, World, u64) {
        let mut stack = Stack::new(US, 99);
        let mut world = World::new();
        let mut now = 0;
        stack.dhcp_start(now);
        assert!(run(&mut stack, &mut world, &mut now, 1000, |s| s.lease().is_some()));
        (stack, world, now)
    }

    #[test]
    fn dhcp_takes_the_offer_asks_for_it_and_keeps_what_the_acknowledgement_says() {
        let (stack, _, _) = bound();
        let lease = stack.lease().unwrap();
        assert_eq!(*lease, Lease { ip: MY_IP, mask: [255, 255, 255, 0], gateway: GATEWAY, dns: DNS, seconds: 3600 });
    }

    #[test]
    fn dhcp_asks_again_when_unanswered_and_gives_up_after_five() {
        let mut stack = Stack::new(US, 5);
        let mut now = 0;
        stack.dhcp_start(now);
        let mut asks = 0;
        while now < 30_000 {
            stack.poll(now);
            while stack.next_frame().is_some() {
                asks += 1;
            }
            now += 100;
        }
        assert_eq!(asks, 5);
        assert!(stack.dhcp_failed());
        assert!(stack.lease().is_none());
        // A second try is allowed.
        stack.dhcp_start(now);
        assert!(!stack.dhcp_failed());
    }

    #[test]
    fn a_ping_to_the_gateway_waits_for_arp_then_measures_the_round_trip() {
        let (mut stack, mut world, mut now) = bound();
        assert!(stack.ping_start(now, GATEWAY, 1));
        // Nothing yet: the gateway's hardware address is not known.
        let first = stack.next_frame().unwrap();
        assert_eq!(wire::parse_frame(&first).unwrap().ethertype, wire::ETH_ARP);
        for answer in world.answer(&first) {
            stack.input(now, &answer);
        }
        assert!(run(&mut stack, &mut world, &mut now, 1000, |s| s.ping.as_ref().is_some_and(|p| p.result.is_some())));
        assert_eq!(stack.ping_result(), Some(Some(0)));
        assert_eq!(stack.ping_result(), None);
    }

    #[test]
    fn a_ping_nobody_answers_times_out() {
        let (mut stack, mut world, mut now) = bound();
        world.lose = 1000;
        assert!(stack.ping_start(now, SITE, 2));
        assert!(run(&mut stack, &mut world, &mut now, 10_000, |s| s.ping.as_ref().is_some_and(|p| p.result.is_some())));
        assert_eq!(stack.ping_result(), Some(None));
    }

    #[test]
    fn arp_asks_a_few_times_then_forgets_the_packet() {
        let (mut stack, mut world, mut now) = bound();
        world.lose = 1000;
        stack.ping_start(now, GATEWAY, 1);
        run(&mut stack, &mut world, &mut now, 5000, |_| false);
        assert_eq!(world.lost, ARP_TRIES as usize);
        assert!(stack.waiting.is_empty());
    }

    #[test]
    fn nothing_can_be_pinged_without_an_address() {
        let mut stack = Stack::new(US, 1);
        assert!(!stack.ping_start(0, GATEWAY, 1));
        assert_eq!(stack.dns_start(0, "example.com"), Err(DnsError::Unaskable));
        assert!(!stack.tcp_open(0, SITE, 80));
    }

    #[test]
    fn the_stack_answers_a_ping_and_an_arp_request_for_itself() {
        let (mut stack, _, now) = bound();
        let echo = wire::icmp(wire::ICMP_ECHO, 0, 5, 6, b"x");
        let packet = wire::ipv4(wire::PROTO_ICMP, GATEWAY, MY_IP, 1, &echo);
        stack.input(now, &wire::frame(US, GATEWAY_MAC, wire::ETH_IP, &packet));
        let out = stack.next_frame().unwrap();
        let frame = wire::parse_frame(&out).unwrap();
        assert_eq!(frame.dst, GATEWAY_MAC);
        let ip = wire::parse_ipv4(frame.payload).unwrap();
        let reply = wire::parse_icmp(ip.payload).unwrap();
        assert_eq!((reply.kind, reply.id, reply.seq, reply.data), (wire::ICMP_ECHO_REPLY, 5, 6, &b"x"[..]));

        let who = wire::arp(&wire::Arp { op: wire::ARP_REQUEST, sha: GATEWAY_MAC, spa: GATEWAY, tha: [0; 6], tpa: MY_IP });
        stack.input(now, &wire::frame(wire::BROADCAST, GATEWAY_MAC, wire::ETH_ARP, &who));
        let out = stack.next_frame().unwrap();
        let reply = wire::parse_arp(wire::parse_frame(&out).unwrap().payload).unwrap();
        assert_eq!((reply.op, reply.sha, reply.spa), (wire::ARP_REPLY, US, MY_IP));
        // And for someone else, nothing.
        let who = wire::arp(&wire::Arp { op: wire::ARP_REQUEST, sha: GATEWAY_MAC, spa: GATEWAY, tha: [0; 6], tpa: [10, 0, 2, 99] });
        stack.input(now, &wire::frame(wire::BROADCAST, GATEWAY_MAC, wire::ETH_ARP, &who));
        assert!(stack.next_frame().is_none());
    }

    #[test]
    fn frames_for_other_hosts_and_other_ports_are_ignored() {
        let (mut stack, _, now) = bound();
        let echo = wire::icmp(wire::ICMP_ECHO, 0, 5, 6, b"x");
        let packet = wire::ipv4(wire::PROTO_ICMP, GATEWAY, [10, 0, 2, 99], 1, &echo);
        stack.input(now, &wire::frame(US, GATEWAY_MAC, wire::ETH_IP, &packet));
        stack.input(now, &wire::frame([9; 6], GATEWAY_MAC, wire::ETH_IP, &wire::ipv4(wire::PROTO_ICMP, GATEWAY, MY_IP, 1, &echo)));
        stack.input(now, &[1, 2, 3]);
        assert!(stack.next_frame().is_none());
    }

    #[test]
    fn a_name_is_looked_up_and_a_missing_one_is_not_found() {
        let (mut stack, mut world, mut now) = bound();
        stack.dns_start(now, "example.com").unwrap();
        assert!(run(&mut stack, &mut world, &mut now, 2000, |s| s.lookup.as_ref().is_some_and(|l| l.result.is_some())));
        assert_eq!(stack.dns_result(), Some(Ok(SITE)));
        stack.dns_start(now, "nowhere.example").unwrap();
        assert!(run(&mut stack, &mut world, &mut now, 2000, |s| s.lookup.as_ref().is_some_and(|l| l.result.is_some())));
        assert_eq!(stack.dns_result(), Some(Err(DnsError::NotFound)));
        assert_eq!(stack.dns_start(now, "not a name"), Err(DnsError::Unaskable));
    }

    #[test]
    fn a_lookup_the_server_ignores_is_asked_again_and_then_fails() {
        let (mut stack, mut world, mut now) = bound();
        world.silent_dns = true;
        stack.dns_start(now, "example.com").unwrap();
        assert!(run(&mut stack, &mut world, &mut now, 20_000, |s| s.lookup.as_ref().is_some_and(|l| l.result.is_some())));
        assert_eq!(stack.dns_result(), Some(Err(DnsError::Failed)));
    }

    #[test]
    fn an_answer_from_the_wrong_place_or_to_the_wrong_question_is_not_believed() {
        let (mut stack, mut world, mut now) = bound();
        world.silent_dns = true;
        stack.dns_start(now, "example.com").unwrap();
        let port = stack.lookup.as_ref().unwrap().port;
        let id = stack.lookup.as_ref().unwrap().id;
        // A forgery from another address, with the right id.
        let mut lie = dns::query(id, "example.com").unwrap();
        lie[2] = 0x81;
        lie[3] = 0x80;
        lie[6..8].copy_from_slice(&[0, 1]);
        lie.extend_from_slice(&[0xc0, 12, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 6, 6, 6, 6]);
        let from_elsewhere = wire::udp([6, 6, 6, 6], MY_IP, 53, port, &lie);
        stack.input(now, &world.ip(wire::PROTO_UDP, [6, 6, 6, 6], MY_IP, &from_elsewhere));
        // The right server, the wrong id.
        let mut wrong = lie.clone();
        wrong[1] ^= 1;
        let wrong_id = wire::udp(DNS, MY_IP, 53, port, &wrong);
        stack.input(now, &world.ip(wire::PROTO_UDP, DNS, MY_IP, &wrong_id));
        assert_eq!(stack.dns_result(), None);
        run(&mut stack, &mut world, &mut now, 100, |_| false);
        assert!(stack.lookup.as_ref().unwrap().result.is_none());
    }

    /// Fetch `url` through the stack, as the driver does: open, send the
    /// request, read until the other end closes.
    fn fetch(stack: &mut Stack, world: &mut World, now: &mut u64) -> Vec<u8> {
        assert!(stack.tcp_open(*now, SITE, 80));
        let request = http::request(&http::parse_url("example.com/").unwrap());
        assert!(run(stack, world, now, 5000, |s| s.tcp().unwrap().can_write()));
        assert_eq!(stack.tcp().unwrap().write(request.as_bytes()), request.len());
        let mut got = Vec::new();
        assert!(run(stack, world, now, 20_000, |s| {
            let t = s.tcp().unwrap();
            got.extend(t.read());
            t.eof()
        }));
        stack.tcp().unwrap().close();
        assert!(run(stack, world, now, 5000, |s| s.tcp().unwrap().is_closed()));
        got
    }

    #[test]
    fn a_page_is_fetched_over_tcp_and_the_connection_closes_cleanly() {
        let (mut stack, mut world, mut now) = bound();
        let raw = fetch(&mut stack, &mut world, &mut now);
        assert!(world.request_seen.starts_with(b"GET / HTTP/1.0\r\nHost: example.com\r\n"));
        let head = http::parse_head(&raw).unwrap().unwrap();
        assert_eq!(head.status, 200);
        assert_eq!(&raw[head.len..], PAGE);
        assert!(http::is_complete(&head, &raw[head.len..]));
        assert_eq!(stack.tcp().unwrap().error(), None);
    }

    #[test]
    fn a_chunked_page_is_fetched_and_joined() {
        let (mut stack, mut world, mut now) = bound();
        world.chunked = true;
        let raw = fetch(&mut stack, &mut world, &mut now);
        let head = http::parse_head(&raw).unwrap().unwrap();
        assert!(head.chunked);
        let (body, done) = http::dechunk(&raw[head.len..]).unwrap();
        assert!(done);
        assert_eq!(body, PAGE);
    }

    #[test]
    fn a_lost_frame_in_a_fetch_is_sent_again_and_the_page_still_arrives() {
        let (mut stack, mut world, mut now) = bound();
        // The first two frames of the exchange are the ARP for the
        // gateway... which is already known; so these are the SYN and its
        // retransmission.
        world.lose = 1;
        let raw = fetch(&mut stack, &mut world, &mut now);
        let head = http::parse_head(&raw).unwrap().unwrap();
        assert_eq!(&raw[head.len..], PAGE);
        assert_eq!(world.lost, 1);
    }

    #[test]
    fn a_connection_to_nowhere_times_out_and_dropping_it_is_quiet() {
        let (mut stack, mut world, mut now) = bound();
        world.lose = 10_000;
        assert!(stack.tcp_open(now, SITE, 80));
        assert!(run(&mut stack, &mut world, &mut now, 200_000, |s| s.tcp().unwrap().is_closed()));
        assert_eq!(stack.tcp().unwrap().error(), Some(tcp::Error::Timeout));
        stack.tcp_drop(now);
        assert!(stack.tcp().is_none());
        assert!(stack.next_frame().is_none());
    }

    #[test]
    fn dropping_a_live_connection_resets_it_and_a_new_one_gets_a_new_port() {
        let (mut stack, mut world, mut now) = bound();
        stack.tcp_open(now, SITE, 80);
        let first_port = stack.tcp().unwrap().local_port;
        assert!(run(&mut stack, &mut world, &mut now, 2000, |s| s.tcp().unwrap().can_write()));
        stack.tcp_drop(now);
        let reset = stack.next_frame().unwrap();
        let ip = wire::parse_ipv4(wire::parse_frame(&reset).unwrap().payload).unwrap();
        let seg = wire::parse_tcp(MY_IP, SITE, ip.payload).unwrap();
        assert_ne!(seg.flags & flag::RST, 0);
        stack.tcp_open(now, SITE, 80);
        assert_ne!(stack.tcp().unwrap().local_port, first_port);
    }
}
