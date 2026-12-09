//! The GSP's message queues: how the driver and GSP-RM talk once it runs.
//!
//! **Written, never run on a card.** One region of system memory, shared:
//!
//! ```text
//!   page 0        page table: the region's own pages, one entry each
//!   CPU queue     a header page (msgqTxHeader, then msgqRxHeader), then
//!                 63 pages of ring -- the driver writes commands here
//!   GSP queue     the same -- GSP-RM writes its messages here
//! ```
//!
//! A message is one or more 4 KiB elements: a `GSP_MSG_QUEUE_ELEMENT`
//! (authentication tag and AAD, a checksum, a sequence number, how many
//! elements) and an `rpc_message_header_v` (version, signature, length,
//! function, results), then the payload. Each queue's writer moves its own
//! write pointer; its reader's read pointer lives in the *other* queue's
//! receive header, so each side only ever writes its own queue.
//!
//! Sources: Nova v6.19 `gsp/cmdq.rs` (`GspMem`, `Msgq`, `DmaGspMem`,
//! `Cmdq::send_command`, `wait_for_msg`, `calculate_checksum`) and
//! `gsp/fw.rs` (`MsgqTxHeader::new`, `GspMsgElement::init`,
//! `rpc_message_header_v::init`) -- Nova v6.18 has no queues; OpenRM
//! `message_queue_priv.h` (`GSP_MSG_QUEUE_ELEMENT`, the size limits,
//! `_checkSum32`), `msgq_priv.h` (`msgqTxHeader`, `msgqRxHeader`), `msgq.c`
//! (free space, pointer wrap), `message_queue_cpu.c` (`GspMsgQueueSendCommand`,
//! `GspMsgQueueReceiveStatus`: the length, checksum and sequence checks),
//! `g_rpc-message-header.h` and `rpc_headers.h`.
//!
//! **Where they disagree:** Nova v6.19's `advance_cpu_write_ptr` wraps with
//! `& MSGQ_NUM_PAGES` -- 0x3f, a mask -- while every read of a pointer, and
//! OpenRM's `msgqTxSubmitBuffers`, wrap modulo the 63 pages. After slot 62
//! the mask stores 63, which OpenRM's reader (`msgqRxGetReadAvailable`)
//! treats as no message at all. This follows OpenRM: modulo 63 throughout,
//! and a pointer of 63 or more read from the other side is refused.
//!
//! Everything works on the shared region as a byte slice and checks every
//! offset; whatever the other side wrote, a bad element is an error, not a
//! panic, and is left unconsumed.

use crate::u32_at;

pub const PAGE: usize = 4096;
/// `MSGQ_NUM_PAGES`: pages of ring in each queue.
pub const MSGQ_NUM_PAGES: u32 = 0x3f;
/// One queue: a page of headers and the ring.
pub const MSGQ_LEN: usize = PAGE * (1 + MSGQ_NUM_PAGES as usize);
/// The whole region: the page-table page and two queues.
pub const SHARED_LEN: usize = PAGE + 2 * MSGQ_LEN;
/// Page-table entries: one per page of the region (`Cmdq::NUM_PTES`).
pub const NUM_PTES: usize = SHARED_LEN / PAGE;
/// Where each queue starts in the region.
pub const CPUQ: usize = PAGE;
pub const GSPQ: usize = PAGE + MSGQ_LEN;
/// `MESSAGE_QUEUE_INIT_ARGUMENTS`' `cmdQueueOffset` and `statQueueOffset`
/// as Nova computes them (`Cmdq::CMDQ_OFFSET`, `STATQ_OFFSET`): each
/// queue's ring, counted from the end of the page table.
pub const CMDQ_OFFSET: usize = CPUQ + PAGE - CPUQ;
pub const STATQ_OFFSET: usize = GSPQ + PAGE - CPUQ;

/// `msgqTxHeader`, at the start of a queue.
pub mod tx {
    pub const VERSION: usize = 0;
    pub const SIZE: usize = 4;
    pub const MSG_SIZE: usize = 8;
    pub const MSG_COUNT: usize = 12;
    pub const WRITE_PTR: usize = 16;
    pub const FLAGS: usize = 20;
    pub const RX_HDR_OFF: usize = 24;
    pub const ENTRY_OFF: usize = 28;
    pub const LEN: usize = 32;
}
/// `msgqRxHeader`, right after the TX header (`rxHdrOff`).
pub const RX_READ_PTR: usize = tx::LEN;

/// `GSP_MSG_QUEUE_ELEMENT` and the `rpc_message_header_v` inside it.
pub mod element {
    pub const AUTH_TAG: usize = 0;
    pub const AAD: usize = 16;
    pub const CHECKSUM: usize = 32;
    pub const SEQ_NUM: usize = 36;
    pub const ELEM_COUNT: usize = 40;
    /// `GSP_MSG_QUEUE_ELEMENT_HDR_SIZE`: `rpc` is 8-aligned, after 4 bytes
    /// of padding.
    pub const RPC: usize = 48;
    pub const HEADER_VERSION: usize = RPC;
    pub const SIGNATURE: usize = RPC + 4;
    pub const LENGTH: usize = RPC + 8;
    pub const FUNCTION: usize = RPC + 12;
    pub const RPC_RESULT: usize = RPC + 16;
    pub const RPC_RESULT_PRIVATE: usize = RPC + 20;
    pub const SEQUENCE: usize = RPC + 24;
    pub const SPARE: usize = RPC + 28;
    /// `sizeof(rpc_message_header_v)`.
    pub const RPC_HEADER_LEN: usize = 32;
    /// `sizeof(GSP_MSG_QUEUE_ELEMENT)`: where the payload starts.
    pub const LEN: usize = RPC + RPC_HEADER_LEN;
}

/// `GSP_MSG_QUEUE_ELEMENT_SIZE_MAX`: a message is at most 16 elements.
pub const ELEMENT_SIZE_MAX: usize = 16 * PAGE;
/// The most payload one message can carry.
pub const PAYLOAD_MAX: usize = ELEMENT_SIZE_MAX - element::LEN;
/// `NV_VGPU_MSG_SIGNATURE_VALID`: "VRPC".
pub const SIGNATURE_VALID: u32 = 0x4350_5256;
/// `NV_VGPU_MSG_HEADER_VERSION`, major 3, minor 0.
pub const HEADER_VERSION: u32 = 0x0300_0000;
/// `NV_VGPU_MSG_RESULT_RPC_PENDING`: what a command's results start as.
pub const RESULT_PENDING: u32 = 0xffff_ffff;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The shared region is not [`SHARED_LEN`] bytes.
    WrongMemory,
    /// Not enough free ring for the message; try once the other side reads.
    Full,
    /// No message waiting.
    Empty,
    /// A payload larger than one message can carry.
    TooLarge,
    /// A read or write pointer of 63 or more.
    BadPointer(u32),
    /// The element header says more elements than are waiting.
    Short { needs: u32, waiting: u32 },
    /// `rpc.length` gives a message shorter than its headers or longer
    /// than 16 elements.
    BadLength(u32),
    /// `elemCount` does not match the length.
    BadElementCount(u32),
    BadChecksum,
    BadSignature(u32),
    /// Not the sequence number expected next.
    BadSequence { got: u32, want: u32 },
    /// The caller's buffer cannot hold the payload.
    BufferTooSmall(usize),
}

/// Which side of the region an [`Endpoint`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// The driver: writes the CPU queue, reads the GSP queue.
    Driver,
    /// GSP-RM, or a loopback standing in for it in tests.
    Gsp,
}

impl Side {
    /// (the queue this side writes, the queue it reads)
    const fn queues(self) -> (usize, usize) {
        match self {
            Side::Driver => (CPUQ, GSPQ),
            Side::Gsp => (GSPQ, CPUQ),
        }
    }
}

fn get32(mem: &[u8], at: usize) -> u32 {
    u32_at(mem, at).unwrap_or(0)
}

fn put32(mem: &mut [u8], at: usize, value: u32) {
    if let Some(bytes) = mem.get_mut(at..at + 4) {
        bytes.copy_from_slice(&value.to_le_bytes());
    }
}

/// `_checkSum32` / `calculate_checksum`: the XOR of the bytes as
/// little-endian 64-bit words (zero-padded to 8), its halves XORed. A
/// message's `checkSum` is set to make this zero over the whole message.
pub fn checksum(bytes: impl IntoIterator<Item = u8>) -> u32 {
    let sum = bytes
        .into_iter()
        .enumerate()
        .fold(0u64, |sum, (i, byte)| sum ^ u64::from(byte) << ((i % 8) * 8));
    (sum >> 32) as u32 ^ sum as u32
}

/// Byte `i` of a message starting at ring slot `slot` of the queue at
/// `queue`: elements are pages, and a message may wrap to slot 0.
fn ring_at(queue: usize, slot: u32, i: usize) -> usize {
    let page = (slot as usize + i / PAGE) % MSGQ_NUM_PAGES as usize;
    queue + PAGE + page * PAGE + i % PAGE
}

/// Set up the driver's half of a fresh region whose bus address is `bus`:
/// the page table mapping the region's own pages in order, the CPU queue's
/// TX header (`MsgqTxHeader::new`), and its read pointer at 0. The rest is
/// zeroed. The GSP queue's TX header is GSP-RM's to write.
pub fn init(mem: &mut [u8], bus: u64) -> Result<(), Error> {
    if mem.len() != SHARED_LEN {
        return Err(Error::WrongMemory);
    }
    mem.fill(0);
    for i in 0..NUM_PTES {
        mem[i * 8..i * 8 + 8].copy_from_slice(&(bus + (i * PAGE) as u64).to_le_bytes());
    }
    write_tx_header(mem, CPUQ);
    Ok(())
}

/// The TX header GSP-RM writes for its own queue; for a loopback.
pub fn init_gsp_side(mem: &mut [u8]) -> Result<(), Error> {
    if mem.len() != SHARED_LEN {
        return Err(Error::WrongMemory);
    }
    write_tx_header(mem, GSPQ);
    Ok(())
}

fn write_tx_header(mem: &mut [u8], queue: usize) {
    for (at, value) in [
        (tx::VERSION, 0),
        (tx::SIZE, MSGQ_LEN as u32),
        (tx::MSG_SIZE, PAGE as u32),
        (tx::MSG_COUNT, MSGQ_NUM_PAGES),
        (tx::WRITE_PTR, 0),
        (tx::FLAGS, 1),
        (tx::RX_HDR_OFF, RX_READ_PTR as u32),
        (tx::ENTRY_OFF, PAGE as u32),
    ] {
        put32(mem, queue + at, value);
    }
}

/// A message received: its function, sequence number, results, and how
/// many payload bytes were copied out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Message {
    pub function: u32,
    pub sequence: u32,
    pub rpc_result: u32,
    pub rpc_result_private: u32,
    pub len: usize,
    pub elements: u32,
}

/// One side of the conversation, with its sequence numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Endpoint {
    pub side: Side,
    /// Sequence number of the next message sent (`txSeqNum`).
    pub tx_seq: u32,
    /// Sequence number expected next (`rxSeqNum`).
    pub rx_seq: u32,
}

impl Endpoint {
    pub const fn new(side: Side) -> Endpoint {
        Endpoint {
            side,
            tx_seq: 0,
            rx_seq: 0,
        }
    }

    /// Elements free in the queue this side writes: one is always left
    /// empty, so full and empty differ (`msgqTxGetFreeSpace`).
    pub fn free(&self, mem: &[u8]) -> Result<u32, Error> {
        let (ours, theirs) = self.side.queues();
        let write = get32(mem, ours + tx::WRITE_PTR);
        let read = get32(mem, theirs + RX_READ_PTR);
        if write >= MSGQ_NUM_PAGES {
            return Err(Error::BadPointer(write));
        }
        if read >= MSGQ_NUM_PAGES {
            return Err(Error::BadPointer(read));
        }
        Ok((read + MSGQ_NUM_PAGES - write - 1) % MSGQ_NUM_PAGES)
    }

    /// Elements waiting in the queue this side reads.
    pub fn waiting(&self, mem: &[u8]) -> Result<u32, Error> {
        let (ours, theirs) = self.side.queues();
        let write = get32(mem, theirs + tx::WRITE_PTR);
        let read = get32(mem, ours + RX_READ_PTR);
        if write >= MSGQ_NUM_PAGES {
            return Err(Error::BadPointer(write));
        }
        if read >= MSGQ_NUM_PAGES {
            return Err(Error::BadPointer(read));
        }
        Ok((write + MSGQ_NUM_PAGES - read) % MSGQ_NUM_PAGES)
    }

    /// Send `payload` as function `function`, results pending (a command).
    pub fn send(&mut self, mem: &mut [u8], function: u32, payload: &[u8]) -> Result<u32, Error> {
        self.send_with_result(mem, function, RESULT_PENDING, payload)
    }

    /// Send with `rpc_result` (and `rpc_result_private`) set: what GSP-RM
    /// answers with. Returns how many elements it took.
    pub fn send_with_result(
        &mut self,
        mem: &mut [u8],
        function: u32,
        rpc_result: u32,
        payload: &[u8],
    ) -> Result<u32, Error> {
        if mem.len() != SHARED_LEN {
            return Err(Error::WrongMemory);
        }
        if payload.len() > PAYLOAD_MAX {
            return Err(Error::TooLarge);
        }
        let len = element::LEN + payload.len();
        let elements = len.div_ceil(PAGE) as u32;
        if elements > self.free(mem)? {
            return Err(Error::Full);
        }
        let (queue, _) = self.side.queues();
        let slot = get32(mem, queue + tx::WRITE_PTR);

        let mut header = [0u8; element::LEN];
        let field = |header: &mut [u8; element::LEN], at: usize, value: u32| {
            header[at..at + 4].copy_from_slice(&value.to_le_bytes())
        };
        field(&mut header, element::SEQ_NUM, self.tx_seq);
        field(&mut header, element::ELEM_COUNT, elements);
        field(&mut header, element::HEADER_VERSION, HEADER_VERSION);
        field(&mut header, element::SIGNATURE, SIGNATURE_VALID);
        field(
            &mut header,
            element::LENGTH,
            (element::RPC_HEADER_LEN + payload.len()) as u32,
        );
        field(&mut header, element::FUNCTION, function);
        field(&mut header, element::RPC_RESULT, rpc_result);
        field(&mut header, element::RPC_RESULT_PRIVATE, rpc_result);
        // The checksum covers the message zero-padded to 8 bytes, with the
        // checksum field zero; set to it, the sum becomes zero.
        let padded = len.next_multiple_of(8);
        let bytes = header
            .iter()
            .chain(payload)
            .copied()
            .chain(core::iter::repeat(0).take(padded - len));
        let sum = checksum(bytes);
        field(&mut header, element::CHECKSUM, sum);

        for (i, byte) in header.iter().chain(payload).enumerate() {
            mem[ring_at(queue, slot, i)] = *byte;
        }
        for i in len..padded {
            mem[ring_at(queue, slot, i)] = 0;
        }
        self.tx_seq = self.tx_seq.wrapping_add(1);
        put32(
            mem,
            queue + tx::WRITE_PTR,
            (slot + elements) % MSGQ_NUM_PAGES,
        );
        Ok(elements)
    }

    /// Take the next message, its payload copied into `out`. A message that
    /// fails a check is refused and left where it is.
    pub fn receive(&mut self, mem: &mut [u8], out: &mut [u8]) -> Result<Message, Error> {
        if mem.len() != SHARED_LEN {
            return Err(Error::WrongMemory);
        }
        let waiting = self.waiting(mem)?;
        if waiting == 0 {
            return Err(Error::Empty);
        }
        let (ours, queue) = self.side.queues();
        let slot = get32(mem, ours + RX_READ_PTR);
        let at = |i: usize| ring_at(queue, slot, i);
        let word = |i: usize| {
            u32::from_le_bytes([mem[at(i)], mem[at(i + 1)], mem[at(i + 2)], mem[at(i + 3)]])
        };

        let elements = word(element::ELEM_COUNT);
        let rpc_length = word(element::LENGTH);
        let len = (element::RPC as u64) + u64::from(rpc_length);
        if len < element::LEN as u64 || len > ELEMENT_SIZE_MAX as u64 {
            return Err(Error::BadLength(rpc_length));
        }
        let len = len as usize;
        if elements as usize != len.div_ceil(PAGE) {
            return Err(Error::BadElementCount(elements));
        }
        if elements > waiting {
            return Err(Error::Short {
                needs: elements,
                waiting,
            });
        }
        if checksum((0..len.next_multiple_of(8)).map(|i| mem[at(i)])) != 0 {
            return Err(Error::BadChecksum);
        }
        let signature = word(element::SIGNATURE);
        if signature != SIGNATURE_VALID {
            return Err(Error::BadSignature(signature));
        }
        let sequence = word(element::SEQ_NUM);
        if sequence != self.rx_seq {
            return Err(Error::BadSequence {
                got: sequence,
                want: self.rx_seq,
            });
        }
        let payload = len - element::LEN;
        let into = out
            .get_mut(..payload)
            .ok_or(Error::BufferTooSmall(payload))?;
        for (i, byte) in into.iter_mut().enumerate() {
            *byte = mem[at(element::LEN + i)];
        }
        let message = Message {
            function: word(element::FUNCTION),
            sequence,
            rpc_result: word(element::RPC_RESULT),
            rpc_result_private: word(element::RPC_RESULT_PRIVATE),
            len: payload,
            elements,
        };
        self.rx_seq = self.rx_seq.wrapping_add(1);
        put32(mem, ours + RX_READ_PTR, (slot + elements) % MSGQ_NUM_PAGES);
        Ok(message)
    }
}
