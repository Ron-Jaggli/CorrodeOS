//! The network: a virtio network card, driven by a ring 3 task,
//! `virtio-net`, that holds its card, its queue memory, a heap, an endpoint
//! and the log, and nothing else. See `corrode_abi::net`.
//!
//! No card is the usual case, and fine: QEMU gives the guest one only when
//! it was asked to (`NET=1`). Without it nothing here starts, and the
//! grants service answers a `grant net` with why not.
//!
//! The endpoint the driver serves is not the terminal's to hold from the
//! start, or to be handed by anything but the person: the one send-only copy
//! the kernel keeps goes to the grants service, which puts it in the
//! terminal's own slot when, and only when, the person clicks Allow.

use core::sync::atomic::{AtomicBool, Ordering};

use corrode_abi::net;

use crate::cap::{self, Rights};
use crate::{ipc, memory, modules, pci, println, task};

/// The endpoint, in the kernel's capability space, kept; and a slot to put
/// each of the driver's other capabilities in on its way, then take back out.
/// 74 to 78 are clear of everything else the kernel keeps.
const NET_ENDPOINT: cap::CapPtr = 74;
const NET_TEMP: cap::CapPtr = 75;

/// Where the grants service keeps its copy of the endpoint, to give on.
pub const GRANTS_SLOT: cap::CapPtr = 3;

static RUNNING: AtomicBool = AtomicBool::new(false);

/// Whether a network service is running to be asked.
pub fn running() -> bool {
    RUNNING.load(Ordering::Acquire)
}

/// Mint `object` into the scratch slot, give it to `driver` at `at`, and
/// take the scratch slot's copy back out: the kernel keeps no authority over
/// the card it has no further use for.
fn give(driver: usize, at: usize, object: cap::Object, rights: Rights) -> bool {
    let given = cap::mint(0, NET_TEMP, object, Rights::ALL).is_ok()
        && cap::grant(driver, NET_TEMP, at, rights).is_ok();
    let _ = cap::delete(NET_TEMP);
    given
}

/// Find a virtio network card and start its driver. Says whether there is
/// one. `grants` is the grants service's task, to be given the endpoint.
pub fn start(grants: Option<usize>) -> bool {
    let Some((index, found)) = pci::find(|device| {
        device.header.vendor == corrode_abi::gpu::VIRTIO_VENDOR
            && matches!(device.header.device, net::VIRTIO_NET | net::VIRTIO_NET_TRANSITIONAL)
    }) else {
        println!("network    : no card -- the machine has no network");
        return false;
    };
    let Some(driver) = modules::find("virtio-net")
        .and_then(|module| task::spawn_program("virtio-net", module.bytes).ok())
    else {
        println!("network    : a card at {}, but no driver for it", found.address);
        return false;
    };
    let Some(queue) = memory::create(net::QUEUE_PAGES, false) else {
        println!("network    : no memory for the card's queues");
        return false;
    };

    let mut given = cap::mint(
        0,
        NET_ENDPOINT,
        cap::Object::Endpoint(ipc::Endpoint::new()),
        Rights::ALL,
    )
    .is_ok()
        && cap::grant(driver, NET_ENDPOINT, net::SERVE, Rights::READ).is_ok()
        && cap::grant(driver, crate::LOG_ENDPOINT, net::LOG, Rights::WRITE).is_ok()
        && give(driver, net::DEVICE, cap::Object::PciDevice(index), Rights::READ_WRITE)
        && give(driver, net::QUEUE, cap::Object::Memory(memory::hold(queue)), Rights::READ_WRITE);
    // The driver's heap is bought from a pool of its own, as an app's is.
    given &= cap::issue_to(
        driver,
        net::POOL,
        cap::Object::Pool(core::sync::atomic::AtomicU64::new(net::POOL_PAGES)),
        Rights::READ_WRITE,
    )
    .is_ok();
    let mut bars = 0;
    for bar in 0..6u8 {
        if let Some(region) = pci::region_of(index, bar) {
            given &= give(driver, net::BARS + bar as usize, cap::Object::DeviceMemory(region), Rights::READ_WRITE);
            bars += 1;
        }
    }
    crate::check(
        "network",
        "the driver holds its card, its memory, and nothing else",
        // The endpoint, the log, the card, the queues, the pool, and a BAR
        // apiece.
        given && cap::slots_used(driver) == Some(5 + bars),
    );
    if !given {
        return false;
    }
    // Only the grants service may hand the endpoint on, and only to send.
    if let Some(grants) = grants {
        if cap::grant(grants, NET_ENDPOINT, GRANTS_SLOT, Rights::WRITE_GRANT).is_err() {
            println!("network    : the grants service cannot reach the network; grant net will say so");
            return false;
        }
    }
    crate::start_all(&[Some(driver)]);
    println!("network    : a card at {}, driven in ring 3", found.address);
    RUNNING.store(true, Ordering::Release);
    true
}
