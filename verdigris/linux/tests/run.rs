//! Verdigris for Linux, run as a person runs it: Windows programs through the
//! built `verdigris`, their output and exit codes checked.
//!
//! `tool.exe` is a Windows program built by rustc from testdata/tool (it needs
//! `rustup component add rust-src`; without it these tests say so and are skipped).
//! The C corpus is CorrodeOS's own (verdigris/c), built by the CorrodeOS
//! container into build/c; where it is absent its tests are skipped.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::OnceLock;

fn verdigris() -> Command {
    Command::new(env!("CARGO_BIN_EXE_verdigris"))
}

fn manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// tool.exe, built once, or None (with a note) if it cannot be.
fn tool() -> Option<&'static Path> {
    static TOOL: OnceLock<Option<PathBuf>> = OnceLock::new();
    TOOL.get_or_init(|| {
        let out = manifest().join("target/tests/tool.exe");
        std::fs::create_dir_all(out.parent().unwrap()).ok()?;
        let built = Command::new(manifest().join("testdata/build-tool.sh"))
            .arg(&out)
            .stderr(Stdio::piped())
            .output()
            .ok()?;
        if built.status.code() == Some(77) {
            let why = String::from_utf8_lossy(&built.stderr);
            // A skipped test passes, which hides that it did not run: say so
            // loudly, and let CI refuse it.
            assert!(std::env::var_os("VERDIGRIS_REQUIRE_TOOL").is_none(), "tool.exe cannot be built: {why}");
            eprintln!("SKIPPING the tests that need tool.exe: {}", why.trim());
            return None;
        }
        assert!(built.status.success(), "tool.exe did not build: {}", String::from_utf8_lossy(&built.stderr));
        Some(out)
    })
    .as_deref()
}

/// A fresh empty directory.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("verdigris-it-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(dir: &Path, args: &[&str], stdin: &[u8]) -> Output {
    use std::io::Write;
    let mut child = verdigris()
        .current_dir(dir)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(stdin).unwrap();
    child.wait_with_output().unwrap()
}

fn text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn standard_input_reaches_the_program_and_its_output_comes_back_byte_for_byte() {
    let Some(tool) = tool() else { return };
    let dir = scratch("cat");
    let data: Vec<u8> = (0..100_000u32).map(|n| (n * 7 % 251) as u8).collect();
    let out = run(&dir, &[tool.to_str().unwrap(), "cat"], &data);
    assert!(out.status.success());
    assert_eq!(out.stdout, data, "binary data through a pipe, both ways, is unchanged");
}

#[test]
fn the_environment_is_linuxs_and_names_ignore_case() {
    let Some(tool) = tool() else { return };
    let dir = scratch("env");
    let out = verdigris()
        .current_dir(&dir)
        .args([tool.to_str().unwrap(), "env", "my_var"])
        .env("MY_VAR", "from linux")
        .output()
        .unwrap();
    assert_eq!(text(&out), "from linux\n");
    let out = run(&dir, &[tool.to_str().unwrap(), "env", "never_set_anywhere"], b"");
    assert_eq!(text(&out), "(unset)\n");
}

#[test]
fn the_program_sees_where_it_was_run_as_c_drive_and_never_the_real_path() {
    let Some(tool) = tool() else { return };
    let dir = scratch("cwd");
    // Run from `dir`, with the exe in target/tests: both are in the view, so
    // C:\ is the deepest folder holding both.
    let out = run(&dir, &[tool.to_str().unwrap(), "cwd"], b"");
    let shown = text(&out);
    assert!(shown.starts_with("C:\\"), "{shown}");
    assert!(!shown.contains('/'), "{shown}");
    assert!(shown.trim_end().ends_with(dir.file_name().unwrap().to_str().unwrap()), "{shown}");
}

#[test]
fn a_program_writes_where_it_was_run_and_reads_back_what_it_wrote() {
    let Some(tool) = tool() else { return };
    let dir = scratch("write");
    let out = run(&dir, &[tool.to_str().unwrap(), "write", "out.txt", "hello", "from", "windows"], b"");
    assert_eq!(text(&out), "hello from windows\n");
    assert_eq!(std::fs::read_to_string(dir.join("out.txt")).unwrap(), "hello from windows");
    let out = run(&dir, &[tool.to_str().unwrap(), "mkdir", "sub"], b"");
    assert_eq!(text(&out), "made\n");
    assert!(dir.join("sub").is_dir());
    let out = run(&dir, &[tool.to_str().unwrap(), "delete", "OUT.TXT"], b"");
    assert_eq!(text(&out), "deleted\n", "names ignore case");
    assert!(!dir.join("out.txt").exists());
}

#[test]
fn nothing_can_be_changed_with_read_only_and_the_program_is_told_write_protect() {
    let Some(tool) = tool() else { return };
    let dir = scratch("ro");
    let out = run(&dir, &["--read-only", tool.to_str().unwrap(), "write", "x.txt", "no"], b"");
    assert_eq!(text(&out), "err 19\n");
    assert!(!dir.join("x.txt").exists());
}

#[test]
fn a_path_outside_what_was_allowed_does_not_exist_to_the_program() {
    let Some(tool) = tool() else { return };
    let dir = scratch("hidden");
    let other = scratch("hidden-other");
    std::fs::write(other.join("secret.txt"), "s").unwrap();
    // The program lives in the folder it runs from, so `C:\` is that folder
    // unless something else is allowed.
    let exe = dir.join("tool.exe");
    std::fs::copy(tool, &exe).unwrap();
    let there = format!("..\\{}\\secret.txt", other.file_name().unwrap().to_str().unwrap());
    let out = run(&dir, &[exe.to_str().unwrap(), "delete", &there], b"");
    assert_eq!(text(&out), "err 3\n", "a folder outside the view is a path that is not there");
    assert!(other.join("secret.txt").exists());
    // Allowed read-only, it is there but cannot be changed.
    let out = run(&dir, &["--allow", other.to_str().unwrap(), exe.to_str().unwrap(), "delete", &there], b"");
    assert_eq!(text(&out), "err 19\n");
    assert!(other.join("secret.txt").exists());
    // Allowed to write, it goes.
    let out = run(&dir, &["--allow-write", other.to_str().unwrap(), exe.to_str().unwrap(), "delete", &there], b"");
    assert_eq!(text(&out), "deleted\n");
    assert!(!other.join("secret.txt").exists());
}

#[test]
fn the_exit_code_is_the_programs() {
    let Some(tool) = tool() else { return };
    let dir = scratch("exit");
    let out = run(&dir, &[tool.to_str().unwrap(), "exit", "42"], b"");
    assert_eq!(out.status.code(), Some(42));
}

#[test]
fn a_program_that_cannot_run_is_refused_with_why() {
    let dir = scratch("refuse");
    let out = run(&dir, &["/bin/sh"], b"");
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("not a Windows program"));
    let out = run(&dir, &["no-such-file.exe"], b"");
    assert_eq!(out.status.code(), Some(1));
    let out = run(&dir, &[], b"");
    assert_eq!(out.status.code(), Some(2), "no program is a usage error");
}

#[test]
fn check_says_it_would_run_and_runs_nothing() {
    let Some(tool) = tool() else { return };
    let dir = scratch("check");
    let out = run(&dir, &["--check", tool.to_str().unwrap(), "exit", "9"], b"");
    assert_eq!(out.status.code(), Some(0), "--check does not run it, so no exit 9");
    assert!(text(&out).contains("runs under Verdigris"));
}

#[test]
fn functions_lists_what_is_provided() {
    let out = run(&scratch("functions"), &["--functions"], b"");
    let list = text(&out);
    assert!(list.contains("kernel32.dll\tCreateFileW"));
    assert!(list.contains("msvcrt.dll\tprintf"));
    assert!(list.lines().count() > 150);
}

/// The CorrodeOS C corpus, built by its container into `build/c`.
fn corpus(name: &str) -> Option<(PathBuf, PathBuf)> {
    let dir = manifest().join("../../build/c");
    let exe = dir.join(name);
    exe.exists().then_some((exe, dir))
}

/// Each check line the program prints as `ok`/`FAIL`: the failures.
fn failures(output: &Output) -> Vec<String> {
    text(output).lines().filter(|line| line.starts_with("FAIL")).map(String::from).collect()
}

#[test]
fn the_c_corpus_passes_every_check_there_is_a_reason_to() {
    // Two checks are about CorrodeOS, and are meant to fail here: a program
    // there has no environment and is given 1 MiB of stack; on Linux it has
    // yours, and at least 8 MiB.
    let expected = [("strings.exe", "FAIL getenv: no environment"), ("bigstack.exe", "FAIL the TEB says 1 MiB of stack")];
    let mut ran = 0;
    for name in ["args.exe", "heap.exe", "printf.exe", "strings.exe", "stdout.exe", "bigstack.exe", "files.exe"] {
        let Some((exe, dir)) = corpus(name) else { continue };
        let out = run(&dir, &["--read-only", exe.to_str().unwrap()], b"");
        let want: Vec<String> = expected.iter().filter(|(n, _)| *n == name).map(|(_, f)| f.to_string()).collect();
        assert_eq!(failures(&out), want, "{name}: {}", text(&out));
        ran += 1;
    }
    eprintln!("{ran} of the C corpus programs ran");
}

#[test]
fn the_c_programs_arguments_arrive_as_typed_and_its_exit_code_is_the_last() {
    let Some((exe, dir)) = corpus("args.exe") else { return };
    let out = run(
        &dir,
        &[exe.to_str().unwrap(), "plain", "two words", "", "a\\\"b", "C:\\dir name\\", "say \"hi\"", "7"],
        b"",
    );
    assert!(failures(&out).is_empty(), "{}", text(&out));
    assert_eq!(out.status.code(), Some(7));
}

#[test]
fn a_program_that_faults_is_told_how_and_ends_like_a_crash() {
    let Some((_, dir)) = corpus("args.exe") else { return };
    let exe = dir.join("../fault.exe");
    if !exe.exists() {
        return;
    }
    let out = run(&dir, &[exe.to_str().unwrap()], b"");
    assert_eq!(out.status.code(), Some(128 + 11));
    assert!(String::from_utf8_lossy(&out.stderr).contains("access violation"));
}

fn build_suite(mode: &str, src_name: &str, out_name: &str) -> Option<PathBuf> {
    use std::sync::Mutex;
    static BUILD_LOCK: Mutex<()> = Mutex::new(());
    let _guard = BUILD_LOCK.lock().unwrap_or_else(|e| e.into_inner());

    let cache = manifest().join("target/tests/suite-cache");
    let src = manifest().join("testdata/suite").join(src_name);
    let out = manifest().join("target/tests/suite").join(out_name);
    let needs_rebuild = match (std::fs::metadata(&out), std::fs::metadata(&src)) {
        (Ok(om), Ok(sm)) => om.modified().ok() < sm.modified().ok(),
        _ => true,
    };
    if !needs_rebuild {
        return Some(out);
    }
    let built = Command::new(manifest().join("testdata/build-win.sh"))
        .args([cache.to_str().unwrap(), mode, src.to_str().unwrap(), out.to_str().unwrap()])
        .stderr(Stdio::piped())
        .output()
        .ok()?;
    if built.status.code() == Some(77) {
        let why = String::from_utf8_lossy(&built.stderr);
        assert!(std::env::var_os("VERDIGRIS_REQUIRE_TOOL").is_none(), "suite build skipped: {why}");
        eprintln!("SKIPPING suite target {out_name}: {}", why.trim());
        return None;
    }
    assert!(
        built.status.success(),
        "{out_name} failed to build: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    Some(out)
}

fn read_ppm_pixel(path: &Path, x: usize, y: usize) -> (u8, u8, u8) {
    let bytes = std::fs::read(path).expect("screenshot ppm exists");
    let mut nl = 0usize;
    let mut header_end = 0usize;
    let mut dims = (0usize, 0usize);
    let mut start = 0usize;
    for (idx, &b) in bytes.iter().enumerate() {
        if b == b'\n' {
            nl += 1;
            let line = std::str::from_utf8(&bytes[start..idx]).unwrap().trim();
            if nl == 2 {
                let mut parts = line.split_whitespace();
                dims.0 = parts.next().unwrap().parse().unwrap();
                dims.1 = parts.next().unwrap().parse().unwrap();
            } else if nl == 3 {
                header_end = idx + 1;
                break;
            }
            start = idx + 1;
        }
    }
    assert!(dims.0 > x && dims.1 > y, "ppm dims too small: {dims:?}");
    let off = header_end + (y * dims.0 + x) * 3;
    (bytes[off], bytes[off + 1], bytes[off + 2])
}

#[test]
fn suite_threads_and_synchronization() {
    let Some(exe) = build_suite("exe", "threads.rs", "threads.exe") else { return };
    let dir = scratch("suite-threads");
    let out = run(&dir, &[exe.to_str().unwrap()], b"");
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(text(&out), "threads=4 sum=10 tls_ok=1 exit_sum=50\n");
}

#[test]
fn suite_pe_dll_load_and_exports() {
    let Some(_dll) = build_suite("dll", "helper.rs", "helper.dll") else { return };
    let Some(exe) = build_suite("exe", "dll_host.rs", "dll_host.exe") else { return };
    let dir = scratch("suite-dll");
    let out = run(&dir, &[exe.to_str().unwrap()], b"");
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(text(&out), "dll_ok=1 sum=142 attached=1\n");
}

#[test]
fn suite_headless_gui_gdi_and_png() {
    let Some(exe) = build_suite("exe", "gui_gdi.rs", "gui_gdi.exe") else { return };
    let dir = scratch("suite-gdi");
    let png = dir.join("out.png");
    let ppm = dir.join("out.ppm");

    let out_png = run(&dir, &["--headless", "--screenshot", png.to_str().unwrap(), exe.to_str().unwrap()], b"");
    assert!(out_png.status.success(), "stderr: {}", String::from_utf8_lossy(&out_png.stderr));
    assert_eq!(text(&out_png), "gui_ok=1\n");
    let raw_png = std::fs::read(&png).unwrap();
    assert!(raw_png.starts_with(b"\x89PNG\r\n\x1a\n"), "valid PNG signature");

    let out_ppm = run(&dir, &["--headless", "--screenshot", ppm.to_str().unwrap(), exe.to_str().unwrap()], b"");
    assert!(out_ppm.status.success());
    let (r, g, b) = read_ppm_pixel(&ppm, 50, 50);
    assert_eq!((r, g, b), (20, 180, 90), "GDI FillRect COLORREF pixel");
}

#[test]
fn suite_d3d11_renders_triangle_headless() {
    let Some(exe) = build_suite("exe", "d3d11_tri.rs", "d3d11_tri.exe") else { return };
    let dir = scratch("suite-d3d11");
    let ppm = dir.join("d3d11.ppm");
    let out = run(&dir, &["--headless", "--screenshot", ppm.to_str().unwrap(), exe.to_str().unwrap()], b"");
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(text(&out), "d3d11_ok=1\n");

    let center = read_ppm_pixel(&ppm, 32, 32);
    assert!(center.1 > 200 && center.0 < 20 && center.2 < 20, "center green triangle: {center:?}");
    let corner = read_ppm_pixel(&ppm, 2, 2);
    assert!(corner.2 > 100 && corner.0 < 20 && corner.1 < 20, "corner blue background: {corner:?}");
}

#[test]
fn suite_d3d9_renders_triangle_headless() {
    let Some(exe) = build_suite("exe", "d3d9_scene.rs", "d3d9_scene.exe") else { return };
    let dir = scratch("suite-d3d9");
    let ppm = dir.join("d3d9.ppm");
    let out = run(&dir, &["--headless", "--screenshot", ppm.to_str().unwrap(), exe.to_str().unwrap()], b"");
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(text(&out), "d3d9_ok=1\n");

    let center = read_ppm_pixel(&ppm, 32, 32);
    assert!(center.0 > 200 && center.1 < 20 && center.2 < 20, "center red triangle: {center:?}");
    let corner = read_ppm_pixel(&ppm, 2, 2);
    assert_eq!(corner, (16, 32, 48), "D3D9 clear background");
}

#[test]
fn suite_win32_extras_registry_network_audio_input_veh() {
    let Some(exe) = build_suite("exe", "win32_extras.rs", "win32_extras.exe") else { return };
    let dir = scratch("suite-extras");
    let out = verdigris()
        .current_dir(&dir)
        .env("VERDIGRIS_REGISTRY", "none")
        .arg(exe.to_str().unwrap())
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(text(&out), "extras_ok=1\n");
}

#[test]
fn suite_native_rust_plugin_and_translation_cli() {
    let Some(so) = build_suite("so", "custom_plugin.rs", "libcustom_plugin.so") else { return };
    let Some(exe) = build_suite("exe", "plugin_user.rs", "plugin_user.exe") else { return };
    let dir = scratch("suite-plugin");

    let list_out = verdigris().arg("--translations").output().unwrap();
    assert!(list_out.status.success());
    let list_txt = String::from_utf8_lossy(&list_out.stdout);
    for id in [
        "kernel32", "msvcrt", "user32", "gdi32", "d3d11", "dxgi", "d3dcompiler",
        "d3d9", "d3d12", "opengl32", "vulkan", "advapi32", "ws2_32", "winmm", "xinput", "shell",
    ] {
        assert!(list_txt.contains(id), "missing translation {id} in --translations:\n{list_txt}");
    }

    let ff = verdigris().args(["--functions-for", "d3d11"]).output().unwrap();
    assert!(ff.status.success());
    assert!(String::from_utf8_lossy(&ff.stdout).contains("d3d11.dll\tD3D11CreateDevice"));

    let ff12 = verdigris().args(["--functions-for", "d3d12"]).output().unwrap();
    assert!(ff12.status.success());
    assert!(String::from_utf8_lossy(&ff12.stdout).contains("d3d12.dll\tD3D12CreateDevice"));

    let dis = verdigris().args(["--disable", "d3d9", "--translations"]).output().unwrap();
    assert!(dis.status.success());
    let dis_txt = String::from_utf8_lossy(&dis.stdout);
    assert!(dis_txt.lines().any(|l| l.starts_with("d3d9\t") && l.contains("\tdisabled\t")));

    let pl_list = verdigris()
        .args(["--plugin", so.to_str().unwrap(), "--translations"])
        .output()
        .unwrap();
    assert!(pl_list.status.success());
    assert!(String::from_utf8_lossy(&pl_list.stdout).contains("custom_plugin\t"));

    let ok_run = run(&dir, &["--plugin", so.to_str().unwrap(), exe.to_str().unwrap()], b"");
    assert!(ok_run.status.success(), "stderr: {}", String::from_utf8_lossy(&ok_run.stderr));
    assert_eq!(text(&ok_run), "plugin_val=1337\n");

    let no_pl = run(&dir, &[exe.to_str().unwrap()], b"");
    assert!(!no_pl.status.success());
    assert!(String::from_utf8_lossy(&no_pl.stderr).contains("custom_plugin.dll"));
}

fn has_vulkan_icd() -> bool {
    ["/usr/share/vulkan/icd.d", "/etc/vulkan/icd.d", "/usr/local/share/vulkan/icd.d"]
        .iter()
        .any(|dir| {
            std::fs::read_dir(dir)
                .ok()
                .is_some_and(|mut it| it.any(|e| e.ok().is_some_and(|f| f.path().extension().is_some_and(|x| x == "json"))))
        })
}

#[test]
fn suite_vulkan_renders_triangle_on_gpu() {
    if !has_vulkan_icd() {
        eprintln!("SKIPPING suite_vulkan_renders_triangle_on_gpu: no Vulkan ICD present");
        return;
    }
    let Some(exe) = build_suite("exe", "vk_tri.rs", "vk_tri.exe") else { return };
    let dir = scratch("suite-vk");
    let out = verdigris()
        .current_dir(&dir)
        .env("VERDIGRIS_GPU", "1")
        .args(["--headless", exe.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr: {}\nstdout: {}", String::from_utf8_lossy(&out.stderr), text(&out));
    assert_eq!(text(&out), "vk_ok=1\n");
}

#[test]
fn suite_d3d12_renders_triangle_on_gpu() {
    let Some(exe) = build_suite("exe", "d3d12_tri.rs", "d3d12_tri.exe") else { return };
    for mode in ["1", "0"] {
        if mode == "1" && !has_vulkan_icd() {
            continue;
        }
        let dir = scratch(&format!("suite-d3d12-{mode}"));
        let ppm = dir.join("d3d12.ppm");
        let out = verdigris()
            .current_dir(&dir)
            .env("VERDIGRIS_GPU", mode)
            .args(["--headless", "--screenshot", ppm.to_str().unwrap(), exe.to_str().unwrap()])
            .output()
            .unwrap();
        assert!(out.status.success(), "mode={mode} stderr: {}", String::from_utf8_lossy(&out.stderr));
        assert_eq!(text(&out), "d3d12_ok=1\n");

        let center = read_ppm_pixel(&ppm, 32, 32);
        assert!(center.1 > 200 && center.0 < 40 && center.2 < 40, "mode={mode} center green triangle: {center:?}");
        let corner = read_ppm_pixel(&ppm, 2, 2);
        assert!(corner.2 > 200 && corner.0 < 40 && corner.1 < 40, "mode={mode} corner blue background: {corner:?}");
    }
}

#[test]
fn suite_d3d11_compute_and_3d_gpu() {
    let Some(exe) = build_suite("exe", "d3d11_gpu_bench.rs", "d3d11_gpu_bench.exe") else { return };
    for mode in ["1", "0"] {
        if mode == "1" && !has_vulkan_icd() {
            continue;
        }
        let dir = scratch(&format!("suite-d3d11-bench-{mode}"));
        let ppm = dir.join("d3d11_bench.ppm");
        let out = verdigris()
            .current_dir(&dir)
            .env("VERDIGRIS_GPU", mode)
            .args(["--headless", "--screenshot", ppm.to_str().unwrap(), exe.to_str().unwrap()])
            .output()
            .unwrap();
        assert!(out.status.success(), "mode={mode} stderr: {}\nstdout: {}", String::from_utf8_lossy(&out.stderr), text(&out));
        let txt = text(&out);
        assert!(txt.contains("d3d11_bench_ok=1"), "mode={mode} stdout: {txt}");
        if mode == "1" {
            assert!(txt.contains("cs_gpu=1"), "mode=1 expected GPU compute readback stdout: {txt}");
        }
        let center = read_ppm_pixel(&ppm, 640, 360);
        assert_ne!(center, (13, 20, 64), "mode={mode} D3D11 mesh should not be back-face culled");
    }
}

#[test]
fn suite_d3d9_sm3_and_3d_gpu() {
    let Some(exe) = build_suite("exe", "d3d9_gpu_bench.rs", "d3d9_gpu_bench.exe") else { return };
    for mode in ["1", "0"] {
        if mode == "1" && !has_vulkan_icd() {
            continue;
        }
        let dir = scratch(&format!("suite-d3d9-bench-{mode}"));
        let out = verdigris()
            .current_dir(&dir)
            .env("VERDIGRIS_GPU", mode)
            .args(["--headless", exe.to_str().unwrap()])
            .output()
            .unwrap();
        assert!(out.status.success(), "mode={mode} stderr: {}\nstdout: {}", String::from_utf8_lossy(&out.stderr), text(&out));
        assert_eq!(text(&out), "d3d9_bench_ok=1\n");
    }
}
