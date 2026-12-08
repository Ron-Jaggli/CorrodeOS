//! Device memory in a task's address space.
//!
//! A driver in ring 3 needs its device's registers, and the syscall boundary
//! takes no pointers. So this is [`crate::surface::map`] again with a
//! different object behind the capability: the task says "put this in my
//! address space" and the kernel says where it went and how long it is.
//!
//! The address depends only on which region it is, so mapping twice is
//! harmless and gives the same answer, and no task ever names a physical
//! address. What a task can reach is exactly the BARs it holds capabilities
//! to -- which for a task holding none is nothing, the same as before there
//! was any of this.
//!
//! # What is held back
//!
//! If a device keeps its MSI-X table behind a BAR, the pages holding that
//! table are not mapped. The table is where each interrupt's destination is
//! written; a driver that could write it could aim a message at any vector
//! on any CPU. The kernel programs it, in [`crate::irq`], and the driver
//! finds a hole there.

use crate::arch::x86_64;
use crate::cap::{self, CapError, CapPtr, Rights};
use crate::mm::paging;
use crate::pci;
use crate::task;

const PAGE: u64 = 4096;
const PAGE_2M: u64 = 2 * 1024 * 1024;

/// Where device memory is mapped in a task: a terabyte up, far above its
/// code, its stack and any surface.
pub const USER_BASE: u64 = 0x0000_0100_0000_0000;

/// Address space set aside for each region, and so the largest BAR that can
/// be mapped at all: 4 GiB.
const SPAN: u64 = 4 << 30;

/// Regions with a place in a task. The table would have to hold more
/// devices than a machine has slots before this mattered.
const REGIONS: usize = 1024;

/// Where a region goes in the lower half of any task that maps it.
pub fn user_address(index: usize) -> u64 {
    USER_BASE + index as u64 * SPAN
}

/// Where a region is in the task that asked, and how much of it there is.
pub struct Mapped {
    pub address: u64,
    pub len: u64,
}

/// Map the device memory in `slot` into the calling task. Requires READ; the
/// mapping is writable only if the capability also carries WRITE.
///
/// Register BARs are uncached (`PCD|PWT`); prefetchable shared-memory BARs (such
/// as VirtIO-GPU `hostmem`) use Write-Combining (`PAT` PA1), mapped with 2 MiB
/// pages where aligned and clear of MSI-X table pages, never executable.
pub fn map(slot: CapPtr) -> Result<Mapped, CapError> {
    let (index, rights) = cap::device_memory_of(slot, Rights::READ)?;
    let region = pci::region(index).ok_or(CapError::Stale)?;
    if index >= REGIONS || region.len > SPAN {
        return Err(CapError::NoSpace);
    }
    let current = task::current_id().ok_or(CapError::NoSuchTask)?;
    // A kernel task has no lower half to put it in.
    let mut space = task::space_of(current).ok_or(CapError::NoSpace)?;

    let cache = if region.prefetchable {
        paging::WRITE_COMBINING
    } else {
        paging::NO_CACHE | paging::WRITE_THROUGH
    };
    let mut flags = paging::USER | paging::NO_EXECUTE | cache;
    if rights.contains(Rights::WRITE) {
        flags |= paging::WRITABLE;
    }

    // Whole pages the kernel keeps: everything the MSI-X table touches.
    let held = region
        .reserved
        .map(|(offset, len)| (offset / PAGE * PAGE, (offset + len).div_ceil(PAGE) * PAGE));

    let address = user_address(index);
    let total = region.len.div_ceil(PAGE) * PAGE;
    let mut offset = 0u64;
    while offset < total {
        let va = address + offset;
        let pa = region.physical + offset;
        let overlaps_held = |start: u64, end: u64| {
            held.is_some_and(|(h_start, h_end)| start < h_end && h_start < end)
        };
        if va.is_multiple_of(PAGE_2M)
            && pa.is_multiple_of(PAGE_2M)
            && offset + PAGE_2M <= region.len
            && !overlaps_held(offset, offset + PAGE_2M)
        {
            if !space.map_2m(va, pa, flags) {
                return Err(CapError::NoSpace);
            }
            x86_64::flush_page(va);
            offset += PAGE_2M;
            continue;
        }
        if !overlaps_held(offset, offset + PAGE) {
            if !space.map_4k(va, pa, flags) {
                return Err(CapError::NoSpace);
            }
            // The entry may have been there already with other permissions. This
            // space is installed on this CPU and no other, so one flush is all.
            x86_64::flush_page(va);
        }
        offset += PAGE;
    }

    Ok(Mapped {
        address,
        len: region.len,
    })
}
