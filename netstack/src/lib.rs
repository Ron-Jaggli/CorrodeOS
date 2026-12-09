//! A network stack, small enough to read: Ethernet, ARP, IPv4, ICMP echo,
//! UDP, DHCP, DNS, TCP and HTTP/1.0, for a client that asks the questions.
//!
//! Like `corrode-pci` and `corrode-virtio`, this crate touches no machine.
//! It is bytes in and bytes out: the driver hands it every frame the card
//! received and a clock, and takes from it every frame to send. That is what
//! lets the build host test all of it -- the wire formats against bytes
//! written out by hand, the TCP state machine against a peer played in the
//! test -- without a card, a guest or a network.
//!
//! What it does not do, on purpose: listen (nothing here accepts a
//! connection), fragment or reassemble IP, speak IPv6, or encrypt. `https`
//! needs TLS, which is its own project; a client built here says so rather
//! than pretend.
//!
//! Layouts are from RFC 791 (IPv4), 792 (ICMP), 768 (UDP), 793 and 9293
//! (TCP), 826 (ARP), 2131 (DHCP), 1035 (DNS) and 1945 (HTTP/1.0).

#![cfg_attr(not(test), no_std)]

extern crate alloc;

pub mod dhcp;
pub mod dns;
pub mod http;
pub mod stack;
pub mod tcp;
pub mod wire;

/// A hardware address.
pub type Mac = [u8; 6];
/// An IPv4 address.
pub type Ip = [u8; 4];

/// Write an address the usual way.
pub fn dotted(ip: Ip) -> alloc::string::String {
    alloc::format!("{}.{}.{}.{}", ip[0], ip[1], ip[2], ip[3])
}

/// Read `a.b.c.d`, and nothing else: four numbers, each up to 255.
pub fn parse_ip(text: &str) -> Option<Ip> {
    let mut ip = [0u8; 4];
    let mut parts = text.split('.');
    for byte in &mut ip {
        let part = parts.next()?;
        if part.is_empty() || part.len() > 3 || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        *byte = part.parse().ok()?;
    }
    parts.next().is_none().then_some(ip)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_read_and_write() {
        assert_eq!(parse_ip("10.0.2.15"), Some([10, 0, 2, 15]));
        assert_eq!(dotted([10, 0, 2, 2]), "10.0.2.2");
        for bad in ["", "1.2.3", "1.2.3.4.5", "256.1.1.1", "1..2.3", "a.b.c.d", "1.2.3.-4", "1.2.3.4 "] {
            assert_eq!(parse_ip(bad), None, "{bad:?}");
        }
    }
}
