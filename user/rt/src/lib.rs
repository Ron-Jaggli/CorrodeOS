//! The ring 3 runtime: what a program has instead of a standard library.
//!
//! A Corrode program is a `no_std` binary that starts at `_start` holding
//! whatever capabilities its parent put in its capability space, and
//! nothing else. This crate is the small amount of code every such program
//! would otherwise write for itself:
//!
//! * [`sys`] -- the system call instruction, once, with the register
//!   convention in one place;
//! * the calls themselves as functions that take slots and return `Result`;
//! * [`device`] -- a device's configuration space, registers and interrupt,
//!   for a driver;
//! * [`log`] -- `println!`, for a program that was given somewhere to print;
//! * the entry point and the panic handler.
//!
//! There is no allocator. A driver's memory is its stack, its statics, and
//! whatever it maps through a capability.
//!
//! # No ambient anything
//!
//! Every function here takes a slot number. That is not ceremony: it is the
//! whole model showing through. There is no `open`, no global namespace, no
//! "the console". A program that was handed nothing can call everything in
//! this crate and every call will fail the same way.

#![no_std]

pub use corrode_abi as abi;
pub use corrode_pci as pci;

pub mod device;
pub mod heap;
pub mod log;
pub mod sys;
pub mod win;

use abi::error;

/// Why a system call failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// No capability in that slot.
    Empty,
    OutOfRange,
    Occupied,
    /// Held, but without the rights the operation needs.
    InsufficientRights,
    /// Held, but pointing at the wrong kind of object.
    WrongType,
    NoSuchTask,
    Stale,
    Refused,
    NoSpace,
    /// The capability is good and the request is not.
    Invalid,
    /// A sealed message that does not check out.
    Forged,
    /// The secure core is not there to ask.
    Unavailable,
    /// A call with a deadline ([`call_until`]) was not answered by then.
    TimedOut,
    /// The kernel does not have that system call.
    BadSyscall,
    /// A status this runtime was built before.
    Unknown(u64),
}

impl Error {
    /// The number the kernel reported, for passing on in a message.
    pub fn code(self) -> u64 {
        match self {
            Error::Empty => error::EMPTY,
            Error::OutOfRange => error::OUT_OF_RANGE,
            Error::Occupied => error::OCCUPIED,
            Error::InsufficientRights => error::INSUFFICIENT_RIGHTS,
            Error::WrongType => error::WRONG_TYPE,
            Error::NoSuchTask => error::NO_SUCH_TASK,
            Error::Stale => error::STALE,
            Error::Refused => error::REFUSED,
            Error::NoSpace => error::NO_SPACE,
            Error::Invalid => error::INVALID,
            Error::Forged => error::FORGED,
            Error::Unavailable => error::UNAVAILABLE,
            Error::TimedOut => error::TIMED_OUT,
            Error::BadSyscall => abi::STATUS_BAD_SYSCALL,
            Error::Unknown(code) => code,
        }
    }
}

pub type Result<T> = core::result::Result<T, Error>;

/// The status of a result as the number it crossed the boundary as: zero
/// for success. For a program reporting on itself in a message.
pub fn status<T>(result: &Result<T>) -> u64 {
    match result {
        Ok(_) => abi::STATUS_OK,
        Err(error) => error.code(),
    }
}

fn check(status: u64) -> Result<()> {
    Err(match status {
        abi::STATUS_OK => return Ok(()),
        error::EMPTY => Error::Empty,
        error::OUT_OF_RANGE => Error::OutOfRange,
        error::OCCUPIED => Error::Occupied,
        error::INSUFFICIENT_RIGHTS => Error::InsufficientRights,
        error::WRONG_TYPE => Error::WrongType,
        error::NO_SUCH_TASK => Error::NoSuchTask,
        error::STALE => Error::Stale,
        error::REFUSED => Error::Refused,
        error::NO_SPACE => Error::NoSpace,
        error::INVALID => Error::Invalid,
        error::FORGED => Error::Forged,
        error::UNAVAILABLE => Error::Unavailable,
        error::TIMED_OUT => Error::TimedOut,
        abi::STATUS_BAD_SYSCALL => Error::BadSyscall,
        other => Error::Unknown(other),
    })
}

/// A message: a label and four words, by value. It is never a pointer into
/// anybody's memory, which is why it can cross the boundary in registers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Message {
    pub label: u64,
    pub words: [u64; 4],
}

impl Message {
    pub const fn new(label: u64, words: [u64; 4]) -> Self {
        Self { label, words }
    }

    fn args(&self, slot: usize) -> sys::Args {
        sys::Args {
            rdi: slot as u64,
            rsi: self.label,
            rdx: self.words[0],
            r10: self.words[1],
            r8: self.words[2],
            r9: self.words[3],
            ..sys::Args::NONE
        }
    }
}

/// What a receive, or the answer to a call, produced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Received {
    /// The sender's task id, or [`abi::FROM_HARDWARE`]. Information, not
    /// authority.
    pub from: u64,
    pub message: Message,
}

impl Received {
    fn from_registers(out: &sys::Out) -> Self {
        Received {
            from: out.rdi,
            message: Message {
                label: out.rsi,
                words: [out.rdx, out.r10, out.r8, out.r9],
            },
        }
    }
}

fn slot_or_none(slot: Option<usize>) -> u64 {
    slot.map_or(abi::NO_SLOT, |slot| slot as u64)
}

/// Say that a rectangle of a surface or a window has been redrawn.
pub fn commit(slot: usize, x: i32, y: i32, width: u32, height: u32) -> Result<()> {
    let out = sys::call(
        abi::SYS_COMMIT,
        sys::Args {
            rdi: slot as u64,
            rsi: x as i64 as u64,
            rdx: y as i64 as u64,
            r10: width as u64,
            r8: height as u64,
            ..sys::Args::NONE
        },
    );
    check(out.rax)
}

/// Wait for the window in `slot` to have an event, or for the clock to read
/// `deadline`. `None` means the deadline came first.
pub fn wait(slot: usize, deadline: u64) -> Result<Option<Message>> {
    let out = sys::call(
        abi::SYS_WAIT,
        sys::Args {
            rdi: slot as u64,
            rsi: deadline,
            ..sys::Args::NONE
        },
    );
    check(out.rax)?;
    Ok((out.rsi != 0).then_some(Message {
        label: out.rsi,
        words: [out.rdx, out.r10, out.r8, out.r9],
    }))
}

/// Nanoseconds since boot, by the monotonic clock.
pub fn now_ns() -> u64 {
    sys::call(abi::SYS_CLOCK, sys::Args::NONE).rdx
}

/// Sleep until the clock reads `deadline` nanoseconds. Returns at once if
/// it already has. Wakes within a scheduling tick -- ten milliseconds -- of
/// the deadline.
pub fn sleep_until(deadline: u64) {
    sys::call(
        abi::SYS_SLEEP,
        sys::Args {
            rdi: deadline,
            ..sys::Args::NONE
        },
    );
}

/// Sleep for `ns` nanoseconds from now.
pub fn sleep_ns(ns: u64) {
    sleep_until(now_ns().saturating_add(ns));
}

/// Give up the rest of this time slice.
pub fn yield_now() {
    sys::call(abi::SYS_YIELD, sys::Args::NONE);
}

/// Stop, for good.
pub fn exit() -> ! {
    exit_with(0)
}

/// End this task, saying `code`: what a Windows program's `ExitProcess`
/// gives, and the kernel passes on to whoever ran it.
pub fn exit_with(code: u32) -> ! {
    loop {
        sys::call(
            abi::SYS_EXIT,
            sys::Args {
                rdi: u64::from(code),
                ..sys::Args::NONE
            },
        );
        // Only reached on a kernel with no such call. Still never return:
        // there is nothing under `_start` to return to.
        yield_now();
    }
}

/// What is in a slot: the kind of object and the rights held on it, as the
/// numbers in [`abi::kind`] and [`abi::rights`]. Needs no rights to ask.
pub fn identify(slot: usize) -> Result<(u8, u32)> {
    let out = sys::call(
        abi::SYS_IDENTIFY,
        sys::Args {
            rdi: slot as u64,
            ..sys::Args::NONE
        },
    );
    check(out.rax)?;
    Ok(((out.rdx >> 8) as u8, out.rdx as u32 & 0xff))
}

/// Send a message one way. Blocks until a receiver takes it.
pub fn send(endpoint: usize, message: Message) -> Result<()> {
    check(sys::call(abi::SYS_SEND, message.args(endpoint)).rax)
}

/// Send a message and a capability with it, narrowed by `mask`. Needs GRANT
/// on the capability being sent.
pub fn send_with(endpoint: usize, message: Message, capability: usize, mask: u32) -> Result<()> {
    let args = sys::Args {
        r12: capability as u64,
        r13: mask as u64,
        ..message.args(endpoint)
    };
    check(sys::call(abi::SYS_SEND, args).rax)
}

/// Send a message and block until it is answered.
///
/// `into` is where a capability arriving in the answer should land.
pub fn call(endpoint: usize, message: Message, into: Option<usize>) -> Result<Received> {
    let args = sys::Args {
        r14: slot_or_none(into),
        ..message.args(endpoint)
    };
    let out = sys::call(abi::SYS_CALL, args);
    check(out.rax)?;
    Ok(Received::from_registers(&out))
}

/// [`call`], giving up when the monotonic clock ([`now_ns`]) reads
/// `deadline`: then [`Error::TimedOut`], and an answer that comes later is
/// dropped by the kernel, never taken for the answer to a later call.
pub fn call_until(endpoint: usize, message: Message, into: Option<usize>, deadline: u64) -> Result<Received> {
    let args = sys::Args {
        r14: slot_or_none(into),
        r15: deadline,
        ..message.args(endpoint)
    };
    let out = sys::call(abi::SYS_CALL_UNTIL, args);
    check(out.rax)?;
    Ok(Received::from_registers(&out))
}

/// Send a message carrying `capability` (narrowed by `mask`) and block until answered.
///
/// `into` is where a capability arriving in the answer should land.
pub fn call_with(
    endpoint: usize,
    message: Message,
    capability: usize,
    mask: u32,
    into: Option<usize>,
) -> Result<Received> {
    let args = sys::Args {
        r12: capability as u64,
        r13: mask as u64,
        r14: slot_or_none(into),
        ..message.args(endpoint)
    };
    let out = sys::call(abi::SYS_CALL, args);
    check(out.rax)?;
    Ok(Received::from_registers(&out))
}

/// Block until a message arrives.
///
/// `into` is where a capability sent with it should land, and `reply` where
/// the capability to answer it should, if it turns out to be a call. Passing
/// no `reply` declares a server that takes one-way messages only.
pub fn recv(endpoint: usize, into: Option<usize>, reply: Option<usize>) -> Result<Received> {
    let out = sys::call(
        abi::SYS_RECV,
        sys::Args {
            rdi: endpoint as u64,
            rsi: slot_or_none(into),
            rdx: slot_or_none(reply),
            ..sys::Args::NONE
        },
    );
    check(out.rax)?;
    Ok(Received::from_registers(&out))
}

/// Answer a call, spending the reply capability the receive produced.
pub fn reply(reply: usize, message: Message) -> Result<()> {
    check(sys::call(abi::SYS_REPLY, message.args(reply)).rax)
}

/// Answer a call and hand over a capability with the answer.
pub fn reply_with(reply: usize, message: Message, capability: usize, mask: u32) -> Result<()> {
    let args = sys::Args {
        r12: capability as u64,
        r13: mask as u64,
        ..message.args(reply)
    };
    check(sys::call(abi::SYS_REPLY, args).rax)
}

/// Copy a capability into another of our own slots, narrowed by `mask`.
/// Returns the rights the copy actually has.
pub fn copy(from: usize, to: usize, mask: u32) -> Result<u32> {
    let out = sys::call(
        abi::SYS_COPY,
        sys::Args {
            rdi: from as u64,
            rsi: to as u64,
            rdx: mask as u64,
            ..sys::Args::NONE
        },
    );
    check(out.rax)?;
    Ok(out.rdx as u32)
}

/// Drop a capability.
pub fn delete(slot: usize) -> Result<()> {
    check(
        sys::call(
            abi::SYS_DELETE,
            sys::Args {
                rdi: slot as u64,
                ..sys::Args::NONE
            },
        )
        .rax,
    )
}

/// Stop the task the Task capability in `slot` names. Needs WRITE on it. The
/// kernel refuses any task a person may not stop: the lock screen, the
/// panel, drivers and services.
pub fn stop(slot: usize) -> Result<()> {
    check(
        sys::call(
            abi::SYS_STOP,
            sys::Args {
                rdi: slot as u64,
                ..sys::Args::NONE
            },
        )
        .rax,
    )
}

/// Memory the kernel mapped for us: where it is and how long.
///
/// The address was the kernel's choice. The length is in bytes and is as
/// trustworthy as the kernel, which is the only thing a program can say
/// about anything it did not compute itself.
#[derive(Clone, Copy, Debug)]
pub struct Mapping {
    pub address: *mut u8,
    pub len: usize,
}

/// Map what a capability names -- device memory, for now -- into this
/// address space.
pub fn map(slot: usize) -> Result<Mapping> {
    let out = sys::call(
        abi::SYS_MAP,
        sys::Args {
            rdi: slot as u64,
            ..sys::Args::NONE
        },
    );
    check(out.rax)?;
    Ok(Mapping {
        address: out.rdx as *mut u8,
        len: out.r10 as usize,
    })
}

/// A surface the kernel mapped for us: its pixels, `0x00RRGGBB`, row by row.
#[derive(Clone, Copy, Debug)]
pub struct SurfaceMapping {
    pub address: *mut u32,
    pub width: u32,
    pub height: u32,
    /// Bytes from one row to the next.
    pub pitch: u32,
}

/// Map a surface. The same call as [`map`]; a surface answers with its
/// shape rather than a length.
pub fn map_surface(slot: usize) -> Result<SurfaceMapping> {
    let out = sys::call(
        abi::SYS_MAP,
        sys::Args {
            rdi: slot as u64,
            ..sys::Args::NONE
        },
    );
    check(out.rax)?;
    Ok(SurfaceMapping {
        address: out.rdx as *mut u32,
        width: out.r10 as u32,
        height: out.r8 as u32,
        pitch: out.r9 as u32,
    })
}

/// Where page `page` of the memory in `slot` is physically: what a device
/// is told. Needs WRITE on the memory.
pub fn physical(slot: usize, page: usize) -> Result<u64> {
    let out = sys::call(
        abi::SYS_PHYSICAL,
        sys::Args {
            rdi: slot as u64,
            rsi: page as u64,
            ..sys::Args::NONE
        },
    );
    check(out.rax)?;
    Ok(out.rdx)
}

/// Buy `pages` of fresh, zeroed memory from the pool in `pool`, and put the
/// capability to it in `into`. Returns its length in bytes; map it to use it.
pub fn alloc(pool: usize, pages: usize, into: usize) -> Result<usize> {
    let out = sys::call(
        abi::SYS_ALLOC,
        sys::Args {
            rdi: pool as u64,
            rsi: pages as u64,
            rdx: into as u64,
            ..sys::Args::NONE
        },
    );
    check(out.rax)?;
    Ok(out.rdx as usize)
}

/// Seal the `len`-byte message at byte [`abi::seal::OVERHEAD`] of the first
/// page of `memory`, with the sealer in `sealer`. The sealed message replaces
/// it from byte 0; its length comes back.
pub fn seal(sealer: usize, memory: usize, len: usize) -> Result<usize> {
    let out = sys::call(
        abi::SYS_SEAL,
        sys::Args {
            rdi: sealer as u64,
            rsi: memory as u64,
            rdx: len as u64,
            ..sys::Args::NONE
        },
    );
    check(out.rax)?;
    Ok(out.rdx as usize)
}

/// Open the `len`-byte sealed message at byte 0 of the first page of
/// `memory`. What was sealed comes back from byte [`abi::seal::OVERHEAD`],
/// and its length is returned.
pub fn unseal(sealer: usize, memory: usize, len: usize) -> Result<usize> {
    let out = sys::call(
        abi::SYS_UNSEAL,
        sys::Args {
            rdi: sealer as u64,
            rsi: memory as u64,
            rdx: len as u64,
            ..sys::Args::NONE
        },
    );
    check(out.rax)?;
    Ok(out.rdx as usize)
}

/// Name the function a program starts in.
///
/// ```ignore
/// corrode_rt::entry!(main);
/// fn main() { /* ... */ }
/// ```
///
/// The kernel enters `_start` on a fresh stack with nothing above it, so
/// returning from `main` exits.
#[macro_export]
macro_rules! entry {
    ($main:path) => {
        #[no_mangle]
        #[link_section = ".text._start"]
        pub extern "C" fn _start() -> ! {
            let main: fn() = $main;
            main();
            $crate::exit()
        }
    };
}

/// A panic says what it can, where it can, and stops.
///
/// If the program was given a log it goes there. If not there is nowhere to
/// say anything, and the program ends exactly as quietly as a task with an
/// empty capability space should.
#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    println!("panic: {}", info);
    exit()
}
