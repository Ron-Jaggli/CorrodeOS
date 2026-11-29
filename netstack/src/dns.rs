//! DNS, the resolver's half (RFC 1035): ask a name server for a host's
//! IPv4 address and read the answer.
//!
//! One question, type A, class IN, with recursion asked for -- the server
//! does the walking. The answer is a list of records in which the names are
//! compressed: a two-byte pointer back into the message. Following those
//! pointers is the only place a malicious answer can hurt, so they are
//! followed a bounded number of times and only backwards.

use alloc::vec::Vec;

use crate::Ip;

pub const PORT: u16 = 53;

const TYPE_A: u16 = 1;
const CLASS_IN: u16 = 1;

/// Why a name did not become an address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The server said there is no such name, or no address for it.
    NotFound,
    /// The server could not or would not answer.
    Server,
    /// What came back was not an answer to this question.
    Garbled,
}

/// A name that can be asked: labels of 1 to 63 letters, digits and hyphens
/// (and underscores, which real names have) that do not start or end with a
/// hyphen, at most 253 characters, no empty labels. A trailing dot is allowed and dropped.
pub fn valid_name(name: &str) -> bool {
    let name = name.strip_suffix('.').unwrap_or(name);
    !name.is_empty()
        && name.len() <= 253
        && name.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        })
}

pub fn query(id: u16, name: &str) -> Option<Vec<u8>> {
    if !valid_name(name) {
        return None;
    }
    let mut out = Vec::with_capacity(18 + name.len());
    out.extend_from_slice(&id.to_be_bytes());
    // Recursion desired; one question.
    out.extend_from_slice(&[0x01, 0x00, 0, 1, 0, 0, 0, 0, 0, 0]);
    for label in name.strip_suffix('.').unwrap_or(name).split('.') {
        out.push(label.len() as u8);
        out.extend_from_slice(label.as_bytes());
    }
    out.push(0);
    out.extend_from_slice(&TYPE_A.to_be_bytes());
    out.extend_from_slice(&CLASS_IN.to_be_bytes());
    Some(out)
}

/// Step over the name at `at`, and say where what follows it starts.
fn skip_name(msg: &[u8], mut at: usize) -> Option<usize> {
    loop {
        let len = *msg.get(at)? as usize;
        match len & 0xc0 {
            0 if len == 0 => return Some(at + 1),
            0 => at += 1 + len,
            // A pointer ends the name, two bytes long.
            0xc0 => {
                msg.get(at + 1)?;
                return Some(at + 2);
            }
            _ => return None,
        }
    }
}

/// The first address in an answer to `query(id, ..)`.
pub fn parse(id: u16, msg: &[u8]) -> Result<Ip, Failure> {
    if msg.len() < 12 || u16::from_be_bytes([msg[0], msg[1]]) != id || msg[2] & 0x80 == 0 {
        return Err(Failure::Garbled);
    }
    match msg[3] & 15 {
        0 => {}
        3 => return Err(Failure::NotFound),
        _ => return Err(Failure::Server),
    }
    let questions = u16::from_be_bytes([msg[4], msg[5]]) as usize;
    let answers = u16::from_be_bytes([msg[6], msg[7]]) as usize;
    let mut at = 12;
    for _ in 0..questions {
        at = skip_name(msg, at).ok_or(Failure::Garbled)? + 4;
    }
    for _ in 0..answers {
        at = skip_name(msg, at).ok_or(Failure::Garbled)?;
        let fixed = msg.get(at..at + 10).ok_or(Failure::Garbled)?;
        let kind = u16::from_be_bytes([fixed[0], fixed[1]]);
        let class = u16::from_be_bytes([fixed[2], fixed[3]]);
        let len = u16::from_be_bytes([fixed[8], fixed[9]]) as usize;
        let data = msg.get(at + 10..at + 10 + len).ok_or(Failure::Garbled)?;
        if kind == TYPE_A && class == CLASS_IN && len == 4 {
            return Ok([data[0], data[1], data[2], data[3]]);
        }
        at += 10 + len;
    }
    // An answer with nothing of type A: the name exists and has no address.
    Err(Failure::NotFound)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_is_a_header_a_name_in_labels_and_a_type() {
        let bytes = query(0x1234, "example.com").unwrap();
        assert_eq!(&bytes[..4], &[0x12, 0x34, 0x01, 0x00]);
        assert_eq!(&bytes[4..6], &[0, 1]);
        assert_eq!(&bytes[12..], b"\x07example\x03com\x00\x00\x01\x00\x01");
        assert_eq!(query(1, "example.com.").unwrap(), query(1, "example.com").unwrap().clone());
    }

    #[test]
    fn names_that_cannot_be_asked_are_not() {
        let long_label = "a".repeat(64);
        let long_name = ["a"; 130].join(".");
        for bad in ["", ".", "a..b", "-.", "a b", "exa\u{e9}mple.com", long_label.as_str(), long_name.as_str()] {
            assert!(query(1, bad).is_none(), "{bad:?}");
        }
        assert!(valid_name("a-b.c_d.e1"));
    }

    /// An answer as a server writes it: the question echoed, then a CNAME
    /// and an A record whose names are pointers back to the question.
    fn answer(id: u16, rcode: u8) -> Vec<u8> {
        let mut out = query(id, "www.example.com").unwrap();
        out[2] = 0x81;
        out[3] = 0x80 | rcode;
        out[6..8].copy_from_slice(&[0, 2]);
        // CNAME www.example.com -> host.example.com ("host" then a pointer).
        out.extend_from_slice(&[0xc0, 12, 0, 5, 0, 1, 0, 0, 0, 60, 0, 7]);
        let host = out.len() as u8;
        out.extend_from_slice(&[4, b'h', b'o', b's', b't', 0xc0, 16]);
        // host.example.com A 93.184.216.34, named by a pointer to the
        // CNAME's data.
        out.extend_from_slice(&[0xc0, host, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 93, 184, 216, 34]);
        out
    }

    #[test]
    fn the_first_a_record_is_the_answer_after_a_cname_and_compressed_names() {
        assert_eq!(parse(9, &answer(9, 0)), Ok([93, 184, 216, 34]));
    }

    #[test]
    fn a_name_that_does_not_exist_is_not_found_and_a_broken_server_is_a_server() {
        assert_eq!(parse(9, &answer(9, 3)), Err(Failure::NotFound));
        assert_eq!(parse(9, &answer(9, 2)), Err(Failure::Server));
        assert_eq!(parse(9, &answer(9, 5)), Err(Failure::Server));
    }

    #[test]
    fn an_answer_to_another_question_or_not_an_answer_or_cut_short_is_garbled() {
        assert_eq!(parse(10, &answer(9, 0)), Err(Failure::Garbled));
        let mut asked = answer(9, 0);
        asked[2] = 0x01; // the response bit clear: this is a query
        assert_eq!(parse(9, &asked), Err(Failure::Garbled));
        let whole = answer(9, 0);
        for cut in [0, 5, 11, whole.len() - 3] {
            assert_eq!(parse(9, &whole[..cut]), Err(Failure::Garbled), "cut at {cut}");
        }
    }

    #[test]
    fn an_answer_with_no_address_in_it_is_not_found() {
        let mut bytes = query(9, "example.com").unwrap();
        bytes[2] = 0x81;
        bytes[3] = 0x80;
        assert_eq!(parse(9, &bytes), Err(Failure::NotFound));
    }

    #[test]
    fn a_pointer_cannot_loop_the_parser() {
        // Skipping a name never follows a pointer, so one that points at
        // itself is two bytes and no more.
        let mut bytes = query(9, "a.b").unwrap();
        bytes[2] = 0x81;
        bytes[3] = 0x80;
        bytes[6..8].copy_from_slice(&[0, 1]);
        let own = bytes.len() as u8;
        bytes.extend_from_slice(&[0xc0, own, 0, 1, 0, 1, 0, 0, 0, 1, 0, 4, 1, 2, 3, 4]);
        assert_eq!(parse(9, &bytes), Ok([1, 2, 3, 4]));
    }
}
