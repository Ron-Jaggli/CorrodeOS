//! Radix3 tables: their shapes, a synthetic image walked byte by byte, the
//! edges, and the real 62 MiB GSP-RM image.

use crate::firmware;
use crate::radix3::{self, build, resolve, Error, Shape, PAGE};

const TABLES: u64 = 0x1_0000_0000;

/// Data pages scattered backwards through memory, so nothing can pass by
/// assuming the image is contiguous.
fn scattered(pages: u64) -> impl Fn(u64) -> u64 {
    move |i| 0x4_0000_0000 + (pages - 1 - i) * 2 * PAGE
}

fn tables(size: u64) -> (Shape, Vec<u8>) {
    let shape = Shape::for_size(size).unwrap();
    let mut out = vec![0xaa; shape.table_len() as usize];
    build(&shape, TABLES, scattered(shape.data_pages), &mut out).unwrap();
    (shape, out)
}

#[test]
fn shapes_count_up_from_the_data() {
    let s = |size| Shape::for_size(size).map(|s| (s.data_pages, s.level2_pages, s.level1_pages, s.level0_pages));
    assert_eq!(s(0), Err(Error::Empty));
    assert_eq!(s(1), Ok((1, 1, 1, 1)));
    assert_eq!(s(PAGE), Ok((1, 1, 1, 1)));
    assert_eq!(s(PAGE + 1), Ok((2, 1, 1, 1)));
    // 512 pages fill one level-2 page; one more needs a second.
    assert_eq!(s(512 * PAGE), Ok((512, 1, 1, 1)));
    assert_eq!(s(512 * PAGE + 1), Ok((513, 2, 1, 1)));
    // 1 GiB fills one level-1 page; one more needs a second, and level 0
    // then has two entries (where Nova would write one).
    assert_eq!(s(1 << 30), Ok((1 << 18, 512, 1, 1)));
    assert_eq!(s((1 << 30) + 1), Ok(((1 << 18) + 1, 513, 2, 1)));
    // 512 GiB is the most level 0 can hold.
    assert_eq!(s(512 << 30), Ok((1 << 27, 1 << 18, 512, 1)));
    assert_eq!(s((512 << 30) + 1), Err(Error::TooLarge));
    assert_eq!(s(u64::MAX), Err(Error::TooLarge));
}

#[test]
fn a_synthetic_image_is_walked_to_every_page() {
    // Three level-2 pages: 1100 data pages and a few bytes.
    let size = 1100 * PAGE + 17;
    let (shape, t) = tables(size);
    assert_eq!(
        (shape.data_pages, shape.level2_pages, shape.level1_pages),
        (1101, 3, 1)
    );
    assert_eq!(t.len() as u64, 5 * PAGE);
    let at = scattered(shape.data_pages);
    for page in 0..shape.data_pages {
        for byte in [0, 1, 0x800, PAGE - 1] {
            let va = page * PAGE + byte;
            assert_eq!(resolve(&t, TABLES, va), Some(at(page) + byte), "{va:#x}");
        }
    }
    // Past the image: nothing there.
    assert_eq!(resolve(&t, TABLES, shape.data_pages * PAGE), None);
    assert_eq!(resolve(&t, TABLES, 512 * 512 * PAGE), None);
    assert_eq!(resolve(&t, TABLES, u64::MAX), None);
    // Level 0 holds the one level-1 page, which holds the three level-2
    // pages, contiguous after it; unused entries are zero.
    let word = |i: usize| u64::from_le_bytes(t[i * 8..i * 8 + 8].try_into().unwrap());
    assert_eq!(word(0), TABLES + PAGE);
    assert_eq!(word(1), 0);
    assert_eq!(
        [word(512), word(513), word(514), word(515)],
        [TABLES + 2 * PAGE, TABLES + 3 * PAGE, TABLES + 4 * PAGE, 0]
    );
    assert_eq!(word(1024), at(0));
    assert_eq!(word(1024 + 1100), at(1100));
    assert_eq!(word(1024 + 1101), 0);
}

#[test]
fn the_buffer_must_be_the_tables_size() {
    let shape = Shape::for_size(10 * PAGE).unwrap();
    for len in [0, shape.table_len() as usize - 1, shape.table_len() as usize + 1] {
        let mut out = vec![0; len];
        assert_eq!(build(&shape, TABLES, |i| i * PAGE, &mut out), Err(Error::WrongBuffer));
    }
}

#[test]
fn broken_tables_resolve_to_nothing_rather_than_panic() {
    let (_, good) = tables(600 * PAGE);
    for at in (0..good.len()).step_by(61).chain([0, 1, 7, 4096, 4097, 8192]) {
        for value in [0u8, 0x01, 0x80, 0xff] {
            let mut t = good.clone();
            t[at] = value;
            for va in [0, PAGE, 511 * PAGE, 512 * PAGE, 599 * PAGE + 5] {
                let _ = resolve(&t, TABLES, va);
            }
        }
    }
    // Cut short anywhere.
    // Page 599's entry is the 88th of the second level-2 page, which is
    // the fourth page of table: it ends at 3 pages + 88 x 8 bytes.
    let needed = 3 * PAGE as usize + 88 * 8;
    for cut in (0..=good.len()).step_by(509).chain([needed - 1, needed]) {
        assert_eq!(
            resolve(&good[..cut], TABLES, 599 * PAGE).is_some(),
            cut >= needed,
            "cut at {cut}"
        );
    }
    // Tables read as if they were somewhere else: a page off, the walk
    // lands on the wrong page (it cannot tell); far off, on nothing.
    assert_ne!(resolve(&good, TABLES + PAGE, 0), resolve(&good, TABLES, 0));
    assert_eq!(resolve(&good, 0, 0), None);
}

#[test]
fn the_real_gsp_image() {
    let Some(gsp) = crate::tests::real("gsp") else { return };
    let image = firmware::elf_section(&gsp, b".fwimage").unwrap();
    let size = image.len() as u64;
    let (shape, t) = tables(size);
    // 0x3c9_9000 bytes = 15513 pages; 31 level-2 pages (15513 / 512 =
    // 30.3); one level-1 page; one level-0 page: 33 pages of table.
    assert_eq!(
        (shape.data_pages, shape.level2_pages, shape.level1_pages, shape.level0_pages),
        (15513, 31, 1, 1)
    );
    assert_eq!(shape.table_pages(), 33);
    let at = scattered(shape.data_pages);
    let word = |i: u64| u64::from_le_bytes(t[i as usize * 8..i as usize * 8 + 8].try_into().unwrap());
    // First and last entries of each level.
    assert_eq!(word(0), TABLES + PAGE);
    assert_eq!(word(radix3::ENTRIES), TABLES + 2 * PAGE);
    assert_eq!(word(radix3::ENTRIES + 30), TABLES + 32 * PAGE);
    assert_eq!(word(2 * radix3::ENTRIES), at(0));
    assert_eq!(word(2 * radix3::ENTRIES + 15512), at(15512));
    // The image, first byte to last.
    assert_eq!(resolve(&t, TABLES, 0), Some(at(0)));
    assert_eq!(resolve(&t, TABLES, size - 1), Some(at(15512) + PAGE - 1));
    for page in (0..shape.data_pages).step_by(97) {
        assert_eq!(resolve(&t, TABLES, page * PAGE + 3), Some(at(page) + 3));
    }
    eprintln!(
        "radix3 over the real {size:#x}-byte GSP-RM image: {} data pages, {} level-2, {} level-1, {} level-0 page(s), {} KiB of table",
        shape.data_pages,
        shape.level2_pages,
        shape.level1_pages,
        shape.level0_pages,
        shape.table_len() / 1024
    );
}
