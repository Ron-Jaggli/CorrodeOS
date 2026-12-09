//! TCP, the client's end of one connection (RFC 9293).
//!
//! Enough to open a connection, send a request, take the answer however it
//! is cut into segments, and close -- and to stay correct when the network
//! is not: a lost segment is sent again after a timeout, one that arrives
//! twice is delivered once, and one that arrives early is dropped and
//! asked for again. That last is the simplest thing that is right, not the
//! fastest: there is no out-of-order queue, no selective acknowledgement,
//! no slow start. The window the sender may fill is a fixed four segments,
//! which on the networks this runs on is neither too small to matter nor
//! large enough to hurt.
//!
//! The connection is a state machine fed segments and the time, and it
//! answers with the segments to send. It does no I/O of its own, so the
//! tests play the other end by hand.

use alloc::vec::Vec;

use crate::wire::{flag, TcpSegment};
use crate::Ip;

/// Largest segment payload: Ethernet's 1500 less the IP and TCP headers.
pub const MSS: usize = 1460;
/// Bytes of received data held for the reader; what the window offers.
pub const RECV_CAP: usize = 32 * 1024;
/// Bytes of unsent and unacknowledged data held for the writer.
pub const SEND_CAP: usize = 64 * 1024;

/// How long to wait for an acknowledgement before sending again, doubling
/// each time up to the longest.
const RTO_START_MS: u64 = 1000;
const RTO_MAX_MS: u64 = 8000;
/// How many times in a row to send again before giving up.
const MAX_RETRIES: u32 = 6;
/// Segments of data that may be in flight at once.
const FLIGHT_SEGMENTS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    SynSent,
    Established,
    /// We closed first; our FIN is not yet acknowledged.
    FinWait1,
    /// Our FIN is acknowledged; the peer has not closed.
    FinWait2,
    /// The peer closed first; we have not.
    CloseWait,
    /// Both closed at once.
    Closing,
    /// The peer closed first, and then we did.
    LastAck,
    Closed,
}

/// Why a connection ended badly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The peer sent a reset: nothing is listening there, or it gave up.
    Reset,
    /// Nothing answered, however often it was asked.
    Timeout,
}

/// A segment to send. The stack puts the ports and addresses on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Out {
    pub flags: u8,
    pub seq: u32,
    pub ack: u32,
    pub window: u16,
    pub mss: Option<u16>,
    pub payload: Vec<u8>,
}

pub struct Tcp {
    pub local_port: u16,
    pub remote_ip: Ip,
    pub remote_port: u16,
    state: State,
    error: Option<Error>,
    iss: u32,
    /// The sequence number of `send[0]`.
    base: u32,
    /// Data to send, from the first byte not yet acknowledged; the first
    /// `sent` bytes of it are on the wire.
    send: Vec<u8>,
    sent: usize,
    fin_queued: bool,
    fin_sent: bool,
    /// The most the peer will take beyond what it has acknowledged.
    snd_wnd: u32,
    /// The next sequence number we expect from the peer.
    rcv_nxt: u32,
    recv: Vec<u8>,
    fin_received: bool,
    mss: usize,
    /// When what is in flight was last sent; `None` if nothing is.
    last_tx: Option<u64>,
    rto: u64,
    retries: u32,
    /// The window last told to the peer, to know when it has grown enough
    /// to be worth telling again.
    advertised: u16,
}

impl Tcp {
    /// A connection to be opened: the first `poll` sends the SYN. `iss` is
    /// the first sequence number, which should be hard to guess.
    pub fn connect(local_port: u16, remote_ip: Ip, remote_port: u16, iss: u32) -> Tcp {
        Tcp {
            local_port,
            remote_ip,
            remote_port,
            state: State::SynSent,
            error: None,
            iss,
            base: iss.wrapping_add(1),
            send: Vec::new(),
            sent: 0,
            fin_queued: false,
            fin_sent: false,
            snd_wnd: 0,
            rcv_nxt: 0,
            recv: Vec::new(),
            fin_received: false,
            mss: 536,
            last_tx: None,
            rto: RTO_START_MS,
            retries: 0,
            advertised: 0,
        }
    }

    pub fn state(&self) -> State {
        self.state
    }

    pub fn error(&self) -> Option<Error> {
        self.error
    }

    /// Whether data can be written: the handshake is done and we have not
    /// closed.
    pub fn can_write(&self) -> bool {
        matches!(self.state, State::Established | State::CloseWait) && !self.fin_queued
    }

    /// The peer has closed and everything it sent has been read.
    pub fn eof(&self) -> bool {
        self.fin_received && self.recv.is_empty()
    }

    /// Nothing more will happen on this connection.
    pub fn is_closed(&self) -> bool {
        self.state == State::Closed
    }

    /// Bytes written and not yet acknowledged.
    pub fn unacknowledged(&self) -> usize {
        self.send.len()
    }

    /// Queue `data` to be sent; says how much was taken.
    pub fn write(&mut self, data: &[u8]) -> usize {
        if !self.can_write() {
            return 0;
        }
        let take = data.len().min(SEND_CAP - self.send.len());
        self.send.extend_from_slice(&data[..take]);
        take
    }

    /// Take what has arrived.
    pub fn read(&mut self) -> Vec<u8> {
        core::mem::take(&mut self.recv)
    }

    /// Say we will send no more. What was written still goes, then a FIN.
    pub fn close(&mut self) {
        if matches!(self.state, State::Established | State::CloseWait) {
            self.fin_queued = true;
        }
    }

    /// Give up on the connection, and say so to the peer if it knows of it.
    pub fn abort(&mut self) -> Option<Out> {
        let synchronised = !matches!(self.state, State::SynSent | State::Closed);
        self.state = State::Closed;
        synchronised.then(|| Out {
            flags: flag::RST | flag::ACK,
            seq: self.snd_nxt(),
            ack: self.rcv_nxt,
            window: 0,
            mss: None,
            payload: Vec::new(),
        })
    }

    fn snd_nxt(&self) -> u32 {
        self.base.wrapping_add(self.sent as u32).wrapping_add(self.fin_sent as u32)
    }

    fn window(&self) -> u16 {
        (RECV_CAP - self.recv.len().min(RECV_CAP)).min(u16::MAX as usize) as u16
    }

    fn ack_only(&mut self) -> Out {
        self.advertised = self.window();
        Out {
            flags: flag::ACK,
            seq: self.snd_nxt(),
            ack: self.rcv_nxt,
            window: self.advertised,
            mss: None,
            payload: Vec::new(),
        }
    }

    fn fail(&mut self, error: Error) {
        self.error = Some(error);
        self.state = State::Closed;
    }

    /// Whether anything is sent and not yet acknowledged.
    fn in_flight(&self) -> bool {
        self.sent > 0 || (self.fin_sent && self.state != State::Closed)
    }

    /// What to send now: the handshake's first segment, data the window has
    /// room for, a FIN once the data is out, whatever has timed out, and a
    /// window update if the reader has made room the peer does not know of.
    pub fn poll(&mut self, now: u64) -> Vec<Out> {
        let mut out = Vec::new();
        match self.state {
            State::Closed => return out,
            State::SynSent => {
                let due = self.last_tx.is_none_or(|at| now >= at + self.rto);
                if due {
                    if self.last_tx.is_some() {
                        self.retries += 1;
                        self.rto = (self.rto * 2).min(RTO_MAX_MS);
                        if self.retries > MAX_RETRIES {
                            self.fail(Error::Timeout);
                            return out;
                        }
                    }
                    self.last_tx = Some(now);
                    out.push(Out {
                        flags: flag::SYN,
                        seq: self.iss,
                        ack: 0,
                        window: self.window(),
                        mss: Some(MSS as u16),
                        payload: Vec::new(),
                    });
                }
                return out;
            }
            _ => {}
        }

        // Nothing acknowledged for too long: send it all again.
        if let (true, Some(at)) = (self.in_flight(), self.last_tx) {
            if now >= at + self.rto {
                self.retries += 1;
                if self.retries > MAX_RETRIES {
                    self.fail(Error::Timeout);
                    return out;
                }
                self.rto = (self.rto * 2).min(RTO_MAX_MS);
                self.sent = 0;
                self.fin_sent = false;
                self.last_tx = None;
            }
        }

        let room = (self.snd_wnd as usize).min(FLIGHT_SEGMENTS * self.mss);
        let mut sent_any = false;
        while self.sent < self.send.len() && self.sent < room {
            let n = (self.send.len() - self.sent).min(self.mss).min(room - self.sent);
            let seq = self.base.wrapping_add(self.sent as u32);
            let payload = self.send[self.sent..self.sent + n].to_vec();
            self.sent += n;
            let push = if self.sent == self.send.len() { flag::PSH } else { 0 };
            self.advertised = self.window();
            out.push(Out {
                flags: flag::ACK | push,
                seq,
                ack: self.rcv_nxt,
                window: self.advertised,
                mss: None,
                payload,
            });
            sent_any = true;
        }
        if self.fin_queued && !self.fin_sent && self.sent == self.send.len() {
            self.advertised = self.window();
            out.push(Out {
                flags: flag::FIN | flag::ACK,
                seq: self.base.wrapping_add(self.sent as u32),
                ack: self.rcv_nxt,
                window: self.advertised,
                mss: None,
                payload: Vec::new(),
            });
            self.fin_sent = true;
            sent_any = true;
            self.state = match self.state {
                State::Established => State::FinWait1,
                State::CloseWait => State::LastAck,
                other => other,
            };
        }
        if sent_any && self.last_tx.is_none() {
            self.last_tx = Some(now);
        }

        // The reader has freed room the peer was told there was not.
        let now_open = self.window();
        if out.is_empty() && now_open >= self.advertised.saturating_add(self.mss as u16) {
            out.push(self.ack_only());
        }
        out
    }

    /// Take a segment from the peer. Returns what to send in answer.
    pub fn on_segment(&mut self, now: u64, seg: &TcpSegment) -> Vec<Out> {
        let mut out = Vec::new();
        if self.state == State::Closed {
            return out;
        }
        if seg.flags & flag::RST != 0 {
            // A reset counts if it answers our SYN, or lands where we are
            // reading: anything else could be anybody's guess.
            let counts = if self.state == State::SynSent {
                seg.flags & flag::ACK != 0 && seg.ack == self.iss.wrapping_add(1)
            } else {
                seg.seq.wrapping_sub(self.rcv_nxt) < RECV_CAP as u32
            };
            if counts {
                self.fail(Error::Reset);
            }
            return out;
        }

        if self.state == State::SynSent {
            if seg.flags & (flag::SYN | flag::ACK) == flag::SYN | flag::ACK && seg.ack == self.iss.wrapping_add(1) {
                self.rcv_nxt = seg.seq.wrapping_add(1);
                self.snd_wnd = seg.window as u32;
                if let Some(mss) = seg.mss {
                    self.mss = (mss as usize).clamp(64, MSS);
                }
                self.state = State::Established;
                self.retries = 0;
                self.rto = RTO_START_MS;
                self.last_tx = None;
                out.push(self.ack_only());
            }
            return out;
        }

        let mut need_ack = false;
        if seg.flags & flag::ACK != 0 {
            self.on_ack(now, seg.ack, seg.window);
        }

        // Data. Whatever of it we already have is dropped; whatever starts
        // beyond what we have is dropped too, and asked for again.
        let mut data = seg.payload;
        let mut seq = seg.seq;
        let fin_at = seg.seq.wrapping_add(seg.payload.len() as u32);
        if !data.is_empty() {
            let behind = self.rcv_nxt.wrapping_sub(seq);
            if (behind as i32) > 0 {
                need_ack = true;
                if (behind as usize) >= data.len() {
                    data = &[];
                } else {
                    data = &data[behind as usize..];
                    seq = self.rcv_nxt;
                }
            }
            if !data.is_empty() {
                if seq == self.rcv_nxt {
                    let room = RECV_CAP - self.recv.len().min(RECV_CAP);
                    let take = data.len().min(room);
                    self.recv.extend_from_slice(&data[..take]);
                    self.rcv_nxt = self.rcv_nxt.wrapping_add(take as u32);
                }
                need_ack = true;
            }
        }
        if seg.flags & flag::FIN != 0 {
            need_ack = true;
            if fin_at == self.rcv_nxt && !self.fin_received {
                self.fin_received = true;
                self.rcv_nxt = self.rcv_nxt.wrapping_add(1);
                self.state = match self.state {
                    State::Established => State::CloseWait,
                    State::FinWait1 => State::Closing,
                    // Our FIN was acknowledged first: all done.
                    State::FinWait2 => State::Closed,
                    other => other,
                };
            }
        }
        if need_ack {
            out.push(self.ack_only());
        }
        out
    }

    fn on_ack(&mut self, now: u64, ack: u32, window: u16) {
        self.snd_wnd = window as u32;
        let flight = self.sent as u32 + self.fin_sent as u32;
        let advanced = ack.wrapping_sub(self.base);
        if advanced == 0 || advanced > flight {
            return;
        }
        let data = (advanced as usize).min(self.sent);
        self.send.drain(..data);
        self.base = self.base.wrapping_add(data as u32);
        self.sent -= data;
        self.retries = 0;
        self.rto = RTO_START_MS;
        let fin_acked = self.fin_sent && advanced == flight;
        self.last_tx = if self.sent > 0 || (self.fin_sent && !fin_acked) { Some(now) } else { None };
        if fin_acked {
            self.state = match self.state {
                State::FinWait1 => State::FinWait2,
                State::Closing | State::LastAck => State::Closed,
                other => other,
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PEER: Ip = [93, 184, 216, 34];

    /// The other end, played by hand: it numbers its own bytes and says what
    /// it has seen.
    struct Peer {
        seq: u32,
        window: u16,
    }

    impl Peer {
        fn segment<'a>(&self, ack: u32, flags: u8, payload: &'a [u8]) -> TcpSegment<'a> {
            TcpSegment {
                sport: 80,
                dport: 49152,
                seq: self.seq,
                ack,
                flags,
                window: self.window,
                mss: None,
                payload,
            }
        }
    }

    /// A connection that has finished its handshake with a peer at `iss`.
    fn established(iss: u32, peer_iss: u32) -> (Tcp, Peer) {
        let mut tcp = Tcp::connect(49152, PEER, 80, iss);
        let syn = tcp.poll(0);
        assert_eq!(syn.len(), 1);
        assert_eq!(syn[0].flags, flag::SYN);
        assert_eq!(syn[0].seq, iss);
        assert_eq!(syn[0].mss, Some(MSS as u16));
        let mut peer = Peer { seq: peer_iss, window: 65535 };
        let mut synack = peer.segment(iss.wrapping_add(1), flag::SYN | flag::ACK, &[]);
        synack.mss = Some(1400);
        let answer = tcp.on_segment(1, &synack);
        peer.seq = peer.seq.wrapping_add(1);
        assert_eq!(tcp.state(), State::Established);
        assert_eq!(answer.len(), 1);
        assert_eq!(answer[0].flags, flag::ACK);
        assert_eq!((answer[0].seq, answer[0].ack), (iss.wrapping_add(1), peer.seq));
        (tcp, peer)
    }

    #[test]
    fn the_handshake_takes_the_peers_mss_and_acknowledges_its_syn() {
        let (tcp, _) = established(1000, 5000);
        assert_eq!(tcp.mss, 1400);
        assert!(tcp.can_write());
    }

    #[test]
    fn data_goes_out_in_segments_no_larger_than_the_mss_and_the_last_is_pushed() {
        let (mut tcp, peer) = established(1000, 5000);
        let request = alloc::vec![7u8; 3000];
        assert_eq!(tcp.write(&request), 3000);
        let out = tcp.poll(2);
        let sizes: Vec<usize> = out.iter().map(|s| s.payload.len()).collect();
        assert_eq!(sizes, [1400, 1400, 200]);
        assert_eq!(out[0].seq, 1001);
        assert_eq!(out[1].seq, 1001 + 1400);
        assert_eq!(out[2].seq, 1001 + 2800);
        assert_eq!(out[0].flags, flag::ACK);
        assert_eq!(out[2].flags, flag::ACK | flag::PSH);
        // Acknowledged, it is no longer held.
        let ack = peer.segment(1001 + 3000, flag::ACK, &[]);
        assert!(tcp.on_segment(3, &ack).is_empty());
        assert_eq!(tcp.unacknowledged(), 0);
        assert!(tcp.poll(4000).is_empty());
    }

    #[test]
    fn no_more_than_the_peers_window_is_in_flight() {
        let (mut tcp, mut peer) = established(1000, 5000);
        peer.window = 100;
        let ack = peer.segment(1001, flag::ACK, &[]);
        tcp.on_segment(2, &ack);
        tcp.write(&[1u8; 500]);
        let out = tcp.poll(3);
        assert_eq!(out.iter().map(|s| s.payload.len()).sum::<usize>(), 100);
        // The window opens as the peer acknowledges.
        peer.window = 400;
        let ack = peer.segment(1001 + 100, flag::ACK, &[]);
        tcp.on_segment(4, &ack);
        let out = tcp.poll(5);
        assert_eq!(out.iter().map(|s| s.payload.len()).sum::<usize>(), 400);
        assert_eq!(out[0].seq, 1101);
    }

    #[test]
    fn received_data_is_acknowledged_and_read_in_order() {
        let (mut tcp, mut peer) = established(1000, 5000);
        let first = peer.segment(1001, flag::ACK | flag::PSH, b"HTTP/1.0 200 OK\r\n");
        let answer = tcp.on_segment(2, &first);
        peer.seq += 17;
        assert_eq!(answer.len(), 1);
        assert_eq!(answer[0].ack, 5001 + 17);
        let second = peer.segment(1001, flag::ACK, b"\r\nhello");
        let answer = tcp.on_segment(3, &second);
        assert_eq!(answer[0].ack, 5001 + 24);
        assert_eq!(tcp.read(), b"HTTP/1.0 200 OK\r\n\r\nhello");
        assert!(tcp.read().is_empty());
    }

    #[test]
    fn a_segment_that_arrives_twice_is_delivered_once_and_asked_about_again() {
        let (mut tcp, peer) = established(1000, 5000);
        let seg = peer.segment(1001, flag::ACK, b"abcdef");
        tcp.on_segment(2, &seg);
        let again = tcp.on_segment(3, &seg);
        assert_eq!(tcp.read(), b"abcdef");
        // It is acknowledged, so the peer stops sending it.
        assert_eq!(again.len(), 1);
        assert_eq!(again[0].ack, 5001 + 6);
    }

    #[test]
    fn a_segment_that_overlaps_what_we_have_gives_only_the_new_bytes() {
        let (mut tcp, mut peer) = established(1000, 5000);
        tcp.on_segment(2, &peer.segment(1001, flag::ACK, b"abcdef"));
        peer.seq += 3; // resend from the middle, with more on the end
        let answer = tcp.on_segment(3, &peer.segment(1001, flag::ACK, b"defghi"));
        assert_eq!(tcp.read(), b"abcdefghi");
        assert_eq!(answer[0].ack, 5001 + 9);
    }

    #[test]
    fn a_segment_that_arrives_early_is_dropped_and_the_missing_one_asked_for() {
        let (mut tcp, mut peer) = established(1000, 5000);
        peer.seq += 10; // ten bytes were lost
        let answer = tcp.on_segment(2, &peer.segment(1001, flag::ACK, b"later"));
        assert!(tcp.read().is_empty());
        assert_eq!(answer.len(), 1);
        assert_eq!(answer[0].ack, 5001);
        // Once the lost bytes come, then the later ones are sent again.
        peer.seq -= 10;
        tcp.on_segment(3, &peer.segment(1001, flag::ACK, b"0123456789"));
        peer.seq += 10;
        tcp.on_segment(4, &peer.segment(1001, flag::ACK, b"later"));
        assert_eq!(tcp.read(), b"0123456789later");
    }

    #[test]
    fn what_is_in_flight_is_sent_again_after_the_timeout_and_doubles_the_wait() {
        let (mut tcp, _) = established(1000, 5000);
        tcp.write(b"GET / HTTP/1.0\r\n\r\n");
        let first = tcp.poll(100);
        assert_eq!(first.len(), 1);
        // Not yet.
        assert!(tcp.poll(1099).is_empty());
        let second = tcp.poll(1100);
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].seq, first[0].seq);
        assert_eq!(second[0].payload, first[0].payload);
        // The wait is two seconds now.
        assert!(tcp.poll(1100 + 1999).is_empty());
        assert_eq!(tcp.poll(1100 + 2000).len(), 1);
    }

    #[test]
    fn a_connection_that_is_never_answered_gives_up_with_a_timeout() {
        let mut tcp = Tcp::connect(49152, PEER, 80, 1);
        let mut now = 0;
        let mut syns = 0;
        while !tcp.is_closed() && now < 200_000 {
            syns += tcp.poll(now).len();
            now += 100;
        }
        assert_eq!(tcp.error(), Some(Error::Timeout));
        assert_eq!(syns, 1 + MAX_RETRIES as usize);
        assert!(tcp.poll(now).is_empty());
    }

    #[test]
    fn a_reset_in_answer_to_the_syn_is_a_refusal() {
        let mut tcp = Tcp::connect(49152, PEER, 80, 1000);
        tcp.poll(0);
        let mut rst = Peer { seq: 0, window: 0 }.segment(1001, flag::RST | flag::ACK, &[]);
        rst.ack = 1001;
        assert!(tcp.on_segment(1, &rst).is_empty());
        assert_eq!(tcp.error(), Some(Error::Reset));
        assert!(tcp.is_closed());
    }

    #[test]
    fn a_reset_from_nowhere_near_the_window_is_ignored() {
        let (mut tcp, mut peer) = established(1000, 5000);
        peer.seq = 5001u32.wrapping_add(1_000_000);
        tcp.on_segment(2, &peer.segment(1001, flag::RST, &[]));
        assert_eq!(tcp.state(), State::Established);
        peer.seq = 5001;
        tcp.on_segment(3, &peer.segment(1001, flag::RST, &[]));
        assert_eq!(tcp.error(), Some(Error::Reset));
    }

    #[test]
    fn the_peer_closing_first_ends_in_close_wait_then_last_ack_then_closed() {
        let (mut tcp, mut peer) = established(1000, 5000);
        tcp.on_segment(2, &peer.segment(1001, flag::ACK, b"bye"));
        peer.seq += 3;
        let answer = tcp.on_segment(3, &peer.segment(1001, flag::FIN | flag::ACK, &[]));
        peer.seq += 1;
        assert_eq!(tcp.state(), State::CloseWait);
        assert_eq!(answer[0].ack, 5001 + 3 + 1);
        // Read what came; then it is the end of the file.
        assert!(!tcp.eof());
        assert_eq!(tcp.read(), b"bye");
        assert!(tcp.eof());
        tcp.close();
        let fin = tcp.poll(4);
        assert_eq!(fin.len(), 1);
        assert_eq!(fin[0].flags, flag::FIN | flag::ACK);
        assert_eq!(tcp.state(), State::LastAck);
        tcp.on_segment(5, &peer.segment(1001 + 1, flag::ACK, &[]));
        assert!(tcp.is_closed());
        assert_eq!(tcp.error(), None);
    }

    #[test]
    fn closing_first_goes_through_fin_wait_and_ends_when_the_peer_closes_too() {
        let (mut tcp, peer) = established(1000, 5000);
        tcp.write(b"hi");
        tcp.close();
        let out = tcp.poll(2);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].payload, b"hi");
        assert_eq!(out[1].flags, flag::FIN | flag::ACK);
        assert_eq!(out[1].seq, 1001 + 2);
        assert_eq!(tcp.state(), State::FinWait1);
        tcp.on_segment(3, &peer.segment(1001 + 3, flag::ACK, &[]));
        assert_eq!(tcp.state(), State::FinWait2);
        let last = tcp.on_segment(4, &peer.segment(1001 + 3, flag::FIN | flag::ACK, &[]));
        assert_eq!(last[0].ack, 5002);
        assert!(tcp.is_closed());
        assert_eq!(tcp.error(), None);
    }

    #[test]
    fn a_lost_fin_is_sent_again() {
        let (mut tcp, _) = established(1000, 5000);
        tcp.close();
        assert_eq!(tcp.poll(2).len(), 1);
        assert!(tcp.poll(500).is_empty());
        let again = tcp.poll(1002);
        assert_eq!(again.len(), 1);
        assert_eq!(again[0].flags, flag::FIN | flag::ACK);
        assert_eq!(again[0].seq, 1001);
    }

    #[test]
    fn sequence_numbers_wrap_without_trouble() {
        let (mut tcp, mut peer) = established(u32::MAX - 5, u32::MAX - 2);
        tcp.write(&[9u8; 20]);
        let out = tcp.poll(2);
        assert_eq!(out[0].seq, u32::MAX - 4);
        tcp.on_segment(3, &peer.segment((u32::MAX - 4).wrapping_add(20), flag::ACK, &[]));
        assert_eq!(tcp.unacknowledged(), 0);
        tcp.on_segment(4, &peer.segment(0, flag::ACK, b"0123456789"));
        peer.seq = peer.seq.wrapping_add(10);
        assert_eq!(tcp.read(), b"0123456789");
        let answer = tcp.on_segment(5, &peer.segment(0, flag::ACK, b"x"));
        assert_eq!(answer[0].ack, peer.seq.wrapping_add(1));
    }

    #[test]
    fn an_old_acknowledgement_or_one_for_what_was_never_sent_changes_nothing() {
        let (mut tcp, peer) = established(1000, 5000);
        tcp.write(b"abc");
        tcp.poll(2);
        tcp.on_segment(3, &peer.segment(1001, flag::ACK, &[]));
        tcp.on_segment(4, &peer.segment(1001 + 99, flag::ACK, &[]));
        assert_eq!(tcp.unacknowledged(), 3);
        tcp.on_segment(5, &peer.segment(1001 + 3, flag::ACK, &[]));
        assert_eq!(tcp.unacknowledged(), 0);
    }

    #[test]
    fn a_full_reader_closes_the_window_and_opening_it_again_is_announced() {
        let (mut tcp, mut peer) = established(1000, 5000);
        let chunk = alloc::vec![1u8; 1400];
        let mut last = Vec::new();
        for _ in 0..24 {
            last = tcp.on_segment(2, &peer.segment(1001, flag::ACK, &chunk));
            peer.seq += 1400;
        }
        // 24 * 1400 = 33600: the buffer holds 32768 and the rest was refused.
        assert_eq!(tcp.read().len(), RECV_CAP);
        assert_eq!(last[0].window, 0);
        // The reader took it all, so there is room, and the peer is told.
        let update = tcp.poll(3);
        assert_eq!(update.len(), 1);
        assert_eq!(update[0].window as usize, RECV_CAP.min(u16::MAX as usize));
        assert!(tcp.poll(4).is_empty());
    }

    #[test]
    fn writing_after_close_or_before_the_handshake_takes_nothing() {
        let mut tcp = Tcp::connect(49152, PEER, 80, 1);
        assert_eq!(tcp.write(b"early"), 0);
        let (mut tcp, _) = established(1000, 5000);
        tcp.close();
        assert_eq!(tcp.write(b"late"), 0);
    }

    #[test]
    fn abort_resets_a_live_connection_and_says_nothing_of_one_never_opened() {
        let mut tcp = Tcp::connect(49152, PEER, 80, 1);
        assert!(tcp.abort().is_none());
        let (mut tcp, _) = established(1000, 5000);
        let rst = tcp.abort().unwrap();
        assert_eq!(rst.flags, flag::RST | flag::ACK);
        assert_eq!(rst.seq, 1001);
        assert!(tcp.is_closed());
    }
}
