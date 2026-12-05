//! The first two RPCs a driver sends GSP-RM, as bytes: `GSP_SET_SYSTEM_INFO`
//! and `SET_REGISTRY`. **Encoding only; never sent to a card.**
//!
//! Nova v6.19 sends both before starting the GSP (`Gsp::boot`), as the
//! first two messages on the command queue ([`crate::msgq`]); v6.18 sends
//! neither. The payload layouts are OpenRM's: `GspSystemInfo` in
//! `src/nvidia/inc/kernel/gpu/gsp/gsp_static_config.h` (928 bytes, with
//! `BUSINFO`, `ACPI_METHOD_DATA`, `GSP_VF_INFO` and `GSP_PCIE_CONFIG_REG`
//! from their own headers), `PACKED_REGISTRY_TABLE` and
//! `PACKED_REGISTRY_ENTRY` in `src/nvidia/generated/g_os_nvoc.h`. The function
//! numbers are `rpc_global_enums.h`'s. A host test lays the structs out from
//! those headers and checks every offset used here and the sizes.
//!
//! Which fields are set, and to what, follows Nova v6.19's
//! `GspSetSystemInfo::init` and `SetRegistry` -- with two exceptions where
//! Nova and OpenRM's `RmPackageRegistry` / `regCopyEntriesToPackedBuffer`
//! differ, and this follows OpenRM, whose GSP-RM reads the table:
//!
//! * `PACKED_REGISTRY_TABLE.size`: OpenRM counts the whole table, its 8-byte
//!   header included; Nova counts the entries and strings only.
//! * `PACKED_REGISTRY_ENTRY.length` for a DWORD entry: OpenRM writes 4
//!   (`sizeof(NvU32)`); Nova writes 0.

use core::ops::Range;

/// `NV_VGPU_MSG_FUNCTION_GSP_SET_SYSTEM_INFO`.
pub const FUNCTION_GSP_SET_SYSTEM_INFO: u32 = 72;
/// `NV_VGPU_MSG_FUNCTION_SET_REGISTRY`.
pub const FUNCTION_SET_REGISTRY: u32 = 73;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The output buffer is too small; this many bytes are needed.
    BufferTooSmall(usize),
    /// A registry key that is empty or holds a NUL byte.
    BadKey,
    /// More registry data than a 32-bit offset can address.
    TooLarge,
}

/// `GspSystemInfo`.
pub mod system_info {
    pub const SIZE: usize = 928;
    pub const GPU_PHYS_ADDR: usize = 0;
    pub const GPU_PHYS_FB_ADDR: usize = 8;
    pub const GPU_PHYS_INST_ADDR: usize = 16;
    pub const NV_DOMAIN_BUS_DEVICE_FUNC: usize = 32;
    pub const MAX_USER_VA: usize = 72;
    pub const PCI_CONFIG_MIRROR_BASE: usize = 80;
    pub const PCI_CONFIG_MIRROR_SIZE: usize = 84;
    pub const PCI_DEVICE_ID: usize = 88;
    pub const PCI_SUB_DEVICE_ID: usize = 92;
    pub const PCI_REVISION_ID: usize = 96;
    pub const B_IS_PRIMARY: usize = 896;
    pub const B_PRESERVE_VIDEO_MEMORY_ALLOCATIONS: usize = 908;
}

/// What `GSP_SET_SYSTEM_INFO` tells GSP-RM about the card's place on the
/// bus. A card driver reads these from the PCI device; a dry run makes
/// them up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SystemInfo {
    /// Bus addresses of BAR0 (registers), BAR1 (framebuffer) and BAR3
    /// (instance memory): `resource_start(0)`, `(1)`, `(3)`.
    pub bar0: u64,
    pub bar1: u64,
    pub bar3: u64,
    /// `pci_dev_id`: bus << 8 | devfn.
    pub bus_device_function: u64,
    pub vendor: u16,
    pub device: u16,
    pub subsystem_vendor: u16,
    pub subsystem_device: u16,
    pub revision: u8,
}

impl SystemInfo {
    /// The payload, 928 bytes, into `out`; everything Nova leaves zero is
    /// zero. Returns the length.
    pub fn encode(&self, out: &mut [u8]) -> Result<usize, Error> {
        use system_info::*;
        let out = out
            .get_mut(..SIZE)
            .ok_or(Error::BufferTooSmall(SIZE))?;
        out.fill(0);
        let put64 = |out: &mut [u8], at: usize, value: u64| {
            out[at..at + 8].copy_from_slice(&value.to_le_bytes())
        };
        let put32 = |out: &mut [u8], at: usize, value: u32| {
            out[at..at + 4].copy_from_slice(&value.to_le_bytes())
        };
        put64(out, GPU_PHYS_ADDR, self.bar0);
        put64(out, GPU_PHYS_FB_ADDR, self.bar1);
        put64(out, GPU_PHYS_INST_ADDR, self.bar3);
        put64(out, NV_DOMAIN_BUS_DEVICE_FUNC, self.bus_device_function);
        // Nova's value: the top of a 47-bit user address space, less a page.
        put64(out, MAX_USER_VA, (1 << 47) - 4096);
        put32(out, PCI_CONFIG_MIRROR_BASE, 0x08_8000);
        put32(out, PCI_CONFIG_MIRROR_SIZE, 0x00_1000);
        put32(
            out,
            PCI_DEVICE_ID,
            u32::from(self.device) << 16 | u32::from(self.vendor),
        );
        put32(
            out,
            PCI_SUB_DEVICE_ID,
            u32::from(self.subsystem_device) << 16 | u32::from(self.subsystem_vendor),
        );
        put32(out, PCI_REVISION_ID, u32::from(self.revision));
        out[B_IS_PRIMARY] = 0;
        out[B_PRESERVE_VIDEO_MEMORY_ALLOCATIONS] = 0;
        Ok(SIZE)
    }
}

/// `PACKED_REGISTRY_TABLE` (`size`, `numEntries`, then the entries) and
/// `PACKED_REGISTRY_ENTRY` (`nameOffset`, `type`, `data`, `length`).
pub mod registry {
    pub const TABLE_HEADER: usize = 8;
    pub const SIZE: usize = 0;
    pub const NUM_ENTRIES: usize = 4;
    pub const ENTRY: usize = 16;
    pub const NAME_OFFSET: usize = 0;
    pub const TYPE: usize = 4;
    pub const DATA: usize = 8;
    pub const LENGTH: usize = 12;
    /// `REGISTRY_TABLE_ENTRY_TYPE_DWORD`.
    pub const TYPE_DWORD: u8 = 1;
}

/// The three keys Nova v6.19 sends, each set to 1: secondary bus reset
/// allowed, PCI configuration kept over a reset, and booting even if the
/// device id is not in GSP-RM's product table.
pub const NOVA_REGISTRY: [(&str, u32); 3] = [
    ("RMSecBusResetEnable", 1),
    ("RMForcePcieConfigSave", 1),
    ("RMDevidCheckIgnore", 1),
];

/// Bytes a registry table of `entries` takes.
pub fn registry_len(entries: &[(&str, u32)]) -> usize {
    registry::TABLE_HEADER
        + entries.len() * registry::ENTRY
        + entries.iter().map(|(key, _)| key.len() + 1).sum::<usize>()
}

/// `SET_REGISTRY`'s payload into `out`: the table, the entries (all DWORD),
/// then the NUL-terminated keys, each `nameOffset` counted from the start of
/// the table. Returns the length.
pub fn encode_registry(entries: &[(&str, u32)], out: &mut [u8]) -> Result<usize, Error> {
    for (key, _) in entries {
        if key.is_empty() || key.as_bytes().contains(&0) {
            return Err(Error::BadKey);
        }
    }
    let len = registry_len(entries);
    let total = u32::try_from(len).map_err(|_| Error::TooLarge)?;
    let count = u32::try_from(entries.len()).map_err(|_| Error::TooLarge)?;
    let out = out.get_mut(..len).ok_or(Error::BufferTooSmall(len))?;
    out.fill(0);
    let put32 = |out: &mut [u8], at: usize, value: u32| {
        out[at..at + 4].copy_from_slice(&value.to_le_bytes())
    };
    put32(out, registry::SIZE, total);
    put32(out, registry::NUM_ENTRIES, count);
    let mut name = registry::TABLE_HEADER + entries.len() * registry::ENTRY;
    for (i, (key, value)) in entries.iter().enumerate() {
        let entry = registry::TABLE_HEADER + i * registry::ENTRY;
        put32(out, entry + registry::NAME_OFFSET, name as u32);
        out[entry + registry::TYPE] = registry::TYPE_DWORD;
        put32(out, entry + registry::DATA, *value);
        put32(out, entry + registry::LENGTH, 4);
        let keyed: Range<usize> = name..name + key.len();
        out[keyed].copy_from_slice(key.as_bytes());
        name += key.len() + 1;
    }
    Ok(len)
}
