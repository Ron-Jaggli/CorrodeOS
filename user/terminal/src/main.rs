//! A terminal: a window of text you can type commands into.
//!
//! The first program that is an application rather than a driver or a
//! check. It holds what every desktop program is given -- an endpoint to
//! the window server, a pool of memory, the log -- and from those makes
//! itself a heap and a window, then waits for keys.
//!
//! Lines go to `corrode-shell`, which has the commands about text and files
//! and runs them in pipes and lists. The files are the ones packed from
//! `root/` at build time, handed over as a read-only blob; a terminal started
//! without them has an empty tree. What only a running program can answer --
//! the clock, its memory, the capabilities it holds -- is this terminal's,
//! and the shell runs those commands like its own.
//!
//! Where a Linux command means the same thing here it has the same name, so
//! fingers that know one know the other. The prompt is `corrode-line`: arrow
//! keys, history, Tab to complete a command, and the usual Ctrl chords.

#![no_std]
#![no_main]

extern crate alloc;

use core::sync::atomic::{AtomicU64, Ordering};

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use corrode_input::{modifier, Key};
use corrode_line::{Editor, Outcome};
use corrode_rt::abi::{app, grants, kind, rights, window};
use corrode_rt::println;
use corrode_shell::{About, Fs, Host, Output, Shell};
use corrode_ui::{line_height, width_of, Event, Rgb, Style, Window};

mod net;

corrode_rt::entry!(main);

const WIDTH: u32 = 600;
const HEIGHT: u32 = 340;
const MARGIN: i32 = 10;
const STYLE: Style = Style::px(16);
const PROMPT_TEXT: &str = "> ";
/// The cursor: a bar this wide, before the character it is on.
const CARET: u32 = 2;

const BACKGROUND: Rgb = 0x0015_1820;
const TEXT: Rgb = 0x00e8_e4dc;
const PROMPT: Rgb = 0x00e0_7a3c;
const QUIET: Rgb = 0x008a_909c;
const ERROR: Rgb = 0x00e8_6a5c;

/// Pages of heap to start with: a megabyte.
const HEAP_PAGES: usize = 256;
/// Lines kept for scrolling back. Older ones are dropped.
const KEEP: usize = 500;
/// The longest `sleep`, so a slip of the finger can't lose the terminal.
const SLEEP_MAX_NS: u64 = 3600 * 1_000_000_000;

/// Slots `caps` looks in. Every desktop program's are below this.
const SLOTS: usize = 17;

/// The terminal's own commands, how to call them, and what they do. The
/// shell lists them in `help` after its own.
const COMMANDS: [About; 23] = [
    ("clear", "", "start with an empty window (or Ctrl+L)"),
    ("history", "", "the lines typed so far"),
    ("uptime", "", "time since the machine started"),
    ("free", "", "this program's memory"),
    ("uname", "[-asrm]", "what system this is"),
    ("sleep", "SECONDS", "wait; Ctrl+C to stop early"),
    ("caps", "", "the capabilities this terminal holds"),
    ("notify", "TEXT", "show TEXT as a notification"),
    ("quit", "APP", "try to close APP's windows (the terminal may not)"),
    ("seal", "", "try to seal with the secure core (the terminal may not)"),
    ("win", "PATH [ARGS] | --why PATH | --list", "run a Windows program; it sees its own folder alone"),
    ("grant", "COMMAND", "ask for what COMMAND needs, then run it"),
    ("revoke", "[ps|kill|lspci|dmesg|net]", "give back what grant gave"),
    ("ifconfig", "", "this machine's network address (after grant net)"),
    ("ping", "HOST", "send four echo requests (after grant net)"),
    ("nslookup", "NAME", "the address of a name (after grant net)"),
    ("fetch", "[-i] URL", "print a web page, http only (after grant net)"),
    ("ps", "", "the running tasks (after grant ps)"),
    ("kill", "ID", "stop a task (after grant kill ID)"),
    ("lspci", "", "the PCI devices (after grant lspci)"),
    ("dmesg", "", "the kernel's log (after grant dmesg)"),
    ("about", "", "what this is"),
    ("exit", "", "close this terminal"),
];

struct Terminal {
    window: Window,
    /// Finished lines, already wrapped to the window, with their colour.
    lines: Vec<(String, Rgb)>,
    editor: Editor,
    focused: bool,
    line_height: u32,
    /// While a command is running, when it finishes. Lines entered meanwhile
    /// wait in `queued`, as a shell's typeahead does.
    busy_until: Option<u64>,
    queued: Vec<String>,
    shell: Shell,
    fs: Fs<'static>,
    /// How many lines back from the newest the view is scrolled: 0 follows
    /// the output.
    back: usize,
}

impl Terminal {
    fn width(&self) -> u32 {
        self.window.width - 2 * MARGIN as u32
    }

    /// Add a line of output, wrapped to the window.
    fn say(&mut self, text: &str, color: Rgb) {
        let width = self.width();
        let mut line = String::new();
        for c in text.chars() {
            line.push(c);
            if width_of(&line, STYLE) > width {
                line.pop();
                self.lines.push((core::mem::take(&mut line), color));
                line.push(c);
            }
        }
        self.lines.push((line, color));
        if self.lines.len() > KEEP {
            self.lines.drain(..self.lines.len() - KEEP);
        }
    }

    /// Rows of output above the prompt.
    fn shown(&self) -> usize {
        let rows = ((self.window.height as i32 - 2 * MARGIN) / self.line_height as i32).max(1);
        rows as usize - 1
    }

    /// Scroll back by `by` lines (forward for negative), within what is
    /// kept.
    fn scroll(&mut self, by: i64) {
        let most = self.lines.len().saturating_sub(self.shown());
        self.back = (self.back as i64 + by).clamp(0, most as i64) as usize;
        println!("{} lines back", self.back);
    }

    fn draw(&mut self) {
        let (width, height) = (self.window.width, self.window.height);
        self.window.fill(0, 0, width, height, BACKGROUND);

        // The prompt is the last row; the newest lines fill the rest, or
        // older ones when scrolled back.
        let shown = self.shown();
        self.back = self.back.min(self.lines.len().saturating_sub(shown));
        let last = self.lines.len() - self.back;
        let first = last.saturating_sub(shown);
        let mut y = MARGIN;
        for index in first..last {
            let (text, color) = &self.lines[index];
            self.window.text(MARGIN, y, text, STYLE, *color);
            y += self.line_height as i32;
        }
        // While scrolled back, a thin scroller says where, as macOS's
        // overlay one does.
        if self.back > 0 {
            let total = self.lines.len();
            let length = height as i32 - 2 * MARGIN;
            let thumb = (length as i64 * shown as i64 / total as i64).max(20) as i32;
            let at = MARGIN + ((length - thumb) as i64 * first as i64 / (total - shown) as i64) as i32;
            self.window.rounded(width as i32 - 7, at, 4, thumb as u32, 2, 0x8080_8088);
        }
        // A command is running: no prompt until it is done.
        if self.busy_until.is_some() {
            self.window.commit_all();
            return;
        }
        let x = MARGIN + self.window.text(MARGIN, y, PROMPT_TEXT, STYLE, PROMPT) as i32;

        // A line wider than the window scrolls sideways to keep the cursor
        // in view: drop characters from the front until it fits.
        let room = (self.width() - width_of(PROMPT_TEXT, STYLE)).saturating_sub(CARET);
        let (line, cursor) = (self.editor.line(), self.editor.cursor());
        let mut start = 0;
        while start < cursor && width_of(&line[start..cursor], STYLE) > room {
            start += 1;
        }
        let caret_x = x + width_of(&line[start..cursor], STYLE) as i32;
        let visible = String::from(&line[start..]);
        self.window.text(x, y, &visible, STYLE, TEXT);
        if self.focused {
            let bar = self.line_height.saturating_sub(4);
            self.window.fill(caret_x, y + 1, CARET, bar, PROMPT);
        }
        self.window.commit_all();
    }

    fn key(&mut self, key: Key, text: Option<char>, modifiers: u8) {
        // Shift+Page Up and Down page through what has scrolled away; any
        // other key brings the prompt back into view first.
        if modifiers & modifier::SHIFT != 0 && matches!(key, Key::PAGE_UP | Key::PAGE_DOWN) {
            let page = self.shown().saturating_sub(1).max(1) as i64;
            self.scroll(if key == Key::PAGE_UP { page } else { -page });
            return;
        }
        if !is_modifier(key) {
            self.back = 0;
        }
        match self.editor.key(key, text, modifiers) {
            Outcome::Submit(line) if self.busy_until.is_some() => self.queued.push(line),
            Outcome::Submit(line) => self.run(&line),
            Outcome::Cancel(line) => {
                if self.busy_until.take().is_some() {
                    self.queued.clear();
                }
                self.say(&format!("{PROMPT_TEXT}{line}^C"), QUIET);
            }
            Outcome::ClearScreen => self.lines.clear(),
            Outcome::Complete => {
                // A command's name first; anything after it, or anything
                // with a slash, is a path in this terminal's files.
                let (word, first) = self.editor.word();
                let choices = if first && !word.contains('/') {
                    let names = self.shell.names(&System::new(&[], "/"));
                    self.editor.complete(&names).into_iter().map(String::from).collect()
                } else {
                    let tmp = corrode_ui::tmp_load();
                    let candidates = match &tmp {
                        Some((_, bytes)) => self.shell.complete_path(word, &self.fs.with_tmp(bytes)),
                        None => self.shell.complete_path(word, &self.fs),
                    };
                    self.editor.complete_word(&candidates)
                };
                if !choices.is_empty() {
                    self.say(&choices.join("  "), QUIET);
                }
            }
            Outcome::Edited | Outcome::Ignored => {}
        }
    }

    /// The running command's time is up: carry on with what was typed
    /// meanwhile.
    fn finish(&mut self) {
        self.busy_until = None;
        while self.busy_until.is_none() && !self.queued.is_empty() {
            let line = self.queued.remove(0);
            self.run(&line);
        }
    }

    fn run(&mut self, line: &str) {
        println!("$ {}", line);
        self.say(&format!("{PROMPT_TEXT}{line}"), QUIET);
        let folder = String::from(self.shell.cwd());
        let mut system = System::new(self.editor.history(), &folder);
        let printed = self.shell.run(line, &self.fs, &mut system);
        if self.shell.cwd() != folder {
            corrode_ui::subtitle(self.shell.cwd());
        }
        let System {
            clear, sleep, exit, ..
        } = system;
        if exit {
            close();
        }
        if clear {
            self.lines.clear();
        }
        for line in printed {
            self.say(&line.text, if line.error { ERROR } else { TEXT });
        }
        // The shell has run the whole line by now, so a sleep holds the
        // prompt after it rather than between its commands.
        if let Some(ns) = sleep {
            self.busy_until = Some(corrode_rt::now_ns().saturating_add(ns));
        }
    }
}

/// The commands only a running terminal can answer, for the shell to run.
/// What they ask of the terminal itself -- an empty window, a wait -- is left
/// here for it to do once the line has run.
struct System<'a> {
    history: &'a [String],
    /// Where relative paths start, for `win`.
    cwd: &'a str,
    clear: bool,
    sleep: Option<u64>,
    exit: bool,
}

impl<'a> System<'a> {
    fn new(history: &'a [String], cwd: &'a str) -> Self {
        System {
            history,
            cwd,
            clear: false,
            sleep: None,
            exit: false,
        }
    }
}

impl Host for System<'_> {
    fn commands(&self) -> &[About] {
        &COMMANDS
    }

    // /tmp is the kernel's, shared with Files and every other terminal.
    fn tmp_load(&mut self) -> Option<(u32, Vec<u8>)> {
        corrode_ui::tmp_load()
    }

    fn tmp_store(&mut self, version: u32, bytes: &[u8]) -> Result<u32, bool> {
        corrode_ui::tmp_store(version, bytes)
    }

    fn run(&mut self, args: &[String], _input: &str, out: &mut Output) -> Option<i32> {
        let rest = &args[1..];
        Some(match args[0].as_str() {
            "clear" => {
                self.clear = true;
                0
            }
            "history" => {
                for (number, line) in self.history.iter().enumerate() {
                    out.line(&format!("{:>5}  {line}", number + 1));
                }
                0
            }
            "uptime" => {
                let seconds = corrode_rt::now_ns() / 1_000_000_000;
                out.line(&format!(
                    "up {}:{:02}:{:02}",
                    seconds / 3600,
                    seconds / 60 % 60,
                    seconds % 60
                ));
                0
            }
            "free" => {
                let (free, total) = corrode_rt::heap::stats();
                // The typeface is proportional, so no columns: a sentence.
                out.line(&format!(
                    "heap: {} KiB total, {} KiB used, {} KiB free",
                    total / 1024,
                    (total - free) / 1024,
                    free / 1024
                ));
                out.line("this program's own pool; there is no system-wide view yet");
                0
            }
            "uname" => match uname(rest.iter().map(String::as_str)) {
                Ok(text) => {
                    out.line(&text);
                    0
                }
                Err(flag) => {
                    out.error(&format!("uname: unknown option {flag}"));
                    1
                }
            },
            "sleep" => match rest.first().and_then(|text| seconds_to_ns(text)) {
                Some(ns) => {
                    self.sleep = Some(ns);
                    0
                }
                None => {
                    out.error("sleep: give a number of seconds, like 2 or 0.5");
                    1
                }
            },
            "exit" => {
                self.exit = true;
                0
            }
            "caps" => {
                caps(out);
                0
            }
            "notify" => {
                let text = args[1..].join(" ");
                if text.is_empty() {
                    out.error("notify: say what");
                    1
                } else if corrode_ui::notify(&text).is_err() {
                    out.error("notify: the desktop did not answer");
                    1
                } else {
                    0
                }
            }
            // The desktop's calls are not the terminal's to make: it holds
            // no shell endpoint, and the window server's own refuses them.
            // Both are tried, to show it.
            "quit" => {
                let Some(app_name) = args.get(1) else {
                    out.error("quit: which app");
                    return Some(1);
                };
                let mut word = [0u8; 8];
                for (slot, byte) in word.iter_mut().zip(app_name.bytes()) {
                    *slot = byte;
                }
                let message = corrode_rt::Message::new(window::QUIT, [u64::from_le_bytes(word), 0, 0, 0]);
                match corrode_rt::call(app::SHELL, message, None) {
                    Ok(_) => out.line("quit: the shell took it"),
                    Err(error) => out.error(&format!("quit: no shell capability ({error:?})")),
                }
                match corrode_rt::call(app::WINDOWS, message, None) {
                    Ok(answer) if answer.message.label == window::DENIED => {
                        out.error("quit: the window server refused it")
                    }
                    Ok(_) => out.line("quit: the window server took it"),
                    Err(error) => out.error(&format!("quit: {error:?}")),
                }
                1
            }
            // Sealing is Settings' and the lock screen's: the terminal holds
            // no sealer, and the kernel says so before it looks at anything
            // else.
            "seal" => {
                match corrode_rt::seal(app::SEAL, app::HEAP, 0) {
                    Ok(_) => out.line("seal: the secure core took it"),
                    Err(error) => {
                        println!("seal: refused ({error:?})");
                        out.error(&format!("seal: no sealer ({error:?})"));
                    }
                }
                1
            }
            "win" => match rest.first().map(String::as_str) {
                None => {
                    out.error("win: which program");
                    1
                }
                Some("--list") => win_list(out),
                Some("--why") => match rest.get(1) {
                    Some(path) => win_why(&corrode_shell::fs::resolve(self.cwd, path), out),
                    None => {
                        out.error("win: --why which program");
                        1
                    }
                },
                Some(path) => win(&corrode_shell::fs::resolve(self.cwd, path), &rest[1..], out),
            },
            "grant" => grant(rest, out),
            "revoke" => revoke(rest, out),
            "ifconfig" | "ping" | "nslookup" | "fetch" => return net::run(args[0].as_str(), rest, out),
            "ps" | "lspci" | "dmesg" | "kill" => {
                let which = args[0].as_str();
                match Needs::of(which, rest) {
                    Ok(needs) => needs.run(out),
                    Err(message) => {
                        out.error(&message);
                        1
                    }
                }
            }
            "about" => {
                out.line("CorrodeOS terminal: a ring 3 program holding a window,");
                out.line("a pool of memory, the log and the boot medium's files,");
                out.line("and nothing else. caps lists them.");
                0
            }
            _ => return None,
        })
    }
}

/// What a command that needs permission needs: which, and for `kill` the
/// task.
struct Needs {
    /// The command's name.
    command: &'static str,
    /// What to ask the grants service for, and for which task.
    what: u64,
    target: u64,
    /// Where the capability lands.
    slot: usize,
}

/// The task the held `kill` capability was asked for. The capability does
/// not say, and the terminal must not stop another task by mistake.
static KILL_TARGET: AtomicU64 = AtomicU64::new(0);

/// Every slot a grant can fill, with the name `revoke` knows it by.
const GRANTED: [(&str, usize); 5] = [
    ("ps", app::GRANTED_TASKS),
    ("lspci", app::GRANTED_PCI),
    ("dmesg", app::GRANTED_LOG),
    ("kill", app::GRANTED_STOP),
    ("net", app::GRANTED_NET),
];

fn held(slot: usize) -> bool {
    corrode_rt::identify(slot).is_ok()
}

impl Needs {
    /// What `command` with `args` needs, or the error to say if it is not
    /// used right.
    fn of(command: &str, args: &[String]) -> Result<Needs, String> {
        match command {
            "net" if args.is_empty() => Ok(Needs {
                command: "net",
                what: grants::NET,
                target: 0,
                slot: app::GRANTED_NET,
            }),
            "net" => Err(String::from("net: takes no arguments")),
            "ps" | "lspci" | "dmesg" if args.is_empty() => {
                let (name, what, slot) = match command {
                    "ps" => ("ps", grants::PS, app::GRANTED_TASKS),
                    "lspci" => ("lspci", grants::LSPCI, app::GRANTED_PCI),
                    _ => ("dmesg", grants::DMESG, app::GRANTED_LOG),
                };
                Ok(Needs { command: name, what, target: 0, slot })
            }
            "ps" | "lspci" | "dmesg" => Err(format!("{command}: takes no arguments")),
            "kill" => match args {
                [id] => id
                    .parse::<u64>()
                    .map(|target| Needs {
                        command: "kill",
                        what: grants::KILL,
                        target,
                        slot: app::GRANTED_STOP,
                    })
                    .map_err(|_| format!("kill: {id} is not a task number; ps lists them")),
                _ => Err(String::from("kill: give one task number; ps lists them")),
            },
            _ => Err(format!(
                "grant: {command} needs nothing to be granted; try it without grant"
            )),
        }
    }

    /// Whether this terminal already holds what it needs.
    fn held(&self) -> bool {
        held(self.slot) && (self.what != grants::KILL || KILL_TARGET.load(Ordering::Relaxed) == self.target)
    }

    /// Run it, if the capability is held; if not, say how to get it.
    fn run(&self, out: &mut Output) -> i32 {
        if !held(self.slot) {
            let ask = if self.what == grants::KILL {
                format!("grant kill {}", self.target)
            } else {
                format!("grant {}", self.command)
            };
            println!("{}: needs permission", self.command);
            out.error(&format!("{}: needs permission. Run: {ask}", self.command));
            return 1;
        }
        match self.what {
            grants::KILL => {
                if KILL_TARGET.load(Ordering::Relaxed) != self.target {
                    out.error(&format!(
                        "kill: this terminal may stop only task {}; revoke kill, then grant kill {}",
                        KILL_TARGET.load(Ordering::Relaxed),
                        self.target
                    ));
                    return 1;
                }
                let stopped = corrode_rt::stop(self.slot);
                // One door, once: stopping a task uses the grant up.
                let _ = corrode_rt::delete(self.slot);
                match stopped {
                    Ok(()) => {
                        println!("kill: task {} stopped", self.target);
                        out.line(&format!("kill: task {} is stopping", self.target));
                        0
                    }
                    Err(error) => {
                        out.error(&format!("kill: task {} could not be stopped ({error:?})", self.target));
                        1
                    }
                }
            }
            grants::NET => {
                out.line("net: allowed. ifconfig, ping, nslookup and fetch work until you revoke net");
                0
            }
            _ => report(self.command, self.slot, out),
        }
    }
}

/// Map the report in `slot` and print it a line at a time.
fn report(command: &str, slot: usize, out: &mut Output) -> i32 {
    let mapping = match corrode_rt::map(slot) {
        Ok(mapping) => mapping,
        Err(error) => {
            out.error(&format!("{command}: the kernel would not give its report ({error:?})"));
            return 1;
        }
    };
    // SAFETY: the kernel mapped `len` bytes here read-only for the life of
    // this task, and wrote them before it returned.
    let bytes = unsafe { core::slice::from_raw_parts(mapping.address, mapping.len) };
    let mut lines = 0;
    for line in String::from_utf8_lossy(bytes).lines() {
        let line: String = line.chars().filter(|c| !c.is_control() || *c == '\t').collect();
        out.line(&line);
        lines += 1;
    }
    println!("{command}: {lines} lines");
    0
}

/// `grant COMMAND`: ask the kernel for what COMMAND needs and, if the
/// person clicked Allow, run it. The kernel shows the prompt and nothing
/// here can answer it.
fn grant(args: &[String], out: &mut Output) -> i32 {
    let Some((command, rest)) = args.split_first() else {
        out.error("grant: which command? ps, kill ID, lspci, dmesg or net");
        return 1;
    };
    let needs = match Needs::of(command, rest) {
        Ok(needs) => needs,
        Err(message) => {
            out.error(&message);
            return 1;
        }
    };
    if needs.held() {
        return needs.run(out);
    }
    if held(needs.slot) {
        out.error(&format!(
            "grant: this terminal holds the grant for task {} already; revoke kill first",
            KILL_TARGET.load(Ordering::Relaxed)
        ));
        return 1;
    }
    let message = corrode_rt::Message::new(grants::ASK, [needs.what, needs.target, 0, 0]);
    println!("grant: asking for {}", needs.command);
    let status = match corrode_rt::call(app::GRANTS, message, None) {
        Ok(answer) => answer.message.words[0],
        Err(error) => {
            out.error(&format!("grant: no grants service ({error:?})"));
            return 1;
        }
    };
    if status != grants::GRANTED {
        let why = match status {
            grants::DENIED => "you said no",
            grants::TIMED_OUT => "nobody answered in time",
            grants::BUSY => "another question is on screen",
            grants::UNAVAILABLE => "no one could answer: the screen is locked, or there is no pointer",
            grants::NOT_ALLOWED => "that task cannot be stopped (or is not there)",
            grants::NO_NETWORK => "this machine has no network card (QEMU needs NET=1)",
            grants::HELD => "already held",
            _ => "the kernel did not understand",
        };
        println!("grant: {} refused: {why}", needs.command);
        out.error(&format!("grant: {}: {why}. Nothing was granted.", needs.command));
        return 1;
    }
    if needs.what == grants::KILL {
        KILL_TARGET.store(needs.target, Ordering::Relaxed);
    }
    println!("grant: {} allowed", needs.command);
    needs.run(out)
}

/// `revoke [WHAT]`: drop what grant gave -- one thing, or all -- so the
/// terminal is back to what it started with. The terminal drops its own
/// capability; the kernel does not take it back.
fn revoke(args: &[String], out: &mut Output) -> i32 {
    let mut dropped = Vec::new();
    for (name, slot) in GRANTED {
        let wanted = args.is_empty() || args.iter().any(|arg| arg == name);
        if wanted && held(slot) && corrode_rt::delete(slot).is_ok() {
            dropped.push(name);
        }
    }
    if let Some(unknown) = args.iter().find(|arg| !GRANTED.iter().any(|(name, _)| name == arg)) {
        out.error(&format!("revoke: {unknown} is not something grant gives: ps, kill, lspci, dmesg, net"));
        return 1;
    }
    println!("revoke: gave back {}", dropped.join(", "));
    if dropped.is_empty() {
        out.line("revoke: nothing was held");
    } else {
        out.line(&format!("revoke: gave back {}", dropped.join(", ")));
    }
    0
}

/// Go, and take the window with us: the window manager drops a window
/// whose program has finished.
fn is_modifier(key: Key) -> bool {
    matches!(
        key,
        Key::LEFT_SHIFT
            | Key::RIGHT_SHIFT
            | Key::LEFT_CTRL
            | Key::RIGHT_CTRL
            | Key::LEFT_ALT
            | Key::RIGHT_ALT
            | Key::CAPS_LOCK
    )
}

fn close() -> ! {
    println!("closed");
    corrode_rt::exit();
}

/// Every capability this terminal holds, a slot to a line.
fn caps(out: &mut Output) {
    for slot in 0..SLOTS {
        let Ok((what, held)) = corrode_rt::identify(slot) else {
            continue;
        };
        let name = match what {
            kind::CONSOLE => "console",
            kind::FRAME => "frame",
            kind::TASK => "task",
            kind::ENDPOINT => "endpoint",
            kind::REPLY => "reply",
            kind::SURFACE => "surface",
            kind::PCI_DEVICE => "pci device",
            kind::DEVICE_MEMORY => "device memory",
            kind::INTERRUPT => "interrupt",
            kind::MEMORY => "memory",
            kind::BLOB => "blob",
            kind::IO_PORTS => "i/o ports",
            kind::POOL => "pool",
            kind::WINDOW => "window",
            kind::SEALER => "sealer",
            kind::REPORT => "report",
            _ => "unknown",
        };
        let mut letters = String::new();
        for (bit, letter) in [
            (rights::READ, 'r'),
            (rights::WRITE, 'w'),
            (rights::GRANT, 'g'),
        ] {
            letters.push(if held & bit != 0 { letter } else { '-' });
        }
        let what = match slot {
            app::WINDOWS => "the window server",
            app::POOL => "memory to grow into",
            app::LOG => "the log",
            app::WINDOW => "this window",
            app::HEAP => "the heap",
            app::FILES => "the files",
            app::SHELL => "the desktop shell",
            app::SEAL => "sealing, by the secure core",
            app::GRANTS => "the right to ask for more",
            app::GRANTED_TASKS => "granted: the running tasks",
            app::GRANTED_PCI => "granted: the PCI devices",
            app::GRANTED_LOG => "granted: the kernel's log",
            app::GRANTED_STOP => "granted: stopping one task",
            app::GRANTED_NET => "granted: the network",
            _ => "",
        };
        out.line(format!("{slot:>3}  {letters}  {name}  {what}").trim_end());
    }
}

/// The files from the boot medium, if this terminal was given them.
fn files() -> Fs<'static> {
    if corrode_rt::identify(app::FILES).map(|(what, _)| what) != Ok(kind::BLOB) {
        println!("no files were given");
        return Fs::empty();
    }
    let Ok(mapping) = corrode_rt::map(app::FILES) else {
        println!("could not map the files");
        return Fs::empty();
    };
    // SAFETY: the kernel mapped `len` bytes here read-only for the life of
    // this task, and no holder of a blob can write it.
    let bytes = unsafe { core::slice::from_raw_parts(mapping.address, mapping.len) };
    match Fs::from_tar(bytes) {
        Ok(fs) => {
            println!("{} files and directories", fs.len());
            fs
        }
        Err(error) => {
            println!("the files are not a tar archive: {:?}", error);
            Fs::empty()
        }
    }
}

/// What `uname` prints for its arguments, or the first one it doesn't know.
fn uname<'a>(args: impl Iterator<Item = &'a str>) -> Result<String, &'a str> {
    let (mut name, mut release, mut machine) = (false, false, false);
    for arg in args {
        let flags = arg.strip_prefix('-').filter(|f| !f.is_empty()).ok_or(arg)?;
        for flag in flags.chars() {
            match flag {
                's' => name = true,
                'r' => release = true,
                'm' => machine = true,
                'a' => (name, release, machine) = (true, true, true),
                _ => return Err(arg),
            }
        }
    }
    if !(release || machine) {
        name = true;
    }
    let parts = [
        (name, "Corrode"),
        (release, env!("CARGO_PKG_VERSION")),
        (machine, "x86_64"),
    ];
    let shown: Vec<&str> = parts
        .iter()
        .filter(|(on, _)| *on)
        .map(|(_, s)| *s)
        .collect();
    Ok(shown.join(" "))
}

/// `2`, `0.5` or `1.25` seconds, in nanoseconds, up to `SLEEP_MAX_NS`.
fn seconds_to_ns(text: &str) -> Option<u64> {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    if whole.is_empty() && fraction.is_empty() || fraction.len() > 9 {
        return None;
    }
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if !digits(whole) || !digits(fraction) {
        return None;
    }
    let whole: u64 = if whole.is_empty() {
        0
    } else {
        whole.parse().ok()?
    };
    let mut nanos: u64 = if fraction.is_empty() {
        0
    } else {
        fraction.parse().ok()?
    };
    for _ in fraction.len()..9 {
        nanos *= 10;
    }
    let ns = whole.checked_mul(1_000_000_000)?.checked_add(nanos)?;
    (ns <= SLEEP_MAX_NS).then_some(ns)
}

fn main() {
    corrode_rt::log::set(app::LOG);
    if corrode_rt::heap::init(app::POOL, app::HEAP, HEAP_PAGES).is_err() {
        println!("no memory for a heap");
        corrode_rt::exit();
    }
    let window = match Window::open_titled(WIDTH, HEIGHT, window::RESIZABLE, "Terminal") {
        Ok(window) => window,
        Err(error) => {
            println!("no window: {:?}", error);
            corrode_rt::exit();
        }
    };
    let mut terminal = Terminal {
        window,
        lines: Vec::new(),
        editor: Editor::new(),
        focused: true,
        line_height: line_height(STYLE) + 2,
        busy_until: None,
        queued: Vec::new(),
        shell: Shell::new(),
        fs: files(),
        back: 0,
    };
    corrode_ui::subtitle(terminal.shell.cwd());
    terminal.say("CorrodeOS terminal", PROMPT);
    let motd = terminal.fs.get("/etc/motd").map(|motd| motd.data);
    match motd.map(String::from_utf8_lossy) {
        Some(text) => {
            for line in text.lines() {
                terminal.say(line, QUIET);
            }
        }
        None => terminal.say("type help and press Enter", QUIET),
    }
    terminal.draw();
    println!("open, {}x{}", terminal.window.width, terminal.window.height);

    loop {
        match terminal
            .window
            .wait(terminal.busy_until.unwrap_or(u64::MAX))
        {
            Event::Key {
                pressed: true,
                key,
                text,
                modifiers,
            } => terminal.key(Key(key), text, modifiers),
            Event::Focus(focused) => terminal.focused = focused,
            // Alt+C copies the line being typed; Alt+V types the clipboard
            // into it.
            Event::Copy => {
                let line = String::from(terminal.editor.line());
                let taken = corrode_ui::clipboard_put(&line);
                println!("copied {} bytes{}", line.len(), if taken { "" } else { " (not taken)" });
                continue;
            }
            Event::Paste => {
                let text = corrode_ui::clipboard_get();
                let count = terminal.editor.paste(&text);
                println!("pasted {count} characters");
            }
            // Toward the person scrolls down, toward the newest.
            Event::Scroll { notches, .. } => terminal.scroll(-notches as i64 * 3),
            Event::Close => close(),
            // Everything is laid out from the window's size each time.
            Event::Resize { width, height } => println!("resized to {}x{}", width, height),
            Event::Timeout => match terminal.busy_until {
                Some(until) if corrode_rt::now_ns() >= until => terminal.finish(),
                _ => continue,
            },
            _ => continue,
        }
        terminal.draw();
    }
}

/// `win PATH ARGS`: run the Windows program at `PATH` in the files, with
/// `ARGS` as its command line, and show what it writes, line by line,
/// until it ends. The desktop starts it (`window::RUN`) seeing its own
/// folder alone, and hands this terminal the endpoint its output goes to;
/// the kernel says when it has ended, however it ended. One still
/// running after ten seconds is stopped.
/// `win --list`: every function Verdigris offers, by DLL.
fn win_list(out: &mut Output) -> i32 {
    let mut exports = Vec::new();
    match corrode_rt::win::each_export(|dll, name| exports.push((String::from(dll), String::from(name)))) {
        Ok(()) => {
            println!("win --list: {} functions", exports.len());
            for line in corrode_shell::windows::exports_report(&exports) {
                out.line(&line);
            }
            0
        }
        Err(error) => {
            out.error(&format!("win --list: {}", error.why()));
            1
        }
    }
}

/// `win --why PATH`: every import of the program Verdigris does not have.
/// Nothing runs.
fn win_why(path: &str, out: &mut Output) -> i32 {
    let mut missing = Vec::new();
    let found = corrode_rt::win::each_missing(path, |dll, name| missing.push((String::from(dll), String::from(name))));
    if let Err(error) = found {
        out.error(&format!("win: {path}: {}", error.why()));
        return 1;
    }
    println!("win: {path}: {} imports Verdigris does not have", missing.len());
    for line in corrode_shell::windows::missing_report(path, &missing) {
        out.line(&line);
    }
    i32::from(!missing.is_empty())
}

fn win(path: &str, args: &[String], out: &mut Output) -> i32 {
    use corrode_rt::win::{self, Ended, NotStarted};

    // The path, a line feed, and the arguments quoted as Windows' rule
    // needs, so the program's C runtime splits them back exactly.
    let text = format!("{path}\n{}", corrode_shell::windows::joined(args));
    let name = corrode_shell::fs::name_of(path);
    let mut line = String::new();
    let mut lines = 0;
    let mut note = String::new();
    let mut notes: Vec<String> = Vec::new();
    let ended = win::run(&text, |piece, ends| {
        line.push_str(piece);
        if ends {
            println!("win: {name}: {line}");
            out.line(&line);
            line.clear();
            lines += 1;
        }
    }, |piece, ends| {
        // The kernel's notes come after the program's last line: kept, then
        // shown below it, and not counted among its lines.
        note.push_str(piece);
        if ends {
            println!("win: {name}: {note}");
            notes.push(core::mem::take(&mut note));
        }
    });
    for note in &notes {
        out.line(note);
    }
    let ended = match ended {
        Ok(ended) => ended,
        // Not a program Verdigris runs: say why, if it is its imports.
        Err(NotStarted::Refused(193)) => {
            println!("win: {path}: {}", NotStarted::Refused(193).why());
            let mut missing = Vec::new();
            let _ = win::each_missing(path, |dll, name| missing.push((String::from(dll), String::from(name))));
            if missing.is_empty() {
                out.error(&format!("win: {path}: {}", NotStarted::Refused(193).why()));
            } else {
                println!("win: {path}: {} imports Verdigris does not have", missing.len());
                for line in corrode_shell::windows::missing_report(path, &missing) {
                    out.error(&line);
                }
            }
            return 1;
        }
        Err(error @ NotStarted::Refused(_)) => {
            println!("win: {path}: {}", error.why());
            out.error(&format!("win: {path}: {}", error.why()));
            return 1;
        }
        Err(NotStarted::NoAnswer(error)) => {
            out.error(&format!("win: the desktop did not answer ({error:?})"));
            return 1;
        }
        Err(error) => {
            out.error(&format!("win: {}", error.why()));
            return 1;
        }
    };
    if !line.is_empty() {
        out.line(&line);
    }
    match ended {
        Ended::Exited(0) => {
            println!("win: {name} ended after {lines} lines");
            0
        }
        Ended::Exited(code) => {
            println!("win: {name} ended after {lines} lines, exit code {code}");
            out.error(&format!("win: {name} ended after {lines} lines, exit code {code}"));
            1
        }
        Ended::Faulted(vector) => {
            let (what, code) = win::exception(vector);
            println!("win: {name} faulted: {what} ({code:#x}), after {lines} lines");
            out.error(&format!("win: {name} faulted: {what} ({code:#x})"));
            1
        }
        Ended::StillRunning => {
            out.error(&format!("win: {name} is still running; no more of it is shown"));
            1
        }
        Ended::Windowed => {
            println!("win: {name} opened a window after {lines} lines");
            0
        }
        Ended::Stopped => {
            println!("win: {name} ran 10 seconds and was stopped");
            out.error(&format!("win: {name} ran 10 seconds and was stopped"));
            1
        }
        Ended::Lost => {
            out.error("win: its output was lost");
            1
        }
    }
}

