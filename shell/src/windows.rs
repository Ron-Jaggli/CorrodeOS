//! Arguments as a Windows command line carries them.
//!
//! A Windows program is given one string, not a list, and its C runtime
//! splits it again (`CommandLineToArgvW` and the Microsoft C runtime agree
//! on the rule). So the list must be joined in the form that splits back
//! into exactly the same arguments:
//!
//! - an argument with no space, tab, newline, vertical tab or quote, and
//!   not empty, goes as it is: backslashes are only special before a quote;
//! - any other goes in quotes, where `n` backslashes before a quote become
//!   `2n + 1` and the quote, `n` backslashes at the end become `2n` (the
//!   closing quote follows them), and any other backslashes stay as they
//!   are.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// One argument, quoted if it must be.
pub fn quoted(argument: &str) -> String {
    if !argument.is_empty() && !argument.contains([' ', '\t', '\n', '\x0b', '"']) {
        return String::from(argument);
    }
    let mut out = String::from("\"");
    let mut backslashes = 0;
    for character in argument.chars() {
        match character {
            '\\' => backslashes += 1,
            '"' => {
                // Each backslash before it doubled, and one more for it.
                out.extend(core::iter::repeat_n('\\', backslashes * 2 + 1));
                out.push('"');
                backslashes = 0;
            }
            _ => {
                out.extend(core::iter::repeat_n('\\', backslashes));
                out.push(character);
                backslashes = 0;
            }
        }
    }
    // Before the closing quote, doubled, so it stays a closing quote.
    out.extend(core::iter::repeat_n('\\', backslashes * 2));
    out.push('"');
    out
}

/// Arguments joined into a command line's tail, one space between each.
pub fn joined<S: AsRef<str>>(arguments: &[S]) -> String {
    let mut line = String::new();
    for (index, argument) in arguments.iter().enumerate() {
        if index > 0 {
            line.push(' ');
        }
        line.push_str(&quoted(argument.as_ref()));
    }
    line
}

/// `(dll, function)` pairs by DLL: lower-cased, as Windows matches DLL
/// names, the DLLs and each one's functions sorted, a repeat said once.
fn grouped(list: &[(String, String)]) -> Vec<(String, Vec<String>)> {
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    for (dll, name) in list {
        let dll = dll.to_ascii_lowercase();
        match groups.iter_mut().find(|(have, _)| *have == dll) {
            Some((_, names)) => names.push(name.clone()),
            None => groups.push((dll, alloc::vec![name.clone()])),
        }
    }
    groups.sort_by(|a, b| a.0.cmp(&b.0));
    for (_, names) in &mut groups {
        names.sort();
        names.dedup();
    }
    groups
}

/// The groups as lines: each DLL with its count, then `dll!name` for each.
fn listed(groups: &[(String, Vec<String>)], out: &mut Vec<String>) {
    for (dll, names) in groups {
        out.push(format!("  {dll} ({})", names.len()));
        for name in names {
            out.push(format!("    {dll}!{name}"));
        }
    }
}

/// What `win` says of a program Verdigris refuses for its imports, or
/// would (`win --why`): every import it does not have, as `dll!name`,
/// grouped by DLL and sorted, with counts. Verdigris has no stubs, so every
/// one of them blocks the program on its own.
pub fn missing_report(path: &str, missing: &[(String, String)]) -> Vec<String> {
    let groups = grouped(missing);
    let count: usize = groups.iter().map(|(_, names)| names.len()).sum();
    if count == 0 {
        return alloc::vec![format!("win: {path}: Verdigris has every function it imports")];
    }
    let functions = if count == 1 { "function" } else { "functions" };
    let mut out = alloc::vec![
        format!("win: {path} imports {count} {functions} Verdigris does not have."),
        String::from("Each one alone refuses it (Verdigris has no stubs):"),
    ];
    listed(&groups, &mut out);
    out
}

/// What `win --list` says: every function Verdigris offers, by DLL.
pub fn exports_report(exports: &[(String, String)]) -> Vec<String> {
    let groups = grouped(exports);
    let count: usize = groups.iter().map(|(_, names)| names.len()).sum();
    let dlls = if groups.len() == 1 { "DLL" } else { "DLLs" };
    let mut out = alloc::vec![format!("Verdigris offers {count} functions in {} {dlls}:", groups.len())];
    listed(&groups, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    /// The Microsoft C runtime's split of everything after the program's
    /// name, written here from its documented rules, apart from
    /// Verdigris's msvcrt so each checks the other.
    fn split(line: &str) -> Vec<String> {
        let chars: Vec<char> = line.chars().collect();
        let mut arguments = Vec::new();
        let mut at = 0;
        loop {
            while at < chars.len() && (chars[at] == ' ' || chars[at] == '\t') {
                at += 1;
            }
            if at == chars.len() {
                return arguments;
            }
            let mut argument = String::new();
            let mut quoted = false;
            while at < chars.len() {
                let c = chars[at];
                if !quoted && (c == ' ' || c == '\t') {
                    break;
                }
                if c == '\\' {
                    let run = chars[at..].iter().take_while(|c| **c == '\\').count();
                    at += run;
                    if chars.get(at) == Some(&'"') {
                        argument.extend(core::iter::repeat_n('\\', run / 2));
                        if run % 2 == 1 {
                            argument.push('"');
                            at += 1;
                        }
                    } else {
                        argument.extend(core::iter::repeat_n('\\', run));
                    }
                    continue;
                }
                if c == '"' {
                    if quoted && chars.get(at + 1) == Some(&'"') {
                        argument.push('"');
                        at += 2;
                        continue;
                    }
                    quoted = !quoted;
                    at += 1;
                    continue;
                }
                argument.push(c);
                at += 1;
            }
            arguments.push(argument);
        }
    }

    #[test]
    fn plain_arguments_go_as_they_are() {
        assert_eq!(quoted("one"), "one");
        assert_eq!(quoted(r"C:\dir\file"), r"C:\dir\file");
        assert_eq!(quoted(r"trailing\"), r"trailing\");
        assert_eq!(joined(&["one", "two"]), "one two");
    }

    #[test]
    fn the_rest_is_quoted_by_windows_rule() {
        assert_eq!(quoted(""), r#""""#);
        assert_eq!(quoted("two three"), r#""two three""#);
        assert_eq!(quoted(r#"say "hi""#), r#""say \"hi\"""#);
        // A backslash before a quote is doubled, then the quote escaped.
        assert_eq!(quoted(r#"a\"b"#), r#""a\\\"b""#);
        // Backslashes before the closing quote are doubled.
        assert_eq!(quoted(r"C:\a b\"), r#""C:\a b\\""#);
        // Elsewhere they stay single.
        assert_eq!(quoted(r"a\b c"), r#""a\b c""#);
        assert_eq!(quoted("tab\there"), "\"tab\there\"");
        assert_eq!(quoted("line\nfeed"), "\"line\nfeed\"");
    }

    /// What the terminal did before (section 88): a backslash before a
    /// quote, or ending a quoted argument, came back different.
    #[test]
    fn the_old_form_lost_backslashes() {
        let old = |argument: &str| {
            let mut out = String::from("\"");
            for c in argument.chars() {
                if c == '"' {
                    out.push('\\');
                }
                out.push(c);
            }
            out.push('"');
            out
        };
        assert_ne!(split(&old(r"C:\a b\")), [r"C:\a b\"]);
        assert_ne!(split(&old(r#"a\"b"#)), [r#"a\"b"#]);
    }

    #[test]
    fn every_list_splits_back_to_itself() {
        let pieces = ["", " ", "\t", "\"", "\\", "\\\\", "a", "b c", "\\\"", "\"\"", "é", "x\\", "\\ "];
        // Every list of up to three arguments, each up to three pieces.
        let mut words: Vec<String> = Vec::new();
        for a in pieces {
            words.push(String::from(a));
            for b in pieces {
                words.push(String::from(a) + b);
                for c in pieces {
                    words.push(String::from(a) + b + c);
                }
            }
        }
        let mut checked = 0;
        for (i, first) in words.iter().enumerate() {
            let one = [first.as_str()];
            assert_eq!(split(&joined(&one)), one, "{first:?}");
            let second = &words[(i * 7 + 3) % words.len()];
            let third = &words[(i * 13 + 5) % words.len()];
            let three = [first.as_str(), second.as_str(), third.as_str()];
            assert_eq!(split(&joined(&three)), three, "{three:?}");
            checked += 1;
        }
        assert!(checked > 2000);
    }

    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(dll, name)| (String::from(*dll), String::from(*name))).collect()
    }

    #[test]
    fn a_refusal_lists_every_missing_import_by_dll_sorted_and_counted() {
        let missing = pairs(&[
            ("USER32.dll", "MessageBoxA"),
            ("KERNEL32.dll", "Sleep"),
            ("KERNEL32.dll", "CreateThread"),
            ("kernel32.DLL", "Sleep"),
        ]);
        assert_eq!(
            missing_report("/programs/x.exe", &missing),
            [
                "win: /programs/x.exe imports 3 functions Verdigris does not have.",
                "Each one alone refuses it (Verdigris has no stubs):",
                "  kernel32.dll (2)",
                "    kernel32.dll!CreateThread",
                "    kernel32.dll!Sleep",
                "  user32.dll (1)",
                "    user32.dll!MessageBoxA",
            ]
        );
    }

    #[test]
    fn one_missing_import_and_none() {
        assert_eq!(
            missing_report("/a.exe", &pairs(&[("GDI32.dll", "TextOutA")]))[..2],
            ["win: /a.exe imports 1 function Verdigris does not have.", "Each one alone refuses it (Verdigris has no stubs):"]
        );
        assert_eq!(missing_report("/a.exe", &[]), ["win: /a.exe: Verdigris has every function it imports"]);
    }

    #[test]
    fn the_list_of_what_there_is() {
        let exports = pairs(&[("kernel32.dll", "WriteFile"), ("msvcrt.dll", "printf"), ("kernel32.dll", "ExitProcess")]);
        assert_eq!(
            exports_report(&exports),
            [
                "Verdigris offers 3 functions in 2 DLLs:",
                "  kernel32.dll (2)",
                "    kernel32.dll!ExitProcess",
                "    kernel32.dll!WriteFile",
                "  msvcrt.dll (1)",
                "    msvcrt.dll!printf",
            ]
        );
    }
}
