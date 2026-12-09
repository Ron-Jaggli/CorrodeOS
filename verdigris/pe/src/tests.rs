//! Files that lie, and one that does not.

use super::*;

const ALLOWED: Range<u64> = 0x40_0000..0x1000_0000;
const BASE: u64 = 0x40_0000;

struct Section {
    rva: u32,
    virtual_len: u32,
    raw: Vec<u8>,
    flags: u32,
}

const TEXT: u32 = 0x6000_0020;
const RDATA: u32 = 0x4000_0040;
const DATA: u32 = 0xc000_0040;

/// Lay out a PE32+ executable: DOS header, PE header, optional header with
/// sixteen empty directories, section table, then each section's bytes at
/// the next 512-byte boundary. The same layout `verdigris/scripts/hello-exe.sh` writes.
fn build(entry: u32, image_len: u32, sections: &[Section]) -> Vec<u8> {
    // The headers: 512 bytes, or more when the section table needs them.
    let headers = (0x44 + COFF_LEN + 240 + sections.len() * SECTION_LEN).div_ceil(0x200) * 0x200;
    let mut file = vec![0u8; headers];
    file[..2].copy_from_slice(b"MZ");
    file[LFANEW..LFANEW + 4].copy_from_slice(&0x40u32.to_le_bytes());
    file[0x40..0x44].copy_from_slice(b"PE\0\0");
    let coff = 0x44;
    file[coff..coff + 2].copy_from_slice(&MACHINE_AMD64.to_le_bytes());
    file[coff + 2..coff + 4].copy_from_slice(&(sections.len() as u16).to_le_bytes());
    file[coff + 16..coff + 18].copy_from_slice(&240u16.to_le_bytes());
    // An executable, large-address aware, its relocations stripped.
    file[coff + 18..coff + 20].copy_from_slice(&0x0023u16.to_le_bytes());
    let optional = coff + COFF_LEN;
    let put32 = |file: &mut Vec<u8>, at: usize, value: u32| {
        file[optional + at..optional + at + 4].copy_from_slice(&value.to_le_bytes())
    };
    file[optional..optional + 2].copy_from_slice(&PE32_PLUS.to_le_bytes());
    put32(&mut file, ENTRY, entry);
    file[optional + IMAGE_BASE..optional + IMAGE_BASE + 8].copy_from_slice(&BASE.to_le_bytes());
    put32(&mut file, SECTION_ALIGNMENT, 0x1000);
    put32(&mut file, FILE_ALIGNMENT, 0x200);
    put32(&mut file, SIZE_OF_IMAGE, image_len);
    put32(&mut file, SIZE_OF_HEADERS, headers as u32);
    // The console subsystem.
    file[optional + 68..optional + 70].copy_from_slice(&3u16.to_le_bytes());
    put32(&mut file, DIRECTORY_COUNT, 16);

    let table = optional + 240;
    for (index, section) in sections.iter().enumerate() {
        let raw_at = file.len();
        let mut raw = section.raw.clone();
        raw.resize(raw.len().div_ceil(0x200) * 0x200, 0);
        let at = table + index * SECTION_LEN;
        file[at..at + 8].copy_from_slice(b".sect\0\0\0");
        file[at + 8..at + 12].copy_from_slice(&section.virtual_len.to_le_bytes());
        file[at + 12..at + 16].copy_from_slice(&section.rva.to_le_bytes());
        file[at + 16..at + 20].copy_from_slice(&(raw.len() as u32).to_le_bytes());
        file[at + 20..at + 24].copy_from_slice(&(raw_at as u32).to_le_bytes());
        file[at + 36..at + 40].copy_from_slice(&section.flags.to_le_bytes());
        file.extend_from_slice(&raw);
    }
    file
}

/// Code in one page, read-only data in the next: the shape of hello.exe.
fn hello() -> Vec<u8> {
    build(
        0x1000,
        0x3000,
        &[
            Section { rva: 0x1000, virtual_len: 62, raw: vec![0xcc; 62], flags: TEXT },
            Section { rva: 0x2000, virtual_len: 32, raw: b"hello".to_vec(), flags: RDATA },
        ],
    )
}

/// Where a field of the optional header is in [`hello`]'s file.
const OPTIONAL: usize = 0x44 + COFF_LEN;
const TABLE: usize = OPTIONAL + 240;

fn put32(file: &mut [u8], at: usize, value: u32) {
    file[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn refused(file: &[u8]) -> Error {
    Pe::parse(file, ALLOWED).expect_err("should be refused")
}

#[test]
fn a_good_program_loads() {
    let file = hello();
    let pe = Pe::parse(&file, ALLOWED).expect("a valid program");
    assert_eq!(pe.entry(), BASE + 0x1000);
    let segments: Vec<_> = pe.segments().collect();
    assert_eq!(segments.len(), 3);
    // The headers, read-only at the base.
    assert_eq!((segments[0].address, segments[0].len), (BASE, 0x200));
    assert!(!segments[0].writable && !segments[0].executable);
    assert_eq!(&segments[0].data[..2], b"MZ");
    // Code: its virtual size, not the file's padding.
    assert_eq!((segments[1].address, segments[1].len), (BASE + 0x1000, 62));
    assert_eq!(segments[1].data, &[0xcc; 62][..]);
    assert!(segments[1].executable && !segments[1].writable);
    // Data: 32 bytes, of which the file supplies them all (padding to 512).
    assert_eq!((segments[2].address, segments[2].len), (BASE + 0x2000, 32));
    assert_eq!(&segments[2].data[..5], b"hello");
    assert!(!segments[2].executable && !segments[2].writable);
}

#[test]
fn bss_is_memory_the_file_does_not_supply() {
    let file = build(
        0x1000,
        0x4000,
        &[
            Section { rva: 0x1000, virtual_len: 16, raw: vec![0x90; 16], flags: TEXT },
            // 8 KiB of zeroed, writable memory with no bytes in the file.
            Section { rva: 0x2000, virtual_len: 0x2000, raw: vec![], flags: DATA },
        ],
    );
    let pe = Pe::parse(&file, ALLOWED).expect("a valid program");
    let data = pe.segments().nth(2).unwrap();
    assert_eq!((data.len, data.data.len()), (0x2000, 0));
    assert!(data.writable);
}

#[test]
fn the_wrong_kind_of_file_is_refused() {
    let good = hello();
    let mut file = good.clone();
    file[0] = b'Z';
    assert_eq!(refused(&file), Error::NotPe);
    let mut file = good.clone();
    file[0x41] = b'X';
    assert_eq!(refused(&file), Error::NotPe);
    // e_lfanew far past the end.
    let mut file = good.clone();
    put32(&mut file, LFANEW, 0xffff_fff0);
    assert!(matches!(refused(&file), Error::NotPe | Error::Truncated));
    // An i386 file, and a PE32 optional header.
    let mut file = good.clone();
    file[0x44..0x46].copy_from_slice(&0x014cu16.to_le_bytes());
    assert_eq!(refused(&file), Error::WrongMachine);
    let mut file = good.clone();
    file[OPTIONAL..OPTIONAL + 2].copy_from_slice(&0x10bu16.to_le_bytes());
    assert_eq!(refused(&file), Error::WrongMachine);
    // A DLL, and an object file (not marked executable).
    let mut file = good.clone();
    file[0x44 + 18..0x44 + 20].copy_from_slice(&0x2023u16.to_le_bytes());
    assert_eq!(refused(&file), Error::NotExecutable);
    let mut file = good.clone();
    file[0x44 + 18..0x44 + 20].copy_from_slice(&0x0021u16.to_le_bytes());
    assert_eq!(refused(&file), Error::NotExecutable);
}

#[test]
fn what_it_would_need_is_refused_until_it_is_done() {
    let good = hello();
    // An import directory pointing at bytes that are not one.
    let mut file = good.clone();
    put32(&mut file, OPTIONAL + DIRECTORIES + IMPORTS * 8, 0x2000);
    put32(&mut file, OPTIONAL + DIRECTORIES + IMPORTS * 8 + 4, 40);
    assert_eq!(refused(&file), Error::BadImports);
    let mut file = good.clone();
    // A TLS directory that is not one (it points at the headers).
    put32(&mut file, OPTIONAL + DIRECTORIES + TLS * 8 + 4, 40);
    assert_eq!(refused(&file), Error::BadTls);
    // The same directories past the count the file declares are not read.
    let mut file = good.clone();
    put32(&mut file, OPTIONAL + DIRECTORY_COUNT, 1);
    put32(&mut file, OPTIONAL + DIRECTORIES + IMPORTS * 8 + 4, 40);
    assert!(Pe::parse(&file, ALLOWED).is_ok());
    // Seventeen directories, or more than the optional header holds.
    let mut file = good.clone();
    put32(&mut file, OPTIONAL + DIRECTORY_COUNT, 17);
    assert_eq!(refused(&file), Error::Malformed);
    let mut file = good;
    file[0x44 + 16..0x44 + 18].copy_from_slice(&200u16.to_le_bytes());
    assert_eq!(refused(&file), Error::Malformed);
}

#[test]
fn the_image_must_fit_where_it_asks_to_go() {
    let good = hello();
    // Where a linker puts a 64-bit executable by default: outside the range,
    // and this one's relocations are stripped, so it cannot be moved.
    let mut file = good.clone();
    file[OPTIONAL + IMAGE_BASE..OPTIONAL + IMAGE_BASE + 8].copy_from_slice(&0x1_4000_0000u64.to_le_bytes());
    assert_eq!(refused(&file), Error::OutsideRange);
    let mut file = good.clone();
    file[OPTIONAL + IMAGE_BASE..OPTIONAL + IMAGE_BASE + 8].copy_from_slice(&0x1000u64.to_le_bytes());
    assert_eq!(refused(&file), Error::Malformed);
    let mut file = good.clone();
    file[OPTIONAL + IMAGE_BASE..OPTIONAL + IMAGE_BASE + 8].copy_from_slice(&0xffff_ffff_ffff_0000u64.to_le_bytes());
    assert_eq!(refused(&file), Error::OutsideRange);
    // An image that runs past the end of the range.
    let mut file = good.clone();
    file[OPTIONAL + IMAGE_BASE..OPTIONAL + IMAGE_BASE + 8].copy_from_slice(&0xfff_0000u64.to_le_bytes());
    put32(&mut file, OPTIONAL + SIZE_OF_IMAGE, 0x2_0000);
    assert_eq!(refused(&file), Error::OutsideRange);
    let mut file = good;
    put32(&mut file, OPTIONAL + SIZE_OF_IMAGE, 0x2800);
    assert_eq!(refused(&file), Error::Malformed);
}

#[test]
fn alignment_other_than_a_page_is_refused() {
    let good = hello();
    for (field, value) in [
        (SECTION_ALIGNMENT, 0x200),
        (SECTION_ALIGNMENT, 0x2000),
        (FILE_ALIGNMENT, 0x100),
        (FILE_ALIGNMENT, 0x300),
        (FILE_ALIGNMENT, 0x2000),
    ] {
        let mut file = good.clone();
        put32(&mut file, OPTIONAL + field, value);
        assert_eq!(refused(&file), Error::Alignment, "{field} = {value:#x}");
    }
}

#[test]
fn sections_that_lie_are_refused() {
    let good = hello();
    let section = |index: usize, field: usize| TABLE + index * SECTION_LEN + field;
    // None, and more than there is room for.
    let mut file = good.clone();
    file[0x44 + 2..0x44 + 4].copy_from_slice(&0u16.to_le_bytes());
    assert_eq!(refused(&file), Error::SectionCount);
    // One more than allowed: with headers long enough to hold their table.
    let mut file = good.clone();
    let count = MAX_SECTIONS as u16 + 1;
    file[0x44 + 2..0x44 + 4].copy_from_slice(&count.to_le_bytes());
    put32(&mut file, OPTIONAL + SIZE_OF_HEADERS, 0x800);
    if file.len() < 0x800 {
        file.resize(0x800, 0);
    }
    assert_eq!(refused(&file), Error::SectionCount);
    // So many the table runs past the headers.
    let mut file = good.clone();
    file[0x44 + 2..0x44 + 4].copy_from_slice(&0xffffu16.to_le_bytes());
    assert_eq!(refused(&file), Error::Malformed);
    // Writable and executable.
    let mut file = good.clone();
    put32(&mut file, section(0, 36), TEXT | 0x8000_0000);
    assert_eq!(refused(&file), Error::WritableAndExecutable);
    // Over the headers, unaligned, overlapping, out of order, past the end.
    for (index, field, value) in [
        (0, 12, 0x0),
        (0, 12, 0x1100),
        (1, 12, 0x1000),
        (1, 12, 0x0),
        (1, 8, 0x1001),
        (0, 8, 0x2000),
    ] {
        let mut file = good.clone();
        put32(&mut file, section(index, field), value);
        assert_eq!(refused(&file), Error::Overlap, "section {index} field {field} = {value:#x}");
    }
    // A section's bytes past the end of the file.
    let mut file = good.clone();
    put32(&mut file, section(1, 20), 0x5000);
    assert_eq!(refused(&file), Error::OutsideFile);
    let mut file = good.clone();
    put32(&mut file, section(1, 20), 0xffff_ff00);
    assert_eq!(refused(&file), Error::OutsideFile);
    // Nothing at all: no virtual size and no bytes.
    let mut file = good.clone();
    put32(&mut file, section(1, 8), 0);
    put32(&mut file, section(1, 16), 0);
    assert_eq!(refused(&file), Error::Malformed);
    // Headers that end before the section table does.
    let mut file = good;
    put32(&mut file, OPTIONAL + SIZE_OF_HEADERS, 0x100);
    assert_eq!(refused(&file), Error::Malformed);
}

#[test]
fn the_entry_must_be_code() {
    for entry in [0x2000, 0x0, 0x2ff0, 0xffff_ffff] {
        let mut file = hello();
        put32(&mut file, OPTIONAL + ENTRY, entry);
        assert_eq!(refused(&file), Error::EntryNotExecutable, "entry {entry:#x}");
    }
}

#[test]
fn every_truncation_is_refused() {
    let file = hello();
    for len in 0..file.len() {
        // The last section's padding is not needed, but its bytes are.
        if len >= 0x400 + 32 {
            break;
        }
        assert!(Pe::parse(&file[..len], ALLOWED).is_err(), "{len} bytes");
    }
}

/// Whatever comes out of `parse` keeps the promises the kernel relies on.
fn check_promises(pe: &Pe) {
    let mut last_end = 0;
    for segment in pe.segments() {
        assert!(segment.address >= ALLOWED.start && segment.address + segment.len <= ALLOWED.end);
        assert!(!(segment.writable && segment.executable));
        assert!(segment.data.len() as u64 <= segment.len);
        assert!(segment.pages().start >= last_end, "segments share a page");
        last_end = segment.pages().end;
    }
    assert!(pe
        .segments()
        .any(|s| s.executable && (s.address..s.address + s.len).contains(&pe.entry())));
}

#[test]
fn random_damage_never_panics_and_never_breaks_a_promise() {
    let good = hello();
    let mut state = 0x853c_49e6_748f_ea9bu64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let mut accepted = 0;
    for _ in 0..20_000 {
        let mut file = good.clone();
        // Damage is aimed at the headers, where the parser reads.
        for _ in 0..1 + next() % 4 {
            let at = (next() % 0x200) as usize;
            file[at] = next() as u8;
        }
        if let Ok(pe) = Pe::parse(&file, ALLOWED) {
            check_promises(&pe);
            accepted += 1;
        }
    }
    // Most single-byte changes land on fields nobody reads.
    assert!(accepted > 0);
}

/// The program the boot test runs, as `verdigris/scripts/hello-exe.sh` writes it.
#[test]
fn the_scripts_hello_exe_loads() {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../scripts/hello-exe.sh");
    let out = std::env::temp_dir().join(format!("corrode-hello-{}.exe", std::process::id()));
    let status = std::process::Command::new("bash")
        .arg(script)
        .arg(&out)
        .status()
        .expect("bash runs");
    assert!(status.success());
    let file = std::fs::read(&out).expect("the script wrote it");
    let _ = std::fs::remove_file(&out);
    let pe = Pe::parse(&file, ALLOWED).expect("hello.exe is a valid program");
    check_promises(&pe);
    assert_eq!(pe.entry(), BASE + 0x1000);
    let segments: Vec<_> = pe.segments().collect();
    assert_eq!(segments.len(), 3);
    assert!(segments[1].executable);
    assert_eq!(segments[2].data, b"hello from a PE, over int 0x80\0\0");
}

/// A program importing `functions` from KERNEL32.dll: code at 0x1000, and
/// at 0x2000 read-only data laid out as `verdigris/scripts/console-exe.sh` lays it
/// out -- the descriptor, a zero one, the lookup table at 0x40, the address
/// table after it, then the DLL's name and each function's hint and name.
fn importing(functions: &[&[u8]]) -> Vec<u8> {
    importing_from(1, functions)
}

/// The same, with `dlls` descriptors that all name the same tables.
fn importing_from(dlls: usize, functions: &[&[u8]]) -> Vec<u8> {
    let n = functions.len();
    let lookup = (20 * (dlls + 1)).div_ceil(0x40) * 0x40;
    let slots = lookup + 8 * (n + 1);
    let dll_at = slots + 8 * (n + 1);
    let mut rdata = vec![0u8; dll_at];
    rdata.extend_from_slice(b"KERNEL32.dll\0");
    let mut entries = vec![];
    for function in functions {
        entries.push(0x2000 + rdata.len() as u64);
        rdata.extend_from_slice(&[0, 0]);
        rdata.extend_from_slice(function);
        rdata.push(0);
    }
    for (index, entry) in entries.iter().enumerate() {
        rdata[lookup + index * 8..lookup + index * 8 + 8].copy_from_slice(&entry.to_le_bytes());
        rdata[slots + index * 8..slots + index * 8 + 8].copy_from_slice(&entry.to_le_bytes());
    }
    for at in (0..dlls).map(|dll| dll * 20) {
        rdata[at..at + 4].copy_from_slice(&(0x2000 + lookup as u32).to_le_bytes());
        rdata[at + 12..at + 16].copy_from_slice(&(0x2000 + dll_at as u32).to_le_bytes());
        rdata[at + 16..at + 20].copy_from_slice(&(0x2000 + slots as u32).to_le_bytes());
    }
    let len = rdata.len() as u32;
    let mut file = build(
        0x1000,
        0x2000 + len.div_ceil(0x1000).max(1) * 0x1000,
        &[
            Section { rva: 0x1000, virtual_len: 16, raw: vec![0xcc; 16], flags: TEXT },
            Section { rva: 0x2000, virtual_len: len, raw: rdata, flags: RDATA },
        ],
    );
    put32(&mut file, OPTIONAL + DIRECTORIES + IMPORTS * 8, 0x2000);
    put32(&mut file, OPTIONAL + DIRECTORIES + IMPORTS * 8 + 4, 40);
    file
}

const CONSOLE: [&[u8]; 3] = [b"GetStdHandle", b"WriteFile", b"ExitProcess"];
/// Where `importing`'s read-only data is in the file.
const RDATA_AT: usize = 0x400;

/// An export table, as kernel32 carries one.
fn table(entries: &[(&[u8], &[u8], u64)]) -> Vec<u8> {
    let mut bytes = exports::MAGIC.to_vec();
    bytes.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&(exports::ENTRY as u32).to_le_bytes());
    for (dll, name, address) in entries {
        let mut entry = [0u8; exports::ENTRY];
        entry[..dll.len()].copy_from_slice(dll);
        entry[exports::DLL_LEN..exports::DLL_LEN + name.len()].copy_from_slice(name);
        entry[exports::DLL_LEN + exports::NAME_LEN..].copy_from_slice(&address.to_le_bytes());
        bytes.extend_from_slice(&entry);
    }
    bytes
}

fn kernel32() -> Vec<u8> {
    table(&[
        (b"kernel32.dll", b"GetStdHandle", 0x800_1000),
        (b"kernel32.dll", b"WriteFile", 0x800_1100),
        (b"kernel32.dll", b"ExitProcess", 0x800_1200),
    ])
}

#[test]
fn imports_are_read_by_name() {
    let file = importing(&CONSOLE);
    let pe = Pe::parse(&file, ALLOWED).expect("a valid program");
    let imports: Vec<_> = imports(&pe);
    assert_eq!(imports.len(), 3);
    for (index, import) in imports.iter().enumerate() {
        assert_eq!(import.dll, b"KERNEL32.dll");
        assert_eq!(import.name, CONSOLE[index]);
        assert_eq!(import.slot, BASE + 0x2060 + 8 * index as u64);
    }
}

#[test]
fn imports_bind_to_exports() {
    let file = importing(&CONSOLE);
    let pe = Pe::parse(&file, ALLOWED).unwrap();
    let table = kernel32();
    let exports = exports::Exports::parse(&table).expect("a table");
    let fixups = bind(&pe, |dll, name| exports.find(dll, name)).expect("all bound");
        assert_eq!(
        fixups,
        [
            Fixup { address: BASE + 0x2060, value: 0x800_1000 },
            Fixup { address: BASE + 0x2068, value: 0x800_1100 },
            Fixup { address: BASE + 0x2070, value: 0x800_1200 },
        ]
    );
    // Something kernel32 does not have refuses the whole program.
    let file = importing(&[b"GetStdHandle", b"CreateThread"]);
    let pe = Pe::parse(&file, ALLOWED).unwrap();
    assert_eq!(bind(&pe, |dll, name| exports.find(dll, name)).unwrap_err(), Error::Unresolved);
    // Function names match exactly; DLL names without regard to case.
    assert_eq!(exports.find(b"KERNEL32.DLL", b"WriteFile"), Some(0x800_1100));
    assert_eq!(exports.find(b"kernel32.dll", b"writefile"), None);
    assert_eq!(exports.find(b"user32.dll", b"WriteFile"), None);
}

#[test]
fn import_tables_that_lie_are_refused() {
    let good = importing(&CONSOLE);
    let lookup = RDATA_AT + 0x40;
    let slots = RDATA_AT + 0x60;
    // By number, not by name.
    let mut file = good.clone();
    file[lookup + 7] = 0x80;
    assert_eq!(refused(&file), Error::ImportByOrdinal);
    // A name outside every section, and one past the end of its section.
    let mut file = good.clone();
    put32(&mut file, lookup, 0x9000);
    assert_eq!(refused(&file), Error::BadImports);
    let mut file = good.clone();
    put32(&mut file, RDATA_AT + 12, 0x2000 + 0x1ff);
    assert_eq!(refused(&file), Error::BadImports);
    // A name with no end within the longest allowed.
    let mut file = good.clone();
    let name = RDATA_AT + 0x80;
    for byte in &mut file[name..name + 80] {
        *byte = b'A';
    }
    assert_eq!(refused(&file), Error::BadImports);
    // An empty DLL name.
    let mut file = good.clone();
    file[name] = 0;
    assert_eq!(refused(&file), Error::BadImports);
    // The address table in code, unaligned, or missing.
    let mut file = good.clone();
    put32(&mut file, RDATA_AT + 16, 0x1000);
    put32(&mut file, RDATA_AT, 0x2040);
    assert_eq!(refused(&file), Error::BadImports);
    let mut file = good.clone();
    put32(&mut file, RDATA_AT + 16, 0x2061);
    assert_eq!(refused(&file), Error::BadImports);
    let mut file = good.clone();
    put32(&mut file, RDATA_AT + 16, 0);
    assert_eq!(refused(&file), Error::BadImports);
    // Slots past the end of the image.
    let mut file = good.clone();
    put32(&mut file, RDATA_AT + 16, 0x2ffc);
    assert_eq!(refused(&file), Error::BadImports);
    // A table with no zero descriptor before the section runs out.
    let mut file = good.clone();
    put32(&mut file, OPTIONAL + DIRECTORIES + IMPORTS * 8, 0x2000 + 0x1f0);
    assert_eq!(refused(&file), Error::BadImports);
    // A lookup table with no zero entry: it runs into the address table,
    // the names, and off the end.
    let mut file = good.clone();
    for at in (slots..slots + 0x20).step_by(8) {
        put32(&mut file, at, 0x2080);
    }
    put32(&mut file, lookup + 24, 0x2080);
    assert!(Pe::parse(&file, ALLOWED).is_err());
}

#[test]
fn too_many_imports_are_refused() {
    let names: Vec<Vec<u8>> = (0..=MAX_IMPORTS).map(|i| format!("F{i}").into_bytes()).collect();
    let many: Vec<&[u8]> = names.iter().map(|n| n.as_slice()).collect();
    let file = importing(&many[..MAX_IMPORTS]);
    let pe = Pe::parse(&file, ALLOWED).expect("the most imports allowed");
    assert_eq!(pe.import_count(), MAX_IMPORTS);
    assert_eq!(refused(&importing(&many)), Error::TooManyImports);
    // One DLL more than allowed is refused; the most, three functions
    // each, allowed.
    assert_eq!(refused(&importing_from(MAX_DLLS + 1, &CONSOLE)), Error::TooManyImports);
    let file = importing_from(MAX_DLLS, &CONSOLE);
    let pe = Pe::parse(&file, ALLOWED).expect("the most DLLs");
    assert_eq!(pe.import_count(), 3 * MAX_DLLS);
}

#[test]
fn export_tables_that_lie_are_not_tables() {
    let good = kernel32();
    assert_eq!(exports::Exports::parse(&good).map(|t| t.iter().count()), Some(3));
    let mut bad = good.clone();
    bad[0] = b'X';
    assert!(exports::Exports::parse(&bad).is_none());
    let mut bad = good.clone();
    bad[8..12].copy_from_slice(&4u32.to_le_bytes());
    assert!(exports::Exports::parse(&bad).is_none());
    let mut bad = good.clone();
    bad[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(exports::Exports::parse(&bad).is_none());
    let mut bad = good.clone();
    bad[12..16].copy_from_slice(&32u32.to_le_bytes());
    assert!(exports::Exports::parse(&bad).is_none());
    assert!(exports::Exports::parse(&good[..10]).is_none());
    // A name that fills its whole field has no zero, and is still read.
    let long = [b'A'; exports::NAME_LEN];
    let full = table(&[(b"d3dcompiler_47.dll", &long, 7)]);
    let exports = exports::Exports::parse(&full).unwrap();
    assert_eq!(exports.find(b"D3DCOMPILER_47.DLL", &long), Some(7));

    // `imports_any_dll` matches case-insensitively and ignores unrelated DLLs.
    let good = importing(&CONSOLE);
    let pe = Pe::parse(&good, ALLOWED).unwrap();
    assert!(pe.imports_any_dll(&[b"KERNEL32.DLL"]));
    assert!(!pe.imports_any_dll(&[b"d3d11.dll", b"dxgi.dll"]));
}

#[test]
fn random_damage_to_imports_never_panics() {
    let good = importing(&CONSOLE);
    let table = kernel32();
    let exports = exports::Exports::parse(&table).unwrap();
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for _ in 0..20_000 {
        let mut file = good.clone();
        for _ in 0..1 + next() % 4 {
            let at = RDATA_AT + (next() % 0x100) as usize;
            file[at] = next() as u8;
        }
        if let Ok(pe) = Pe::parse(&file, ALLOWED) {
            check_promises(&pe);
            if let Ok(fixups) = bind(&pe, |dll, name| exports.find(dll, name)) {
                // Every slot written is 8-aligned, in the image, not in code.
                for fixup in fixups.iter() {
                    assert_eq!(fixup.address % 8, 0);
                    assert!(pe.segments().skip(1).any(|s| !s.executable
                        && fixup.address >= s.address
                        && fixup.address + 8 <= s.address + s.len));
                }
            }
        }
    }
}

/// The program phase 2's boot test runs, as `verdigris/scripts/console-exe.sh`
/// writes it.
#[test]
fn the_scripts_console_exe_loads_and_binds() {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../scripts/console-exe.sh");
    let out = std::env::temp_dir().join(format!("corrode-console-{}.exe", std::process::id()));
    let status = std::process::Command::new("bash").arg(script).arg(&out).status().expect("bash runs");
    assert!(status.success());
    let file = std::fs::read(&out).expect("the script wrote it");
    let _ = std::fs::remove_file(&out);
    let pe = Pe::parse(&file, ALLOWED).expect("console.exe is a valid program");
    check_promises(&pe);
    let names: Vec<_> = imports(&pe).iter().map(|import| import.name).collect();
    assert_eq!(names, CONSOLE);
    let table = kernel32();
    let exports = exports::Exports::parse(&table).unwrap();
    assert!(bind(&pe, |dll, name| exports.find(dll, name)).is_ok());
}


/// The program phase 3's boot test runs, as `verdigris/scripts/reader-exe.sh`
/// assembles it: three sections, the last uninitialised, and fifteen
/// imports, all bound to kernel32's table.
#[test]
fn the_scripts_reader_exe_loads_and_binds() {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../scripts/reader-exe.sh");
    let out = std::env::temp_dir().join(format!("corrode-reader-{}.exe", std::process::id()));
    let status = std::process::Command::new("bash").arg(script).arg(&out).status().expect("bash runs");
    assert!(status.success());
    let file = std::fs::read(&out).expect("the script wrote it");
    let _ = std::fs::remove_file(&out);
    let pe = Pe::parse(&file, ALLOWED).expect("reader.exe is a valid program");
    check_promises(&pe);
    let names: Vec<_> = imports(&pe).iter().map(|import| import.name).collect();
    let wanted: [&[u8]; 15] = [
        b"CreateFileW",
        b"ReadFile",
        b"GetFileSize",
        b"CloseHandle",
        b"GetLastError",
        b"FindFirstFileW",
        b"FindNextFileW",
        b"FindClose",
        b"GetCurrentDirectoryW",
        b"SetCurrentDirectoryW",
        b"GetFullPathNameW",
        b"GetCommandLineW",
        b"GetStdHandle",
        b"WriteFile",
        b"ExitProcess",
    ];
    assert_eq!(names, wanted);
    let entries: Vec<(&[u8], &[u8], u64)> = wanted
        .iter()
        .enumerate()
        .map(|(index, name)| (&b"kernel32.dll"[..], *name, 0x800_1000 + index as u64 * 0x100))
        .collect();
    let table = table(&entries);
    let exports = exports::Exports::parse(&table).unwrap();
    assert!(bind(&pe, |dll, name| exports.find(dll, name)).is_ok());
    // The buffer it reads into is writable and not code; its code is not
    // writable.
    let segments: Vec<_> = pe.segments().collect();
    assert!(segments.iter().any(|segment| segment.writable && !segment.executable && segment.address == 0x403000));
    assert!(segments.iter().filter(|segment| segment.executable).all(|segment| !segment.writable));
}

/// Where a linker puts a 64-bit program by default.
const LINKED_AT: u64 = 0x1_4000_0000;

/// A program linked at [`LINKED_AT`] with the relocations to move it: code
/// at 0x1000; at 0x2000 data holding a pointer to itself at 8 and one to
/// past its file bytes, into its zeroed end, at 0x40; at 0x3000 the base
/// relocation table, one block for page 0x2000 with `entries`.
fn relocatable(entries: &[u16]) -> Vec<u8> {
    let mut data = vec![0u8; 16];
    data[8..16].copy_from_slice(&(LINKED_AT + 0x2000).to_le_bytes());
    let mut table = vec![];
    table.extend_from_slice(&0x2000u32.to_le_bytes());
    table.extend_from_slice(&(8 + 2 * entries.len() as u32).to_le_bytes());
    for entry in entries {
        table.extend_from_slice(&entry.to_le_bytes());
    }
    let len = table.len() as u32;
    let mut file = build(
        0x1000,
        0x3000 + len.div_ceil(0x1000) * 0x1000,
        &[
            Section { rva: 0x1000, virtual_len: 16, raw: vec![0xcc; 16], flags: TEXT },
            Section { rva: 0x2000, virtual_len: 0x100, raw: data, flags: DATA },
            Section { rva: 0x3000, virtual_len: len, raw: table, flags: RDATA },
        ],
    );
    file[OPTIONAL + IMAGE_BASE..OPTIONAL + IMAGE_BASE + 8].copy_from_slice(&LINKED_AT.to_le_bytes());
    // An executable, large-address aware, relocations kept.
    file[0x44 + 18..0x44 + 20].copy_from_slice(&0x0022u16.to_le_bytes());
    put32(&mut file, OPTIONAL + DIRECTORIES + RELOCATIONS * 8, 0x3000);
    put32(&mut file, OPTIONAL + DIRECTORIES + RELOCATIONS * 8 + 4, len);
    file
}

const DIR64_AT_8: u16 = 0xa008;
const DIR64_IN_BSS: u16 = 0xa040;
const PADDING: u16 = 0;

/// The fixups moving `pe` makes in the page at `page`, in order.
fn fixups(pe: &Pe, page: u64) -> Vec<Fixup> {
    let mut all = vec![];
    pe.moved_fixups(|fixup| {
        if fixup.address & !0xfff == page {
            all.push(fixup);
        }
    });
    all
}

#[test]
fn a_program_with_relocations_is_moved_where_it_may_go() {
    let file = relocatable(&[DIR64_AT_8, DIR64_IN_BSS, PADDING]);
    let pe = Pe::parse(&file, ALLOWED).expect("moved, not refused");
    check_promises(&pe);
    assert!(pe.moved());
    assert_eq!((pe.base(), pe.preferred_base()), (BASE, LINKED_AT));
    assert_eq!(pe.relocations(), 2);
    assert_eq!(pe.entry(), BASE + 0x1000);
    let addresses: Vec<_> = pe.segments().map(|segment| segment.address).collect();
    assert_eq!(addresses, [BASE, BASE + 0x1000, BASE + 0x2000, BASE + 0x3000]);
    // The header's ImageBase says where it is.
    let base_field = BASE + (OPTIONAL + IMAGE_BASE) as u64;
    assert_eq!(fixups(&pe, BASE), [Fixup { address: base_field, value: BASE }]);
    assert_eq!(fixups(&pe, BASE + 0x1000), []);
    // The pointer moves with it; zeroed memory moves by as much from zero.
    let delta = BASE.wrapping_sub(LINKED_AT);
    assert_eq!(
        fixups(&pe, BASE + 0x2000),
        [
            Fixup { address: BASE + 0x2008, value: BASE + 0x2000 },
            Fixup { address: BASE + 0x2040, value: delta },
        ]
    );
    // Moved to the lowest 64 KiB boundary the range allows.
    let pe = Pe::parse(&file, 0x40_1000..0x1000_0000).expect("moved higher");
    assert_eq!(pe.base(), 0x41_0000);
    assert_eq!(fixups(&pe, 0x41_2000)[0], Fixup { address: 0x41_2008, value: 0x41_2000 });
}

#[test]
fn a_program_that_fits_is_not_moved() {
    let file = relocatable(&[DIR64_AT_8]);
    let pe = Pe::parse(&file, 0x1_0000_0000..0x2_0000_0000).expect("loaded where it asked");
    assert!(!pe.moved());
    assert_eq!((pe.base(), pe.relocations()), (LINKED_AT, 0));
    for page in [LINKED_AT, LINKED_AT + 0x2000] {
        assert_eq!(fixups(&pe, page), []);
    }
}

#[test]
fn a_program_that_cannot_be_moved_is_refused() {
    // Relocations stripped, as `/FIXED` marks them.
    let mut file = relocatable(&[DIR64_AT_8]);
    file[0x44 + 18..0x44 + 20].copy_from_slice(&0x0023u16.to_le_bytes());
    assert_eq!(refused(&file), Error::OutsideRange);
    // No table.
    let mut file = relocatable(&[DIR64_AT_8]);
    put32(&mut file, OPTIONAL + DIRECTORIES + RELOCATIONS * 8 + 4, 0);
    assert_eq!(refused(&file), Error::OutsideRange);
    // Too big for the range even at its start.
    let file = relocatable(&[DIR64_AT_8]);
    assert_eq!(Pe::parse(&file, 0x40_0000..0x40_3000).unwrap_err(), Error::OutsideRange);
}

#[test]
fn relocation_tables_that_lie_are_refused() {
    for (entries, why) in [
        (&[0x3008u16][..], "HIGHLOW, a 32-bit type"),
        (&[0xa000 | 0xffc], "across a page"),
        (&[0xa000 | 0x0fc], "past the section's end"),
        (&[0x1008], "HIGH"),
    ] {
        assert_eq!(refused(&relocatable(entries)), Error::BadRelocations, "{why}");
    }
    let good = relocatable(&[DIR64_AT_8]);
    let directory = OPTIONAL + DIRECTORIES + RELOCATIONS * 8;
    // Where `build` puts the third section's bytes: the table.
    let block = 0x600;
    for (at, value, why) in [
        (block, 0x3000u32, "past the end of the table's own section"),
        (block, 0x5000, "a page past the image"),
        (block, 0x2001, "an unaligned page"),
        (block, 0x0, "the headers' page"),
        (block + 4, 6, "a block shorter than its header"),
        (block + 4, 11, "a block of odd length"),
        (block + 4, 12, "a block past the table"),
        (directory, 0x5000, "a table outside every section"),
        (directory + 4, 0x2000, "a table longer than its section"),
    ] {
        let mut file = good.clone();
        put32(&mut file, at, value);
        assert_eq!(refused(&file), Error::BadRelocations, "{why}");
    }
}

#[test]
fn random_damage_to_relocations_never_panics() {
    let good = relocatable(&[DIR64_AT_8, DIR64_IN_BSS, PADDING]);
    let mut state = 0x2545_f491_4f6c_dd1du64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for _ in 0..20_000 {
        let mut file = good.clone();
        for _ in 0..1 + next() % 4 {
            // The table, or the directory that points at it.
            let at = if next() % 4 == 0 {
                OPTIONAL + DIRECTORIES + RELOCATIONS * 8 + (next() % 8) as usize
            } else {
                0x600 + (next() % 16) as usize
            };
            file[at] = next() as u8;
        }
        if let Ok(pe) = Pe::parse(&file, ALLOWED) {
            check_promises(&pe);
            pe.moved_fixups(|fixup| {
                assert!(fixup.address % 0x1000 <= 0x1000 - 8, "across a page");
                assert!(pe.segments().any(|s| fixup.address >= s.address && fixup.address + 8 <= s.address + s.len));
            });
        }
    }
}

/// Every import, in order.
fn imports<'a>(pe: &Pe<'a>) -> Vec<Import<'a>> {
    let mut all = Vec::new();
    pe.each_import(|import| all.push(import));
    all
}

/// Every fixup binding gives, or why it failed.
fn bind(pe: &Pe<'_>, resolve: impl FnMut(&[u8], &[u8]) -> Option<u64>) -> Result<Vec<Fixup>, Error> {
    let mut all = Vec::new();
    pe.bind(resolve, |fixup| all.push(fixup)).map(|()| all)
}

/// A program with thread-local storage: its TLS directory at 0x2000, a
/// 16-byte template at 0x2100, the index slot at 0x2200 and a callback
/// array at 0x2208 naming its code. `change` damages the read-only data.
fn with_tls(change: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut rdata = vec![0u8; 0x220];
    let fields: [u64; 4] = [BASE + 0x2100, BASE + 0x2110, BASE + 0x2200, BASE + 0x2208];
    for (i, field) in fields.iter().enumerate() {
        rdata[i * 8..i * 8 + 8].copy_from_slice(&field.to_le_bytes());
    }
    rdata[32..36].copy_from_slice(&32u32.to_le_bytes());
    rdata[0x100..0x110].copy_from_slice(b"template, 16 by.");
    rdata[0x208..0x210].copy_from_slice(&(BASE + 0x1000).to_le_bytes());
    change(&mut rdata);
    let len = rdata.len() as u32;
    let mut file = build(
        0x1000,
        0x3000,
        &[
            Section { rva: 0x1000, virtual_len: 16, raw: vec![0xcc; 16], flags: TEXT },
            Section { rva: 0x2000, virtual_len: len, raw: rdata, flags: RDATA },
        ],
    );
    put32(&mut file, OPTIONAL + DIRECTORIES + TLS * 8, 0x2000);
    put32(&mut file, OPTIONAL + DIRECTORIES + TLS * 8 + 4, 40);
    file
}

#[test]
fn thread_local_storage_is_read() {
    let file = with_tls(|_| {});
    let pe = Pe::parse(&file, ALLOWED).expect("a program with TLS");
    let tls = pe.tls().expect("its TLS");
    assert_eq!(tls.template, b"template, 16 by.");
    assert_eq!(tls.len, 16 + 32);
    assert_eq!(tls.callbacks, BASE + 0x2208);
    // None without a directory.
    assert_eq!(Pe::parse(&hello(), ALLOWED).unwrap().tls(), None);
    // Moved: the callback array moves with the image; its entries are
    // relocations' business, not the directory's.
    let moved = Pe::parse(&file, 0x80_0000..0x1000_0000);
    assert!(moved.is_err(), "no relocations, so it cannot be moved");
}

#[test]
fn thread_local_storage_that_lies_is_refused() {
    // An index slot that is not zero.
    assert_eq!(refused(&with_tls(|r| r[0x200] = 1)), Error::BadTls);
    // An index slot outside the image.
    assert_eq!(refused(&with_tls(|r| r[16..24].copy_from_slice(&(BASE + 0x9000).to_le_bytes()))), Error::BadTls);
    // A template that ends before it starts, or lies outside the file.
    assert_eq!(refused(&with_tls(|r| r[8..16].copy_from_slice(&(BASE + 0x20f0).to_le_bytes()))), Error::BadTls);
    assert_eq!(refused(&with_tls(|r| r[8..16].copy_from_slice(&(BASE + 0x2900).to_le_bytes()))), Error::BadTls);
    // An address below the base.
    assert_eq!(refused(&with_tls(|r| r[0..8].copy_from_slice(&0x1000u64.to_le_bytes()))), Error::BadTls);
    // More storage than allowed.
    assert_eq!(refused(&with_tls(|r| r[32..36].copy_from_slice(&(MAX_TLS as u32).to_le_bytes()))), Error::BadTls);
    // A callback array that is not aligned, or not in the image.
    assert_eq!(refused(&with_tls(|r| r[24..32].copy_from_slice(&(BASE + 0x2204).to_le_bytes()))), Error::BadTls);
    assert_eq!(refused(&with_tls(|r| r[24..32].copy_from_slice(&(BASE + 0x8000).to_le_bytes()))), Error::BadTls);
    // Random damage to the directory never panics.
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for _ in 0..20_000 {
        let file = with_tls(|r| {
            for _ in 0..1 + next() % 3 {
                let at = (next() % 40) as usize;
                r[at] = next() as u8;
            }
        });
        if let Ok(pe) = Pe::parse(&file, ALLOWED) {
            let tls = pe.tls().expect("still a TLS directory");
            assert!(tls.len <= MAX_TLS && tls.template.len() as u64 <= tls.len);
        }
    }
}

#[test]
fn many_sections_are_allowed() {
    let sections: Vec<Section> = (0..MAX_SECTIONS as u32)
        .map(|i| Section { rva: 0x1000 * (i + 1), virtual_len: 8, raw: vec![0xcc; 8], flags: if i == 0 { TEXT } else { RDATA } })
        .collect();
    let file = build(0x1000, 0x1000 * (MAX_SECTIONS as u32 + 1), &sections);
    let pe = Pe::parse(&file, ALLOWED).expect("32 sections");
    assert_eq!(pe.segments().count(), MAX_SECTIONS + 1);
}

#[test]
fn a_move_gives_every_fixup_in_one_walk() {
    let file = relocatable(&[DIR64_AT_8, PADDING, DIR64_IN_BSS]);
    let pe = Pe::parse(&file, ALLOWED).expect("moved");
    let mut all = vec![];
    pe.moved_fixups(|fixup| all.push(fixup));
    let delta = BASE.wrapping_sub(LINKED_AT);
    assert_eq!(
        all,
        [
            Fixup { address: BASE + (OPTIONAL + IMAGE_BASE) as u64, value: BASE },
            Fixup { address: BASE + 0x2008, value: BASE + 0x2000 },
            Fixup { address: BASE + 0x2040, value: delta },
        ]
    );
    // Not moved: none at all.
    let pe = Pe::parse(&file, 0x1_0000_0000..0x2_0000_0000).expect("where it asked");
    let mut count = 0;
    pe.moved_fixups(|_| count += 1);
    assert_eq!(count, 0);
}

#[test]
fn too_many_relocations_are_refused() {
    let most = vec![DIR64_AT_8; MAX_RELOCATIONS];
    let file = relocatable(&most);
    let pe = Pe::parse(&file, ALLOWED).expect("the most allowed");
    assert_eq!(pe.relocations(), MAX_RELOCATIONS);
    let one_more = vec![DIR64_AT_8; MAX_RELOCATIONS + 1];
    assert_eq!(refused(&relocatable(&one_more)), Error::TooManyRelocations);
    // Padding is not an address, so it does not count.
    let mut padded = vec![PADDING; 16];
    padded.extend_from_slice(&most);
    assert!(Pe::parse(&relocatable(&padded), ALLOWED).is_ok());
}

#[test]
fn the_stack_a_program_asks_for_is_read() {
    let mut file = hello();
    assert_eq!(Pe::parse(&file, ALLOWED).unwrap().stack_reserve(), 0);
    file[OPTIONAL + 72..OPTIONAL + 80].copy_from_slice(&0x20_0000u64.to_le_bytes());
    assert_eq!(Pe::parse(&file, ALLOWED).unwrap().stack_reserve(), 0x20_0000);
    // Whatever it says, it is only read: the loader decides what to give.
    file[OPTIONAL + 72..OPTIONAL + 80].copy_from_slice(&u64::MAX.to_le_bytes());
    assert_eq!(Pe::parse(&file, ALLOWED).unwrap().stack_reserve(), u64::MAX);
}

#[test]
fn every_unresolved_import_is_named_not_just_the_first() {
    let table = kernel32();
    let exports = exports::Exports::parse(&table).expect("a table");
    let file = importing(&[b"CreateThread", b"GetStdHandle", b"Sleep"]);
    let pe = Pe::parse(&file, ALLOWED).unwrap();
    let mut missing = Vec::new();
    pe.each_unresolved(|dll, name| exports.find(dll, name), |import| missing.push((import.dll, import.name)));
    assert_eq!(missing, [(&b"KERNEL32.dll"[..], &b"CreateThread"[..]), (&b"KERNEL32.dll"[..], &b"Sleep"[..])]);
    // A program kernel32 serves whole has none.
    let file = importing(&CONSOLE);
    let pe = Pe::parse(&file, ALLOWED).unwrap();
    let mut none = 0;
    pe.each_unresolved(|dll, name| exports.find(dll, name), |_| none += 1);
    assert_eq!(none, 0);
}
