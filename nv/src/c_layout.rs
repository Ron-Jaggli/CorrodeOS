//! Test only: lay out a C `typedef struct` from a header the way a C
//! compiler for x86_64 would, so encoders here can be checked against the
//! reference header itself rather than against offsets copied out of it.
//!
//! It reads `ref-ogkm/` (NVIDIA's open-gpu-kernel-modules, `570.144`) when
//! that is checked out beside the tree -- like `firmware/`, ignored and
//! never committed -- and the tests that use it skip with a note when it is
//! not. It knows the `Nv*` scalar types, arrays, nested and anonymous
//! `struct` and `union`, and earlier `typedef struct`s of the same file; that
//! is all the GSP headers need. Anything else is an error, not a guess.

use std::collections::HashMap;

/// One field, by its name (nested names joined with `.`, anonymous ones
/// flattened), its offset and its size in bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub offset: usize,
    pub size: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    pub size: usize,
    pub align: usize,
    pub fields: Vec<Field>,
}

impl Layout {
    pub fn offset(&self, name: &str) -> Option<usize> {
        self.fields.iter().find(|f| f.name == name).map(|f| f.offset)
    }
}

/// The checked-out reference tree, if it is there.
pub fn ref_ogkm(path: &str) -> Option<String> {
    let full = format!("{}/../ref-ogkm/{path}", env!("CARGO_MANIFEST_DIR"));
    match std::fs::read_to_string(&full) {
        Ok(text) => Some(text),
        Err(_) => {
            eprintln!("skipped: {full} is not there (ref-ogkm is not checked out)");
            None
        }
    }
}

fn scalar(name: &str) -> Option<usize> {
    Some(match name {
        "NvU8" | "NvS8" | "NvBool" | "char" => 1,
        "NvU16" | "NvS16" => 2,
        "NvU32" | "NvS32" | "NvV32" | "NvHandle" => 4,
        "NvU64" | "NvS64" | "NvP64" | "NvLength" => 8,
        _ => return None,
    })
}

fn tokens(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut lines = String::new();
    // Drop preprocessor lines and // comments, then /* */ comments.
    for line in text.lines() {
        if line.trim_start().starts_with('#') {
            continue;
        }
        let line = line.split("//").next().unwrap_or("");
        lines.push_str(line);
        lines.push('\n');
    }
    let mut text = String::new();
    let mut rest = lines.as_str();
    while let Some(start) = rest.find("/*") {
        text.push_str(&rest[..start]);
        rest = rest[start..].find("*/").map_or("", |end| &rest[start + end + 2..]);
    }
    text.push_str(rest);

    let mut word = String::new();
    for c in text.chars() {
        if c.is_alphanumeric() || c == '_' {
            word.push(c);
            continue;
        }
        if !word.is_empty() {
            out.push(std::mem::take(&mut word));
        }
        if "{}[];,*()=".contains(c) {
            out.push(c.to_string());
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

struct Parser<'a> {
    tokens: &'a [String],
    at: usize,
    known: &'a HashMap<String, Layout>,
    defines: &'a HashMap<String, usize>,
}

/// A C integer literal: decimal or hex, perhaps in parentheses, perhaps
/// with a `u`, `U`, `ul` or `ULL` suffix.
fn number(text: &str) -> Option<usize> {
    let text = text.trim().trim_start_matches('(').trim_end_matches(')').trim();
    let text = text.trim_end_matches(['u', 'U', 'l', 'L']);
    match text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
        Some(hex) => usize::from_str_radix(hex, 16).ok(),
        None => text.parse().ok(),
    }
}

/// `#define NAME <integer>` lines, the only macros array lengths use here.
fn defines(text: &str) -> HashMap<String, usize> {
    let mut out = HashMap::new();
    for line in text.lines() {
        let mut words = line.trim_start().strip_prefix("#define").unwrap_or("").split_whitespace();
        let (Some(name), Some(value)) = (words.next(), words.next()) else {
            continue;
        };
        if let Some(value) = number(value) {
            out.insert(name.to_string(), value);
        }
    }
    out
}

fn round_up(value: usize, to: usize) -> usize {
    value.div_ceil(to) * to
}

impl Parser<'_> {
    fn next(&mut self) -> Result<&str, String> {
        let token = self.tokens.get(self.at).ok_or("end of header")?;
        self.at += 1;
        Ok(token)
    }

    fn peek(&self) -> Option<&str> {
        self.tokens.get(self.at).map(String::as_str)
    }

    fn expect(&mut self, want: &str) -> Result<(), String> {
        let got = self.next()?.to_string();
        if got == want {
            Ok(())
        } else {
            Err(format!("expected {want}, found {got}"))
        }
    }

    /// After `struct {` or `union {`: the members up to the matching `}`.
    fn aggregate(&mut self, union: bool) -> Result<Layout, String> {
        let mut fields = Vec::new();
        let (mut size, mut align) = (0usize, 1usize);
        while self.peek() != Some("}") {
            let kind = self.next()?.to_string();
            let (member, prefix) = if (kind == "struct" || kind == "union") && self.peek() == Some("{") {
                self.expect("{")?;
                let inner = self.aggregate(kind == "union")?;
                self.expect("}")?;
                let name = if self.peek() == Some(";") {
                    None
                } else {
                    Some(self.next()?.to_string())
                };
                (inner, name)
            } else {
                let mut kind = if kind == "struct" || kind == "union" {
                    self.next()?.to_string()
                } else {
                    kind
                };
                while kind == "const" || kind == "volatile" {
                    kind = self.next()?.to_string();
                }
                let pointer = self.peek() == Some("*");
                while self.peek() == Some("*") {
                    self.expect("*")?;
                }
                let flexible = self.tokens.get(self.at + 1).map(String::as_str) == Some("[")
                    && self.tokens.get(self.at + 2).map(String::as_str) == Some("]");
                let base = match scalar(&kind) {
                    _ if pointer => Layout {
                        size: 8,
                        align: 8,
                        fields: Vec::new(),
                    },
                    // A flexible array member takes no room; its type's
                    // alignment is taken as 1 if it is not known.
                    None if flexible && !self.known.contains_key(&kind) => Layout {
                        size: 0,
                        align: 1,
                        fields: Vec::new(),
                    },
                    Some(n) => Layout {
                        size: n,
                        align: n,
                        fields: Vec::new(),
                    },
                    None => self
                        .known
                        .get(&kind)
                        .cloned()
                        .ok_or(format!("unknown type {kind}"))?,
                };
                let name = self.next()?.to_string();
                let mut count = 1usize;
                while self.peek() == Some("[") {
                    self.expect("[")?;
                    if self.peek() == Some("]") {
                        self.expect("]")?;
                        count = 0;
                        continue;
                    }
                    let n = self.next()?.to_string();
                    let n = number(&n)
                        .or_else(|| self.defines.get(&n).copied())
                        .ok_or(format!("array length {n}"))?;
                    self.expect("]")?;
                    count *= n;
                }
                let mut align = base.align;
                if self.peek() == Some("__align__") {
                    self.expect("__align__")?;
                    let n = self.next()?.to_string();
                    align = align.max(number(&n).ok_or(format!("alignment {n}"))?);
                }
                let mut fields = vec![Field {
                    name: String::new(),
                    offset: 0,
                    size: base.size * count,
                }];
                fields.extend(base.fields.iter().cloned());
                (
                    Layout {
                        size: base.size * count,
                        align,
                        fields,
                    },
                    Some(name),
                )
            };
            self.expect(";")?;
            let offset = if union { 0 } else { round_up(size, member.align) };
            for field in &member.fields {
                let name = match (&prefix, field.name.is_empty()) {
                    (Some(p), true) => p.clone(),
                    (Some(p), false) => format!("{p}.{}", field.name),
                    (None, _) => field.name.clone(),
                };
                fields.push(Field {
                    name,
                    offset: offset + field.offset,
                    size: field.size,
                });
            }
            align = align.max(member.align);
            size = if union {
                size.max(member.size)
            } else {
                offset + member.size
            };
        }
        Ok(Layout {
            size: round_up(size, align),
            align,
            fields,
        })
    }
}

/// Every `typedef struct { ... } Name;` and `typedef union { ... } Name;`
/// in `text`, laid out, and `typedef Known Alias;`. One it cannot lay out
/// (a function pointer, say) is left out, not an error for the rest.
/// `NV_DECLARE_ALIGNED(type name, n)` is read as `type name` aligned to `n`.
pub fn typedefs(text: &str) -> Result<HashMap<String, Layout>, String> {
    typedefs_with(text, HashMap::new())
}

/// The same, knowing `known` (from another header) already.
pub fn typedefs_with(
    text: &str,
    mut known: HashMap<String, Layout>,
) -> Result<HashMap<String, Layout>, String> {
    let text = declare_aligned(text);
    let tokens = tokens(&text);
    let defines = defines(&text);
    let mut at = 0;
    while at + 2 < tokens.len() {
        if tokens[at] != "typedef" {
            at += 1;
            continue;
        }
        let kind = tokens[at + 1].as_str();
        if kind != "struct" && kind != "union" {
            // `typedef Known Alias;`
            if tokens.get(at + 3).map(String::as_str) == Some(";") {
                let alias = known.get(&tokens[at + 1]).cloned().or_else(|| {
                    scalar(&tokens[at + 1]).map(|n| Layout {
                        size: n,
                        align: n,
                        fields: Vec::new(),
                    })
                });
                if let Some(layout) = alias {
                    known.insert(tokens[at + 2].clone(), layout);
                }
            }
            at += 1;
            continue;
        }
        let open = if tokens[at + 2] == "{" {
            at + 3
        } else if tokens.get(at + 3).map(String::as_str) == Some("{") {
            at + 4
        } else {
            at += 1;
            continue;
        };
        let mut parser = Parser {
            tokens: &tokens,
            at: open,
            known: &known,
            defines: &defines,
        };
        let parsed = parser.aggregate(kind == "union").and_then(|layout| {
            parser.expect("}")?;
            Ok((layout, parser.next()?.to_string()))
        });
        match parsed {
            Ok((layout, name)) => {
                at = parser.at;
                known.insert(name, layout);
            }
            Err(_) => at += 1,
        }
    }
    Ok(known)
}

/// `NV_DECLARE_ALIGNED(rpc_message_header_v rpc, 8)` -> `rpc_message_header_v
/// rpc __align__ 8`, which the parser reads as an alignment for the member:
/// it is what puts `rpc` at offset 48 in `GSP_MSG_QUEUE_ELEMENT`.
fn declare_aligned(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("NV_DECLARE_ALIGNED(") {
        out.push_str(&rest[..start]);
        let inner = &rest[start + "NV_DECLARE_ALIGNED(".len()..];
        let Some(end) = inner.find(')') else {
            rest = inner;
            continue;
        };
        match inner[..end].rsplit_once(',') {
            Some((decl, align)) => {
                out.push_str(decl);
                out.push_str(" __align__ ");
                out.push_str(align.trim());
            }
            None => out.push_str(&inner[..end]),
        }
        rest = &inner[end + 1..];
    }
    out.push_str(rest);
    out
}

#[test]
fn a_struct_with_a_union_lays_out_as_c_does() {
    let header = "
        // a comment { with braces }
        #define X 1
        #define COUNT (0x2u)
        typedef struct { NvU8 a; NvU32 b; } Inner;   /* size 8 */
        typedef struct Tag
        {
            NvU16 first;
            union { NvU64 wide; struct { NvU8 lo; NvU8 hi[3]; } bytes; };
            Inner inner[COUNT];
            NvU8 last;
            NV_DECLARE_ALIGNED(NvU32 wide_aligned, 16);
        } Outer;
    ";
    let all = typedefs(header).unwrap();
    assert_eq!(all["Inner"].size, 8);
    let outer = &all["Outer"];
    assert_eq!(outer.offset("first"), Some(0));
    assert_eq!(outer.offset("wide"), Some(8));
    assert_eq!(outer.offset("bytes.hi"), Some(9));
    assert_eq!(outer.offset("inner"), Some(16));
    assert_eq!(outer.offset("inner.b"), Some(20));
    assert_eq!(outer.offset("last"), Some(32));
    assert_eq!(outer.offset("wide_aligned"), Some(48));
    assert_eq!((outer.size, outer.align), (64, 16));
}
