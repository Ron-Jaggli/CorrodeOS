//! Register access, split in two: reading and writing.
//!
//! A driver for a card it may only look at should not be *able* to write
//! one, and here that is a matter of types, not of care. [`BarRead`] reads
//! a 32-bit register of BAR0; [`BarWrite`] adds writing. Every sequence in
//! this crate that writes a register -- resetting a falcon, loading it,
//! starting it -- takes a `BarWrite`. The real BAR0 mapping in
//! `user/nvidia` implements [`BarRead`] alone, so handing it to a sequence
//! that writes is a compile error, not a fault on the card:
//!
//! ```
//! use corrode_nv::bar::{BarRead, BarWrite};
//!
//! struct Both;
//! impl BarRead for Both {
//!     fn len(&self) -> usize { 4 }
//!     fn read32(&self, _: usize) -> u32 { 0 }
//! }
//! impl BarWrite for Both {
//!     fn write32(&mut self, _: usize, _: u32) {}
//! }
//!
//! fn arm(bar: &mut impl BarWrite) { bar.write32(0, 1) }
//! arm(&mut Both);
//! ```
//!
//! and the same call with a read-only mapping does not build:
//!
//! ```compile_fail,E0277
//! use corrode_nv::bar::{BarRead, BarWrite};
//!
//! struct ReadOnly;
//! impl BarRead for ReadOnly {
//!     fn len(&self) -> usize { 4 }
//!     fn read32(&self, _: usize) -> u32 { 0 }
//! }
//!
//! fn arm(bar: &mut impl BarWrite) { bar.write32(0, 1) }
//! arm(&mut ReadOnly);
//! ```
//!
//! The only implementation of [`BarWrite`] in the tree is the simulator's
//! ([`crate::sim`]); a host test reads every Rust file in the workspace to
//! keep it that way.

/// Reading BAR0, a 32-bit register at a time.
pub trait BarRead {
    /// Bytes mapped.
    fn len(&self) -> usize;

    /// The register at `offset`. An offset that is not 4-byte aligned or not
    /// inside the mapping reads as [`crate::regs::DEAD`], as a register the
    /// bus could not reach would: implementations must not panic on it.
    fn read32(&self, offset: usize) -> u32;

    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Writing BAR0. **Only the simulator implements this.**
pub trait BarWrite: BarRead {
    /// Write the register at `offset`. Misaligned or out-of-range offsets
    /// are dropped, never a panic.
    fn write32(&mut self, offset: usize, value: u32);

    /// Read, change the bits in `mask` to those of `value`, write back.
    fn update32(&mut self, offset: usize, mask: u32, value: u32) {
        let old = self.read32(offset);
        self.write32(offset, (old & !mask) | (value & mask));
    }
}

/// Whether a 32-bit access at `offset` fits a mapping of `len` bytes.
pub const fn in_range(offset: usize, len: usize) -> bool {
    offset.is_multiple_of(4) && offset < len && len - offset >= 4
}
