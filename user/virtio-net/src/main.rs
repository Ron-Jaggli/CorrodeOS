//! The network: a driver for a virtio network card, in ring 3, with the
//! stack (`corrode-netstack`) inside it.
//!
//! It holds its card, its queue memory, a heap, an endpoint to be called on
//! and a log, and nothing else. Who may call it is the kernel's to say: the
//! terminal gets a send-only copy of the endpoint when, and only when, the
//! person clicks Allow on a grant.
//!
//! The service is driven by its callers, not by a clock of its own. While no
//! one is asking, it is blocked waiting to be asked, and the card's receive
//! queue fills and then drops what the network sends; a frame that matters
//! (an ARP reply, a TCP segment) is sent again by whoever wants it, as it
//! would be on any lossy wire. While someone is asking -- a ping, a name, a
//! page -- the service polls the card and the stack until it has the answer
//! or has waited long enough.
//!
//! The device protocol is the Virtual I/O Device specification 1.2: 3.1 for
//! bringing a device up, 4.1 for the PCI transport, 5.1 for the network
//! device.

#![no_std]
#![no_main]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

use corrode_netstack::dns;
use corrode_netstack::http::{self, Bad, Url, UrlError};
use corrode_netstack::stack::{DnsError, Stack};
use corrode_netstack::{dotted, parse_ip, tcp, Ip, Mac};
use corrode_rt::abi::net;
use corrode_rt::device::{Config, Mmio};
use corrode_rt::{abi, identify, now_ns, println, recv, reply, yield_now, Error, Message};
use corrode_virtio::net as frames;
use corrode_virtio::pci::{common, Layout};
use corrode_virtio::queue::{self, Buffer, Queue};
use corrode_virtio::{status, F_VERSION_1};

corrode_rt::entry!(main);

const PAGE: usize = 4096;

/// How the queue memory is laid out, by page: the two rings, then the
/// buffers frames are received into, then the ones they are sent from.
const RX_RING: usize = 0;
const TX_RING: usize = 1;
const RX_FIRST: usize = 2;
const RX_BUFFERS: usize = 16;
const TX_FIRST: usize = RX_FIRST + RX_BUFFERS;
const TX_BUFFERS: usize = 4;

/// How long to wait for each thing, in milliseconds.
const DHCP_WAIT_MS: u64 = 12_000;
const DNS_WAIT_MS: u64 = 6_000;
const CONNECT_WAIT_MS: u64 = 10_000;
/// The longest a page may take in all, and the longest it may go without a
/// byte arriving.
const FETCH_WAIT_MS: u64 = 30_000;
const STALL_MS: u64 = 10_000;
/// Redirects followed before a page is given as it is.
const REDIRECTS: usize = 5;

fn now_ms() -> u64 {
    now_ns() / 1_000_000
}

/// A memory capability, mapped.
struct Pages {
    base: *mut u8,
    len: usize,
    slot: usize,
}

impl Pages {
    fn map(slot: usize) -> Result<Pages, Error> {
        let mapping = corrode_rt::map(slot)?;
        Ok(Pages { base: mapping.address, len: mapping.len, slot })
    }

    fn page(&self, page: usize) -> *mut u8 {
        assert!((page + 1) * PAGE <= self.len);
        // SAFETY: inside the mapping, just checked.
        unsafe { self.base.add(page * PAGE) }
    }

    fn physical(&self, page: usize) -> Result<u64, Error> {
        corrode_rt::physical(self.slot, page)
    }

    /// The bytes of `len` starting `offset` into page `page`.
    fn bytes(&mut self, page: usize, offset: usize, len: usize) -> &mut [u8] {
        assert!(offset + len <= PAGE);
        // SAFETY: inside one page of the mapping, ours for the life of the
        // task. The device writes a receive buffer only between its being
        // offered and its being taken back, while no slice of it is held.
        unsafe { core::slice::from_raw_parts_mut(self.page(page).add(offset), len) }
    }
}

/// The card, set up.
struct Nic {
    bars: [Option<Mmio>; 6],
    common: (usize, usize),
    rx_doorbell: (usize, usize),
    tx_doorbell: (usize, usize),
    rx: Queue,
    tx: Queue,
    pages: Pages,
    mac: Mac,
    /// Which buffer page a receive request, by its token, is for.
    rx_page: [u8; queue::MAX_SIZE as usize],
    tx_page: [u8; queue::MAX_SIZE as usize],
    tx_free: Vec<usize>,
}

impl Nic {
    fn mmio(&self, (bar, offset): (usize, usize)) -> (&Mmio, usize) {
        (self.bars[bar].as_ref().expect("mapped in bring_up"), offset)
    }

    fn read8(&self, at: usize) -> u8 {
        let (mmio, base) = self.mmio(self.common);
        mmio.read8(base + at)
    }

    fn write8(&self, at: usize, value: u8) {
        let (mmio, base) = self.mmio(self.common);
        mmio.write8(base + at, value)
    }

    fn read16(&self, at: usize) -> u16 {
        let (mmio, base) = self.mmio(self.common);
        mmio.read16(base + at)
    }

    fn write16(&self, at: usize, value: u16) {
        let (mmio, base) = self.mmio(self.common);
        mmio.write16(base + at, value)
    }

    fn read32(&self, at: usize) -> u32 {
        let (mmio, base) = self.mmio(self.common);
        mmio.read32(base + at)
    }

    fn write32(&self, at: usize, value: u32) {
        let (mmio, base) = self.mmio(self.common);
        mmio.write32(base + at, value)
    }

    /// A 64-bit field, written as two halves, low first, as 4.1.3.1 allows.
    fn write64(&self, at: usize, value: u64) {
        self.write32(at, value as u32);
        self.write32(at + 4, (value >> 32) as u32);
    }

    fn ring(&self, doorbell: (usize, usize), queue: u16) {
        let (mmio, base) = self.mmio(doorbell);
        mmio.write16(base, queue);
    }

    /// Offer the receive buffer in page `page` to the card.
    fn offer(&mut self, page: usize) -> Result<(), Error> {
        let address = self.pages.physical(page)?;
        let buffer = Buffer { address, len: PAGE as u32, device_writes: true };
        let token = self.rx.submit(&[buffer]).ok_or(Error::NoSpace)?;
        self.rx_page[token as usize] = page as u8;
        Ok(())
    }

    /// Every frame the card has received, handed to `each`, and the buffers
    /// given back to it.
    fn receive(&mut self, mut each: impl FnMut(&[u8])) {
        let mut returned = false;
        while let Some(used) = self.rx.take() {
            let page = self.rx_page[used.token as usize] as usize;
            let written = used.written as usize;
            if written <= PAGE {
                let buffer = self.pages.bytes(page, 0, PAGE);
                if let Some(frame) = frames::frame(buffer, written) {
                    each(frame);
                }
            }
            if self.offer(page).is_ok() {
                returned = true;
            }
        }
        if returned {
            self.ring(self.rx_doorbell, frames::RX_QUEUE);
        }
    }

    /// Send one frame. If every send buffer is out with the card, the frame
    /// is dropped: the stack sends again what matters.
    fn send(&mut self, frame: &[u8]) {
        while let Some(used) = self.tx.take() {
            self.tx_free.push(self.tx_page[used.token as usize] as usize);
        }
        let Some(page) = self.tx_free.pop() else { return };
        if frame.len() > frames::FRAME_MAX {
            self.tx_free.push(page);
            return;
        }
        let Ok(address) = self.pages.physical(page) else {
            self.tx_free.push(page);
            return;
        };
        let buffer = self.pages.bytes(page, 0, frames::HEADER_LEN + frame.len());
        frames::header(buffer);
        buffer[frames::HEADER_LEN..].copy_from_slice(frame);
        let chain = Buffer { address, len: (frames::HEADER_LEN + frame.len()) as u32, device_writes: false };
        match self.tx.submit(&[chain]) {
            Some(token) => {
                self.tx_page[token as usize] = page as u8;
                self.ring(self.tx_doorbell, frames::TX_QUEUE);
            }
            None => self.tx_free.push(page),
        }
    }
}

/// Set up queue `number` as 4.1.5.1.3 says, and return the offset of its
/// doorbell from the notification structure's start.
fn set_up_queue(nic: &Nic, number: u16, ring_page: usize, layout: &queue::Layout) -> Result<usize, Error> {
    nic.write16(common::QUEUE_SELECT, number);
    let offered = nic.read16(common::QUEUE_SIZE);
    if offered < queue::MAX_SIZE {
        println!("queue {} only has {} entries", number, offered);
        return Err(Error::NoSpace);
    }
    nic.write16(common::QUEUE_SIZE, queue::MAX_SIZE);
    nic.write16(common::QUEUE_MSIX_VECTOR, common::NO_VECTOR);
    let ring = nic.pages.physical(ring_page)?;
    nic.write64(common::QUEUE_DESC, ring + layout.desc as u64);
    nic.write64(common::QUEUE_DRIVER, ring + layout.avail as u64);
    nic.write64(common::QUEUE_DEVICE, ring + layout.used as u64);
    let notify_offset = nic.read16(common::QUEUE_NOTIFY_OFF) as usize;
    nic.write16(common::QUEUE_ENABLE, 1);
    Ok(notify_offset)
}

/// Bring the card up, as 3.1.1 lists it, as far as running queues.
fn bring_up() -> Result<Nic, Error> {
    let config = Config(net::DEVICE);
    config.enable()?;
    let layout = Layout::read(&config);
    let (Some(common_region), Some(notify_region), Some(device_region)) = (layout.common, layout.notify, layout.device) else {
        println!("no virtio common, notify or device structure");
        return Err(Error::Invalid);
    };

    let mut bars: [Option<Mmio>; 6] = [None, None, None, None, None, None];
    for region in [common_region, notify_region, device_region] {
        let bar = region.bar as usize;
        if bars[bar].is_none() {
            let slot = net::BARS + bar;
            if identify(slot).map(|(kind, _)| kind) != Ok(abi::kind::DEVICE_MEMORY) {
                println!("BAR {} holds a structure and was not given to us", bar);
                return Err(Error::Empty);
            }
            bars[bar] = Some(Mmio::map(slot)?);
        }
    }

    let mut pages = Pages::map(net::QUEUE)?;
    if pages.len < (TX_FIRST + TX_BUFFERS) * PAGE {
        println!("only {} bytes of queue memory", pages.len);
        return Err(Error::NoSpace);
    }
    let ring = queue::Layout::new(queue::MAX_SIZE).ok_or(Error::Invalid)?;
    // SAFETY: pages 0 and 1 of the queue memory are ours, mapped writable
    // for the life of the task, 4 KiB aligned, each holds a whole ring, and
    // the only other party to them is the device they are about to be given
    // to.
    let (rx, tx) = unsafe { (Queue::new(pages.page(RX_RING), ring), Queue::new(pages.page(TX_RING), ring)) };
    // Receive buffers are written by the device; start from nothing.
    for page in RX_FIRST..TX_FIRST + TX_BUFFERS {
        pages.bytes(page, 0, PAGE).fill(0);
    }
    let mut nic = Nic {
        bars,
        common: (common_region.bar as usize, common_region.offset as usize),
        rx_doorbell: (notify_region.bar as usize, notify_region.offset as usize),
        tx_doorbell: (notify_region.bar as usize, notify_region.offset as usize),
        rx,
        tx,
        pages,
        mac: [0; 6],
        rx_page: [0; queue::MAX_SIZE as usize],
        tx_page: [0; queue::MAX_SIZE as usize],
        tx_free: (TX_FIRST..TX_FIRST + TX_BUFFERS).collect(),
    };

    nic.write8(common::DEVICE_STATUS, 0);
    while nic.read8(common::DEVICE_STATUS) != 0 {
        yield_now();
    }
    let mut state = status::ACKNOWLEDGE | status::DRIVER;
    nic.write8(common::DEVICE_STATUS, status::ACKNOWLEDGE);
    nic.write8(common::DEVICE_STATUS, state);

    // Virtio 1 and the hardware address, and nothing else: no offloads, no
    // merged buffers, no control queue.
    nic.write32(common::DEVICE_FEATURE_SELECT, 0);
    let low = nic.read32(common::DEVICE_FEATURE) as u64;
    nic.write32(common::DEVICE_FEATURE_SELECT, 1);
    let offered = low | (nic.read32(common::DEVICE_FEATURE) as u64) << 32;
    if offered & F_VERSION_1 == 0 || offered & frames::F_MAC == 0 {
        println!("the card does not speak virtio 1 with a hardware address");
        nic.write8(common::DEVICE_STATUS, state | status::FAILED);
        return Err(Error::Invalid);
    }
    let wanted = F_VERSION_1 | frames::F_MAC;
    nic.write32(common::DRIVER_FEATURE_SELECT, 0);
    nic.write32(common::DRIVER_FEATURE, wanted as u32);
    nic.write32(common::DRIVER_FEATURE_SELECT, 1);
    nic.write32(common::DRIVER_FEATURE, (wanted >> 32) as u32);
    state |= status::FEATURES_OK;
    nic.write8(common::DEVICE_STATUS, state);
    if nic.read8(common::DEVICE_STATUS) & status::FEATURES_OK == 0 {
        println!("the card would not accept our features");
        return Err(Error::Refused);
    }

    nic.write16(common::MSIX_CONFIG, common::NO_VECTOR);
    let rx_offset = set_up_queue(&nic, frames::RX_QUEUE, RX_RING, &ring)?;
    let tx_offset = set_up_queue(&nic, frames::TX_QUEUE, TX_RING, &ring)?;
    nic.rx_doorbell.1 += rx_offset * layout.notify_multiplier as usize;
    nic.tx_doorbell.1 += tx_offset * layout.notify_multiplier as usize;

    // The hardware address is the first six bytes of the device's own
    // configuration (5.1.4).
    let (mmio, base) = nic.mmio((device_region.bar as usize, device_region.offset as usize));
    let mut mac = [0u8; 6];
    for (i, byte) in mac.iter_mut().enumerate() {
        *byte = mmio.read8(base + i);
    }
    nic.mac = mac;

    for page in RX_FIRST..RX_FIRST + RX_BUFFERS {
        nic.offer(page)?;
    }
    nic.write8(common::DEVICE_STATUS, state | status::DRIVER_OK);
    nic.ring(nic.rx_doorbell, frames::RX_QUEUE);
    Ok(nic)
}

/// The text of a call, and the page it makes.
struct Service {
    nic: Option<Nic>,
    stack: Stack,
    text: [u8; net::TEXT_MAX],
    text_len: usize,
    response: Vec<u8>,
    ping_seq: u16,
}

type Outcome<T> = Result<T, u64>;

impl Service {
    /// Take what the card has, run the clock, and send what is due.
    fn pump(&mut self) {
        let now = now_ms();
        let Some(nic) = &mut self.nic else { return };
        let stack = &mut self.stack;
        nic.receive(|frame| stack.input(now, frame));
        stack.poll(now);
        while let Some(frame) = stack.next_frame() {
            nic.send(&frame);
        }
    }

    /// Pump until `done` or `wait` milliseconds have passed. Says whether it
    /// was done.
    fn spin(&mut self, wait: u64, mut done: impl FnMut(&mut Stack) -> bool) -> bool {
        let deadline = now_ms() + wait;
        loop {
            self.pump();
            if done(&mut self.stack) {
                return true;
            }
            if now_ms() >= deadline {
                return false;
            }
            yield_now();
        }
    }

    /// An address to be had, asking for one if there is none.
    fn ensure_lease(&mut self) -> Outcome<()> {
        if self.nic.is_none() {
            return Err(net::NO_ADDRESS);
        }
        if self.stack.lease().is_none() {
            self.stack.dhcp_start(now_ms());
            self.spin(DHCP_WAIT_MS, |stack| stack.lease().is_some() || stack.dhcp_failed());
        }
        match self.stack.lease() {
            Some(_) => Ok(()),
            None => Err(net::NO_ADDRESS),
        }
    }

    fn text(&self) -> Outcome<&str> {
        core::str::from_utf8(&self.text[..self.text_len]).map_err(|_| net::BAD_URL)
    }

    fn resolve(&mut self, name: &str) -> Outcome<Ip> {
        if let Some(ip) = parse_ip(name) {
            return Ok(ip);
        }
        if !dns::valid_name(name) {
            return Err(net::BAD_URL);
        }
        self.ensure_lease()?;
        self.stack.dns_start(now_ms(), name).map_err(|_| net::BAD_URL)?;
        let mut answer = None;
        self.spin(DNS_WAIT_MS, |stack| {
            answer = stack.dns_result();
            answer.is_some()
        });
        match answer {
            Some(Ok(ip)) => Ok(ip),
            Some(Err(DnsError::NotFound)) => Err(net::NOT_FOUND),
            Some(Err(DnsError::Unaskable)) => Err(net::BAD_URL),
            Some(Err(DnsError::Failed)) | None => Err(net::TIMEOUT),
        }
    }

    fn ping(&mut self, ip: Ip) -> Outcome<u32> {
        self.ensure_lease()?;
        self.ping_seq = self.ping_seq.wrapping_add(1);
        if !self.stack.ping_start(now_ms(), ip, self.ping_seq) {
            return Err(net::NO_ADDRESS);
        }
        let mut result = None;
        self.spin(5_000, |stack| {
            result = stack.ping_result();
            result.is_some()
        });
        match result {
            Some(Some(ms)) => Ok(ms),
            _ => Err(net::TIMEOUT),
        }
    }

    /// One GET of `url` from `ip`: the whole response, head and body as they
    /// came, up to the most that is kept.
    fn get(&mut self, ip: Ip, url: &Url) -> Outcome<Vec<u8>> {
        self.ensure_lease()?;
        if !self.stack.tcp_open(now_ms(), ip, url.port) {
            return Err(net::NO_ADDRESS);
        }
        let connected = self.spin(CONNECT_WAIT_MS, |stack| {
            stack.tcp().is_none_or(|t| t.can_write() || t.is_closed())
        });
        let opened = self.stack.tcp().is_some_and(|t| t.can_write());
        if !opened {
            let error = self.stack.tcp().and_then(|t| t.error());
            self.stack.tcp_drop(now_ms());
            return Err(match (connected, error) {
                (_, Some(tcp::Error::Reset)) => net::REFUSED,
                _ => net::TIMEOUT,
            });
        }

        let request = http::request(url);
        let mut sent = 0;
        let mut raw: Vec<u8> = Vec::new();
        let mut head: Option<http::Head> = None;
        let mut failure = None;
        let started = now_ms();
        let mut last_byte = started;
        let mut finished = false;
        while !finished {
            self.pump();
            let now = now_ms();
            let Some(connection) = self.stack.tcp() else { break };
            if sent < request.len() {
                sent += connection.write(&request.as_bytes()[sent..]);
            }
            let got = connection.read();
            if !got.is_empty() {
                last_byte = now;
                raw.extend_from_slice(&got);
            }
            let eof = connection.eof();
            let closed = connection.is_closed();
            let error = connection.error();
            if head.is_none() {
                match http::parse_head(&raw) {
                    Ok(parsed) => head = parsed,
                    Err(Bad::Status) | Err(Bad::Chunks) => {
                        failure = Some(net::BAD_RESPONSE);
                        break;
                    }
                }
            }
            if let Some(head) = &head {
                finished = http::is_complete(head, &raw[head.len..]);
            }
            if eof || (closed && error.is_none()) {
                finished = true;
            } else if closed || error.is_some() {
                // A reset or a timeout after some of the page arrived is
                // still a page, as far as it goes.
                if raw.is_empty() {
                    failure = Some(if error == Some(tcp::Error::Reset) { net::REFUSED } else { net::TIMEOUT });
                }
                break;
            }
            if raw.len() >= net::RESPONSE_MAX {
                break;
            }
            if now.saturating_sub(last_byte) > STALL_MS || now.saturating_sub(started) > FETCH_WAIT_MS {
                if raw.is_empty() {
                    failure = Some(net::TIMEOUT);
                }
                break;
            }
            yield_now();
        }

        // Say goodbye properly if there is anyone to say it to.
        if let Some(connection) = self.stack.tcp() {
            connection.close();
        }
        self.spin(1_000, |stack| stack.tcp().is_none_or(|t| t.is_closed()));
        self.stack.tcp_drop(now_ms());
        match failure {
            Some(status) => Err(status),
            None => Ok(raw),
        }
    }

    /// Fetch what the text buffer names, following redirects to other `http`
    /// URLs. Keeps the response, with the body joined if it came in chunks,
    /// and says the HTTP status and how long the head is.
    fn fetch(&mut self) -> Outcome<(u16, usize)> {
        let mut url = http::parse_url(self.text()?).map_err(|error| match error {
            UrlError::Https => net::HTTPS,
            _ => net::BAD_URL,
        })?;
        for hop in 0..=REDIRECTS {
            let ip = self.resolve(&url.host.clone())?;
            let raw = self.get(ip, &url)?;
            let Some(head) = http::parse_head(&raw).map_err(|_| net::BAD_RESPONSE)? else {
                return Err(net::BAD_RESPONSE);
            };
            let moved = matches!(head.status, 301 | 302 | 303 | 307 | 308);
            if moved && hop < REDIRECTS {
                if let Some(next) = head.location.as_deref().and_then(|location| follow(&url, location)) {
                    println!("redirected to {}{}", next.host, next.path);
                    url = next;
                    continue;
                }
            }
            let mut kept = raw[..head.len].to_vec();
            let body = &raw[head.len..];
            if head.chunked {
                match http::dechunk(body) {
                    Ok((joined, _)) => kept.extend_from_slice(&joined),
                    Err(_) => return Err(net::BAD_RESPONSE),
                }
            } else {
                kept.extend_from_slice(body);
            }
            kept.truncate(net::RESPONSE_MAX);
            let total = kept.len();
            self.response = kept;
            return Ok((head.status, head.len.min(total)));
        }
        Err(net::FAILED)
    }

    fn info(&self) -> [u64; 4] {
        let word = |ip: Ip| u32::from_le_bytes(ip) as u64;
        let mut mac = 0u64;
        let hardware = self.nic.as_ref().map_or([0; 6], |nic| nic.mac);
        for (i, byte) in hardware.iter().enumerate() {
            mac |= (*byte as u64) << (8 * i);
        }
        match self.stack.lease() {
            Some(lease) => [
                word(lease.ip) | word(lease.mask) << 32,
                word(lease.gateway) | word(lease.dns) << 32,
                mac,
                lease.seconds as u64 | 1 << 32,
            ],
            None => [0, 0, mac, 0],
        }
    }

    fn handle(&mut self, message: Message) -> [u64; 4] {
        let words = message.words;
        let answer = |result: Outcome<[u64; 3]>| match result {
            Ok([a, b, c]) => [net::OK, a, b, c],
            Err(status) => [status, 0, 0, 0],
        };
        match message.label {
            net::INFO => {
                // Ask for an address now if there is none, so the answer is
                // the network's and not just the lack of one.
                let _ = self.ensure_lease();
                self.info()
            }
            net::PING => {
                let ip = (words[0] as u32).to_le_bytes();
                answer(self.ping(ip).map(|ms| [ms as u64, 0, 0]))
            }
            net::PUT => {
                let offset = (words[0] & 0xffff_ffff) as usize;
                let total = (words[0] >> 32) as usize;
                if total > net::TEXT_MAX || offset > total {
                    return [net::BAD_URL, 0, 0, 0];
                }
                let mut bytes = [0u8; 24];
                for (i, word) in words[1..].iter().enumerate() {
                    bytes[8 * i..8 * i + 8].copy_from_slice(&word.to_le_bytes());
                }
                let take = (total - offset).min(24);
                self.text[offset..offset + take].copy_from_slice(&bytes[..take]);
                self.text_len = total;
                [net::OK, 0, 0, 0]
            }
            net::RESOLVE => {
                let result = self.text().map(String::from).and_then(|name| self.resolve(&name));
                answer(result.map(|ip| [u32::from_le_bytes(ip) as u64, 0, 0]))
            }
            net::FETCH => {
                let result = self.fetch();
                answer(result.map(|(status, head)| [status as u64, head as u64, self.response.len() as u64]))
            }
            net::READ => {
                let offset = words[0] as usize;
                let mut out = [0u64; 4];
                for (i, word) in out.iter_mut().enumerate() {
                    let mut bytes = [0u8; 8];
                    for (j, byte) in bytes.iter_mut().enumerate() {
                        *byte = self.response.get(offset + 8 * i + j).copied().unwrap_or(0);
                    }
                    *word = u64::from_le_bytes(bytes);
                }
                out
            }
            _ => [net::FAILED, 0, 0, 0],
        }
    }
}

/// Where a `Location` header sends us from `from`: a full `http` URL, a
/// path on the same host, or `//host/path`. `https` and anything else it
/// does not understand is `None`, and the redirect is shown, not followed.
fn follow(from: &Url, location: &str) -> Option<Url> {
    if location.starts_with("//") {
        return http::parse_url(&alloc::format!("http:{location}")).ok();
    }
    if location.starts_with('/') {
        return Some(Url { host: from.host.clone(), port: from.port, path: location.into() });
    }
    if location.contains("://") {
        return http::parse_url(location).ok();
    }
    None
}

fn main() {
    corrode_rt::log::set(net::LOG);
    if corrode_rt::heap::init(net::POOL, net::HEAP, net::HEAP_PAGES).is_err() {
        println!("no memory for a heap");
        return;
    }
    // Without a card this still answers, every call with why: a terminal
    // that called and waited on a driver that had gone would wait for good.
    let nic = match bring_up() {
        Ok(nic) => Some(nic),
        Err(error) => {
            println!("no card: {:?}", error);
            None
        }
    };
    let mac = nic.as_ref().map_or([0; 6], |nic| nic.mac);
    let seed = now_ns() ^ u64::from_le_bytes([mac[0], mac[1], mac[2], mac[3], mac[4], mac[5], 0x5a, 0xa5]);
    let mut service = Service {
        stack: Stack::new(mac, seed),
        nic,
        text: [0; net::TEXT_MAX],
        text_len: 0,
        response: Vec::new(),
        ping_seq: 0,
    };

    if service.nic.is_some() {
        println!(
            "card {:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}",
            mac[0], mac[1], mac[2], mac[3], mac[4], mac[5]
        );
        match service.ensure_lease() {
            Ok(()) => {
                let lease = *service.stack.lease().expect("just leased");
                println!(
                    "address {} gateway {} dns {}",
                    dotted(lease.ip),
                    dotted(lease.gateway),
                    dotted(lease.dns)
                );
                // The gateway answering is the first proof that frames
                // leave and come back: say so, once, where the boot log
                // can be read by a test.
                match service.ping(lease.gateway) {
                    Ok(ms) => println!("gateway answered a ping in {} ms", ms),
                    Err(status) => println!("gateway did not answer a ping (status {})", status),
                }
            }
            Err(_) => println!("no address: the card has no network behind it"),
        }
    }
    println!("ready");

    loop {
        let received = match recv(net::SERVE, None, Some(net::REPLY)) {
            Ok(received) => received,
            Err(error) => {
                println!("cannot receive: {:?}", error);
                return;
            }
        };
        let words = service.handle(received.message);
        if identify(net::REPLY).is_ok() {
            let _ = reply(net::REPLY, Message::new(abi::STATUS_OK, words));
        }
    }
}
