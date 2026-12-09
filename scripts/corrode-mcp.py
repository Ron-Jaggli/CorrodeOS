#!/usr/bin/env python3
"""Corrode MCP server: the project's dev loop, shaped for an LLM agent.

Why it exists: building and testing Corrode means `./corrode <target>` (podman +
cargo + QEMU), which prints thousands of lines; PROGRESS.md is 4000+ lines; a
boot test leaves screenshots and a serial log. Every raw read of those costs
tokens the agent doesn't need to spend. These tools return digests instead and
let the agent drill down only when it has to.

  overview   one-call orientation (git, build freshness, recent jobs, latest log entry)
  map        the workspace's crates: path, size, one-line purpose
  targets    runnable ./corrode targets with one-line descriptions
  run        run target(s); returns a digest (diagnostics, test totals, PASS/FAIL, shots)
  job        list / wait for / cancel jobs
  log        drill into a job's raw output or build/serial.log (grep / tail / range)
  shot       view a build/ screenshot, downscaled/cropped, or diff two
  progress   navigate PROGRESS.md by section or regex instead of reading it whole
  outline    signatures of a Rust file or crate, with line numbers

Everything that builds or boots goes through ./corrode, so it stays in the
container: Corrode never runs on the host, and this server never makes it.
Interactive targets (run, run-gui, run-vault, shell) and `clean-artifacts` are
refused. Container networking (NET=1) can't be switched on from here.

Standard library only (Pillow + numpy are used for `shot` when present).
Speaks newline-delimited JSON-RPC 2.0 over stdio.
"""
import base64
import fcntl
import io
import json
import os
import re
import signal
import subprocess
import sys
import threading
import time
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
from pathlib import Path

ROOT = Path(os.environ.get("CORRODE_ROOT") or Path(__file__).resolve().parent.parent)
BUILD = ROOT / "build"
STATE = BUILD / "mcp"
SERIAL = BUILD / "serial.log"
PROGRESS = ROOT / "PROGRESS.md"

SERVER_INFO = {"name": "corrode", "version": "1.0.0"}
PROTOCOLS = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"]
INSTRUCTIONS = (
    "Corrode OS dev tools. Builds/tests run in a container via ./corrode; never run Corrode on the host. "
    "Prefer these over raw shell/reads: `run` (digest, not logs), `log` to drill into a job or build/serial.log, "
    "`shot` to see test screenshots (downscaled), `progress` instead of reading PROGRESS.md (4k lines), "
    "`outline` instead of reading whole source files, `map`/`targets` to discover. "
    "A successful run with no source changes since is answered from cache; pass force=true to rerun."
)

INTERACTIVE = {"run", "run-gui", "run-vault", "shell"}
REFUSED = {"clean-artifacts", "clean"}
# Make variables an agent may set per run. NET / ENGINE are deliberately absent:
# container networking stays off, and the container engine isn't ours to pick.
KNOBS = {"CPUS", "MEM", "PROFILE", "FEATURES", "BOOT_TIMEOUT", "SHOT_DELAY", "MACHINE", "GPU",
         "USB", "STORE", "PASSCODE_FORM", "SCENARIO", "FRAMES"}
KNOB_ENV = {"NO_KVM", "JOBS", "SINCE", "TESTS"}  # JOBS: boot tests at once for test-all; SINCE: test-quick's git ref
KNOB_VALUE = re.compile(r"^[\w./:,=+-]*$")
# Edits to these don't change what a build or boot produces.
FP_SKIP_EXT = (".md", ".png", ".gif", ".jpg", ".txt")
FP_SKIP_PREFIX = ("docs/", ".claude/", ".mcp.json")

ANSI = re.compile(r"\x1b\[[0-9;?]*[A-Za-z]|\r")


def clean(s):
    return ANSI.sub("", s)


def clip(s, n):
    s = " ".join(s.split())
    return s if len(s) <= n else s[: n - 1] + "…"


def ago(t):
    d = max(0, int(time.time() - t))
    if d < 90:
        return f"{d}s"
    if d < 5400:
        return f"{d // 60}m"
    if d < 129600:
        return f"{d // 3600}h"
    return f"{d // 86400}d"


def rel(p):
    try:
        return str(Path(p).resolve().relative_to(ROOT))
    except ValueError:
        return str(p)


class ToolError(Exception):
    """Raised for a bad call; the message goes back to the model, so make it actionable."""


# --------------------------------------------------------------------------- Makefile

_mk_cache = {"mtime": None, "data": None}


def makefile():
    """{name: {"desc": str, "deps": str}} for each rule in the Makefile."""
    path = ROOT / "Makefile"
    try:
        mtime = path.stat().st_mtime_ns
    except OSError:
        raise ToolError("no Makefile at the project root")
    if _mk_cache["mtime"] == mtime:
        return _mk_cache["data"]
    out, comment = {}, []
    rule = re.compile(r"^([A-Za-z][\w-]*)\s*:(?!=)\s*(.*)$")
    for ln in path.read_text(errors="replace").splitlines():
        if ln.startswith("#"):
            comment.append(ln.lstrip("# ").rstrip())
            continue
        m = rule.match(ln)
        if m and m.group(1) not in out:
            text = " ".join(comment)
            first = re.split(r"(?<=[.:;])\s", text, maxsplit=1)[0] if text else ""
            out[m.group(1)] = {"desc": clip(first, 110), "deps": m.group(2)}
        comment = []
    _mk_cache.update(mtime=mtime, data=out)
    return out


# --------------------------------------------------------------------------- fingerprint


def changed_fingerprint(env):
    """What `test-quick` chose its tests from: the files that differ from HEAD (or from SINCE), by path,
    size and mtime, plus HEAD itself. A pass of test-quick is only as good as that set, so that is what
    its cache entry is keyed on, rather than on the whole tree."""
    import hashlib

    def git(*args):
        return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, timeout=30).stdout.decode(errors="replace")
    try:
        since = (env or {}).get("SINCE")
        if since:
            paths = git("diff", "--name-only", since).split()
        else:
            paths = sorted(set(git("diff", "--name-only", "HEAD").split() + git("ls-files", "-o", "--exclude-standard").split()))
            if not paths:  # a clean tree: the runner then takes the last commit
                paths = git("diff", "--name-only", "HEAD~1", "HEAD").split()
        h = hashlib.sha1((git("rev-parse", "HEAD") + (since or "")).encode())
        newest = 0
        for pth in paths:
            try:
                st = os.stat(ROOT / pth)
                h.update(f"{pth}\0{st.st_size}\0{st.st_mtime_ns}\n".encode())
                newest = max(newest, st.st_mtime_ns)
            except OSError:
                h.update(f"{pth}\0gone\n".encode())
        return (len(paths), newest, h.hexdigest())
    except (OSError, subprocess.TimeoutExpired):
        return None


def fingerprint_for(target, env=None):
    return changed_fingerprint(env) if target == "test-quick" else fingerprint()


def fingerprint():
    """(file count, newest mtime) over the files a build depends on; cheap, no hashing."""
    try:
        raw = subprocess.run(["git", "ls-files", "-z", "-co", "--exclude-standard"], cwd=ROOT,
                             capture_output=True, timeout=30).stdout
    except (OSError, subprocess.TimeoutExpired):
        return None
    n, newest = 0, 0
    for b in raw.split(b"\0"):
        if not b:
            continue
        s = b.decode(errors="replace")
        if s.endswith(FP_SKIP_EXT) or s.startswith(FP_SKIP_PREFIX):
            continue
        try:
            st = os.stat(ROOT / s)
        except OSError:
            continue
        n += 1
        newest = max(newest, st.st_mtime_ns)
    return (n, newest)


# --------------------------------------------------------------------------- digests

DIAG = re.compile(r"^(error|warning)(?:\[(\w+)\])?: (.+)$")
LOC = re.compile(r"^\s*--> (\S+?:\d+)(?::\d+)?")
VERDICT = re.compile(r"^(.*\S)\s*\b(PASS|FAIL)\s*$")
# The kernel's own banners for a panic or a fault ("*** KERNEL PANIC ***", "*** TASK FAULT ***"). Matching
# free text instead would flag the boot log's harmless "vector : 14 (page fault)" table.
PANICKY = re.compile(r"^\*\*\* [A-Z][A-Z ]+ \*\*\*|\bpanicked at\b")
SUMMARY_NOISE = re.compile(r"aborting due to|could not compile|generated \d+ warning|build failed|^warning: build")


def parse_cargo(lines):
    diags, seen = [], set()
    for i, ln in enumerate(lines):
        m = DIAG.match(ln)
        if not m or SUMMARY_NOISE.search(ln):
            continue
        loc = ""
        for nxt in lines[i + 1:i + 4]:
            lm = LOC.match(nxt)
            if lm:
                loc = lm.group(1)
                break
        key = (m.group(1), m.group(3), loc)
        if key in seen:
            continue
        seen.add(key)
        diags.append((m.group(1), m.group(2) or "", clip(m.group(3), 140), loc))
    return diags


def parse_tests(lines):
    passed = failed = ignored = suites = 0
    failures, crate = [], ""
    for i, ln in enumerate(lines):
        m = re.match(r"\s*Running .*?\((?:.*/)?deps/([\w-]+?)-[0-9a-f]{8,}\)", ln) or re.match(r"\s*Doc-tests (\S+)", ln)
        if m:
            crate = m.group(1)
        m = re.match(r"test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored", ln)
        if m:
            suites += 1
            passed += int(m.group(1))
            failed += int(m.group(2))
            ignored += int(m.group(3))
        m = re.match(r"test (\S+) \.\.\. FAILED", ln)
        if m:
            failures.append([crate, m.group(1), ""])
    for f in failures:
        for i, ln in enumerate(lines):
            if ln.startswith(f"---- {f[1]} stdout"):
                body = []
                for nxt in lines[i + 1:i + 12]:
                    if not nxt.strip() or nxt.startswith(("failures:", "----")):
                        if body:
                            break
                        continue
                    body.append(nxt.strip())
                f[2] = clip(" ".join(body[:3]), 220)
                break
    return (passed, failed, ignored, suites), failures


def serial_summary(started):
    try:
        if SERIAL.stat().st_mtime < started - 0.05:
            return None
        text = clean(SERIAL.read_text(errors="replace"))
    except OSError:
        return None
    lines = text.splitlines()
    ok = sum(1 for l in lines if re.search(r"\bPASS\s*$", l))
    bad = [l for l in lines if re.search(r"\bFAIL\s*$", l)]
    odd = []
    for i, l in enumerate(lines):
        if PANICKY.search(l):
            odd.append(l + (" | " + lines[i + 1].strip() if i + 1 < len(lines) else ""))
    return {"lines": len(lines), "pass": ok, "fail": bad, "odd": odd}


def digest(job, text, rc):
    """-> (status, headline, detail_lines). Never returns the raw log."""
    lines = clean(text).splitlines()
    target, started = job["target"], job["started"]
    detail = []
    status = "PASS" if rc == 0 else "FAIL"

    diags = parse_cargo(lines)
    errs = [d for d in diags if d[0] == "error"]
    warns = [d for d in diags if d[0] == "warning"]
    if errs:
        detail.append(f"errors: {len(errs)}")
        for _, code, msg, loc in errs[:8]:
            detail.append(f"  {loc or '?'}: {msg}" + (f" [{code}]" if code else ""))
        if len(errs) > 8:
            detail.append(f"  … {len(errs) - 8} more (log grep='^error')")
    if warns:
        detail.append(f"warnings: {len(warns)}")
        for _, _, msg, loc in warns[:5]:
            detail.append(f"  {loc or '?'}: {msg}")
        if len(warns) > 5:
            detail.append(f"  … {len(warns) - 5} more (log grep='^warning')")

    (tp, tf, ti, ts), failures = parse_tests(lines)
    if ts:
        detail.append(f"unit tests: {tp} passed, {tf} failed, {ti} ignored ({ts} suites)")
        for crate, name, msg in failures[:8]:
            detail.append(f"  FAILED {crate + '::' if crate else ''}{name}" + (f" — {msg}" if msg else ""))
        if tf or failures:
            status = "FAIL"

    verdicts = [VERDICT.match(l) for l in lines]
    verdicts = [(m.group(1).strip(), m.group(2)) for m in verdicts if m]
    vp = sum(1 for _, v in verdicts if v == "PASS")
    vfail = [t for t, v in verdicts if v == "FAIL"]
    if verdicts:
        detail.append(f"checks: {vp} PASS / {len(vfail)} FAIL")
        shown = vfail if len(verdicts) > 12 else [t + " " + v for t, v in verdicts]
        for t in shown[:12]:
            detail.append("  " + clip(t, 150))
        if vfail:
            status = "FAIL"

    ser = serial_summary(started) if rc is not None else None
    if ser:
        # Every ordinary boot ends one demo program with a TASK FAULT on purpose; that is only news
        # in the tests that exist to cause a fault. Any other banner (KERNEL PANIC...) is always news.
        if target not in IMAGE_MUTATORS:
            ser["odd"] = [l for l in ser["odd"] if not l.startswith("*** TASK FAULT ***")]
    if ser and (target == "boot-test" or target in IMAGE_MUTATORS or not verdicts or ser["fail"] or ser["odd"]):
        detail.append(f"serial: {ser['lines']} lines, {ser['pass']} PASS / {len(ser['fail'])} FAIL"
                      + (f", {len(ser['odd'])} fault/panic banner(s)" if ser["odd"] else ""))
        for l in ser["fail"][:6]:
            detail.append("  " + clip(l, 150))
        for l in ser["odd"][:3]:
            detail.append("  ! " + clip(l, 150))
        if ser["fail"]:
            status = "FAIL"

    shots = sorted(p for p in BUILD.glob("*.png") if p.stat().st_mtime >= started - 0.05) if BUILD.exists() else []
    if shots:
        names = " ".join(p.stem for p in shots[:14]) + (f" +{len(shots) - 14}" if len(shots) > 14 else "")
        detail.append(f"shots: {names}  (see shot)")

    if status == "FAIL" and not errs and not failures and not vfail:
        tail = [l for l in lines if l.strip()][-12:]
        detail.append("tail:")
        detail += ["  " + clip(l, 160) for l in tail]
    if (target.endswith("-test") and not verdicts and not ser and rc == 0 and not shots):
        detail.append("note: exited 0 but printed no PASS/FAIL verdict")
    return status, detail


# --------------------------------------------------------------------------- jobs

JOBS = {}


class FileLock:
    """flock(2) on a file under build/mcp: holds across processes, so two servers (say, two
    Claude sessions on one checkout) can't run containers over each other's build/ and target/."""

    def __init__(self, name):
        self.path, self.fd = STATE / name, None

    def acquire(self, cancelled=lambda: False, poll=0.4):
        STATE.mkdir(parents=True, exist_ok=True)
        self.fd = os.open(self.path, os.O_CREAT | os.O_RDWR, 0o644)
        while True:
            try:
                fcntl.flock(self.fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
                return True
            except BlockingIOError:
                if cancelled():
                    os.close(self.fd)
                    self.fd = None
                    return False
                time.sleep(poll)

    def release(self):
        if self.fd is not None:
            fcntl.flock(self.fd, fcntl.LOCK_UN)
            os.close(self.fd)
            self.fd = None


def read_index():
    try:
        d = json.loads((STATE / "index.json").read_text())
    except (OSError, ValueError):
        d = {}
    for k, v in (("seq", 0), ("jobs", {}), ("cache", {})):
        d.setdefault(k, v)
    return d


_idx_thread_lock = threading.Lock()


@contextmanager
def index_txn():
    """Read-modify-write of build/mcp/index.json, serialised across threads and processes."""
    with _idx_thread_lock:
        lk = FileLock("index.lock")
        lk.acquire()
        try:
            idx = read_index()
            yield idx
            try:
                tmp = STATE / f"index.json.{os.getpid()}"
                tmp.write_text(json.dumps(idx))
                tmp.replace(STATE / "index.json")
            except OSError:
                pass
        finally:
            lk.release()


def sorted_jobs(idx):
    return sorted(idx["jobs"], key=lambda k: int(k[1:]))


# These leave a kernel built with a feature flag (or another profile) in build/corrode.iso, so a cached
# "iso PASS" from before them no longer describes what's on disk.
IMAGE_MUTATORS = {"fault-test", "wx-test", "stack-test", "user-test"}
IMAGE_TARGETS = {"iso", "all", "vault-iso", "kernel", "user"}


def cache_key(target, env):
    return target + "|" + ",".join(f"{k}={env[k]}" for k in sorted(env))


def valid_target(name):
    mk = makefile()
    if name in INTERACTIVE:
        raise ToolError(f"'{name}' is interactive and never exits; use boot-test or screenshot to see the OS headless")
    if name in REFUSED:
        raise ToolError(f"'{name}' wipes build/ and target/ (a full rebuild follows); ask the user to run it themselves")
    if name not in mk:
        close = [t for t in mk if name in t or t in name][:6]
        raise ToolError(f"unknown target '{name}'" + (f"; did you mean: {', '.join(close)}" if close else "; see targets"))


def split_env(env):
    make_vars, proc_env = [], {}
    for k, v in (env or {}).items():
        v = str(v)
        if k in KNOB_ENV:
            proc_env[k] = v
        elif k in KNOBS:
            make_vars.append(f"{k}={v}")
        else:
            raise ToolError(f"env knob '{k}' not allowed; allowed: {', '.join(sorted(KNOBS | KNOB_ENV))}")
        if not KNOB_VALUE.match(v):
            raise ToolError(f"env value for {k} has characters outside [\\w./:,=+-]")
    return make_vars, proc_env


def default_timeout(target):
    if target in ("test-all", "test-quick"):
        return 7200
    return 1800 if target in ("iso", "vault-iso", "user", "kernel") else 900


def start_job(target, env, timeout):
    with index_txn() as ix:
        ix["seq"] += 1
        jid = f"j{ix['seq']}"
    STATE.mkdir(parents=True, exist_ok=True)
    job = {"id": jid, "target": target, "env": env, "timeout": timeout, "state": "queued",
           "created": time.time(), "started": time.time(), "ended": None, "status": None,
           "detail": [], "log": STATE / f"{jid}.log", "done": threading.Event(), "proc": None,
           "cancelled": False, "key": cache_key(target, env)}
    job["log"].write_bytes(b"")
    JOBS[jid] = job
    threading.Thread(target=run_job, args=(job,), daemon=True).start()
    return job


def kill_group(proc):
    try:
        os.killpg(proc.pid, signal.SIGTERM)
        try:
            proc.wait(timeout=3)
        except subprocess.TimeoutExpired:
            os.killpg(proc.pid, signal.SIGKILL)
    except (ProcessLookupError, PermissionError):
        pass


def stop_container(job):
    """Killing the podman client leaves its container running, and ./corrode gives us no name or id for
    it. So find the one that is ours: this image, exactly `make <target> <vars>`, created after the job
    started. Runs are serialised by run.lock, so at most one can match."""
    if os.environ.get("ENGINE", "podman") != "podman":
        return
    want = ["make", job["target"]] + split_env(job["env"])[0]
    try:
        ps = subprocess.run(["podman", "ps", "--no-trunc", "--format", "json"], capture_output=True, text=True, timeout=15)
        for c in json.loads(ps.stdout or "[]"):
            if c.get("Command") == want and str(c.get("Image", "")).split("/")[-1].startswith("corrode-dev") \
                    and c.get("Created", 0) >= int(job["started"]) - 2:
                subprocess.run(["podman", "kill", c["Id"]], capture_output=True, timeout=15)
    except (OSError, ValueError, subprocess.TimeoutExpired):
        pass


def kill_job(job):
    if job["proc"]:
        stop_container(job)  # first: with its container gone the podman client exits at once
        kill_group(job["proc"])


def run_job(job):
    try:
        lock = FileLock("run.lock")
        if not lock.acquire(cancelled=lambda: job["cancelled"]):
            job.update(status="CANCELLED", detail=[], ended=time.time())
            return
        try:
            job.update(state="running", started=time.time())
            make_vars, proc_env = split_env(job["env"])
            env = os.environ.copy()
            env.update(proc_env)
            env.pop("NET", None)  # container networking is the user's switch, not ours
            argv = [str(ROOT / "corrode"), job["target"]] + make_vars
            rc, timed_out = None, False
            try:
                with open(job["log"], "wb") as lf:
                    proc = subprocess.Popen(argv, cwd=ROOT, env=env, stdin=subprocess.DEVNULL, stdout=lf,
                                            stderr=subprocess.STDOUT, start_new_session=True)
                    job["proc"] = proc
                    try:
                        rc = proc.wait(timeout=job["timeout"])
                    except subprocess.TimeoutExpired:
                        timed_out = True
                        kill_job(job)
            except OSError as e:
                job["log"].write_text(f"could not start ./corrode: {e}\n")
                rc = 127
            job["ended"] = time.time()
            text = job["log"].read_text(errors="replace")
            if job["cancelled"]:
                job["status"], job["detail"] = "CANCELLED", []
            elif timed_out:
                job["status"], job["detail"] = "TIMEOUT", [f"killed after {job['timeout']}s; raise timeout or see log"]
            else:
                job["status"], job["detail"] = digest(job, text, rc)
            job["rc"] = rc
        finally:
            lock.release()
    except Exception as e:  # never leave a waiter hanging
        job.update(status="ERROR", detail=[f"server error: {e!r}"], ended=time.time())
    finally:
        job["state"] = "done"
        job["ended"] = job["ended"] or time.time()
        record(job)
        job["done"].set()


def record(job):
    nlines = 0
    try:
        nlines = job["log"].read_bytes().count(b"\n")
    except OSError:
        pass
    job["lines"] = nlines
    fp = fingerprint_for(job["target"], job["env"]) if job["status"] == "PASS" else None
    with index_txn() as ix:
        ix["jobs"][job["id"]] = {"target": job["target"], "env": job["env"], "status": job["status"],
                                 "elapsed": round((job["ended"] or 0) - job["started"], 1),
                                 "ended": job["ended"], "lines": nlines, "detail": job["detail"]}
        if job["target"] in IMAGE_MUTATORS or {"FEATURES", "PROFILE"} & set(job["env"]):
            for k in [k for k in ix["cache"] if k.split("|")[0] in IMAGE_TARGETS]:
                ix["cache"].pop(k)
        if fp:
            ix["cache"][job["key"]] = {"job": job["id"], "fp": list(fp), "ended": job["ended"]}
        else:
            ix["cache"].pop(job["key"], None)
        keep = sorted_jobs(ix)[-40:]
        for k in sorted_jobs(ix):
            if k not in keep:
                ix["jobs"].pop(k)
                try:
                    (STATE / f"{k}.log").unlink()
                except OSError:
                    pass


def cached_pass(target, env):
    ent = read_index()["cache"].get(cache_key(target, env))
    if not ent:
        return None
    fp = fingerprint_for(target, env)
    if not fp or list(fp) != ent["fp"]:
        return None
    if "iso" in makefile().get(target, {}).get("deps", "").split() and not (BUILD / "corrode.iso").exists():
        return None
    return ent


def headline(job_id, target, status, elapsed, extra=""):
    return f"{status} {target} ({elapsed:.0f}s, {job_id}{extra})"


def last_line(job):
    try:
        with open(job["log"], "rb") as f:
            f.seek(0, 2)
            f.seek(max(0, f.tell() - 600))
            tail = clean(f.read().decode(errors="replace")).strip().splitlines()
        return clip(tail[-1], 90) if tail else ""
    except OSError:
        return ""


def wait_for(job, deadline, ctx):
    n = 0
    while not job["done"].is_set():
        left = deadline - time.time()
        if left <= 0:
            return False
        job["done"].wait(min(10, left))
        n += 1
        ctx.progress(n, f"{job['id']} {job['target']}: {last_line(job)}")
    return True


def render_job(job, brief=False):
    el = (job["ended"] or time.time()) - job["started"]
    if job["status"] is None:
        what = "queued behind another build" if job["state"] == "queued" else f"running {el:.0f}s: {last_line(job)}"
        return [f"RUNNING {job['target']} ({job['id']}) — {what}", f"  job(id='{job['id']}', wait=240) to wait; log(job='{job['id']}') to peek"]
    head = headline(job["id"], job["target"], job["status"], el, f", {job['lines']} log lines" if job["status"] != "PASS" else "")
    if brief and job["status"] == "PASS":
        shots = [d for d in job["detail"] if d.startswith("shots:")]
        checks = [d for d in job["detail"] if d.startswith(("checks:", "unit tests:", "serial:"))]
        return [head + "".join(" · " + c for c in checks) + (" · " + shots[0] if shots else "")]
    return [head] + ["  " + d if not d.startswith("  ") else d for d in job["detail"]]


# --------------------------------------------------------------------------- tools


def t_overview(a, ctx):
    out = []

    def git(*args):
        try:
            return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, timeout=20).stdout
        except (OSError, subprocess.TimeoutExpired):
            return ""
    st = git("status", "--porcelain=v1", "-b").splitlines()
    branch = st[0][3:].split("...")[0] if st else "?"
    dirty = [l for l in st[1:]]
    last = git("log", "-1", "--format=%h %s (%cr)").strip()
    out.append(f"branch {branch}, {len(dirty)} changed/untracked; HEAD {clip(last, 100)}")
    if dirty:
        out.append("  " + ", ".join(clip(l[3:], 40) for l in dirty[:6]) + (f" +{len(dirty) - 6}" if len(dirty) > 6 else ""))
    iso = BUILD / "corrode.iso"
    fp = fingerprint()
    if iso.exists():
        stale = fp and fp[1] / 1e9 > iso.stat().st_mtime
        out.append(f"iso built {ago(iso.stat().st_mtime)} ago" + (" — STALE (sources newer; `run iso`)" if stale else " — up to date"))
    else:
        out.append("iso: not built (`run iso`)")
    if SERIAL.exists():
        out.append(f"serial.log from {ago(SERIAL.stat().st_mtime)} ago")
    ix = read_index()
    for jid in sorted_jobs(ix)[-3:]:
        j = ix["jobs"][jid]
        out.append(f"last job {jid}: {j['status']} {j['target']} {ago(j['ended'] or time.time())} ago")
    for j in JOBS.values():
        if j["status"] is None:
            out.append(f"in flight: {j['id']} {j['target']} ({j['state']})")
    secs = progress_sections()
    nums = [s for s in secs if s["num"] is not None]
    if nums:
        out.append(f"PROGRESS.md: {len(nums)} sections, latest §{nums[-1]['num']} {clip(nums[-1]['title'], 70)}")
    mk = makefile()
    out.append(f"{len(mk)} make targets ({sum(1 for t in mk if t.endswith('-test'))} *-test); `targets`, `map`, `progress`, `outline` to explore")
    return "\n".join(out)


def cargo_members():
    txt = (ROOT / "Cargo.toml").read_text(errors="replace")
    m = re.search(r"members\s*=\s*\[(.*?)\]", txt, re.S)
    return re.findall(r'"([^"]+)"', m.group(1)) if m else []


def t_map(a, ctx):
    flt = (a.get("filter") or "").lower()
    rows = []
    for mem in cargo_members():
        d = ROOT / mem
        name = ""
        try:
            nm = re.search(r'^name\s*=\s*"([^"]+)"', (d / "Cargo.toml").read_text(errors="replace"), re.M)
            name = nm.group(1) if nm else ""
        except OSError:
            continue
        loc = 0
        for f in (d / "src").rglob("*.rs") if (d / "src").exists() else []:
            try:
                loc += f.read_bytes().count(b"\n")
            except OSError:
                pass
        doc = ""
        for entry in ("lib.rs", "main.rs"):
            p = d / "src" / entry
            if p.exists():
                with open(p, errors="replace") as fh:
                    parts = []
                    for ln in fh:
                        if ln.startswith("//!"):
                            parts.append(ln[3:].strip())
                            if parts[-1].endswith((".", ":")) or len(parts) >= 3:
                                break
                        elif parts or ln.strip():
                            break
                doc = clip(" ".join(parts), 95)
                break
        row = f"{mem} [{name.removeprefix('corrode-')}] {loc}L {doc}"
        if not flt or flt in row.lower():
            rows.append(row)
    if not rows:
        raise ToolError(f"no crate matches '{flt}'")
    return f"{len(rows)} crates (path [name] LOC purpose); unit-testable on host via `run test`:\n" + "\n".join(rows)


def t_targets(a, ctx):
    q = (a.get("query") or "").lower()
    mk = makefile()
    groups = {"quick": [], "build": [], "boot-test": [], "other": []}
    for name, info in mk.items():
        if name in INTERACTIVE | REFUSED:
            continue
        line = f"{name}" + (f" — {clip(info['desc'], 70)}" if info["desc"] else "")
        if q and q not in line.lower():
            continue
        g = "quick" if name in {"test-quick", "test-all"} else "boot-test" if name.endswith("-test") else ("build" if name in {"all", "iso", "check", "clippy", "test", "fmt", "kernel", "user", "kernel32", "vault-iso", "vault-disk"} else "other")
        groups[g].append(line)
    out = []
    for g, items in groups.items():
        if items:
            out.append(f"[{g}]")
            out += items
    if not out:
        raise ToolError(f"no target matches '{q}'")
    if groups["quick"] and not q:
        out.append("quick: test-quick runs only the boot tests for what changed (table: scripts/tests.tbl; env SINCE=<git ref> for a range), "
                   "test-all runs them all (env JOBS=<n> boot tests at once); a pass of test-quick is cached on the files it chose")
    out.append("env knobs for run: " + " ".join(sorted(KNOBS | KNOB_ENV)))
    out.append("refused: " + " ".join(sorted(INTERACTIVE | REFUSED)))
    return "\n".join(out)


def t_run(a, ctx):
    targets = a.get("targets") or ([a["target"]] if a.get("target") else [])
    if not targets:
        raise ToolError("give target (e.g. 'check') or targets (e.g. ['lock-test','snap-test'])")
    if len(targets) > 20:
        raise ToolError("at most 20 targets per call")
    for t in targets:
        valid_target(t)
    env = {k: str(v) for k, v in (a.get("env") or {}).items()}
    split_env(env)  # validate now, not in the worker
    force = bool(a.get("force"))
    wait = max(0, min(int(a.get("wait", 240)), 3600))
    deadline = time.time() + wait
    stop = bool(a.get("stop_on_fail"))
    plan = []
    for t in targets:
        hit = None if force else cached_pass(t, env)
        plan.append((t, hit, None))
    jobs = {}
    for t, hit, _ in plan:
        if not hit:
            jobs[t] = start_job(t, env, int(a.get("timeout") or default_timeout(t)))
    out = []
    single = len(targets) == 1
    for t, hit, _ in plan:
        if hit:
            prev = read_index()["jobs"].get(hit["job"], {})
            out.append(f"PASS {t} (cached: no source change since {ago(hit['ended'])} ago, {hit['job']}; force=true to rerun)")
            if single:
                out += ["  " + d.lstrip() if not d.startswith("  ") else d for d in prev.get("detail", [])]
            continue
        job = jobs[t]
        if not wait_for(job, deadline, ctx):
            out += render_job(job)
            continue
        out += render_job(job, brief=not single)
        if stop and job["status"] != "PASS":
            for rest, h2, _ in plan[[p[0] for p in plan].index(t) + 1:]:
                if rest in jobs:
                    jobs[rest]["cancelled"] = True
                    out.append(f"SKIPPED {rest} (stop_on_fail)")
            break
    if not single:
        ok = sum(1 for l in out if l.startswith("PASS"))
        bad = sum(1 for l in out if l.startswith(("FAIL", "TIMEOUT", "ERROR")))
        out.insert(0, f"{len(targets)} targets: {ok} PASS, {bad} not")
    return "\n".join(out)


def t_job(a, ctx):
    jid = a.get("id")
    ix = read_index()
    if not jid:
        if not ix["jobs"]:
            return "no jobs yet"
        rows = []
        for k in sorted_jobs(ix)[-12:]:
            j = ix["jobs"][k]
            live = JOBS.get(k)
            if live and live["status"] is None:
                rows.append(f"{k} {live['target']} {live['state'].upper()}")
            else:
                rows.append(f"{k} {j['target']} {j['status']} {j['elapsed']:.0f}s {ago(j['ended'])} ago")
        return "\n".join(rows)
    job = JOBS.get(jid)
    if not job:
        j = ix["jobs"].get(jid)
        if not j:
            raise ToolError(f"unknown job '{jid}'; job() lists recent ones")
        return "\n".join([headline(jid, j["target"], j["status"], j["elapsed"], f", {j['lines']} log lines")] + ["  " + d.lstrip() if not d.startswith("  ") else d for d in j["detail"]])
    if a.get("cancel") and job["status"] is None:
        job["cancelled"] = True
        kill_job(job)
        job["done"].wait(15)
    elif a.get("wait"):
        wait_for(job, time.time() + max(0, min(int(a["wait"]), 3600)), ctx)
    return "\n".join(render_job(job))


def resolve_log(src):
    if not src or src == "last":
        ix = read_index()
        if not ix["jobs"]:
            raise ToolError("no jobs yet; run something first, or log(job='serial')")
        src = sorted_jobs(ix)[-1]
    if src == "serial":
        p = SERIAL
    elif re.fullmatch(r"j\d+", src):
        p = STATE / f"{src}.log"
    else:
        raise ToolError("job must be a job id like 'j7', 'last', or 'serial'")
    if not p.exists():
        raise ToolError(f"{src}: no log on disk (old jobs are pruned after 40)")
    return src, p


def t_log(a, ctx):
    src, p = resolve_log(a.get("job"))
    lines = clean(p.read_text(errors="replace")).splitlines()
    total = len(lines)
    cap = max(500, min(int(a.get("max_chars", 5000)), 30000))
    head = f"[{src}: {total} lines, {ago(p.stat().st_mtime)} ago]"
    if a.get("grep"):
        try:
            rx = re.compile(a["grep"], re.I if a.get("ignore_case", True) else 0)
        except re.error as e:
            raise ToolError(f"bad regex: {e}")
        c = max(0, min(int(a.get("context", 1)), 8))
        hits = [i for i, l in enumerate(lines) if rx.search(l)]
        if not hits:
            return head + f" no match for /{a['grep']}/"
        keep, last = [], -1
        for i in hits[: int(a.get("max_matches", 40))]:
            lo, hi = max(last + 1, i - c), min(total, i + c + 1)
            if lo > last + 1 and keep:
                keep.append("--")
            keep += [f"{j + 1}: {lines[j]}" for j in range(lo, hi)] if lo < hi else []
            last = max(last, hi - 1)
        body = [clip(l, 220) if len(l) > 220 else l for l in keep]
        note = f" ({len(hits)} matches" + (f", first {a.get('max_matches', 40)} shown" if len(hits) > a.get("max_matches", 40) else "") + ")"
        head += note
    elif a.get("from"):
        s = max(1, int(a["from"]))
        n = max(1, min(int(a.get("lines", 60)), 400))
        body = [f"{s + i}: {l}" for i, l in enumerate(lines[s - 1:s - 1 + n])]
    elif a.get("head"):
        body = [f"{i + 1}: {l}" for i, l in enumerate(lines[: int(a["head"])])]
    else:
        n = max(1, min(int(a.get("tail", 40)), 400))
        body = [f"{total - min(n, total) + i + 1}: {l}" for i, l in enumerate(lines[-n:])]
    text = "\n".join(body)
    if len(text) > cap:
        text = text[:cap] + f"\n… cut at {cap} chars; narrow with grep/from/lines"
    return head + "\n" + text


def png_candidates():
    return sorted(BUILD.glob("*.png"), key=lambda p: -p.stat().st_mtime)


def find_image(name):
    base = name[6:] if name.startswith("build/") else name
    for cand in (base, base + ".png", base + ".ppm"):
        p = (BUILD / cand).resolve()
        if BUILD.resolve() in p.parents and p.is_file():
            return p
    raise ToolError(f"no image '{name}' in build/; shot() lists them")


def t_shot(a, ctx):
    name = a.get("name")
    if not name:
        rows = []
        for p in png_candidates()[:40]:
            rows.append(f"{p.stem} ({ago(p.stat().st_mtime)})")
        dirs = [f"{d.name}/ ({len(list(d.glob('*.ppm')))} frames)" for d in sorted(BUILD.glob("motion-*")) if d.is_dir()]
        return "build/ images, newest first: " + ", ".join(rows) + ("\nframe dirs: " + ", ".join(dirs) if dirs else "")
    try:
        from PIL import Image
    except ImportError:
        p = find_image(name)
        return [{"type": "text", "text": f"{rel(p)} (Pillow missing, sent unscaled)"}, image_block(p.read_bytes())]
    p = find_image(name)
    im = Image.open(p).convert("RGB")
    full = im.size
    notes = [f"{p.stem} {full[0]}x{full[1]}, {ago(p.stat().st_mtime)} ago"]
    if a.get("against"):
        q = find_image(a["against"])
        other = Image.open(q).convert("RGB")
        if other.size != im.size:
            raise ToolError(f"sizes differ: {p.stem} {im.size} vs {q.stem} {other.size}")
        try:
            import numpy as np
        except ImportError:
            raise ToolError("diff needs numpy")
        thr = int(a.get("threshold", 8))
        d = np.abs(np.asarray(im, dtype=np.int16) - np.asarray(other, dtype=np.int16)).max(axis=2) > thr
        n = int(d.sum())
        if not n:
            return f"{p.stem} vs {q.stem}: identical within threshold {thr}"
        ys, xs = np.where(d)
        x0, y0, x1, y1 = int(xs.min()), int(ys.min()), int(xs.max()) + 1, int(ys.max()) + 1
        pad = 12
        box = (max(0, x0 - pad), max(0, y0 - pad), min(full[0], x1 + pad), min(full[1], y1 + pad))
        a_c, b_c = other.crop(box), im.crop(box)
        w, h = a_c.size
        stacked = w > h  # wide regions stack, tall ones sit side by side: either keeps text readable when scaled
        notes.append(f"vs {q.stem}: {100 * n / d.size:.2f}% px differ, bbox x={x0} y={y0} w={x1 - x0} h={y1 - y0}; "
                     f"image: {q.stem} {'above' if stacked else 'left of'} {p.stem}")
        if stacked:
            im = Image.new("RGB", (w, h * 2 + 6), (255, 0, 255))
            im.paste(a_c, (0, 0))
            im.paste(b_c, (0, h + 6))
        else:
            im = Image.new("RGB", (w * 2 + 6, h), (255, 0, 255))
            im.paste(a_c, (0, 0))
            im.paste(b_c, (w + 6, 0))
    elif a.get("crop"):
        c = a["crop"]
        if not (isinstance(c, list) and len(c) == 4):
            raise ToolError("crop must be [x, y, w, h] in full-resolution pixels")
        x, y, w, h = (int(v) for v in c)
        box = (max(0, x), max(0, y), min(full[0], x + w), min(full[1], y + h))
        if box[2] <= box[0] or box[3] <= box[1]:
            raise ToolError(f"crop is outside the {full[0]}x{full[1]} image")
        im = im.crop(box)
        notes.append(f"crop x={box[0]} y={box[1]} w={box[2] - box[0]} h={box[3] - box[1]}")
    default_w = 640 if im.size == full else 800
    width = max(64, min(int(a.get("width") or default_w), 1600))
    if im.size[1] * width / im.size[0] > 900 and not a.get("width"):
        width = max(64, round(im.size[0] * 900 / im.size[1]))  # tall composites: keep the image-token cost bounded
    if width != im.size[0]:
        up = width > im.size[0]
        if not up or a.get("width"):
            im = im.resize((width, max(1, round(im.size[1] * width / im.size[0]))), Image.NEAREST if up else Image.LANCZOS)
    notes.append(f"shown {im.size[0]}x{im.size[1]}" + ("; crop=[x,y,w,h] to zoom" if im.size[0] < full[0] and not a.get("crop") else ""))
    buf = io.BytesIO()
    im.save(buf, "PNG")
    return [{"type": "text", "text": "; ".join(notes)}, image_block(buf.getvalue())]


def image_block(data):
    return {"type": "image", "data": base64.b64encode(data).decode(), "mimeType": "image/png"}


_prog = {"mtime": None, "secs": None, "lines": None}


def progress_sections():
    try:
        mtime = PROGRESS.stat().st_mtime_ns
    except OSError:
        return []
    if _prog["mtime"] != mtime:
        lines = PROGRESS.read_text(errors="replace").splitlines()
        secs = []
        for i, ln in enumerate(lines):
            m = re.match(r"^## (.+)$", ln)
            if m:
                t = m.group(1).strip()
                nm = re.match(r"(\d+)\.\s+(.*)", t)
                secs.append({"num": int(nm.group(1)) if nm else None, "title": nm.group(2) if nm else t, "start": i})
        for k, s in enumerate(secs):
            s["end"] = secs[k + 1]["start"] if k + 1 < len(secs) else len(lines)
        _prog.update(mtime=mtime, secs=secs, lines=lines)
    return _prog["secs"]


def t_progress(a, ctx):
    secs = progress_sections()
    if not secs:
        raise ToolError("PROGRESS.md not found or has no '## ' sections")
    lines = _prog["lines"]
    def label(s, with_title=False):
        if s["num"] is not None:
            return f"§{s['num']}" + (f" {clip(s['title'], 60)}" if with_title else "")
        return f"[{clip(s['title'], 60)}]"
    if a.get("section") is not None and str(a["section"]).strip():
        key = str(a["section"]).strip().lstrip("§")
        if key.isdigit():
            hit = [s for s in secs if s["num"] == int(key)]
        else:
            hit = [s for s in secs if key.lower() in s["title"].lower()]
        if not hit:
            raise ToolError(f"no section '{key}'; progress() shows the latest and special ones")
        if len(hit) > 1:
            return "several match, pick one:\n" + "\n".join(f"{label(s, True)} (L{s['start'] + 1})" for s in hit[:15])
        s = hit[0]
        text = "\n".join(lines[s["start"]:s["end"]])
        off = max(0, int(a.get("offset", 0)))
        cap = max(500, min(int(a.get("max_chars", 6000)), 30000))
        chunk = text[off:off + cap]
        more = len(text) - off - len(chunk)
        tail = f"\n… {more} more chars; progress(section={key!r}, offset={off + len(chunk)})" if more > 0 else ""
        return f"{label(s)} L{s['start'] + 1}-{s['end']} ({len(text)} chars)\n{chunk}{tail}"
    if a.get("query"):
        try:
            rx = re.compile(a["query"], re.I)
        except re.error:
            rx = re.compile(re.escape(a["query"]), re.I)
        by = {}
        for k, s in enumerate(secs):
            for i in range(s["start"], s["end"]):
                if rx.search(lines[i]):
                    by.setdefault(k, []).append(i)
        if not by:
            return f"no match for /{a['query']}/"
        order = sorted(by, key=lambda k: (-len(by[k]), -k))[:12]
        out = [f"{sum(len(v) for v in by.values())} lines in {len(by)} sections (top {len(order)} by hits):"]
        for k in sorted(order):
            s = secs[k]
            out.append(f"{label(s, True)} — {len(by[k])} hits")
            for i in by[k][:2]:
                m = rx.search(lines[i])
                lo = max(0, m.start() - 50)
                out.append(f"   L{i + 1}: …{clip(lines[i][lo:lo + 130], 130)}")
        out.append("progress(section=N) reads one")
        return "\n".join(out)
    n = max(1, min(int(a.get("recent", 8)), 40))
    nums = [s for s in secs if s["num"] is not None]
    out = [f"PROGRESS.md: {len(lines)} lines, {len(nums)} numbered sections. Latest:"]
    for s in nums[-n:]:
        out.append(f"§{s['num']} {clip(s['title'], 80)} ({s['end'] - s['start']}L)")
    special = [s for s in secs if s["num"] is None]
    out.append("Other: " + "; ".join(f"{s['title']} (L{s['start'] + 1})" for s in special))
    out.append("progress(section=N|title-words) reads one; progress(query=regex) searches")
    return "\n".join(out)


ITEM = re.compile(r"^(\s*)(pub(?:\([^)]*\))?\s+)?((?:(?:unsafe|const|async|extern\s+\"[^\"]*\")\s+)*)(fn|struct|enum|trait|type|mod|const|static|union|impl|macro_rules!)\b")
SKIP_DIRS = {"target", ".git", "build"}


def outline_file(path, allp, want_docs, budget):
    items, hidden = [], 0
    try:
        lines = path.read_text(errors="replace").splitlines()
    except OSError:
        return items, 0, 0
    header = ""
    for ln in lines[:8]:
        if ln.startswith("//!"):
            header = clip(ln[3:], 90)
            break
    for i, ln in enumerate(lines):
        m = ITEM.match(ln)
        if not m or ln.lstrip().startswith("//"):
            continue
        indent, pub, _, kind = m.groups()
        if kind == "mod" and ln.rstrip().endswith(";") and not pub and not allp:
            continue
        if not (pub or allp or kind in ("impl", "trait") or (kind == "fn" and "main" in ln and not indent)):
            hidden += 1
            continue
        sig = ln.strip()
        j = i
        while not re.search(r"[{;]\s*(//.*)?$|=\s*[^=]|\)\s*(->[^{]*)?$", sig) and j < i + 4 and j + 1 < len(lines):
            j += 1
            sig += " " + lines[j].strip()
        sig = re.split(r"\s*(?:\{|;|\bwhere\b)", sig, maxsplit=1)[0]
        if kind in ("const", "static"):
            sig = sig.split("=")[0].strip()
        doc = ""
        if want_docs:
            k = i - 1
            while k >= 0 and (lines[k].strip().startswith("#[") or not lines[k].strip()):
                k -= 1
            if k >= 0 and lines[k].strip().startswith("///"):
                while k - 1 >= 0 and lines[k - 1].strip().startswith("///"):
                    k -= 1
                doc = " // " + clip(lines[k].strip()[3:], 80)
        depth = " " * min(len(indent) // 4, 3)
        items.append(f"{depth}L{i + 1} {clip(sig, 120)}{doc}")
        if len(items) >= budget:
            break
    return items, len(lines), hidden


def t_outline(a, ctx):
    rawp = a.get("path")
    if not rawp:
        raise ToolError("path is required, e.g. 'render/src/lib.rs' or 'user/ui'")
    p = (ROOT / rawp).resolve()
    if ROOT.resolve() not in (p, *p.parents) or not p.exists():
        raise ToolError(f"'{rawp}' is not inside the project or doesn't exist")
    files = [p] if p.is_file() else sorted(f for f in p.rglob("*.rs") if not (set(f.relative_to(p).parts) & SKIP_DIRS))
    if not files:
        raise ToolError(f"no .rs files under {rawp}")
    cap = max(20, min(int(a.get("max", 150)), 600))
    out, used, hidden = [], 0, 0
    for f in files:
        items, n, h = outline_file(f, bool(a.get("all")), bool(a.get("docs")), cap - used)
        hidden += h
        if not items and len(files) > 1:
            continue
        out.append(f"{rel(f)} ({n}L)")
        out += items
        used += len(items)
        if used >= cap:
            out.append(f"… capped at {cap} items; narrow path or raise max")
            break
    if hidden and not a.get("all"):
        out.append(f"({hidden} private items hidden; all=true shows them)")
    return "\n".join(out) if out else f"{rawp}: no public items (all=true shows private)"


TOOLS = [
    {"name": "overview", "fn": t_overview, "ro": True,
     "description": "One-call orientation: git branch/changes, whether the ISO is stale, recent jobs, latest PROGRESS entry. Start here.",
     "schema": {"type": "object", "properties": {}}},
    {"name": "map", "fn": t_map, "ro": True,
     "description": "Workspace crates: path, name, lines of code, one-line purpose. Optional filter substring.",
     "schema": {"type": "object", "properties": {"filter": {"type": "string"}}}},
    {"name": "targets", "fn": t_targets, "ro": True,
     "description": "Runnable ./corrode targets with one-line descriptions (build vs *-test boot tests). Optional query substring.",
     "schema": {"type": "object", "properties": {"query": {"type": "string"}}}},
    {"name": "run", "fn": t_run, "ro": False,
     "description": "Run ./corrode target(s) in the container and return a digest: errors with file:line, warnings, unit-test totals and failures, PASS/FAIL checks, serial summary, screenshots written. Not raw output; use log for that. Identical passing runs with no source change since are served from cache. One build at a time; extra jobs queue.",
     "schema": {"type": "object", "properties": {
         "target": {"type": "string", "description": "e.g. check, clippy, test, iso, boot-test, lock-test"},
         "targets": {"type": "array", "items": {"type": "string"}, "description": "several, run in order; one line each if they pass"},
         "env": {"type": "object", "description": "knobs, e.g. {\"GPU\":\"virtio\",\"CPUS\":\"1\"}; see targets for the list"},
         "wait": {"type": "integer", "description": "seconds to wait before returning a running job id (default 240)"},
         "force": {"type": "boolean", "description": "skip the cache"},
         "stop_on_fail": {"type": "boolean"},
         "timeout": {"type": "integer", "description": "kill after N seconds (default 900; 1800 for iso)"}}}},
    {"name": "job", "fn": t_job, "ro": False,
     "description": "No id: list recent jobs. With id: show result, optionally wait=N seconds for a running job, or cancel=true.",
     "schema": {"type": "object", "properties": {"id": {"type": "string"}, "wait": {"type": "integer"}, "cancel": {"type": "boolean"}}}},
    {"name": "log", "fn": t_log, "ro": True,
     "description": "Read a job's raw output or build/serial.log (job='serial'; default last job). Default: last 40 lines. grep=regex (+context) finds things; from/lines or head page through. Output is capped.",
     "schema": {"type": "object", "properties": {
         "job": {"type": "string", "description": "j7 | last | serial"},
         "grep": {"type": "string"}, "context": {"type": "integer"}, "max_matches": {"type": "integer"},
         "tail": {"type": "integer"}, "head": {"type": "integer"},
         "from": {"type": "integer", "description": "1-based start line"}, "lines": {"type": "integer"},
         "max_chars": {"type": "integer"}}}},
    {"name": "shot", "fn": t_shot, "ro": True,
     "description": "View a build/ screenshot (name without .png), downscaled to 640px wide by default to save tokens. crop=[x,y,w,h] in full-res pixels zooms in. against=other-name shows what changed (side by side, cropped to the diff). No name: list images.",
     "schema": {"type": "object", "properties": {
         "name": {"type": "string"}, "crop": {"type": "array", "items": {"type": "integer"}},
         "width": {"type": "integer"}, "against": {"type": "string"}, "threshold": {"type": "integer"}}}},
    {"name": "progress", "fn": t_progress, "ro": True,
     "description": "Navigate PROGRESS.md (4k lines). No args: latest sections + special headings. section=N or title words reads one (paged). query=regex finds sections.",
     "schema": {"type": "object", "properties": {
         "section": {"type": ["integer", "string"]}, "query": {"type": "string"}, "recent": {"type": "integer"},
         "offset": {"type": "integer"}, "max_chars": {"type": "integer"}}}},
    {"name": "outline", "fn": t_outline, "ro": True,
     "description": "Signatures with line numbers for a Rust file or a crate dir (pub items, impls, traits). Cheaper than reading; then Read the lines you need. all=true includes private; docs=true adds first doc line.",
     "schema": {"type": "object", "properties": {
         "path": {"type": "string"}, "all": {"type": "boolean"}, "docs": {"type": "boolean"}, "max": {"type": "integer"}},
         "required": ["path"]}},
]
BY_NAME = {t["name"]: t for t in TOOLS}


# --------------------------------------------------------------------------- JSON-RPC

OUT_LOCK = threading.Lock()


def send(obj):
    data = json.dumps(obj, separators=(",", ":"), ensure_ascii=False)
    with OUT_LOCK:
        sys.stdout.write(data + "\n")
        sys.stdout.flush()


class Ctx:
    def __init__(self, token):
        self.token = token

    def progress(self, n, message):
        if self.token is not None:
            send({"jsonrpc": "2.0", "method": "notifications/progress",
                  "params": {"progressToken": self.token, "progress": n, "message": message}})


def call_tool(params):
    name = params.get("name")
    tool = BY_NAME.get(name)
    if not tool:
        return {"content": [{"type": "text", "text": f"unknown tool '{name}'; tools: {', '.join(BY_NAME)}"}], "isError": True}
    ctx = Ctx((params.get("_meta") or {}).get("progressToken"))
    try:
        res = tool["fn"](params.get("arguments") or {}, ctx)
        content = res if isinstance(res, list) else [{"type": "text", "text": res}]
        return {"content": content}
    except ToolError as e:
        return {"content": [{"type": "text", "text": str(e)}], "isError": True}
    except (ValueError, TypeError) as e:
        return {"content": [{"type": "text", "text": f"bad arguments: {e}"}], "isError": True}
    except Exception as e:  # keep the server alive; say what broke
        return {"content": [{"type": "text", "text": f"internal error in {name}: {e!r}"}], "isError": True}


def handle(msg):
    mid, method, params = msg.get("id"), msg.get("method"), msg.get("params") or {}
    if method == "initialize":
        want = params.get("protocolVersion")
        ver = want if want in PROTOCOLS else PROTOCOLS[0]
        result = {"protocolVersion": ver, "capabilities": {"tools": {"listChanged": False}},
                  "serverInfo": SERVER_INFO, "instructions": INSTRUCTIONS}
    elif method == "ping":
        result = {}
    elif method == "tools/list":
        result = {"tools": [{"name": t["name"], "description": t["description"], "inputSchema": t["schema"],
                             "annotations": {"readOnlyHint": t["ro"], "openWorldHint": False}} for t in TOOLS]}
    elif method == "tools/call":
        result = call_tool(params)
    elif mid is None:
        return  # notification we don't care about
    else:
        send({"jsonrpc": "2.0", "id": mid, "error": {"code": -32601, "message": f"method not found: {method}"}})
        return
    if mid is not None:
        send({"jsonrpc": "2.0", "id": mid, "result": result})


def shutdown(exit_after=True):
    """The client went away: don't leave containers running behind it."""
    for j in list(JOBS.values()):
        if j["status"] is None:
            j["cancelled"] = True
            kill_job(j)
    if exit_after:
        os._exit(0)


def main():
    signal.signal(signal.SIGTERM, lambda *_: shutdown())
    signal.signal(signal.SIGINT, lambda *_: shutdown())
    pool = ThreadPoolExecutor(max_workers=8)
    for raw in sys.stdin:
        raw = raw.strip()
        if not raw:
            continue
        try:
            msg = json.loads(raw)
        except ValueError:
            send({"jsonrpc": "2.0", "id": None, "error": {"code": -32700, "message": "parse error"}})
            continue
        if isinstance(msg, dict):
            # tools/call can block for minutes; everything else is instant. Don't stall the reader.
            if msg.get("method") == "tools/call":
                pool.submit(handle, msg)
            else:
                handle(msg)
    shutdown(exit_after=False)


if __name__ == "__main__":
    main()
