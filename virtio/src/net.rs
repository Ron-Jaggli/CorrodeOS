//! The virtio network device's frames (5.1).
//!
//! The device has two queues that matter here: queue 0, where the driver
//! leaves empty buffers for frames to arrive in, and queue 1, where it
//! leaves frames to send. Each buffer starts with a small header in front of
//! the Ethernet frame; this driver asks for no offloads, so every field in
//! it is zero going out and none of it is read coming in.

/// The device's MAC address is in its configuration space (5.1.4).
pub const F_MAC: u64 = 1 << 5;

/// Receive and transmit queues, by number (5.1.2).
pub const RX_QUEUE: u16 = 0;
pub const TX_QUEUE: u16 = 1;

/// Bytes of `struct virtio_net_hdr` before each frame. With virtio 1 it is
/// always twelve: ten of header and the two-byte buffer count that only
/// means something if buffers may be merged, which they are not here.
pub const HEADER_LEN: usize = 12;

/// The longest Ethernet frame the stack makes: 1500 of payload and 14 of
/// header. The device may hand over more (VLAN tags, jumbo frames) if the
/// receive buffer has room; the driver drops what does not fit.
pub const FRAME_MAX: usize = 1514;

/// Write the header for a frame to send and say how long it is.
pub fn header(out: &mut [u8]) -> usize {
    out[..HEADER_LEN].fill(0);
    HEADER_LEN
}

/// The frame in a received buffer, given the bytes the device wrote: the
/// buffer less its header, if there is anything left and it is a frame the
/// stack could have.
pub fn frame(buffer: &[u8], written: usize) -> Option<&[u8]> {
    let written = written.min(buffer.len());
    (written > HEADER_LEN + 14 && written - HEADER_LEN <= FRAME_MAX).then(|| &buffer[HEADER_LEN..written])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_header_is_twelve_zero_bytes_and_leaves_the_rest_alone() {
        let mut out = [0xaa; 20];
        assert_eq!(header(&mut out), 12);
        assert_eq!(&out[..12], &[0; 12]);
        assert_eq!(&out[12..], &[0xaa; 8]);
    }

    #[test]
    fn a_received_frame_is_what_follows_the_header_and_nothing_odd_gets_through() {
        let mut buffer = [0u8; 2048];
        buffer[12..16].copy_from_slice(b"abcd");
        assert_eq!(frame(&buffer, 12 + 60).map(<[u8]>::len), Some(60));
        assert_eq!(&frame(&buffer, 12 + 60).unwrap()[..4], b"abcd");
        // Nothing but a header, or less than an Ethernet header, or more
        // than a frame can be.
        assert!(frame(&buffer, 12).is_none());
        assert!(frame(&buffer, 12 + 13).is_none());
        assert!(frame(&buffer, 12 + FRAME_MAX + 1).is_none());
        assert!(frame(&buffer, 12 + FRAME_MAX).is_some());
        // A device that claims more than the buffer holds is clamped.
        assert!(frame(&buffer[..100], 5000).is_some());
    }
}
