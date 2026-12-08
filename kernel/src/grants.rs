//! The grants service: the one place a program's ask for more authority is
//! answered, and only ever by the person.
//!
//! The terminal holds a send-only endpoint to this task
//! ([`corrode_abi::app::GRANTS`]) and nothing else that reaches it. It
//! asks for one of five things by number (`ps`, `kill ID`, `lspci`,
//! `dmesg`, `net`). The service looks up what that is, in its own table; checks
//! what it can without bothering the person (a task that may not be
//! stopped is refused with no prompt); puts a question to the person with
//! [`crate::prompt`], worded here from what the kernel knows of the caller;
//! and, only on a click on Allow, puts one capability in the caller's own
//! slot for it.
//!
//! What goes in is as small as the thing asked for: a READ-only report, or
//! a Task capability for the one task, with WRITE to stop it. Never GRANT,
//! so the terminal cannot pass it to anything else. Anything but Allow --
//! Deny, Escape, nobody there, nobody *able* to be there -- hands over
//! nothing, and the service checks that it did, and says so on the log.

use alloc::format;
use alloc::string::String;
use corrode_abi::{app, grants, report};

use crate::cap::{self, Object, Rights};
use crate::ipc;
use crate::prompt::{self, Decision, NotAsked};
use crate::task;

/// The service's capability to receive on, and the slot for a caller's
/// reply, as the other kernel services keep theirs.
const ENDPOINT: cap::CapPtr = 0;
const REPLY: cap::CapPtr = 1;

/// The slots a grant fills in the caller, in the order `app` names them.
const SLOTS: [usize; 6] = [
    app::GRANTED_TASKS,
    app::GRANTED_PCI,
    app::GRANTED_LOG,
    app::GRANTED_STOP,
    app::GRANTED_NET,
    app::GRANTED_GPU3D,
];

static GRANTS_TASK: core::sync::atomic::AtomicUsize =
    core::sync::atomic::AtomicUsize::new(usize::MAX);

pub fn set_task(id: usize) {
    GRANTS_TASK.store(id, Ordering::Release);
}

pub fn task_id() -> Option<usize> {
    let id = GRANTS_TASK.load(Ordering::Acquire);
    (id != usize::MAX).then_some(id)
}

/// What a number asked for is: the slot it goes in, what goes there, with
/// what rights, and what the person is shown.
struct Asked {
    slot: usize,
    source: Source,
    rights: Rights,
    what: String,
}

/// Where what is given comes from.
enum Source {
    /// An object made for the caller, here and now.
    New(Object),
    /// Authority that already exists and is only passed on, narrowed -- the
    /// network's endpoint -- from this slot of the service's own space.
    Held(cap::CapPtr),
}

fn lookup(what: u64, target: u64) -> Result<Asked, u64> {
    Ok(match what {
        grants::PS => Asked {
            slot: app::GRANTED_TASKS,
            source: Source::New(Object::Report(report::TASKS)),
            rights: Rights::READ,
            what: String::from("list the running tasks"),
        },
        grants::LSPCI => Asked {
            slot: app::GRANTED_PCI,
            source: Source::New(Object::Report(report::PCI)),
            rights: Rights::READ,
            what: String::from("list the PCI devices"),
        },
        grants::DMESG => Asked {
            slot: app::GRANTED_LOG,
            source: Source::New(Object::Report(report::LOG)),
            rights: Rights::READ,
            what: String::from("read the kernel's log"),
        },
        grants::KILL => {
            let id = usize::try_from(target).map_err(|_| grants::NOT_ALLOWED)?;
            // Said before the person is asked: a task that may not be
            // stopped is not a question to put to them.
            if !task::stoppable(id) {
                return Err(grants::NOT_ALLOWED);
            }
            Asked {
                slot: app::GRANTED_STOP,
                source: Source::New(Object::Task(id)),
                rights: Rights::READ_WRITE,
                what: format!("stop task {id} ({})", task::name_of(id).unwrap_or("?")),
            }
        }
        grants::NET => {
            // Said before the person is asked: there is nothing to allow
            // if there is no network to reach.
            if !crate::net::running() {
                return Err(grants::NO_NETWORK);
            }
            Asked {
                slot: app::GRANTED_NET,
                source: Source::Held(crate::net::GRANTS_SLOT),
                rights: Rights::WRITE,
                what: String::from("use the network: look up names, ping, and fetch web pages"),
            }
        }
        grants::GPU3D => {
            if !crate::gpu3d::running() {
                return Err(grants::NO_GPU3D);
            }
            Asked {
                slot: app::GRANTED_GPU3D,
                source: Source::Held(crate::gpu3d::GRANTS_SLOT),
                rights: Rights::WRITE,
                what: String::from("use 3D GPU acceleration"),
            }
        }
        _ => return Err(grants::UNKNOWN),
    })
}

/// How many of the caller's grant slots are filled.
fn held(task_id: usize) -> usize {
    task::with_cspace(task_id, |cspace| {
        SLOTS.iter().filter(|slot| cspace.get(**slot).is_ok()).count()
    })
    .unwrap_or(0)
}

fn handle(from: usize, message: ipc::Message) -> u64 {
    if message.label != grants::ASK {
        return grants::UNKNOWN;
    }
    let program = task::name_of(from).unwrap_or("?");
    let asked = match lookup(message.words[0], message.words[1]) {
        Ok(asked) => asked,
        Err(status) => {
            crate::println!("grants     : {program} (task {from}) asked for {} {}: refused, no prompt", message.words[0], message.words[1]);
            return status;
        }
    };
    // Already held: say so; revoking is the holder's to do.
    if task::with_cspace(from, |cspace| cspace.get(asked.slot).is_ok()) == Some(true) {
        return grants::HELD;
    }
    let before = held(from);
    let who = prompt::describe(program, from);
    crate::println!("grants     : {program} (task {from}) asks to {}", asked.what);
    let status = match prompt::ask(who, asked.what.clone()) {
        Err(NotAsked::Busy) => grants::BUSY,
        Err(NotAsked::Unavailable) => grants::UNAVAILABLE,
        Ok(Decision::Allow) => {
            // The task it was for may have ended while the person thought.
            let still = match asked.source {
                Source::New(Object::Task(id)) => task::stoppable(id),
                _ => true,
            };
            if !still {
                grants::NOT_ALLOWED
            } else if match asked.source {
                // Passed on from what this service holds, narrowed to what
                // was asked: to send, and not to pass on.
                Source::Held(held) => cap::grant(from, held, asked.slot, asked.rights).is_ok(),
                Source::New(object) => cap::issue_to(from, asked.slot, object, asked.rights).is_ok(),
            } {
                crate::println!(
                    "grants     : allowed: {program} (task {from}) may {}, without the right to pass it on",
                    asked.what
                );
                return grants::GRANTED;
            } else {
                grants::HELD
            }
        }
        Ok(Decision::Deny) => grants::DENIED,
        Ok(Decision::TimedOut) => grants::TIMED_OUT,
        Ok(Decision::Failed) => grants::UNAVAILABLE,
    };
    // Not allowed. What the caller holds must be what it held.
    let after = held(from);
    if after == before {
        crate::println!(
            "grants     : refused (status {status}): {program} (task {from}) was handed nothing"
        );
    } else {
        crate::println!(
            "grants     : BUG: refused (status {status}) but {program} (task {from}) holds {after} grants, not {before}"
        );
    }
    status
}

/// The service: a kernel task, with the endpoint to receive on in slot 0.
pub extern "C" fn service() {
    loop {
        let Ok(received) = ipc::recv(ENDPOINT, None, Some(REPLY)) else {
            return;
        };
        let status = handle(received.from, received.message);
        let _ = ipc::reply(
            REPLY,
            ipc::Message {
                label: grants::ANSWER,
                words: [status, 0, 0, 0],
            },
            None,
        );
    }
}

// ---- Boot checks -------------------------------------------------------

use core::sync::atomic::{AtomicU64, Ordering};

/// The statuses the check client was answered with, and how many grants it
/// held after each. `u64::MAX` until it has been.
const ASKS: [(u64, u64); 4] = [
    (grants::PS, 0),
    (grants::DMESG, 0),
    (grants::KILL, 0),
    (grants::KILL, 9999),
];
static STATUS: [AtomicU64; 4] = [const { AtomicU64::new(u64::MAX) }; 4];
static HELD: [AtomicU64; 4] = [const { AtomicU64::new(u64::MAX) }; 4];

/// A client with nothing but the right to ask, as the terminal has: it
/// asks, and counts what it holds afterwards.
extern "C" fn client() {
    for (n, (what, target)) in ASKS.iter().enumerate() {
        let answer = ipc::call(
            0,
            ipc::Message {
                label: grants::ASK,
                words: [*what, *target, 0, 0],
            },
            None,
            None,
        );
        let status = answer.map_or(u64::MAX - 1, |answer| answer.message.words[0]);
        let mine = task::current_id().unwrap_or(0);
        // What it holds first: the checker waits on the status.
        HELD[n].store(held(mine) as u64, Ordering::SeqCst);
        STATUS[n].store(status, Ordering::SeqCst);
    }
}

fn grants_check(name: &str, ok: bool) {
    crate::check("grants", name, ok);
}

/// Prove, before the desktop is up to ask anybody anything, what a refused
/// grant is: no capability, whatever the reason it was refused. Called once
/// the service is running.
pub fn checks(endpoint: cap::CapPtr) {
    // The prompt's layout: always in the card, never overlapping, and not
    // always in the same place.
    let mut inside = true;
    let mut apart = true;
    let mut places = alloc::collections::BTreeSet::new();
    let mut seed = 0x1234_5678_9abc_def0u64;
    for _ in 0..2000 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let (card, allow, deny) = prompt::layout((1024, 768), seed);
        let within = |r: corrode_render::Rect| {
            r.x >= card.x
                && r.y >= card.y
                && r.x + r.width as i32 <= card.x + card.width as i32
                && r.y + r.height as i32 <= card.y + card.height as i32
        };
        inside &= within(allow) && within(deny);
        apart &= allow.x + allow.width as i32 <= deny.x || deny.x + deny.width as i32 <= allow.x;
        places.insert((allow.x, allow.y));
    }
    grants_check("the prompt's buttons are in the card, apart", inside && apart);
    grants_check("and Allow is not always in the same place", places.len() > 50);

    // What may be stopped: not a kernel task, not one that is not there.
    grants_check(
        "kill is refused for kernel tasks and for no task",
        !task::stoppable(0) && !task::stoppable(usize::MAX) && !task::stoppable(100_000),
    );

    // The reports say true things.
    let tasks = crate::report::text(report::TASKS);
    let log = crate::report::text(report::LOG);
    let pci = crate::report::text(report::PCI);
    grants_check(
        "the task report lists this service by name",
        core::str::from_utf8(&tasks).is_ok_and(|text| text.starts_with("ID  NAME") && text.contains("  grants  ")),
    );
    grants_check(
        "the log report holds what the kernel printed",
        core::str::from_utf8(&log).is_ok_and(|text| text.contains("PASS") && text.lines().count() > 20),
    );
    grants_check(
        "the PCI report has a function a line",
        core::str::from_utf8(&pci).is_ok_and(|text| text.lines().next().is_some_and(|line| line.contains(':'))),
    );

    // Refusals. The client holds only the right to ask.
    let Some(id) = task::spawn("grants-ask", client) else {
        grants_check("start a client that only asks", false);
        return;
    };
    let given = cap::grant(id, endpoint, 0, Rights::WRITE).is_ok();
    crate::start_all(&[Some(id)]);
    let deadline = crate::time::now_ns() + 3_000_000_000;
    while STATUS[3].load(Ordering::SeqCst) == u64::MAX && crate::time::now_ns() < deadline {
        task::sleep_until(crate::time::now_ns() + 10_000_000);
    }
    let status = |n: usize| STATUS[n].load(Ordering::SeqCst);
    let nothing = HELD.iter().all(|held| held.load(Ordering::SeqCst) == 0);
    grants_check("give a client the right to ask, and no more", given);
    grants_check(
        "a grant nobody can answer is refused, not given",
        status(0) == grants::UNAVAILABLE && status(1) == grants::UNAVAILABLE,
    );
    grants_check(
        "a kill of a task that may not be stopped is refused",
        status(2) == grants::NOT_ALLOWED && status(3) == grants::NOT_ALLOWED,
    );
    grants_check("and each refusal handed the client nothing", nothing);
}
