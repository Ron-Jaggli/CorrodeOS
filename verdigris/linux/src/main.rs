//! Verdigris for Linux: run Windows x86-64 programs natively in pure Rust.
//!
//! Not Wine. Verdigris began as the Windows compatibility layer for CorrodeOS
//! (`verdigris/README.md`), and this standalone Linux edition loads PE32+ EXEs
//! and DLLs directly into memory with modular pure-Rust translations for Win32
//! (`kernel32`), CRT (`msvcrt`/`ucrtbase`), GUI (`user32`/`gdi32`/`msimg32`),
//! Direct3D (`d3d11`/`dxgi`/`d3dcompiler_47`/`d3d9`), OpenGL (`opengl32`),
//! Vulkan (`vulkan-1`), Registry (`advapi32`/`bcrypt`), WinSock2 (`ws2_32`),
//! audio (`winmm`), XInput (`xinput1_4`), and shell/OLE/NTDLL/DWM, plus native
//! `.so` Rust plugins.

#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
compile_error!("Verdigris runs 64-bit Windows programs natively: it needs x86-64 Linux");

extern crate alloc;

#[path = "../../kernel32/src/format.rs"]
mod format;
#[path = "../../kernel32/src/text.rs"]
mod text;

mod audio;
mod console;
mod cxxrt;
mod display;
mod exports;
mod gdi;
mod gfx;
mod hostfs;
mod input;
mod k32;
mod libc;
mod loader;
mod modules;
mod msvcrt;
mod net;
mod pe_image;
mod plugin;
mod process;
mod registry;
mod shell;
mod stdio;
mod sys;
mod translate;
mod user;
mod winextra;
mod winhttp;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
Usage: verdigris [OPTIONS] PROGRAM.exe [ARGUMENTS...]

Run a Windows x86-64 program natively on Linux.

Options:
  -w, --allow-write PATH  let the program see and change PATH (repeatable)
  -a, --allow PATH        let the program see PATH, read-only (repeatable)
  -r, --read-only         nothing the program sees (files or registry) can change
      --check             say whether PROGRAM would run, and run nothing
      --translations      list all built-in and plugin translation modules
      --functions         list all Windows functions Verdigris provides
      --functions-for DLL list provided Windows functions for DLL or translation ID
      --disable ID        disable a translation module by ID (repeatable)
      --plugin PATH       load a native Rust .so translation plugin (repeatable)
      --dll-dir DIR       add directory to PE DLL search order (repeatable)
      --headless          run GUI/3D offscreen without opening X11 windows
      --software          force CPU software rasterization for Direct3D
      --screenshot PATH   write the last presented framebuffer to PATH (.png/.ppm)
      --frame-limit N     stop cleanly after N presented frames
      --metrics           print startup/FPS timing summary to stderr
      --allow-jit         allow RWX VirtualAlloc/PE sections for JIT engines
      --trace             log PE loading and import resolution traces to stderr
  -h, --help              this text
  -V, --version           the version

The program sees the directory you run it from (read-write) and the one its
.exe is in (read-only), as C:\\. Add more with --allow and --allow-write.
Additional plugins may also be set via VERDIGRIS_PLUGINS=a.so:b.so.
";

struct Options {
    program: Option<PathBuf>,
    args: Vec<String>,
    allow: Vec<(PathBuf, bool)>,
    read_only: bool,
    check: bool,
    list_translations: bool,
    list_functions: bool,
    functions_for: Option<String>,
    disable: Vec<String>,
    plugins: Vec<PathBuf>,
    dll_dirs: Vec<PathBuf>,
    headless: bool,
    software: bool,
    screenshot: Option<PathBuf>,
    frame_limit: Option<u64>,
    metrics: bool,
    allow_jit: bool,
    trace: bool,
}

enum Parsed {
    Run(Box<Options>),
    Done(ExitCode),
}

fn parse(mut args: impl Iterator<Item = String>) -> Parsed {
    let mut allow = Vec::new();
    let mut read_only = false;
    let mut check = false;
    let mut list_translations = false;
    let mut list_functions = false;
    let mut functions_for = None;
    let mut disable = Vec::new();
    let mut plugins = Vec::new();
    let mut dll_dirs = Vec::new();
    let mut headless = false;
    let mut software = false;
    let mut screenshot = None;
    let mut frame_limit = None;
    let mut metrics = false;
    let mut allow_jit = false;
    let mut trace = false;
    let mut program = None;

    let usage = |message: String| {
        eprintln!("verdigris: {message}\nTry 'verdigris --help'.");
        Parsed::Done(ExitCode::from(2))
    };

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{USAGE}");
                return Parsed::Done(ExitCode::SUCCESS);
            }
            "-V" | "--version" => {
                println!("verdigris {}", env!("CARGO_PKG_VERSION"));
                return Parsed::Done(ExitCode::SUCCESS);
            }
            "--translations" => list_translations = true,
            "--functions" => list_functions = true,
            "--functions-for" => match args.next() {
                Some(dll) => functions_for = Some(dll),
                None => return usage("--functions-for needs a DLL or translation ID".into()),
            },
            "--disable" => match args.next() {
                Some(id) => disable.push(id),
                None => return usage("--disable needs a translation ID".into()),
            },
            "--plugin" => match args.next() {
                Some(path) => plugins.push(PathBuf::from(path)),
                None => return usage("--plugin needs a shared library path".into()),
            },
            "--dll-dir" => match args.next() {
                Some(dir) => dll_dirs.push(PathBuf::from(dir)),
                None => return usage("--dll-dir needs a directory path".into()),
            },
            "--headless" => headless = true,
            "--software" => software = true,
            "--screenshot" => match args.next() {
                Some(path) => screenshot = Some(PathBuf::from(path)),
                None => return usage("--screenshot needs an output file path".into()),
            },
            "--frame-limit" => match args.next() {
                Some(n) => match n.parse::<u64>() {
                    Ok(v) if v > 0 => frame_limit = Some(v),
                    _ => return usage("--frame-limit needs a positive integer".into()),
                },
                None => return usage("--frame-limit needs a frame count".into()),
            },
            "--metrics" => metrics = true,
            "--allow-jit" => allow_jit = true,
            "--trace" => trace = true,
            "-r" | "--read-only" => read_only = true,
            "--check" => check = true,
            "-a" | "--allow" | "-w" | "--allow-write" => {
                let write = arg == "-w" || arg == "--allow-write";
                match args.next() {
                    Some(path) => allow.push((PathBuf::from(path), write)),
                    None => return usage(format!("{arg} needs a path")),
                }
            }
            "--" => {
                program = args.next().map(PathBuf::from);
                break;
            }
            option if option.starts_with('-') && option.len() > 1 => {
                return usage(format!("unknown option {option}"));
            }
            _ => {
                program = Some(PathBuf::from(arg));
                break;
            }
        }
    }

    Parsed::Run(Box::new(Options {
        program,
        args: args.collect(),
        allow,
        read_only,
        check,
        list_translations,
        list_functions,
        functions_for,
        disable,
        plugins,
        dll_dirs,
        headless,
        software,
        screenshot,
        frame_limit,
        metrics,
        allow_jit,
        trace,
    }))
}

/// One argument as the Microsoft C runtime will split it back out.
fn quote(argument: &str) -> String {
    if !argument.is_empty() && !argument.contains([' ', '\t', '"', '\n']) {
        return argument.to_string();
    }
    let mut out = String::from("\"");
    let mut backslashes = 0;
    for character in argument.chars() {
        match character {
            '\\' => backslashes += 1,
            '"' => {
                out.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
                out.push('"');
                backslashes = 0;
            }
            other => {
                out.extend(std::iter::repeat_n('\\', backslashes));
                out.push(other);
                backslashes = 0;
            }
        }
    }
    out.extend(std::iter::repeat_n('\\', backslashes * 2));
    out.push('"');
    out
}

fn fail(program: &Path, message: &str) -> ExitCode {
    eprintln!("verdigris: {}: {message}", program.display());
    ExitCode::from(1)
}

fn main() -> ExitCode {
    display::init_clock();
    let options = match parse(std::env::args().skip(1)) {
        Parsed::Run(options) => options,
        Parsed::Done(code) => return code,
    };

    let mut plugin_paths = Vec::new();
    if let Ok(env_plugins) = std::env::var("VERDIGRIS_PLUGINS") {
        for entry in std::env::split_paths(&env_plugins) {
            if !entry.as_os_str().is_empty() {
                plugin_paths.push(entry);
            }
        }
    }
    plugin_paths.extend(options.plugins.iter().cloned());

    if !plugin_paths.is_empty() || !options.disable.is_empty() {
        let mut reg = translate::registry().write().unwrap();
        for p in &plugin_paths {
            match plugin::load_plugin(p) {
                Ok(t) => reg.register_plugin(t),
                Err(err) => {
                    eprintln!("verdigris: {err}");
                    return ExitCode::from(1);
                }
            }
        }
        for id in &options.disable {
            reg.disable(id);
        }
    }

    if options.list_translations {
        let reg = translate::registry().read().unwrap();
        for s in reg.summaries() {
            let status = if s.enabled { "enabled" } else { "disabled" };
            let dlls = s.dlls.join(",");
            println!(
                "{}\t{}\t{}\t{}\t{} exports\t{}\t{}",
                s.id,
                s.category.as_str(),
                s.source,
                status,
                s.export_count,
                dlls,
                s.description
            );
        }
        return ExitCode::SUCCESS;
    }

    if options.list_functions {
        let mut all = exports::all();
        all.sort();
        for (dll, name, _) in all {
            println!("{dll}\t{name}");
        }
        return ExitCode::SUCCESS;
    }

    if let Some(ref filter) = options.functions_for {
        let mut filtered = translate::registry().read().unwrap().exports_for(filter);
        filtered.sort();
        for (dll, name, _) in filtered {
            println!("{dll}\t{name}");
        }
        return ExitCode::SUCCESS;
    }

    let Some(program) = options.program else {
        eprint!("{USAGE}");
        return ExitCode::from(2);
    };

    let bytes = match std::fs::read(&program) {
        Ok(bytes) => bytes,
        Err(error) => return fail(&program, &error.to_string()),
    };
    let program_real = match std::fs::canonicalize(&program) {
        Ok(path) => path,
        Err(error) => return fail(&program, &error.to_string()),
    };
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
    let folder = program_real.parent().map_or_else(|| PathBuf::from("/"), Path::to_path_buf);

    display::configure(options.headless, options.screenshot.clone());
    display::configure_metrics(options.metrics, options.frame_limit);
    if options.software {
        gfx::vk_backend::set_force_software(true);
    }
    registry::set_read_only(options.read_only);
    let mut search_dirs = vec![folder.clone(), cwd.clone()];
    search_dirs.extend(options.dll_dirs.iter().cloned());
    modules::configure(search_dirs, options.allow_jit, options.trace);

    if options.check {
        return match loader::check_only(&bytes) {
            Ok(()) => {
                println!("{}: runs under Verdigris", program.display());
                ExitCode::SUCCESS
            }
            Err(loader::Refusal(why)) => fail(&program, &why),
        };
    }

    let loaded = match loader::load(&bytes, &program_real) {
        Ok(loaded) => loaded,
        Err(loader::Refusal(why)) => return fail(&program, &why),
    };
    drop(bytes);

    // What the program may see: where it is run from, and where it lives.
    let mut allowed = vec![(folder, false)];
    allowed.extend(options.allow.iter().cloned());
    if options.read_only {
        allowed.iter_mut().for_each(|(_, write)| *write = false);
    }
    let view = hostfs::HostView::new(&cwd, !options.read_only, &allowed);
    let start = view.home().to_string();

    let program_windows = program_real
        .to_str()
        .map_or_else(|| String::from("C:\\program.exe"), |real| view.windows_path(real));
    // The program's own folder is in the view by construction, so its own path is too.
    let mut line = quote(&program_windows);
    for argument in &options.args {
        line.push(' ');
        line.push_str(&quote(argument));
    }
    let mut command_line: Vec<u16> = line.encode_utf16().collect();
    command_line.push(0);
    let mut command_line_utf8 = line.into_bytes();
    command_line_utf8.push(0);
    let mut env: Vec<(String, String)> = std::env::vars_os()
        .filter_map(|(name, value)| Some((name.into_string().ok()?, value.into_string().ok()?)))
        .collect();
    let has_env = |list: &[(String, String)], key: &str| {
        list.iter().any(|(k, _)| k.eq_ignore_ascii_case(key))
    };
    let profile_host = std::env::var("VERDIGRIS_APPDATA")
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| {
            options
                .allow
                .iter()
                .find(|(_, w)| *w)
                .map(|(p, _)| p.to_string_lossy().into_owned())
        })
        .or_else(|| std::env::var("HOME").ok().filter(|s| !s.is_empty()))
        .unwrap_or_else(|| cwd.to_string_lossy().into_owned());
    let profile_real = std::fs::canonicalize(&profile_host)
        .unwrap_or_else(|_| PathBuf::from(&profile_host));
    let win_profile = profile_real
        .to_str()
        .map_or_else(|| String::from("C:\\"), |real| view.windows_path(real));
    let win_profile_trim = win_profile.trim_end_matches('\\');
    if !has_env(&env, "USERPROFILE") {
        env.push(("USERPROFILE".into(), win_profile.clone()));
    }
    if !has_env(&env, "APPDATA") {
        env.push(("APPDATA".into(), format!("{win_profile_trim}\\AppData\\Roaming")));
    }
    if !has_env(&env, "LOCALAPPDATA") {
        env.push(("LOCALAPPDATA".into(), format!("{win_profile_trim}\\AppData\\Local")));
    }
    let win_temp = format!("{win_profile_trim}\\AppData\\Local\\Temp");
    if !has_env(&env, "TEMP") {
        env.push(("TEMP".into(), win_temp.clone()));
    }
    if !has_env(&env, "TMP") {
        env.push(("TMP".into(), win_temp));
    }
    if !has_env(&env, "HOMEDRIVE") {
        env.push(("HOMEDRIVE".into(), "C:".into()));
    }
    if !has_env(&env, "HOMEPATH") {
        let hp = win_profile_trim.strip_prefix("C:").unwrap_or("\\");
        env.push(("HOMEPATH".into(), if hp.is_empty() { "\\".into() } else { hp.into() }));
    }
    if !has_env(&env, "OS") {
        env.push(("OS".into(), "Windows_NT".into()));
    }

    k32::install(k32::WorldInit {
        view,
        cwd: start,
        command_line,
        command_line_utf8,
        program: program_real,
        env,
        image_base: loaded.base,
    });
    loader::run(loaded)
}
