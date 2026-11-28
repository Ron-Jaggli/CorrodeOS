//! The trusted prompt: a question to the person that no program can draw,
//! answer, or tell apart from the real one by clicking it.
//!
//! `grant` asks the grants service ([`crate::grants`]) for a capability,
//! and the service asks here. The prompt is the desktop's own: layers the
//! kernel puts in the scene above every window, the lock screen's cover
//! included, not a window a program drew. While it is up the desktop
//! sends it every key and every pointer event and nothing else, so no
//! window hears them and none can be told the person is looking.
//!
//! # What makes it trusted
//!
//! - **Its words are the kernel's.** The terminal says only *what for* (a
//!   number); the program's name and number come from the kernel's own
//!   record of who called, and the sentence from a table here. A program
//!   cannot make the prompt say something else.
//! - **Only a click on Allow grants.** Press and release both inside the
//!   Allow button, with the pointer. No key does: Enter, Space and the
//!   rest are swallowed, and Escape is Deny. So a program that can type
//!   (a terminal can) cannot answer for the person, and a pasted newline
//!   does nothing.
//! - **It cannot be clicked at once.** The buttons wake half a second
//!   after the prompt appears, so the click or key that started `grant`
//!   cannot land on one, and a program that raises it at the instant the
//!   person is about to click gets nothing.
//! - **It does not wait for ever.** Thirty seconds, and it is a Deny.
//! - **Allow is somewhere different each time.** A driver that feeds the
//!   desktop pointer events cannot see the screen, so it cannot click a
//!   place it was not told; the button's place is random within the card.
//!
//! # What it is not
//!
//! A program can draw something that looks like it. It does no harm: a
//! click on that is a click on that program's window, and the only thing
//! that puts a capability in a task's hands is this prompt's Allow, seen
//! by the service, never by a program.
//!
//! The input drivers are inside the line. They are ring 3 tasks that
//! already see every key typed, the passcode's among them, and a hostile
//! one could press Allow at the place it guessed. The random place makes
//! that a guess, not a certainty. It does not make it impossible.

use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use corrode_render::anim::{Animation, Fx};
use corrode_render::scene::{Layer, LayerId, Scene};
use corrode_render::{Color, Rect};
use corrode_theme::Theme;

use crate::arch::x86_64::without_interrupts;
use crate::sync::SpinLock;
use crate::task;

/// How long the buttons stay asleep once the prompt is up.
pub const ARM_NS: u64 = 500_000_000;
/// How long the person has, before it is a Deny.
///
/// Five seconds in the test build, so a test can watch it run out.
pub const WAIT_NS: u64 = if cfg!(feature = "prompt-test") {
    5_000_000_000
} else {
    30_000_000_000
};
/// How long the service waits on the desktop at all, past that: the desktop
/// may not be painting.
const GIVE_UP_NS: u64 = WAIT_NS + 10_000_000_000;

/// What the person answered, or did not.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Decision {
    Allow,
    Deny,
    TimedOut,
    /// The prompt could not be drawn, so nothing was asked.
    Failed,
}

/// A question for the person, as the kernel words it.
pub struct Request {
    pub seq: u64,
    /// "terminal (task 7) asks to".
    pub who: String,
    /// "list the running tasks".
    pub what: String,
}

static NEXT: AtomicU64 = AtomicU64::new(1);
/// A prompt is waiting to be shown, or is up.
static ACTIVE: AtomicBool = AtomicBool::new(false);
static PENDING: SpinLock<Option<Request>> = SpinLock::new(None);
static ANSWER: SpinLock<Option<(u64, Decision)>> = SpinLock::new(None);
/// The sequence number of a request the service has stopped waiting for.
static WITHDRAWN: AtomicU64 = AtomicU64::new(0);
/// The desktop's word that a person with a pointer can answer: set by the
/// desk while a pointer has moved and the screen is not locked.
static READY: AtomicBool = AtomicBool::new(false);

/// For the desk: whether a prompt could be answered now.
pub fn set_ready(ready: bool) {
    READY.store(ready, Ordering::Relaxed);
}

/// Whether a person could answer a prompt now.
pub fn ready() -> bool {
    READY.load(Ordering::Relaxed)
}

/// Why a question was not asked.
#[derive(Debug, PartialEq, Eq)]
pub enum NotAsked {
    /// One is up already.
    Busy,
    /// Nobody could answer: no pointer, or the screen is locked.
    Unavailable,
}

/// Ask the person, from a kernel task, and wait for the answer. Blocks the
/// calling task, not the desktop.
pub fn ask(who: String, what: String) -> Result<Decision, NotAsked> {
    if !ready() {
        return Err(NotAsked::Unavailable);
    }
    if ACTIVE
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Relaxed)
        .is_err()
    {
        return Err(NotAsked::Busy);
    }
    let seq = NEXT.fetch_add(1, Ordering::Relaxed);
    without_interrupts(|| {
        *ANSWER.lock() = None;
        *PENDING.lock() = Some(Request { seq, who, what });
    });
    let give_up = crate::time::now_ns() + GIVE_UP_NS;
    let decision = loop {
        let answered = without_interrupts(|| {
            let mut answer = ANSWER.lock();
            match *answer {
                Some((number, decision)) if number == seq => {
                    *answer = None;
                    Some(decision)
                }
                _ => None,
            }
        });
        if let Some(decision) = answered {
            break decision;
        }
        if crate::time::now_ns() >= give_up {
            // Never shown, or the desk has stopped: take it back.
            WITHDRAWN.store(seq, Ordering::Release);
            without_interrupts(|| *PENDING.lock() = None);
            break Decision::TimedOut;
        }
        if task::sleep_until(crate::time::now_ns() + 10_000_000) {
            task::yield_now();
        }
    };
    ACTIVE.store(false, Ordering::Release);
    Ok(decision)
}

/// For the desk: the question waiting to be shown, if any.
pub fn take_request() -> Option<Request> {
    without_interrupts(|| PENDING.lock().take())
}

/// For the desk: the answer to question `seq`.
pub fn answer(seq: u64, decision: Decision) {
    without_interrupts(|| *ANSWER.lock() = Some((seq, decision)));
}

/// For the desk: the service has stopped waiting for question `seq`.
pub fn withdrawn(seq: u64) -> bool {
    WITHDRAWN.load(Ordering::Acquire) == seq
}

const CARD: (u32, u32) = (380, 196);
const BUTTON: (u32, u32) = (112, 34);
/// The band the buttons sit in, from the card's left and top.
const BAND_TOP: i32 = 128;
const BAND_HEIGHT: u32 = 56;
const SIDE: i32 = 20;

/// Where the card and its two buttons go, given the screen and a random
/// number. The buttons are in the card, apart, and which side Allow is on
/// and how high is the random number's.
pub fn layout(screen: (u32, u32), random: u64) -> (Rect, Rect, Rect) {
    let card = Rect::new(
        (screen.0 as i32 - CARD.0 as i32) / 2,
        (screen.1 as i32 - CARD.1 as i32) / 3,
        CARD.0,
        CARD.1,
    );
    let across = CARD.0 as i32 - 2 * SIDE - BUTTON.0 as i32;
    let up = (BAND_HEIGHT - BUTTON.1) as i32;
    let allow_x = (random & 0xffff) as i32 % (across + 1);
    let allow_y = ((random >> 16) & 0xffff) as i32 % (up + 1);
    let deny_y = ((random >> 32) & 0xffff) as i32 % (up + 1);
    // Deny goes to the far side, so the two never touch.
    let deny_x = if allow_x + BUTTON.0 as i32 / 2 < CARD.0 as i32 / 2 - SIDE {
        across
    } else {
        0
    };
    let button = |x: i32, y: i32| {
        Rect::new(card.x + SIDE + x, card.y + BAND_TOP + y, BUTTON.0, BUTTON.1)
    };
    (card, button(allow_x, allow_y), button(deny_x, deny_y))
}

/// A number the kernel has no reason to make predictable: RDRAND, and the
/// clock if the processor will not give one.
pub fn random() -> u64 {
    for _ in 0..16 {
        let (word, ok): (u64, u8);
        // SAFETY: RDRAND writes one register and the carry flag.
        unsafe {
            core::arch::asm!(
                "rdrand {word}",
                "setc {ok}",
                word = out(reg) word,
                ok = out(reg_byte) ok,
                options(nomem, nostack),
            );
        }
        if ok == 1 {
            return word;
        }
    }
    // A mixed clock: unpredictable to a program that cannot see it, which
    // is all this is asked to be.
    let mut x = crate::time::now_ns() ^ 0x9e37_79b9_7f4a_7c15;
    x ^= x << 13;
    x ^= x >> 7;
    x ^ (x << 17)
}

/// Text already drawn into the atlas: where, and how wide it came out.
#[derive(Clone, Copy)]
pub struct Text {
    pub src: Rect,
    pub width: u32,
}

/// What a prompt says, drawn: the words and the two labels.
pub struct Texts {
    pub title: Text,
    pub who: Text,
    pub what: Text,
    pub note: Text,
    pub allow: Text,
    pub deny: Text,
    /// The atlas slots they are in, to give back.
    pub slots: [usize; 6],
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Button {
    Allow,
    Deny,
}

/// The prompt on screen.
pub struct Prompt {
    pub seq: u64,
    layers: Vec<LayerId>,
    slots: [usize; 6],
    allow: Rect,
    deny: Rect,
    armed_at: u64,
    deadline: u64,
    /// The button the left button went down on, while it is down.
    pressed: Option<Button>,
}

fn inside(rect: Rect, at: (i32, i32)) -> bool {
    at.0 >= rect.x
        && at.1 >= rect.y
        && at.0 < rect.x + rect.width as i32
        && at.1 < rect.y + rect.height as i32
}

impl Prompt {
    pub fn show<const N: usize>(
        scene: &mut Scene<N>,
        theme: &Theme,
        seq: u64,
        texts: Texts,
        now: u64,
    ) -> Option<Self> {
        let screen = scene.screen();
        let (card, allow, deny) = layout((screen.width, screen.height), random());
        let mut layers = Vec::new();
        let mut add = |scene: &mut Scene<N>, layer: Layer| -> Option<()> {
            layers.push(scene.add(layer)?);
            Some(())
        };
        // The rest of the desktop, put back and dimmed: whatever is under,
        // it is not what is being asked about.
        let mut dim = Layer::solid(Rect::new(0, 0, screen.width, screen.height), Color::BLACK);
        dim.opacity = Animation::rest(Fx::from_int(150));
        add(scene, dim)?;
        add(scene, crate::input::pane(card, crate::input::card_radius(theme), theme))?;
        let text = |scene: &mut Scene<N>, add: &mut dyn FnMut(&mut Scene<N>, Layer) -> Option<()>, t: Text, x: i32, y: i32, color: Color, opacity: i32| {
            let mut layer = Layer::mask(x, y, t.src, color);
            layer.width = Animation::rest(Fx::from_int(t.width as i32));
            layer.opacity = Animation::rest(Fx::from_int(opacity));
            add(scene, layer)
        };
        let ink = theme.text();
        text(scene, &mut add, texts.title, card.x + SIDE, card.y + 16, ink, 255)?;
        text(scene, &mut add, texts.who, card.x + SIDE, card.y + 50, ink, 200)?;
        text(scene, &mut add, texts.what, card.x + SIDE, card.y + 72, ink, 255)?;
        text(scene, &mut add, texts.note, card.x + SIDE, card.y + 102, ink, 150)?;
        add(scene, Layer::solid(allow, Color::rgb(0x2e, 0x7d, 0x4f)))?;
        add(scene, Layer::solid(deny, Color::rgb(0x58, 0x5a, 0x63)))?;
        for (button, label) in [(allow, texts.allow), (deny, texts.deny)] {
            let x = button.x + (button.width as i32 - label.width as i32) / 2;
            let y = button.y + (button.height as i32 - label.src.height as i32) / 2;
            text(scene, &mut add, label, x, y, Color::WHITE, 255)?;
        }
        Some(Prompt {
            seq,
            layers,
            slots: texts.slots,
            allow,
            deny,
            armed_at: now + ARM_NS,
            deadline: now + WAIT_NS,
            pressed: None,
        })
    }

    /// Where the Allow button is: for the test build to say, never for a
    /// program.
    #[cfg(feature = "prompt-test")]
    pub fn allow_button(&self) -> Rect {
        self.allow
    }

    #[cfg(feature = "prompt-test")]
    pub fn deny_button(&self) -> Rect {
        self.deny
    }

    pub fn layers(&self) -> impl Iterator<Item = LayerId> + '_ {
        self.layers.iter().copied()
    }

    fn hit(&self, at: (i32, i32)) -> Option<Button> {
        if inside(self.allow, at) {
            Some(Button::Allow)
        } else if inside(self.deny, at) {
            Some(Button::Deny)
        } else {
            None
        }
    }

    /// The pointer is at `at` with the buttons `buttons`, having had
    /// `before` a moment ago. Allow only for a press and a release that
    /// both land inside Allow, after the buttons have woken.
    pub fn pointer(&mut self, at: (i32, i32), before: u8, buttons: u8, now: u64) -> Option<Decision> {
        let (was, is) = (before & 1 != 0, buttons & 1 != 0);
        if is && !was {
            self.pressed = if now >= self.armed_at { self.hit(at) } else { None };
        } else if was && !is {
            let started = self.pressed.take();
            return match (started, self.hit(at)) {
                (Some(Button::Allow), Some(Button::Allow)) => Some(Decision::Allow),
                (Some(Button::Deny), Some(Button::Deny)) => Some(Decision::Deny),
                _ => None,
            };
        }
        None
    }

    /// Time passing: the person's time may be up.
    pub fn tick(&self, now: u64) -> Option<Decision> {
        (now >= self.deadline).then_some(Decision::TimedOut)
    }

    /// The prompt's layers and the atlas slots it drew from, for whoever
    /// takes it down to remove once it has faded and give back then.
    pub fn into_parts(self) -> (Vec<LayerId>, [usize; 6]) {
        (self.layers, self.slots)
    }
}

/// The words for what is asked, as the kernel says them.
pub fn describe(program: &str, from: usize) -> String {
    alloc::format!("{program} (task {from}) asks to")
}
