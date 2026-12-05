//! The message queues: layouts against OpenRM's headers, a loopback "GSP"
//! that answers, the ring wrapping round, and what is refused. The loopback
//! is this same code on the other side; it shows the two halves agree with
//! each other and with our reading of the references, not with GSP-RM.

use crate::c_layout;
use crate::msgq::{self, element, tx, Endpoint, Error, Message, Side, MSGQ_NUM_PAGES, PAGE, SHARED_LEN};

const FUNCTION_SET_SYSTEM_INFO: u32 = 72;

fn region() -> Vec<u8> {
    let mut mem = vec![0xee; SHARED_LEN];
    msgq::init(&mut mem, 0x1_0070_0000).unwrap();
    msgq::init_gsp_side(&mut mem).unwrap();
    mem
}

fn payload(len: usize, seed: u8) -> Vec<u8> {
    (0..len).map(|i| (i as u8).wrapping_mul(31).wrapping_add(seed)).collect()
}

#[test]
fn layouts_match_openrm() {
    let (Some(element_h), Some(rpc_h), Some(msgq_h)) = (
        c_layout::ref_ogkm("src/nvidia/inc/kernel/gpu/gsp/message_queue_priv.h"),
        c_layout::ref_ogkm("src/nvidia/generated/g_rpc-message-header.h"),
        c_layout::ref_ogkm("src/common/shared/msgq/inc/msgq/msgq_priv.h"),
    ) else {
        return;
    };
    let rpc = c_layout::typedefs(&rpc_h).unwrap();
    let header = rpc["rpc_message_header_v"].clone();
    assert_eq!(header.size, element::RPC_HEADER_LEN);
    for (name, at) in [
        ("header_version", element::HEADER_VERSION),
        ("signature", element::SIGNATURE),
        ("length", element::LENGTH),
        ("function", element::FUNCTION),
        ("rpc_result", element::RPC_RESULT),
        ("rpc_result_private", element::RPC_RESULT_PRIVATE),
        ("sequence", element::SEQUENCE),
        ("u", element::SPARE),
    ] {
        assert_eq!(header.offset(name).map(|o| o + element::RPC), Some(at), "{name}");
    }
    let all = c_layout::typedefs_with(&element_h, rpc.clone()).unwrap();
    let e = &all["GSP_MSG_QUEUE_ELEMENT"];
    assert_eq!(e.size, element::LEN);
    for (name, at) in [
        ("authTagBuffer", element::AUTH_TAG),
        ("aadBuffer", element::AAD),
        ("checkSum", element::CHECKSUM),
        ("seqNum", element::SEQ_NUM),
        ("elemCount", element::ELEM_COUNT),
        ("rpc", element::RPC),
        ("rpc.length", element::LENGTH),
        ("rpc.function", element::FUNCTION),
    ] {
        assert_eq!(e.offset(name), Some(at), "{name}");
    }
    let q = c_layout::typedefs(&msgq_h).unwrap();
    let txh = &q["msgqTxHeader"];
    assert_eq!(txh.size, tx::LEN);
    for (name, at) in [
        ("version", tx::VERSION),
        ("size", tx::SIZE),
        ("msgSize", tx::MSG_SIZE),
        ("msgCount", tx::MSG_COUNT),
        ("writePtr", tx::WRITE_PTR),
        ("flags", tx::FLAGS),
        ("rxHdrOff", tx::RX_HDR_OFF),
        ("entryOff", tx::ENTRY_OFF),
    ] {
        assert_eq!(txh.offset(name), Some(at), "{name}");
    }
    assert_eq!(q["msgqRxHeader"].size, 4);
    eprintln!(
        "GSP_MSG_QUEUE_ELEMENT {} bytes, rpc_message_header_v {}, msgqTxHeader {}: offsets as ref-ogkm's headers give",
        e.size, header.size, txh.size
    );
}

#[test]
fn the_region_is_laid_out_as_nova_lays_it_out() {
    let mem = region();
    assert_eq!(SHARED_LEN, 129 * PAGE);
    assert_eq!((msgq::CMDQ_OFFSET, msgq::STATQ_OFFSET), (0x1000, 0x41000));
    // The page table maps the region's own pages in order.
    for i in [0, 1, 128] {
        let pte = u64::from_le_bytes(mem[i * 8..i * 8 + 8].try_into().unwrap());
        assert_eq!(pte, 0x1_0070_0000 + (i * PAGE) as u64);
    }
    assert!(mem[129 * 8..PAGE].iter().all(|b| *b == 0));
    let word = |at: usize| u32::from_le_bytes(mem[at..at + 4].try_into().unwrap());
    let q = msgq::CPUQ;
    assert_eq!(
        [
            word(q + tx::VERSION),
            word(q + tx::SIZE),
            word(q + tx::MSG_SIZE),
            word(q + tx::MSG_COUNT),
            word(q + tx::WRITE_PTR),
            word(q + tx::FLAGS),
            word(q + tx::RX_HDR_OFF),
            word(q + tx::ENTRY_OFF),
        ],
        [0, 0x40000, 0x1000, 63, 0, 1, 32, 0x1000]
    );
    assert_eq!(msgq::init(&mut [0u8; 100], 0), Err(Error::WrongMemory));
}

#[test]
fn the_checksum_is_openrm_s_word_xor_and_sums_a_message_to_zero() {
    // _checkSum32: XOR of 64-bit little-endian words, then hi ^ lo.
    let bytes: Vec<u8> = (0..40u8).collect();
    let words = bytes
        .chunks(8)
        .map(|c| u64::from_le_bytes(c.try_into().unwrap()))
        .fold(0, |a, w| a ^ w);
    assert_eq!(msgq::checksum(bytes.iter().copied()), (words >> 32) as u32 ^ words as u32);
    assert_eq!(msgq::checksum([]), 0);
    // A message in the ring sums to zero with its checksum in place.
    let mut mem = region();
    let mut driver = Endpoint::new(Side::Driver);
    driver.send(&mut mem, FUNCTION_SET_SYSTEM_INFO, &payload(37, 1)).unwrap();
    let start = msgq::CPUQ + PAGE;
    let len = (element::LEN + 37).next_multiple_of(8);
    assert_eq!(msgq::checksum(mem[start..start + len].iter().copied()), 0);
}

#[test]
fn a_loopback_gsp_answers() {
    let mut mem = region();
    let mut driver = Endpoint::new(Side::Driver);
    let mut gsp = Endpoint::new(Side::Gsp);
    let command = payload(0x123, 7);
    assert_eq!(driver.send(&mut mem, FUNCTION_SET_SYSTEM_INFO, &command), Ok(1));
    assert_eq!(gsp.waiting(&mem), Ok(1));

    // The element as sent: headers as Nova and OpenRM fill them.
    let e = msgq::CPUQ + PAGE;
    let word = |at: usize| u32::from_le_bytes(mem[e + at..e + at + 4].try_into().unwrap());
    assert_eq!(mem[e..e + 32], [0; 32]);
    assert_eq!(word(element::SEQ_NUM), 0);
    assert_eq!(word(element::ELEM_COUNT), 1);
    assert_eq!(word(element::HEADER_VERSION), 0x0300_0000);
    assert_eq!(word(element::SIGNATURE), 0x4350_5256);
    assert_eq!(word(element::LENGTH), 32 + 0x123);
    assert_eq!(word(element::FUNCTION), FUNCTION_SET_SYSTEM_INFO);
    assert_eq!(word(element::RPC_RESULT), 0xffff_ffff);
    assert_eq!(word(element::RPC_RESULT_PRIVATE), 0xffff_ffff);

    let mut got = vec![0u8; msgq::PAYLOAD_MAX];
    let message = gsp.receive(&mut mem, &mut got).unwrap();
    assert_eq!(
        message,
        Message {
            function: FUNCTION_SET_SYSTEM_INFO,
            sequence: 0,
            rpc_result: 0xffff_ffff,
            rpc_result_private: 0xffff_ffff,
            len: 0x123,
            elements: 1,
        }
    );
    assert_eq!(&got[..0x123], &command[..]);
    assert_eq!(gsp.waiting(&mem), Ok(0));
    assert_eq!(gsp.receive(&mut mem, &mut got), Err(Error::Empty));

    // It answers on its own queue, results 0, the payload back.
    gsp.send_with_result(&mut mem, FUNCTION_SET_SYSTEM_INFO, 0, &got[..0x123])
        .unwrap();
    let mut back = vec![0u8; 0x123];
    let answer = driver.receive(&mut mem, &mut back).unwrap();
    assert_eq!((answer.function, answer.rpc_result, answer.sequence), (FUNCTION_SET_SYSTEM_INFO, 0, 0));
    assert_eq!(back, command);
    assert_eq!((driver.tx_seq, driver.rx_seq, gsp.tx_seq, gsp.rx_seq), (1, 1, 1, 1));
}

#[test]
fn the_ring_wraps_round_and_the_pointers_stay_below_63() {
    let mut mem = region();
    let mut driver = Endpoint::new(Side::Driver);
    let mut gsp = Endpoint::new(Side::Gsp);
    let mut buffer = vec![0u8; msgq::PAYLOAD_MAX];
    let mut elements = 0u32;
    // Sizes from nothing to the largest, so messages straddle the end of
    // the ring at every offset.
    for n in 0..500usize {
        let len = (n * 997) % (msgq::PAYLOAD_MAX + 1);
        let sent = payload(len, n as u8);
        elements += driver.send(&mut mem, 1000 + n as u32, &sent).unwrap();
        let got = gsp.receive(&mut mem, &mut buffer).unwrap();
        assert_eq!((got.function, got.sequence, got.len), (1000 + n as u32, n as u32, len));
        assert_eq!(&buffer[..len], &sent[..], "message {n}");
        gsp.send_with_result(&mut mem, got.function, 0, &buffer[..len]).unwrap();
        let answer = driver.receive(&mut mem, &mut buffer).unwrap();
        assert_eq!((answer.sequence, answer.len), (n as u32, len));
        assert_eq!(&buffer[..len], &sent[..]);
        for queue in [msgq::CPUQ, msgq::GSPQ] {
            let at = queue + tx::WRITE_PTR;
            let write = u32::from_le_bytes(mem[at..at + 4].try_into().unwrap());
            assert!(write < MSGQ_NUM_PAGES, "write pointer {write}");
        }
    }
    // Round the ring many times over.
    assert!(elements > 20 * MSGQ_NUM_PAGES, "{elements}");
}

#[test]
fn a_full_ring_says_so_and_one_slot_stays_empty() {
    let mut mem = region();
    let mut driver = Endpoint::new(Side::Driver);
    assert_eq!(driver.free(&mem), Ok(62));
    for _ in 0..62 {
        driver.send(&mut mem, 1, &[]).unwrap();
    }
    assert_eq!(driver.free(&mem), Ok(0));
    assert_eq!(driver.send(&mut mem, 1, &[]), Err(Error::Full));
    // A 16-element message does not fit 15 free elements.
    let mut gsp = Endpoint::new(Side::Gsp);
    let mut out = [0u8; 16];
    for _ in 0..15 {
        gsp.receive(&mut mem, &mut out).unwrap();
    }
    assert_eq!(driver.free(&mem), Ok(15));
    assert_eq!(
        driver.send(&mut mem, 1, &vec![0; msgq::PAYLOAD_MAX]),
        Err(Error::Full)
    );
    assert_eq!(driver.send(&mut mem, 1, &vec![0; msgq::PAYLOAD_MAX + 1]), Err(Error::TooLarge));
}

#[test]
fn corrupted_short_and_out_of_order_elements_are_refused_and_left_in_place() {
    let mut good = region();
    let mut driver = Endpoint::new(Side::Driver);
    driver.send(&mut good, 9, &payload(5000, 3)).unwrap(); // two elements
    let e = msgq::CPUQ + PAGE;
    let mut out = vec![0u8; msgq::PAYLOAD_MAX];

    // Every byte of the message, changed: refused, nothing consumed.
    let len = element::LEN + 5000;
    for at in 0..len {
        let mut mem = good.clone();
        mem[e + at] ^= 0x5a;
        let mut gsp = Endpoint::new(Side::Gsp);
        let result = gsp.receive(&mut mem, &mut out);
        assert!(result.is_err(), "byte {at} changed and accepted");
        assert_eq!(gsp.rx_seq, 0);
        assert_eq!(gsp.waiting(&mem), Ok(2));
    }

    let refused = |tweak: &dyn Fn(&mut Vec<u8>), want: Error| {
        let mut mem = good.clone();
        tweak(&mut mem);
        let mut gsp = Endpoint::new(Side::Gsp);
        assert_eq!(gsp.receive(&mut mem, &mut out.clone()), Err(want));
    };
    let set = |mem: &mut Vec<u8>, at: usize, value: u32| mem[at..at + 4].copy_from_slice(&value.to_le_bytes());
    // Only one of its two elements is there yet.
    refused(&|m| set(m, msgq::CPUQ + tx::WRITE_PTR, 1), Error::Short { needs: 2, waiting: 1 });
    // Pointers out of range, either side's.
    refused(&|m| set(m, msgq::CPUQ + tx::WRITE_PTR, 63), Error::BadPointer(63));
    refused(&|m| set(m, msgq::GSPQ + msgq::RX_READ_PTR, 0xffff_ffff), Error::BadPointer(0xffff_ffff));
    // Lengths shorter than the headers, longer than 16 elements, and
    // wrapping u32: refused before the checksum is read.
    refused(&|m| set(m, e + element::LENGTH, 31), Error::BadLength(31));
    refused(&|m| set(m, e + element::LENGTH, 16 * 4096), Error::BadLength(16 * 4096));
    refused(&|m| set(m, e + element::LENGTH, u32::MAX), Error::BadLength(u32::MAX));
    refused(&|m| set(m, e + element::ELEM_COUNT, 1), Error::BadElementCount(1));
    // Nothing there.
    let mut empty = region();
    assert_eq!(Endpoint::new(Side::Gsp).receive(&mut empty, &mut out), Err(Error::Empty));
    // A buffer too small: refused, still there.
    let mut mem = good.clone();
    let mut gsp = Endpoint::new(Side::Gsp);
    assert_eq!(gsp.receive(&mut mem, &mut [0u8; 4999]), Err(Error::BufferTooSmall(5000)));
    assert!(gsp.receive(&mut mem, &mut out).is_ok());
    // Out of order: a receiver expecting sequence 1 refuses 0.
    let mut mem = good.clone();
    let mut late = Endpoint::new(Side::Gsp);
    late.rx_seq = 1;
    assert_eq!(late.receive(&mut mem, &mut out), Err(Error::BadSequence { got: 0, want: 1 }));
    // The wrong size of region.
    assert_eq!(gsp.receive(&mut [0u8; 64], &mut out), Err(Error::WrongMemory));
}

#[test]
fn whatever_the_other_side_writes_nothing_panics() {
    let mut out = vec![0u8; msgq::PAYLOAD_MAX];
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for _ in 0..300 {
        let mut mem = region();
        // Garbage pointers and garbage in the first two ring pages.
        let w = (next() % 70) as u32;
        mem[msgq::CPUQ + tx::WRITE_PTR..][..4].copy_from_slice(&w.to_le_bytes());
        for i in 0..2 * PAGE {
            mem[msgq::CPUQ + PAGE + i] = next() as u8;
        }
        let mut gsp = Endpoint::new(Side::Gsp);
        let _ = gsp.receive(&mut mem, &mut out);
        let _ = gsp.waiting(&mem);
    }
}
