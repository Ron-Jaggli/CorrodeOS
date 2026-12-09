//! Driver-agnostic 3D GPU broker and boot self-test.
//!
//! Probes the active display/GPU driver endpoint (`driver_endpoint`) via
//! `corrode_abi::gpu3d::QUERY_CAPS`. When 3D acceleration is present, starts a
//! narrow capability-gating kernel broker (`gpu3d-broker`) that allows only
//! `gpu3d` labels (`140..=145`), enforces per-client context ownership, and
//! strips `GRANT` before forwarding client shmem / target surfaces to the
//! ring-3 GPU driver.

use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use corrode_abi::{gpu3d, STATUS_OK};

use crate::cap::{self, Object, Rights};
use crate::{ipc, memory, modules, println, surface, task, time, windows};

const GPU3D_ENDPOINT: cap::CapPtr = 50;
const GPU3D_TEST_SURFACE: cap::CapPtr = 52;

/// Where `grants` keeps its copy of the 3D broker endpoint.
pub const GRANTS_SLOT: cap::CapPtr = 4;

const BROKER_SERVE: cap::CapPtr = 0;
const BROKER_REPLY: cap::CapPtr = 1;
const BROKER_DRIVER: cap::CapPtr = 2;
const BROKER_INCOMING: cap::CapPtr = 3;
const BROKER_FORWARD: cap::CapPtr = 4;

static RUNNING: AtomicBool = AtomicBool::new(false);

pub fn running() -> bool {
    RUNNING.load(Ordering::Acquire)
}

/// Grant a send-only handle to the 3D broker (`Rights::WRITE`, without `GRANT`)
/// into `slot` of `task` when 3D hardware acceleration is active.
pub fn grant_to(task: usize, slot: cap::CapPtr) -> bool {
    running() && cap::grant(task, GPU3D_ENDPOINT, slot, Rights::WRITE).is_ok()
}

fn call_driver(driver_endpoint: cap::CapPtr, label: u64, words: [u64; 4]) -> Option<[u64; 4]> {
    let ans = ipc::call(driver_endpoint, ipc::Message { label, words }, None, None).ok()?;
    Some(ans.message.words)
}

fn unpack_name(w1: [u64; 4], w2: [u64; 4], len: usize) -> [u8; gpu3d::ADAPTER_NAME_MAX] {
    let mut out = [0u8; gpu3d::ADAPTER_NAME_MAX];
    for (i, w) in w1.iter().chain(w2.iter()).enumerate() {
        out[i * 8..(i + 1) * 8].copy_from_slice(&w.to_le_bytes());
    }
    let clamped = len.min(out.len());
    out[clamped..].fill(0);
    out
}

extern "C" fn broker_service() {
    let mut owners: [Option<usize>; 8] = [None; 8];

    loop {
        let Ok(received) = ipc::recv(BROKER_SERVE, Some(BROKER_INCOMING), Some(BROKER_REPLY)) else {
            return;
        };
        let from = received.from;
        let msg = received.message;
        let words = match msg.label {
            gpu3d::QUERY_CAPS => {
                if msg.words[0] != 0 {
                    let valid = usize::try_from(msg.words[0])
                        .ok()
                        .and_then(|c| c.checked_sub(1))
                        .and_then(|idx| owners.get(idx).copied())
                        .flatten()
                        == Some(from);
                    if !valid {
                        [gpu3d::status::BAD_CTX, 0, 0, 0]
                    } else {
                        forward_plain(msg)
                    }
                } else {
                    forward_plain(msg)
                }
            }
            gpu3d::OPEN_CTX => {
                let forwarded = match cap::memory_of(BROKER_INCOMING, Rights::READ_WRITE) {
                    Ok((mem_idx, _)) => {
                        if cap::issue(BROKER_FORWARD, Object::Memory(memory::hold(mem_idx)), Rights::ALL)
                            .is_ok()
                        {
                            ipc::call(
                                BROKER_DRIVER,
                                msg,
                                Some((BROKER_FORWARD, Rights::READ_WRITE)),
                                None,
                            )
                            .map(|r| r.message.words)
                            .unwrap_or([gpu3d::status::DEVICE_LOST, 0, 0, 0])
                        } else {
                            [gpu3d::status::NO_MEMORY, 0, 0, 0]
                        }
                    }
                    Err(_) => [gpu3d::status::INVALID, 0, 0, 0],
                };
                if forwarded[0] == gpu3d::status::OK {
                    if let Some(slot) = usize::try_from(forwarded[1])
                        .ok()
                        .and_then(|c| c.checked_sub(1))
                        .filter(|idx| *idx < owners.len())
                    {
                        owners[slot] = Some(from);
                    }
                }
                forwarded
            }
            gpu3d::SUBMIT | gpu3d::WAIT_FENCE | gpu3d::CLOSE_CTX => {
                let slot = usize::try_from(msg.words[0]).ok().and_then(|c| c.checked_sub(1));
                if slot.and_then(|idx| owners.get(idx).copied()).flatten() != Some(from) {
                    [gpu3d::status::BAD_CTX, 0, 0, 0]
                } else {
                    let ans = forward_plain(msg);
                    if msg.label == gpu3d::CLOSE_CTX && ans[0] == gpu3d::status::OK {
                        if let Some(idx) = slot.filter(|i| *i < owners.len()) {
                            owners[idx] = None;
                        }
                    }
                    ans
                }
            }
            gpu3d::PRESENT_SURFACE => {
                let slot = usize::try_from(msg.words[0]).ok().and_then(|c| c.checked_sub(1));
                if slot.and_then(|idx| owners.get(idx).copied()).flatten() != Some(from) {
                    [gpu3d::status::BAD_CTX, 0, 0, 0]
                } else {
                    let surf_idx = cap::surface_of(BROKER_INCOMING, Rights::READ_WRITE)
                        .map(|(s, _)| s)
                        .ok()
                        .or_else(|| {
                            cap::window_of(BROKER_INCOMING, Rights::READ_WRITE)
                                .ok()
                                .and_then(|(win_idx, _)| windows::surface_of(win_idx))
                        });
                    match surf_idx {
                        Some(idx) => {
                            if cap::issue(BROKER_FORWARD, Object::Surface(idx), Rights::ALL).is_ok() {
                                ipc::call(
                                    BROKER_DRIVER,
                                    msg,
                                    Some((BROKER_FORWARD, Rights::READ_WRITE)),
                                    None,
                                )
                                .map(|r| r.message.words)
                                .unwrap_or([gpu3d::status::DEVICE_LOST, 0, 0, 0])
                            } else {
                                [gpu3d::status::NO_MEMORY, 0, 0, 0]
                            }
                        }
                        None => [gpu3d::status::INVALID, 0, 0, 0],
                    }
                }
            }
            _ => [gpu3d::status::INVALID, 0, 0, 0],
        };

        let _ = cap::delete(BROKER_FORWARD);
        let _ = cap::delete(BROKER_INCOMING);
        let _ = ipc::reply(
            BROKER_REPLY,
            ipc::Message {
                label: STATUS_OK,
                words,
            },
            None,
        );
    }
}

fn forward_plain(msg: ipc::Message) -> [u64; 4] {
    ipc::call(BROKER_DRIVER, msg, None, None)
        .map(|r| r.message.words)
        .unwrap_or([gpu3d::status::DEVICE_LOST, 0, 0, 0])
}

/// Probe `driver_endpoint` for `gpu3d` support and, if available, start the
/// broker, expose it to `grants`, and run the ring-3 `gpu3d-test` verification.
pub fn start(driver_endpoint: cap::CapPtr, grants_task: Option<usize>) -> bool {
    let Some(caps0) = call_driver(driver_endpoint, gpu3d::QUERY_CAPS, [0, 0, 0, 0]) else {
        println!("gpu3d      : driver did not answer QUERY_CAPS");
        return false;
    };
    if caps0[0] != gpu3d::status::OK {
        println!("gpu3d      : driver reports no 3D acceleration (2D mode)");
        return false;
    }

    let caps_mask = caps0[1];
    let vram_mib = caps0[2];
    let name_len = caps0[3] as usize;
    let w1 = call_driver(driver_endpoint, gpu3d::QUERY_CAPS, [0, 1, 0, 0]).unwrap_or([0; 4]);
    let w2 = call_driver(driver_endpoint, gpu3d::QUERY_CAPS, [0, 2, 0, 0]).unwrap_or([0; 4]);
    let name_buf = unpack_name(w1, w2, name_len);
    let name = core::str::from_utf8(&name_buf[..name_len.min(gpu3d::ADAPTER_NAME_MAX)]).unwrap_or("");
    println!(
        "gpu3d      : {} ({} MiB VRAM, caps {:#x})",
        name, vram_mib, caps_mask
    );
    crate::check(
        "gpu3d",
        "hardware 3D adapter reported via gpu3d ABI",
        !name.is_empty() && vram_mib > 0,
    );

    if cap::mint(
        0,
        GPU3D_ENDPOINT,
        Object::Endpoint(ipc::Endpoint::new()),
        Rights::ALL,
    )
    .is_err()
    {
        return false;
    }

    let Some(broker) = task::spawn("gpu3d-broker", broker_service) else {
        crate::check("gpu3d", "spawn gpu3d broker task", false);
        return false;
    };
    let ok = cap::grant(broker, GPU3D_ENDPOINT, BROKER_SERVE, Rights::READ).is_ok()
        && cap::grant(broker, driver_endpoint, BROKER_DRIVER, Rights::WRITE).is_ok();
    if !ok {
        crate::check("gpu3d", "grant broker capabilities", false);
        return false;
    }

    if let Some(grants) = grants_task {
        let _ = cap::grant(grants, GPU3D_ENDPOINT, GRANTS_SLOT, Rights::WRITE_GRANT);
    }

    RUNNING.store(true, Ordering::Release);
    crate::start_all(&[Some(broker)]);

    run_gpu3d_test();
    true
}

fn run_gpu3d_test() {
    let Some(module) = modules::find("gpu3d-test") else {
        println!("gpu3d      : no gpu3d-test module loaded; skipping self-test");
        return;
    };
    let Some(surf_idx) = surface::create(64, 64) else {
        crate::check("gpu3d", "allocate 64x64 surface for gpu3d-test", false);
        return;
    };
    let minted = cap::mint(0, GPU3D_TEST_SURFACE, Object::Surface(surf_idx), Rights::ALL).is_ok();
    let Ok(client) = task::spawn_program("gpu3d-test", module.bytes) else {
        crate::check("gpu3d", "spawn ring-3 gpu3d-test", false);
        surface::retire(surf_idx);
        let _ = cap::delete(GPU3D_TEST_SURFACE);
        return;
    };

    let granted = minted
        && cap::grant(client, GPU3D_ENDPOINT, gpu3d::SERVICE, Rights::WRITE).is_ok()
        && cap::issue_to(
            client,
            gpu3d::POOL,
            Object::Pool(AtomicU64::new(1024)),
            Rights::READ_WRITE,
        )
        .is_ok()
        && cap::grant(client, crate::LOG_ENDPOINT, gpu3d::LOG, Rights::WRITE).is_ok()
        && cap::grant(client, GPU3D_TEST_SURFACE, gpu3d::SURFACE, Rights::ALL).is_ok();

    crate::check(
        "gpu3d",
        "gpu3d-test holds only its four capabilities",
        granted && cap::slots_used(client) == Some(4),
    );
    crate::start_all(&[Some(client)]);

    let deadline = time::now_ns() + 20_000_000_000;
    while task::state_of(client) != Some(task::State::Finished) && time::now_ns() < deadline {
        task::sleep_until(time::now_ns() + 10_000_000);
    }
    let finished = task::state_of(client) == Some(task::State::Finished);
    crate::check("gpu3d", "ring-3 gpu3d-test completed cleanly", finished);

    let mut pixels_ok = false;
    if let Some((ptr, w, h)) = surface::pixels(surf_idx) {
        if w == 64 && h == 64 {
            // SAFETY: kernel read-only surface mapping covers `w * h` u32s.
            let (center, corner) = unsafe {
                (
                    ptr.add(32 * 64 + 32).read_volatile(),
                    ptr.read_volatile(),
                )
            };
            let is_green =
                ((center >> 16) & 0xff) < 16 && ((center >> 8) & 0xff) > 240 && (center & 0xff) < 16;
            let is_red =
                ((corner >> 16) & 0xff) > 240 && ((corner >> 8) & 0xff) < 16 && (corner & 0xff) < 16;
            pixels_ok = is_green && is_red;
            if !pixels_ok {
                println!(
                    "gpu3d      : unexpected presented pixels corner={:#08x} center={:#08x}",
                    corner, center
                );
            }
        }
    }
    crate::check(
        "gpu3d",
        "ring-3 SPIR-V triangle rendered and presented onto surface",
        finished && pixels_ok,
    );

    surface::retire(surf_idx);
    let _ = cap::delete(GPU3D_TEST_SURFACE);
}
