//! Finding a virtio device's structures through PCI (4.1.4).
//!
//! A modern virtio device describes itself with vendor-specific PCI
//! capabilities, each saying which BAR one of its structures is behind and
//! where in it. A driver reads those through its configuration space
//! capability, then maps the BARs it was given.

use corrode_pci::{Capabilities, ConfigSpace, CAP_VENDOR};

pub const COMMON: u8 = 1;
pub const NOTIFY: u8 = 2;
pub const ISR: u8 = 3;
pub const DEVICE: u8 = 4;
pub const SHM: u8 = 8;

/// Maximum number of VirtIO shared memory capabilities tracked per device.
pub const MAX_SHM: usize = 4;

/// One structure: which BAR, how far in, how long.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    pub bar: u8,
    pub offset: u32,
    pub length: u32,
}

/// One shared memory region (`VIRTIO_PCI_CAP_SHM_CFG`, VirtIO 1.2 §4.1.4.8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShmRegion {
    pub id: u8,
    pub bar: u8,
    pub offset: u64,
    pub length: u64,
}

/// Where everything is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Layout {
    pub common: Option<Region>,
    pub notify: Option<Region>,
    /// Bytes between one queue's doorbell and the next.
    pub notify_multiplier: u32,
    pub isr: Option<Region>,
    pub device: Option<Region>,
    pub shm: [Option<ShmRegion>; MAX_SHM],
}

impl Layout {
    /// Read every virtio capability a function has. The first of each kind
    /// wins, as the specification asks: a device may offer alternatives and
    /// lists the one it prefers first.
    pub fn read(config: &impl ConfigSpace) -> Layout {
        let mut layout = Layout::default();
        for (id, at) in Capabilities::new(config) {
            if id != CAP_VENDOR {
                continue;
            }
            let at = at as u16;
            let cap_len = config.read8(at + 2);
            let kind = config.read8(at + 3);
            let bar = config.read8(at + 4);
            // BARs past the sixth are reserved values, not BARs.
            if bar > 5 {
                continue;
            }
            if kind == SHM {
                if cap_len < 24 {
                    continue;
                }
                let shm_id = config.read8(at + 5);
                let offset = (config.read32(at + 8) as u64) | ((config.read32(at + 16) as u64) << 32);
                let length = (config.read32(at + 12) as u64) | ((config.read32(at + 20) as u64) << 32);
                let already = layout.shm.iter().flatten().any(|s| s.id == shm_id);
                if !already {
                    if let Some(slot) = layout.shm.iter_mut().find(|s| s.is_none()) {
                        *slot = Some(ShmRegion {
                            id: shm_id,
                            bar,
                            offset,
                            length,
                        });
                    }
                }
                continue;
            }
            let region = Region {
                bar,
                offset: config.read32(at + 8),
                length: config.read32(at + 12),
            };
            let slot = match kind {
                COMMON => &mut layout.common,
                NOTIFY => &mut layout.notify,
                ISR => &mut layout.isr,
                DEVICE => &mut layout.device,
                _ => continue,
            };
            if slot.is_none() {
                *slot = Some(region);
                if kind == NOTIFY {
                    layout.notify_multiplier = config.read32(at + 16);
                }
            }
        }
        layout
    }

    pub fn shm_by_id(&self, id: u8) -> Option<ShmRegion> {
        self.shm.iter().flatten().copied().find(|s| s.id == id)
    }

    /// The host-visible GPU blob window (`VIRTIO_GPU_SHM_ID_HOST_VISIBLE = 1`,
    /// or `0` on older devices).
    pub fn host_visible_shm(&self) -> Option<ShmRegion> {
        self.shm_by_id(1).or_else(|| self.shm_by_id(0))
    }
}

/// Offsets into the common configuration structure (4.1.4.3).
pub mod common {
    pub const DEVICE_FEATURE_SELECT: usize = 0x00;
    pub const DEVICE_FEATURE: usize = 0x04;
    pub const DRIVER_FEATURE_SELECT: usize = 0x08;
    pub const DRIVER_FEATURE: usize = 0x0c;
    pub const MSIX_CONFIG: usize = 0x10;
    pub const NUM_QUEUES: usize = 0x12;
    pub const DEVICE_STATUS: usize = 0x14;
    pub const CONFIG_GENERATION: usize = 0x15;
    pub const QUEUE_SELECT: usize = 0x16;
    pub const QUEUE_SIZE: usize = 0x18;
    pub const QUEUE_MSIX_VECTOR: usize = 0x1a;
    pub const QUEUE_ENABLE: usize = 0x1c;
    pub const QUEUE_NOTIFY_OFF: usize = 0x1e;
    pub const QUEUE_DESC: usize = 0x20;
    pub const QUEUE_DRIVER: usize = 0x28;
    pub const QUEUE_DEVICE: usize = 0x30;
    /// Written to a vector register to mean "no interrupt for this".
    pub const NO_VECTOR: u16 = 0xffff;
}

#[cfg(test)]
mod tests {
    use super::*;
    use corrode_pci::{CAPABILITIES, STATUS, Width};

    struct ArrayConfig([u8; 256]);

    impl ArrayConfig {
        fn new() -> Self {
            let mut c = [0u8; 256];
            // Status capabilities bit (bit 4 of status @ 0x06)
            c[STATUS as usize] = 1 << 4;
            c[CAPABILITIES as usize] = 0x40;
            Self(c)
        }

        fn put8(&mut self, at: u16, v: u8) {
            self.0[at as usize] = v;
        }

        fn put32(&mut self, at: u16, v: u32) {
            self.0[at as usize..at as usize + 4].copy_from_slice(&v.to_le_bytes());
        }
    }

    impl ConfigSpace for ArrayConfig {
        fn read(&self, offset: u16, width: Width) -> u32 {
            let at = offset as usize;
            match width {
                Width::Byte => self.0[at] as u32,
                Width::Word => u16::from_le_bytes([self.0[at], self.0[at + 1]]) as u32,
                Width::Dword => {
                    u32::from_le_bytes([self.0[at], self.0[at + 1], self.0[at + 2], self.0[at + 3]])
                }
            }
        }

        fn write(&self, _offset: u16, _width: Width, _value: u32) {}
    }

    fn write_shm_cap(cfg: &mut ArrayConfig, at: u16, next: u8, len: u8, bar: u8, id: u8, off: u64, size: u64) {
        cfg.put8(at, CAP_VENDOR);
        cfg.put8(at + 1, next);
        cfg.put8(at + 2, len);
        cfg.put8(at + 3, SHM);
        cfg.put8(at + 4, bar);
        cfg.put8(at + 5, id);
        cfg.put32(at + 8, off as u32);
        cfg.put32(at + 12, size as u32);
        cfg.put32(at + 16, (off >> 32) as u32);
        cfg.put32(at + 20, (size >> 32) as u32);
    }

    #[test]
    fn reads_64bit_shm_cfg_and_ignores_invalid() {
        let mut cfg = ArrayConfig::new();
        // Short SHM cap (< 24) should be skipped
        write_shm_cap(&mut cfg, 0x40, 0x60, 16, 4, 1, 0, 0x1000);
        // Valid 64-bit SHM cap at 0x60 with shmid=1 on BAR 4
        write_shm_cap(&mut cfg, 0x60, 0x80, 24, 4, 1, 0x1_0000_2000, 0x2_1000_0000);
        // Invalid BAR 6 should be ignored
        write_shm_cap(&mut cfg, 0x80, 0xa0, 24, 6, 2, 0, 0x1000);
        // Valid SHM cap with shmid=0 on BAR 2
        write_shm_cap(&mut cfg, 0xa0, 0, 24, 2, 0, 0x4000, 0x8000);

        let layout = Layout::read(&cfg);
        assert_eq!(
            layout.shm_by_id(1),
            Some(ShmRegion {
                id: 1,
                bar: 4,
                offset: 0x1_0000_2000,
                length: 0x2_1000_0000,
            })
        );
        assert_eq!(layout.shm_by_id(2), None);
        assert_eq!(
            layout.shm_by_id(0),
            Some(ShmRegion {
                id: 0,
                bar: 2,
                offset: 0x4000,
                length: 0x8000,
            })
        );
        // host_visible_shm prefers id=1 over id=0
        assert_eq!(layout.host_visible_shm().map(|s| s.id), Some(1));
    }
}
