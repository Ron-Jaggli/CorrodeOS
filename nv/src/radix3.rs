//! Radix3: the three-level page table LIBOS reads the GSP-RM image through.
//!
//! The GSP bootloader finds the 60-odd MiB GSP-RM image in system memory,
//! where it need not be contiguous, through a table of 4 KiB pages of
//! 64-bit bus addresses, 512 to a page, in three levels:
//!
//! ```text
//!   level 0   one page: an entry per level-1 page   <- sysmemAddrOfRadix3Elf
//!   level 1   an entry per level-2 page
//!   level 2   an entry per page of the image
//!   data      the image, mapped from GSP address 0
//! ```
//!
//! Sources: Nova v6.19 `firmware/gsp.rs` (`GspFirmware::new`,
//! `map_into_lvl`) -- Nova v6.18 does not build it -- and OpenRM
//! `kgspCreateRadix3_IMPL` (`kernel_gsp.c`), whose layout this keeps: the
//! table pages contiguous, level 0 then level 1 then level 2, and the count
//! of each level's pages worked from the bottom up, with level 0 required
//! to be one page.
//!
//! **The references differ** in level 0: Nova writes only its first entry
//! (the first level-1 page); OpenRM writes one per level-1 page. They agree
//! whenever level 1 is a single page, which holds for any image under 1 GiB
//! (512 x 512 pages) -- the `570.144` image is 62 MiB. This writes them all,
//! as OpenRM does.
//!
//! Everything here is arithmetic on byte slices and bus addresses given to
//! it. Building tables touches no card; reading them back ([`resolve`]) is
//! what a test, or a simulated bootloader, does to check them.

use crate::u64_at;

/// `LIBOS_MEMORY_REGION_RADIX_PAGE_SIZE`.
pub const PAGE: u64 = 4096;
/// Entries in a page: 4096 bytes of 8-byte addresses.
pub const ENTRIES: u64 = PAGE / 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// An image of no bytes.
    Empty,
    /// So large that level 0 would need more than one page (512 GiB).
    TooLarge,
    /// The buffer for the tables is not `table_pages` pages.
    WrongBuffer,
}

/// How many pages each level takes, for an image of a given size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    pub data_pages: u64,
    pub level2_pages: u64,
    pub level1_pages: u64,
    /// Always 1.
    pub level0_pages: u64,
}

impl Shape {
    /// The shape for `size` bytes of image: each level a page for every
    /// 512 entries of the level below, rounded up.
    pub fn for_size(size: u64) -> Result<Shape, Error> {
        if size == 0 {
            return Err(Error::Empty);
        }
        let data_pages = size.div_ceil(PAGE);
        let level2_pages = data_pages.div_ceil(ENTRIES);
        let level1_pages = level2_pages.div_ceil(ENTRIES);
        let level0_pages = level1_pages.div_ceil(ENTRIES);
        if level0_pages != 1 {
            return Err(Error::TooLarge);
        }
        Ok(Shape {
            data_pages,
            level2_pages,
            level1_pages,
            level0_pages,
        })
    }

    /// Pages of table, all three levels.
    pub fn table_pages(&self) -> u64 {
        self.level0_pages + self.level1_pages + self.level2_pages
    }

    /// Bytes of table.
    pub fn table_len(&self) -> u64 {
        self.table_pages() * PAGE
    }

    /// Where level 1 starts, in bytes from the start of the tables.
    pub fn level1_offset(&self) -> u64 {
        self.level0_pages * PAGE
    }

    /// Where level 2 starts.
    pub fn level2_offset(&self) -> u64 {
        (self.level0_pages + self.level1_pages) * PAGE
    }
}

fn put(out: &mut [u8], index: u64, value: u64) -> Result<(), Error> {
    let at = usize::try_from(index * 8).map_err(|_| Error::WrongBuffer)?;
    out.get_mut(at..at + 8)
        .ok_or(Error::WrongBuffer)?
        .copy_from_slice(&value.to_le_bytes());
    Ok(())
}

/// Fill `out` -- exactly [`Shape::table_len`] bytes, to live at bus address
/// `tables_at` -- with the tables for an image whose page `i` the card
/// reaches at `data_page(i)`. Unused entries are zero. Level 0 is at
/// `tables_at`: that is `sysmemAddrOfRadix3Elf`.
pub fn build(
    shape: &Shape,
    tables_at: u64,
    mut data_page: impl FnMut(u64) -> u64,
    out: &mut [u8],
) -> Result<(), Error> {
    if out.len() as u64 != shape.table_len() {
        return Err(Error::WrongBuffer);
    }
    out.fill(0);
    let level1_at = tables_at + shape.level1_offset();
    let level2_at = tables_at + shape.level2_offset();
    // Entries are numbered across the whole table, page after page.
    for i in 0..shape.level1_pages {
        put(out, i, level1_at + i * PAGE)?;
    }
    let level1 = shape.level1_offset() / 8;
    for i in 0..shape.level2_pages {
        put(out, level1 + i, level2_at + i * PAGE)?;
    }
    let level2 = shape.level2_offset() / 8;
    for i in 0..shape.data_pages {
        put(out, level2 + i, data_page(i))?;
    }
    Ok(())
}

/// Where the card would find byte `va` of the image, walking `tables` (at
/// bus address `tables_at`) as the bootloader does. `None` for an address
/// past the image or a table entry that points outside the tables: every
/// offset is checked, nothing panics.
pub fn resolve(tables: &[u8], tables_at: u64, va: u64) -> Option<u64> {
    let page = va / PAGE;
    let l2_index = page % ENTRIES;
    let l1_index = (page / ENTRIES) % ENTRIES;
    let l0_index = page / ENTRIES / ENTRIES;
    if l0_index >= ENTRIES {
        return None;
    }
    let entry = |page_at: u64, index: u64| -> Option<u64> {
        let offset = page_at.checked_sub(tables_at)?;
        if offset % PAGE != 0 {
            return None;
        }
        let at = usize::try_from(offset.checked_add(index * 8)?).ok()?;
        match u64_at(tables, at)? {
            0 => None,
            value => Some(value),
        }
    };
    let level1 = entry(tables_at, l0_index)?;
    let level2 = entry(level1, l1_index)?;
    let data = entry(level2, l2_index)?;
    data.checked_add(va % PAGE)
}
