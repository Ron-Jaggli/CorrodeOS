//! DHCP, the client's half (RFC 2131): ask for an address, take the first
//! offer, ask for it by name, and read what the server says it is.
//!
//! Four messages in all -- discover, offer, request, acknowledgement -- and
//! one options area to read. The leases a virtual network hands out are
//! long, so there is no renewal: a guest that outlives its lease is a
//! problem for a later, longer-lived guest.

use alloc::vec::Vec;

use crate::{Ip, Mac};

pub const SERVER_PORT: u16 = 67;
pub const CLIENT_PORT: u16 = 68;

pub const DISCOVER: u8 = 1;
pub const OFFER: u8 = 2;
pub const REQUEST: u8 = 3;
pub const ACK: u8 = 5;
pub const NAK: u8 = 6;

const MAGIC: [u8; 4] = [99, 130, 83, 99];

const OPT_MASK: u8 = 1;
const OPT_ROUTER: u8 = 3;
const OPT_DNS: u8 = 6;
const OPT_REQUESTED: u8 = 50;
const OPT_LEASE: u8 = 51;
const OPT_TYPE: u8 = 53;
const OPT_SERVER: u8 = 54;
const OPT_PARAMS: u8 = 55;
const OPT_END: u8 = 255;

/// What a server said, as much of it as is used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reply {
    pub kind: u8,
    pub xid: u32,
    /// "Your address."
    pub ip: Ip,
    pub server: Option<Ip>,
    pub mask: Option<Ip>,
    pub router: Option<Ip>,
    pub dns: Option<Ip>,
    pub lease_s: Option<u32>,
}

fn message(xid: u32, mac: Mac, kind: u8, extra: &[(u8, &[u8])]) -> Vec<u8> {
    let mut out = alloc::vec![0u8; 236];
    out[0] = 1; // a request from a client
    out[1] = 1; // Ethernet
    out[2] = 6;
    out[4..8].copy_from_slice(&xid.to_be_bytes());
    // Ask for the answer to be broadcast: this host has no address to be
    // sent one at yet.
    out[10] = 0x80;
    out[28..34].copy_from_slice(&mac);
    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&[OPT_TYPE, 1, kind]);
    for (code, data) in extra {
        out.push(*code);
        out.push(data.len() as u8);
        out.extend_from_slice(data);
    }
    out.extend_from_slice(&[OPT_PARAMS, 3, OPT_MASK, OPT_ROUTER, OPT_DNS]);
    out.push(OPT_END);
    out
}

pub fn discover(xid: u32, mac: Mac) -> Vec<u8> {
    message(xid, mac, DISCOVER, &[])
}

/// Ask for `ip`, which `server` offered.
pub fn request(xid: u32, mac: Mac, ip: Ip, server: Ip) -> Vec<u8> {
    message(xid, mac, REQUEST, &[(OPT_REQUESTED, &ip), (OPT_SERVER, &server)])
}

/// Read a server's message, if it is one for this transaction's client.
pub fn parse(bytes: &[u8], mac: Mac) -> Option<Reply> {
    if bytes.len() < 240 || bytes[0] != 2 || bytes[236..240] != MAGIC || bytes[28..34] != mac {
        return None;
    }
    let mut reply = Reply {
        xid: u32::from_be_bytes(bytes[4..8].try_into().ok()?),
        ip: bytes[16..20].try_into().ok()?,
        ..Reply::default()
    };
    let mut options = &bytes[240..];
    while let Some((&code, rest)) = options.split_first() {
        match code {
            0 => options = rest,
            OPT_END => break,
            _ => {
                let len = *rest.first()? as usize;
                let data = rest.get(1..1 + len)?;
                let first = || -> Option<Ip> { data.get(..4)?.try_into().ok() };
                match code {
                    OPT_TYPE => reply.kind = *data.first()?,
                    OPT_SERVER => reply.server = first(),
                    OPT_MASK => reply.mask = first(),
                    OPT_ROUTER => reply.router = first(),
                    OPT_DNS => reply.dns = first(),
                    OPT_LEASE => reply.lease_s = Some(u32::from_be_bytes(data.get(..4)?.try_into().ok()?)),
                    _ => {}
                }
                options = &rest[1 + len..];
            }
        }
    }
    (reply.kind != 0).then_some(reply)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAC: Mac = [0x52, 0x54, 0x00, 0x12, 0x34, 0x56];

    /// What QEMU's built-in server says, as it says it.
    fn server_says(kind: u8, xid: u32) -> Vec<u8> {
        let mut out = alloc::vec![0u8; 236];
        out[0] = 2;
        out[1] = 1;
        out[2] = 6;
        out[4..8].copy_from_slice(&xid.to_be_bytes());
        out[16..20].copy_from_slice(&[10, 0, 2, 15]);
        out[28..34].copy_from_slice(&MAC);
        out.extend_from_slice(&MAGIC);
        out.extend_from_slice(&[OPT_TYPE, 1, kind]);
        out.extend_from_slice(&[OPT_SERVER, 4, 10, 0, 2, 2]);
        out.extend_from_slice(&[OPT_LEASE, 4, 0, 0, 0x0e, 0x10]);
        out.extend_from_slice(&[OPT_MASK, 4, 255, 255, 255, 0]);
        out.extend_from_slice(&[OPT_ROUTER, 4, 10, 0, 2, 2]);
        // Two name servers: the first is the one used.
        out.extend_from_slice(&[OPT_DNS, 8, 10, 0, 2, 3, 10, 0, 2, 4]);
        out.extend_from_slice(&[0, 0, OPT_END]);
        out
    }

    #[test]
    fn a_discover_names_the_client_and_asks_for_a_broadcast_answer() {
        let bytes = discover(0xdead_beef, MAC);
        assert_eq!(bytes[0], 1);
        assert_eq!(&bytes[4..8], &[0xde, 0xad, 0xbe, 0xef]);
        assert_eq!(bytes[10], 0x80);
        assert_eq!(&bytes[28..34], &MAC);
        assert_eq!(&bytes[236..240], &MAGIC);
        assert_eq!(&bytes[240..243], &[OPT_TYPE, 1, DISCOVER]);
        assert_eq!(*bytes.last().unwrap(), OPT_END);
    }

    #[test]
    fn a_request_asks_for_the_address_offered_by_the_server_that_offered_it() {
        let bytes = request(1, MAC, [10, 0, 2, 15], [10, 0, 2, 2]);
        let text = &bytes[240..];
        assert!(text.windows(6).any(|w| w == [OPT_REQUESTED, 4, 10, 0, 2, 15]));
        assert!(text.windows(6).any(|w| w == [OPT_SERVER, 4, 10, 0, 2, 2]));
        assert_eq!(&text[..3], &[OPT_TYPE, 1, REQUEST]);
    }

    #[test]
    fn an_offer_is_read_for_everything_that_is_used() {
        let reply = parse(&server_says(OFFER, 77), MAC).unwrap();
        assert_eq!(reply.kind, OFFER);
        assert_eq!(reply.xid, 77);
        assert_eq!(reply.ip, [10, 0, 2, 15]);
        assert_eq!(reply.server, Some([10, 0, 2, 2]));
        assert_eq!(reply.mask, Some([255, 255, 255, 0]));
        assert_eq!(reply.router, Some([10, 0, 2, 2]));
        assert_eq!(reply.dns, Some([10, 0, 2, 3]));
        assert_eq!(reply.lease_s, Some(3600));
    }

    #[test]
    fn what_is_not_for_this_client_or_not_a_reply_or_cut_short_is_refused() {
        assert!(parse(&server_says(OFFER, 1), [9; 6]).is_none());
        let mut request_side = server_says(OFFER, 1);
        request_side[0] = 1;
        assert!(parse(&request_side, MAC).is_none());
        let mut no_magic = server_says(OFFER, 1);
        no_magic[236] = 0;
        assert!(parse(&no_magic, MAC).is_none());
        let whole = server_says(OFFER, 1);
        // An option that runs off the end is not guessed at, and is not a
        // panic either.
        for cut in 240..whole.len() {
            let _ = parse(&whole[..cut], MAC);
        }
        assert!(parse(&whole[..whole.len() - 12], MAC).is_none());
        let mut no_type = server_says(OFFER, 1);
        no_type[242] = 0;
        no_type[240] = 0;
        no_type[241] = 0;
        assert!(parse(&no_type, MAC).is_none());
        assert!(parse(&[], MAC).is_none());
    }

    #[test]
    fn a_nak_is_read_as_one() {
        assert_eq!(parse(&server_says(NAK, 1), MAC).unwrap().kind, NAK);
    }
}
