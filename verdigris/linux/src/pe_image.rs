//! PE32+ (x86-64) executable and DLL parser.
//!
//! Supports both `.exe` and `.dll` images, import by name and import by
//! ordinal, export directories (including forwarder strings), base
//! relocations (`DIR64`, `HIGHLOW`), and TLS directories.

use std::collections::HashMap;
use std::ops::Range;

const PAGE: u64 = 4096;
const BASE_ALIGNMENT: u64 = 0x1_0000;

const DOS_MAGIC: &[u8; 2] = b"MZ";
const PE_MAGIC: &[u8; 4] = b"PE\0\0";
const LFANEW: usize = 0x3c;
const COFF_LEN: usize = 20;
const SECTION_LEN: usize = 40;

const MACHINE_AMD64: u16 = 0x8664;
const PE32_PLUS: u16 = 0x20b;
const RELOCS_STRIPPED: u16 = 0x0001;
const EXECUTABLE_IMAGE: u16 = 0x0002;
const DLL_CHAR: u16 = 0x2000;

// Optional header offsets.
const ENTRY: usize = 16;
const IMAGE_BASE: usize = 24;
const SECTION_ALIGNMENT: usize = 32;
const FILE_ALIGNMENT: usize = 36;
const SIZE_OF_IMAGE: usize = 56;
const SIZE_OF_HEADERS: usize = 60;
const SUBSYSTEM: usize = 68;
const SIZE_OF_STACK_RESERVE: usize = 72;
const DIRECTORY_COUNT: usize = 108;
const DIRECTORIES: usize = 112;

const DIR_EXPORTS: usize = 0;
const DIR_IMPORTS: usize = 1;
const DIR_RELOCATIONS: usize = 5;
const DIR_TLS: usize = 9;
const MAX_DIRECTORIES: usize = 16;

const MAX_SECTIONS: usize = 64;
const MAX_DLLS: usize = 512;
const MAX_IMPORTS: usize = 65536;
const MAX_NAME: usize = 512;
const MAX_TLS: u64 = 16 * 1024 * 1024;
const MAX_RELOCATIONS: usize = 1 << 20;
const DESCRIPTOR_LEN: usize = 20;
const BY_ORDINAL: u64 = 1 << 63;

const REL_ABSOLUTE: u16 = 0;
const REL_HIGHLOW: u16 = 3;
const REL_DIR64: u16 = 10;

const SCN_EXECUTE: u32 = 0x2000_0000;
const SCN_WRITE: u32 = 0x8000_0000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PeError {
    Truncated,
    NotPe,
    WrongMachine,
    NotExecutable,
    UnexpectedDll,
    Malformed,
    Alignment,
    SectionCount,
    OutsideFile,
    OutsideRange,
    Overlap,
    WritableAndExecutable,
    EntryNotExecutable,
    BadImports,
    TooManyImports,
    BadExports,
    BadTls,
    BadRelocations,
    TooManyRelocations,
}

impl PeError {
    pub fn describe(self) -> &'static str {
        match self {
            PeError::Truncated => "the file ends before its own headers say it does",
            PeError::NotPe => "not a Windows program (no MZ and PE headers)",
            PeError::WrongMachine => "not a 64-bit Windows image (32-bit or unsupported architecture)",
            PeError::NotExecutable => "an object file, not an executable or DLL",
            PeError::UnexpectedDll => "a DLL, not a runnable program",
            PeError::Malformed => "its PE headers contradict themselves",
            PeError::Alignment => "its sections are not aligned to 4 KiB pages",
            PeError::SectionCount => "it has no sections, or too many",
            PeError::OutsideFile => "a section reaches outside the file",
            PeError::OutsideRange => "it must load where it cannot, and has no relocations to move it",
            PeError::Overlap => "its sections overlap or are out of order",
            PeError::WritableAndExecutable => {
                "a section is both writable and executable; pass --allow-jit if JIT code is intentional"
            }
            PeError::EntryNotExecutable => "its entry point is not in executable code",
            PeError::BadImports => "its import table is malformed",
            PeError::TooManyImports => "it imports more functions than the limit allows",
            PeError::BadExports => "its export table is malformed",
            PeError::BadTls => "its thread-local storage table is malformed",
            PeError::BadRelocations => "its relocation table is malformed",
            PeError::TooManyRelocations => "it has too many relocations",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PeSegment<'a> {
    pub address: u64,
    pub len: u64,
    pub data: &'a [u8],
    pub writable: bool,
    pub executable: bool,
}

impl<'a> PeSegment<'a> {
    pub fn pages(&self) -> Range<u64> {
        let start = (self.address / PAGE) * PAGE;
        let end = self.address.saturating_add(self.len).div_ceil(PAGE) * PAGE;
        start..end
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportSymbol {
    Name(String),
    Ordinal(u16),
}

#[derive(Clone, Debug)]
pub struct PeImport {
    pub dll: String,
    pub symbol: ImportSymbol,
    pub slot: u64,
}

#[derive(Clone, Debug)]
pub enum ExportTarget {
    Address(u64),
    Forwarder { dll: String, symbol: ImportSymbol },
}

#[derive(Clone, Debug, Default)]
pub struct ExportTable {
    pub by_name: HashMap<String, ExportTarget>,
    pub by_ordinal: HashMap<u16, ExportTarget>,
}

#[derive(Clone, Debug)]
pub struct PeTls<'a> {
    pub template: &'a [u8],
    pub len: u64,
    pub index_slot: u64,
    pub callbacks: u64,
}

#[derive(Clone, Copy, Debug)]
pub enum RelocFixup {
    U64 { address: u64, value: u64 },
    U32 { address: u64, value: u32 },
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct PeImage<'a> {
    pub is_dll: bool,
    pub entry: u64,
    pub has_entry: bool,
    pub base: u64,
    pub preferred_base: u64,
    pub delta: u64,
    pub image_len: u64,
    pub stack_reserve: u64,
    pub subsystem: u16,
    pub segments: Vec<PeSegment<'a>>,
    pub imports: Vec<PeImport>,
    pub exports: ExportTable,
    pub tls: Option<PeTls<'a>>,
    pub reloc_fixups: Vec<RelocFixup>,
    pub base_field: u64,
}

fn u16_at(bytes: &[u8], at: usize) -> Result<u16, PeError> {
    let slice = bytes
        .get(at..at.checked_add(2).ok_or(PeError::Truncated)?)
        .ok_or(PeError::Truncated)?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn u32_at(bytes: &[u8], at: usize) -> Result<u32, PeError> {
    let slice = bytes
        .get(at..at.checked_add(4).ok_or(PeError::Truncated)?)
        .ok_or(PeError::Truncated)?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn u64_at(bytes: &[u8], at: usize) -> Result<u64, PeError> {
    let slice = bytes
        .get(at..at.checked_add(8).ok_or(PeError::Truncated)?)
        .ok_or(PeError::Truncated)?;
    Ok(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn file_at<'a>(segments: &[PeSegment<'a>], address: u64, len: u64, err: PeError) -> Result<&'a [u8], PeError> {
    for segment in segments.iter().skip(1) {
        let Some(offset) = address.checked_sub(segment.address) else {
            continue;
        };
        let end = offset.checked_add(len).ok_or(err)?;
        if end <= segment.data.len() as u64 {
            return Ok(&segment.data[offset as usize..end as usize]);
        }
    }
    Err(err)
}

fn name_at(segments: &[PeSegment<'_>], address: u64, err: PeError) -> Result<String, PeError> {
    for segment in segments.iter().skip(1) {
        let Some(offset) = address.checked_sub(segment.address) else {
            continue;
        };
        let Some(rest) = segment.data.get(offset as usize..) else {
            continue;
        };
        let Some(len) = rest.iter().take(MAX_NAME + 1).position(|b| *b == 0) else {
            return Err(err);
        };
        if len == 0 {
            return Err(err);
        }
        return Ok(String::from_utf8_lossy(&rest[..len]).into_owned());
    }
    Err(err)
}

fn original_bytes<const N: usize>(segments: &[PeSegment<'_>], address: u64) -> [u8; N] {
    let mut out = [0u8; N];
    for segment in segments {
        let Some(offset) = address.checked_sub(segment.address) else {
            continue;
        };
        if offset < segment.len {
            for (i, b) in out.iter_mut().enumerate() {
                *b = segment.data.get(offset as usize + i).copied().unwrap_or(0);
            }
            break;
        }
    }
    out
}

fn parse_imports(segments: &[PeSegment<'_>], base: u64, table_rva: u32) -> Result<Vec<PeImport>, PeError> {
    let mut out = Vec::new();
    for index in 0.. {
        let at = base + table_rva as u64 + (index * DESCRIPTOR_LEN) as u64;
        let desc = file_at(segments, at, DESCRIPTOR_LEN as u64, PeError::BadImports)?;
        if desc.iter().all(|b| *b == 0) {
            break;
        }
        if index >= MAX_DLLS {
            return Err(PeError::TooManyImports);
        }
        let lookup = u32_at(desc, 0)? as u64;
        let dll = name_at(segments, base + u32_at(desc, 12)? as u64, PeError::BadImports)?;
        let slots = u32_at(desc, 16)? as u64;
        let lookup = if lookup == 0 { slots } else { lookup };
        if slots == 0 {
            return Err(PeError::BadImports);
        }
        for entry in 0.. {
            let entry_at = (entry * 8) as u64;
            let value = u64_at(
                file_at(segments, base + lookup + entry_at, 8, PeError::BadImports)?,
                0,
            )?;
            if value == 0 {
                break;
            }
            if out.len() >= MAX_IMPORTS {
                return Err(PeError::TooManyImports);
            }
            let symbol = if value & BY_ORDINAL != 0 {
                ImportSymbol::Ordinal((value & 0xffff) as u16)
            } else {
                let hint = value
                    .checked_add(2)
                    .filter(|v| *v < (1 << 31))
                    .ok_or(PeError::BadImports)?;
                let name = name_at(segments, base + hint, PeError::BadImports)?;
                ImportSymbol::Name(name)
            };
            let slot = base + slots + entry_at;
            let holder = segments
                .iter()
                .skip(1)
                .find(|seg| slot >= seg.address && slot + 8 <= seg.address + seg.len);
            if holder.is_none_or(|seg| seg.executable) {
                return Err(PeError::BadImports);
            }
            out.push(PeImport {
                dll: dll.clone(),
                symbol,
                slot,
            });
        }
    }
    Ok(out)
}

fn parse_forwarder(text: &str) -> Option<ExportTarget> {
    let (dll_part, sym_part) = text.split_once('.')?;
    let dll = format!("{dll_part}.dll");
    let symbol = if let Some(ord_str) = sym_part.strip_prefix('#') {
        ImportSymbol::Ordinal(ord_str.parse::<u16>().ok()?)
    } else {
        ImportSymbol::Name(sym_part.to_string())
    };
    Some(ExportTarget::Forwarder { dll, symbol })
}

fn parse_exports(
    segments: &[PeSegment<'_>],
    base: u64,
    dir_rva: u32,
    dir_len: u32,
) -> Result<ExportTable, PeError> {
    let mut table = ExportTable::default();
    let dir = file_at(segments, base + dir_rva as u64, 40, PeError::BadExports)?;
    let ord_base = u32_at(dir, 16)?;
    let num_funcs = u32_at(dir, 20)? as usize;
    let num_names = u32_at(dir, 24)? as usize;
    let addr_funcs = u32_at(dir, 28)? as u64;
    let addr_names = u32_at(dir, 32)? as u64;
    let addr_ords = u32_at(dir, 36)? as u64;

    if num_funcs > 65536 || num_names > 65536 {
        return Err(PeError::BadExports);
    }
    let funcs_bytes = if num_funcs == 0 {
        &[][..]
    } else {
        file_at(segments, base + addr_funcs, (num_funcs * 4) as u64, PeError::BadExports)?
    };
    let mut targets: Vec<Option<ExportTarget>> = Vec::with_capacity(num_funcs);
    let dir_end = dir_rva.saturating_add(dir_len);
    for i in 0..num_funcs {
        let rva = u32_at(funcs_bytes, i * 4)?;
        if rva == 0 {
            targets.push(None);
            continue;
        }
        let target = if rva >= dir_rva && rva < dir_end {
            let fwd = name_at(segments, base + rva as u64, PeError::BadExports)?;
            parse_forwarder(&fwd).unwrap_or(ExportTarget::Address(base + rva as u64))
        } else {
            ExportTarget::Address(base + rva as u64)
        };
        if let Some(ord) = ord_base.checked_add(i as u32).and_then(|o| u16::try_from(o).ok()) {
            table.by_ordinal.insert(ord, target.clone());
        }
        targets.push(Some(target));
    }

    if num_names > 0 {
        let names_bytes = file_at(segments, base + addr_names, (num_names * 4) as u64, PeError::BadExports)?;
        let ords_bytes = file_at(segments, base + addr_ords, (num_names * 2) as u64, PeError::BadExports)?;
        for i in 0..num_names {
            let name_rva = u32_at(names_bytes, i * 4)? as u64;
            let ord_idx = u16_at(ords_bytes, i * 2)? as usize;
            let name = name_at(segments, base + name_rva, PeError::BadExports)?;
            if let Some(Some(target)) = targets.get(ord_idx) {
                table.by_name.insert(name, target.clone());
            }
        }
    }
    Ok(table)
}

fn parse_tls<'a>(
    segments: &[PeSegment<'a>],
    base: u64,
    preferred: u64,
    dir_rva: u32,
) -> Result<PeTls<'a>, PeError> {
    let fields = file_at(segments, base + dir_rva as u64, 40, PeError::BadTls)?;
    let here = |va: u64| -> Result<u64, PeError> {
        va.checked_sub(preferred)
            .and_then(|rva| rva.checked_add(base))
            .ok_or(PeError::BadTls)
    };
    let start = u64_at(fields, 0)?;
    let end = u64_at(fields, 8)?;
    let index = u64_at(fields, 16)?;
    let callbacks = u64_at(fields, 24)?;
    let zero_fill = u32_at(fields, 32)? as u64;

    let template_len = end.checked_sub(start).ok_or(PeError::BadTls)?;
    let len = template_len
        .checked_add(zero_fill)
        .filter(|l| *l <= MAX_TLS)
        .ok_or(PeError::BadTls)?;
    let template = if template_len == 0 {
        &[][..]
    } else {
        file_at(segments, here(start)?, template_len, PeError::BadTls)?
    };
    let inside = |addr: u64, l: u64| {
        segments
            .iter()
            .skip(1)
            .any(|seg| addr >= seg.address && addr.saturating_add(l) <= seg.address + seg.len)
    };
    let index_slot = if index == 0 {
        0
    } else {
        let slot = here(index)?;
        if !inside(slot, 4) {
            return Err(PeError::BadTls);
        }
        slot
    };
    let callbacks = if callbacks == 0 {
        0
    } else {
        let at = here(callbacks)?;
        if !inside(at, 8) || !at.is_multiple_of(8) {
            return Err(PeError::BadTls);
        }
        at
    };
    Ok(PeTls {
        template,
        len,
        index_slot,
        callbacks,
    })
}

fn parse_relocations(
    segments: &[PeSegment<'_>],
    base: u64,
    delta: u64,
    reloc_rva: u32,
    reloc_len: u32,
) -> Result<Vec<RelocFixup>, PeError> {
    let table = file_at(
        segments,
        base + reloc_rva as u64,
        reloc_len as u64,
        PeError::BadRelocations,
    )?;
    let mut fixups = Vec::new();
    let mut at = 0usize;
    while at < table.len() {
        let page = u32_at(table, at).map_err(|_| PeError::BadRelocations)? as u64;
        let size = u32_at(table, at + 4).map_err(|_| PeError::BadRelocations)? as usize;
        if size < 8 || !size.is_multiple_of(2) || !page.is_multiple_of(PAGE) {
            return Err(PeError::BadRelocations);
        }
        let end = at
            .checked_add(size)
            .filter(|e| *e <= table.len())
            .ok_or(PeError::BadRelocations)?;
        for chunk in table[at + 8..end].as_chunks::<2>().0 {
            let entry = u16::from_le_bytes([chunk[0], chunk[1]]);
            let kind = entry >> 12;
            let addr = base + page + u64::from(entry & 0xfff);
            match kind {
                REL_ABSOLUTE => {}
                REL_DIR64 => {
                    if fixups.len() >= MAX_RELOCATIONS {
                        return Err(PeError::TooManyRelocations);
                    }
                    let inside = segments
                        .iter()
                        .skip(1)
                        .any(|s| addr >= s.address && addr + 8 <= s.address + s.len);
                    if !inside {
                        return Err(PeError::BadRelocations);
                    }
                    let orig = u64::from_le_bytes(original_bytes::<8>(segments, addr));
                    fixups.push(RelocFixup::U64 {
                        address: addr,
                        value: orig.wrapping_add(delta),
                    });
                }
                REL_HIGHLOW => {
                    if fixups.len() >= MAX_RELOCATIONS {
                        return Err(PeError::TooManyRelocations);
                    }
                    let inside = segments
                        .iter()
                        .skip(1)
                        .any(|s| addr >= s.address && addr + 4 <= s.address + s.len);
                    if !inside {
                        return Err(PeError::BadRelocations);
                    }
                    let orig = u32::from_le_bytes(original_bytes::<4>(segments, addr));
                    fixups.push(RelocFixup::U32 {
                        address: addr,
                        value: orig.wrapping_add(delta as u32),
                    });
                }
                _ => return Err(PeError::BadRelocations),
            }
        }
        at = end;
    }
    Ok(fixups)
}

impl<'a> PeImage<'a> {
    pub fn parse(
        bytes: &'a [u8],
        allowed: Range<u64>,
        allow_dll: bool,
        allow_jit: bool,
    ) -> Result<PeImage<'a>, PeError> {
        if bytes.get(..2) != Some(DOS_MAGIC) {
            return Err(PeError::NotPe);
        }
        let pe = u32_at(bytes, LFANEW)? as usize;
        if bytes.get(pe..pe.checked_add(4).ok_or(PeError::Truncated)?) != Some(PE_MAGIC) {
            return Err(PeError::NotPe);
        }
        let coff = pe + 4;
        if u16_at(bytes, coff)? != MACHINE_AMD64 {
            return Err(PeError::WrongMachine);
        }
        let sections = u16_at(bytes, coff + 2)? as usize;
        let optional_len = u16_at(bytes, coff + 16)? as usize;
        let characteristics = u16_at(bytes, coff + 18)?;
        if characteristics & EXECUTABLE_IMAGE == 0 {
            return Err(PeError::NotExecutable);
        }
        let is_dll = characteristics & DLL_CHAR != 0;
        if is_dll && !allow_dll {
            return Err(PeError::UnexpectedDll);
        }

        let optional = coff + COFF_LEN;
        let header = bytes
            .get(optional..optional.checked_add(optional_len).ok_or(PeError::Truncated)?)
            .ok_or(PeError::Truncated)?;
        if u16_at(header, 0)? != PE32_PLUS {
            return Err(PeError::WrongMachine);
        }
        let entry_rva = u32_at(header, ENTRY)? as u64;
        let preferred = u64_at(header, IMAGE_BASE)?;
        let section_alignment = u32_at(header, SECTION_ALIGNMENT)? as u64;
        let file_alignment = u32_at(header, FILE_ALIGNMENT)? as u64;
        let image_len = u32_at(header, SIZE_OF_IMAGE)? as u64;
        let headers_len = u32_at(header, SIZE_OF_HEADERS)? as u64;
        let stack_reserve = u64_at(header, SIZE_OF_STACK_RESERVE)?;
        let subsystem = u16_at(header, SUBSYSTEM)?;
        let directories = u32_at(header, DIRECTORY_COUNT)? as usize;

        if section_alignment != PAGE || !file_alignment.is_power_of_two() || !(512..=PAGE).contains(&file_alignment) {
            return Err(PeError::Alignment);
        }
        if directories > MAX_DIRECTORIES || DIRECTORIES + directories * 8 > optional_len {
            return Err(PeError::Malformed);
        }
        let directory = |idx: usize| -> Result<(u32, u32), PeError> {
            if idx >= directories {
                return Ok((0, 0));
            }
            let at = DIRECTORIES + idx * 8;
            Ok((u32_at(header, at)?, u32_at(header, at + 4)?))
        };
        let (export_rva, export_len) = directory(DIR_EXPORTS)?;
        let (import_rva, import_len) = directory(DIR_IMPORTS)?;
        let (reloc_rva, reloc_len) = directory(DIR_RELOCATIONS)?;
        let (tls_rva, tls_len) = directory(DIR_TLS)?;
        let movable = characteristics & RELOCS_STRIPPED == 0 && reloc_len != 0;

        if !preferred.is_multiple_of(BASE_ALIGNMENT) || image_len == 0 || !image_len.is_multiple_of(PAGE) {
            return Err(PeError::Malformed);
        }
        let fits = |base: u64| base >= allowed.start && base.checked_add(image_len).is_some_and(|e| e <= allowed.end);
        let base = if fits(preferred) {
            preferred
        } else {
            let lowest = allowed.start.checked_next_multiple_of(BASE_ALIGNMENT);
            match lowest {
                Some(lowest) if movable && fits(lowest) => lowest,
                _ => return Err(PeError::OutsideRange),
            }
        };

        let table = optional + optional_len;
        let table_end = sections
            .checked_mul(SECTION_LEN)
            .and_then(|l| l.checked_add(table))
            .ok_or(PeError::Truncated)?;
        if headers_len < table_end as u64 || headers_len > image_len {
            return Err(PeError::Malformed);
        }
        let header_bytes = bytes.get(..headers_len as usize).ok_or(PeError::Truncated)?;
        if sections == 0 || sections > MAX_SECTIONS {
            return Err(PeError::SectionCount);
        }

        let mut segments = Vec::with_capacity(sections + 1);
        segments.push(PeSegment {
            address: base,
            len: headers_len,
            data: header_bytes,
            writable: false,
            executable: false,
        });

        let mut next = headers_len.div_ceil(PAGE) * PAGE;
        let mut entry_ok = is_dll && entry_rva == 0;
        for index in 0..sections {
            let at = table + index * SECTION_LEN;
            let virtual_len = u32_at(bytes, at + 8)? as u64;
            let rva = u32_at(bytes, at + 12)? as u64;
            let raw_len = u32_at(bytes, at + 16)? as u64;
            let raw_at = u32_at(bytes, at + 20)? as u64;
            let flags = u32_at(bytes, at + 36)?;

            let len = if virtual_len == 0 { raw_len } else { virtual_len };
            if len == 0 {
                return Err(PeError::Malformed);
            }
            if !rva.is_multiple_of(PAGE) || rva < next {
                return Err(PeError::Overlap);
            }
            let end = rva.checked_add(len).ok_or(PeError::Overlap)?;
            if end > image_len {
                return Err(PeError::Overlap);
            }
            next = end.div_ceil(PAGE) * PAGE;

            let supplied = raw_len.min(len);
            let data = if supplied == 0 {
                &bytes[..0]
            } else {
                let from = usize::try_from(raw_at).map_err(|_| PeError::OutsideFile)?;
                let to = usize::try_from(raw_at + supplied).map_err(|_| PeError::OutsideFile)?;
                bytes.get(from..to).ok_or(PeError::OutsideFile)?
            };

            let writable = flags & SCN_WRITE != 0;
            let executable = flags & SCN_EXECUTE != 0;
            if writable && executable && !allow_jit {
                return Err(PeError::WritableAndExecutable);
            }
            if executable && entry_rva != 0 && (rva..end).contains(&entry_rva) {
                entry_ok = true;
            }
            segments.push(PeSegment {
                address: base + rva,
                len,
                data,
                writable,
                executable,
            });
        }

        if !entry_ok {
            return Err(PeError::EntryNotExecutable);
        }

        let imports = if import_len == 0 {
            Vec::new()
        } else {
            parse_imports(&segments, base, import_rva)?
        };
        let exports = if export_len == 0 {
            ExportTable::default()
        } else {
            parse_exports(&segments, base, export_rva, export_len)?
        };
        let tls = if tls_len == 0 {
            None
        } else {
            Some(parse_tls(&segments, base, preferred, tls_rva)?)
        };

        let delta = base.wrapping_sub(preferred);
        let reloc_fixups = if delta == 0 {
            Vec::new()
        } else {
            parse_relocations(&segments, base, delta, reloc_rva, reloc_len)?
        };

        Ok(PeImage {
            is_dll,
            entry: base + entry_rva,
            has_entry: entry_rva != 0,
            base,
            preferred_base: preferred,
            delta,
            image_len,
            stack_reserve,
            subsystem,
            segments,
            imports,
            exports,
            tls,
            reloc_fixups,
            base_field: base + (optional + IMAGE_BASE) as u64,
        })
    }

    #[allow(dead_code)]
    pub fn is_gui(&self) -> bool {
        self.subsystem == 2
    }

    pub fn memory_span(&self) -> (u64, u64) {
        let first = self.segments.iter().map(|s| s.pages().start).min().unwrap_or(0);
        let last = self.segments.iter().map(|s| s.pages().end).max().unwrap_or(0);
        (first, last)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a minimal valid PE32+ DLL in memory with 2 sections (.text, .rdata)
    /// exporting `AddOne` (ordinal 1) and forwarding `FwdSleep` -> `KERNEL32.Sleep`.
    fn synthetic_dll() -> Vec<u8> {
        let mut buf = vec![0u8; 0x3000];
        buf[0..2].copy_from_slice(b"MZ");
        buf[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());

        let pe = 0x80;
        buf[pe..pe + 4].copy_from_slice(b"PE\0\0");
        // COFF
        buf[pe + 4..pe + 6].copy_from_slice(&MACHINE_AMD64.to_le_bytes());
        buf[pe + 6..pe + 8].copy_from_slice(&2u16.to_le_bytes());
        buf[pe + 20..pe + 22].copy_from_slice(&240u16.to_le_bytes());
        buf[pe + 22..pe + 24].copy_from_slice(&(EXECUTABLE_IMAGE | DLL_CHAR).to_le_bytes());

        // Optional header (starts at 0x98)
        let opt = pe + 24;
        buf[opt..opt + 2].copy_from_slice(&PE32_PLUS.to_le_bytes());
        buf[opt + ENTRY..opt + ENTRY + 4].copy_from_slice(&0x1000u32.to_le_bytes());
        buf[opt + IMAGE_BASE..opt + IMAGE_BASE + 8].copy_from_slice(&0x1_8000_0000u64.to_le_bytes());
        buf[opt + SECTION_ALIGNMENT..opt + SECTION_ALIGNMENT + 4].copy_from_slice(&4096u32.to_le_bytes());
        buf[opt + FILE_ALIGNMENT..opt + FILE_ALIGNMENT + 4].copy_from_slice(&512u32.to_le_bytes());
        buf[opt + SIZE_OF_IMAGE..opt + SIZE_OF_IMAGE + 4].copy_from_slice(&0x3000u32.to_le_bytes());
        buf[opt + SIZE_OF_HEADERS..opt + SIZE_OF_HEADERS + 4].copy_from_slice(&0x400u32.to_le_bytes());
        buf[opt + SUBSYSTEM..opt + SUBSYSTEM + 2].copy_from_slice(&3u16.to_le_bytes());
        buf[opt + DIRECTORY_COUNT..opt + DIRECTORY_COUNT + 4].copy_from_slice(&16u32.to_le_bytes());
        // Export directory at RVA 0x2000, size 0x100
        buf[opt + DIRECTORIES..opt + DIRECTORIES + 4].copy_from_slice(&0x2000u32.to_le_bytes());
        buf[opt + DIRECTORIES + 4..opt + DIRECTORIES + 8].copy_from_slice(&0x100u32.to_le_bytes());

        // Sections at opt + 240 = 0x188
        let sec = opt + 240;
        // .text: RVA 0x1000, raw 0x1000..0x2000
        buf[sec..sec + 5].copy_from_slice(b".text");
        buf[sec + 8..sec + 12].copy_from_slice(&0x100u32.to_le_bytes());
        buf[sec + 12..sec + 16].copy_from_slice(&0x1000u32.to_le_bytes());
        buf[sec + 16..sec + 20].copy_from_slice(&0x1000u32.to_le_bytes());
        buf[sec + 20..sec + 24].copy_from_slice(&0x1000u32.to_le_bytes());
        buf[sec + 36..sec + 40].copy_from_slice(&(0x6000_0020u32).to_le_bytes());
        // .rdata: RVA 0x2000, raw 0x2000..0x3000
        let sec2 = sec + 40;
        buf[sec2..sec2 + 6].copy_from_slice(b".rdata");
        buf[sec2 + 8..sec2 + 12].copy_from_slice(&0x200u32.to_le_bytes());
        buf[sec2 + 12..sec2 + 16].copy_from_slice(&0x2000u32.to_le_bytes());
        buf[sec2 + 16..sec2 + 20].copy_from_slice(&0x1000u32.to_le_bytes());
        buf[sec2 + 20..sec2 + 24].copy_from_slice(&0x2000u32.to_le_bytes());
        buf[sec2 + 36..sec2 + 40].copy_from_slice(&(0x4000_0040u32).to_le_bytes());

        // Export directory at 0x2000
        let exp = 0x2000;
        buf[exp + 16..exp + 20].copy_from_slice(&1u32.to_le_bytes()); // Base = 1
        buf[exp + 20..exp + 24].copy_from_slice(&2u32.to_le_bytes()); // NumberOfFunctions = 2
        buf[exp + 24..exp + 28].copy_from_slice(&2u32.to_le_bytes()); // NumberOfNames = 2
        buf[exp + 28..exp + 32].copy_from_slice(&0x2030u32.to_le_bytes()); // AddressOfFunctions
        buf[exp + 32..exp + 36].copy_from_slice(&0x2040u32.to_le_bytes()); // AddressOfNames
        buf[exp + 36..exp + 40].copy_from_slice(&0x2050u32.to_le_bytes()); // AddressOfNameOrdinals

        // Functions: [0] = 0x1020 (.text), [1] = 0x2080 (forwarder inside export dir)
        buf[0x2030..0x2034].copy_from_slice(&0x1020u32.to_le_bytes());
        buf[0x2034..0x2038].copy_from_slice(&0x2080u32.to_le_bytes());
        // Names: [0] = 0x2060 ("AddOne"), [1] = 0x2070 ("FwdSleep")
        buf[0x2040..0x2044].copy_from_slice(&0x2060u32.to_le_bytes());
        buf[0x2044..0x2048].copy_from_slice(&0x2070u32.to_le_bytes());
        // Ordinals: [0] = 0, [1] = 1
        buf[0x2050..0x2052].copy_from_slice(&0u16.to_le_bytes());
        buf[0x2052..0x2054].copy_from_slice(&1u16.to_le_bytes());
        // Strings
        buf[0x2060..0x2067].copy_from_slice(b"AddOne\0");
        buf[0x2070..0x2079].copy_from_slice(b"FwdSleep\0");
        buf[0x2080..0x208f].copy_from_slice(b"KERNEL32.Sleep\0");
        buf
    }

    #[test]
    fn parses_dll_exports_and_forwarders() {
        let bytes = synthetic_dll();
        assert_eq!(
            PeImage::parse(&bytes, 0x40_0000..0x7000_0000_0000, false, false).unwrap_err(),
            PeError::UnexpectedDll
        );
        let img = PeImage::parse(&bytes, 0x40_0000..0x7000_0000_0000, true, false).unwrap();
        assert!(img.is_dll);
        assert_eq!(img.base, 0x1_8000_0000);
        match img.exports.by_name.get("AddOne") {
            Some(ExportTarget::Address(addr)) => assert_eq!(*addr, 0x1_8000_1020),
            other => panic!("unexpected AddOne export: {other:?}"),
        }
        match img.exports.by_ordinal.get(&1) {
            Some(ExportTarget::Address(addr)) => assert_eq!(*addr, 0x1_8000_1020),
            other => panic!("unexpected ordinal 1 export: {other:?}"),
        }
        match img.exports.by_name.get("FwdSleep") {
            Some(ExportTarget::Forwarder { dll, symbol }) => {
                assert_eq!(dll, "KERNEL32.dll");
                assert_eq!(*symbol, ImportSymbol::Name("Sleep".into()));
            }
            other => panic!("unexpected FwdSleep export: {other:?}"),
        }
    }

    #[test]
    fn parses_unaligned_4byte_iat_and_large_tls() {
        let mut buf = synthetic_dll();
        let opt = 0x80 + 24;
        // Clear Export directory + .rdata contents; add Import directory at RVA 0x2000 and TLS at RVA 0x20f0.
        buf[opt + DIRECTORIES..opt + DIRECTORIES + 8].fill(0);
        buf[0x2000..0x3000].fill(0);
        // DIR_IMPORTS (index 1 -> offset 8)
        buf[opt + DIRECTORIES + 8..opt + DIRECTORIES + 12].copy_from_slice(&0x2000u32.to_le_bytes());
        buf[opt + DIRECTORIES + 12..opt + DIRECTORIES + 16].copy_from_slice(&40u32.to_le_bytes());
        // DIR_TLS (index 9 -> offset 72)
        buf[opt + DIRECTORIES + 72..opt + DIRECTORIES + 76].copy_from_slice(&0x20f0u32.to_le_bytes());
        buf[opt + DIRECTORIES + 76..opt + DIRECTORIES + 80].copy_from_slice(&40u32.to_le_bytes());

        // Grow .rdata virtual_len to hold TLS end.
        let sec2 = opt + 240 + 40;
        buf[sec2 + 8..sec2 + 12].copy_from_slice(&0x300u32.to_le_bytes());

        // Import descriptor at 0x2000: OriginalFirstThunk=0x2040, Name=0x2060, FirstThunk=0x2084 (4-byte aligned!).
        buf[0x2000..0x2004].copy_from_slice(&0x2040u32.to_le_bytes());
        buf[0x2000 + 12..0x2000 + 16].copy_from_slice(&0x2060u32.to_le_bytes());
        buf[0x2000 + 16..0x2000 + 20].copy_from_slice(&0x2084u32.to_le_bytes());
        // ILT at 0x2040: hint/name at 0x2070
        buf[0x2040..0x2048].copy_from_slice(&0x2070u64.to_le_bytes());
        buf[0x2060..0x206d].copy_from_slice(b"KERNEL32.dll\0");
        buf[0x2070..0x2072].copy_from_slice(&0u16.to_le_bytes());
        buf[0x2072..0x207e].copy_from_slice(b"ExitProcess\0");
        // Unaligned IAT at 0x2084
        buf[0x2084..0x208c].copy_from_slice(&0x2070u64.to_le_bytes());

        // TLS directory at 0x20f0: raw [0x2120..0x2130], zero_fill = 1 MiB (> old 256 KiB cap), idx = 0x2140.
        buf[0x20f0..0x20f8].copy_from_slice(&0x1_8000_2120u64.to_le_bytes());
        buf[0x20f8..0x2100].copy_from_slice(&0x1_8000_2130u64.to_le_bytes());
        buf[0x2100..0x2108].copy_from_slice(&0x1_8000_2140u64.to_le_bytes());
        buf[0x2110..0x2114].copy_from_slice(&(1u32 << 20).to_le_bytes());

        let img = PeImage::parse(&buf, 0x40_0000..0x7000_0000_0000, true, false).unwrap();
        assert_eq!(img.imports.len(), 1);
        assert_eq!(img.imports[0].slot, 0x1_8000_2084);
        assert_eq!(img.imports[0].symbol, ImportSymbol::Name("ExitProcess".into()));
        let tls = img.tls.expect("TLS parsed");
        assert_eq!(tls.len, 16 + (1 << 20));
        assert_eq!(tls.index_slot, 0x1_8000_2140);
    }
}
