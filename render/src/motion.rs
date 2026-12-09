//! The desktop's motions, named, in one table.
//!
//! A motion here is not code that moves something. It is the *parameters* of
//! an [`Animation`]: a spring's stiffness and damping, or a curve and how long
//! it takes. The code that plays one asks the table for the name -- "window
//! open", "banner out" -- and gets back a [`Motion`], which makes the
//! formula when it is given a start time, where it is and where it is going.
//! Changing how the desktop moves is changing a row, never the code that
//! plays it, and `desktop.conf` can change the row (`motion.window_open =
//! spring 300 72`).
//!
//! Nothing here steps anything. A [`Motion`] is plain data; what it builds is
//! an [`Animation`], sampled by whoever paints.
//!
//! # Choosing a kind
//!
//! * **Springs for what arrives and for what can be re-aimed.** A spring
//!   starts from any position and any speed ([`Motion::retarget`]), so a
//!   window sent somewhere new mid-flight bends instead of jumping. Slightly
//!   under-damped ones overshoot a little and settle: things that arrive.
//! * **Eases for what leaves, and for opacity.** A fixed-duration curve ends
//!   when it says it will, which is what a fade out wants.

use crate::anim::{Animation, Ease, Fx, Spring, Velocity};

/// How one value moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    /// Not at all: it is where it is going from the first frame. What every
    /// motion becomes with `animation_speed = 0`.
    Instant,
    /// A damped spring: its undamped period in milliseconds, and its damping
    /// as a percentage of critical -- 100 is the fastest approach with no
    /// overshoot, below it overshoots, above it is sluggish.
    Spring { response_ms: u16, damping: u16 },
    /// A fixed-duration curve.
    Ease { ms: u16, ease: Ease },
}

impl Motion {
    pub const fn spring(response_ms: u16, damping: u16) -> Self {
        Self::Spring { response_ms, damping }
    }

    pub const fn ease(ms: u16, ease: Ease) -> Self {
        Self::Ease { ms, ease }
    }

    /// The spring this is, if it is one.
    pub const fn as_spring(self) -> Option<Spring> {
        match self {
            Self::Spring { response_ms, damping } => Some(Spring::from_response(
                response_ms as u32,
                Fx::ratio(damping as i32, 100),
            )),
            _ => None,
        }
    }

    /// This motion at an animation speed in percent: 100 is as written, 200 is
    /// twice as quick, 0 is none.
    pub fn scaled(self, speed: u8) -> Self {
        if speed == 0 {
            return Self::Instant;
        }
        let scale = |ms: u16| (ms as u32 * 100 / speed as u32).clamp(1, u16::MAX as u32) as u16;
        match self {
            Self::Instant => Self::Instant,
            Self::Spring { response_ms, damping } => Self::Spring {
                response_ms: scale(response_ms),
                damping,
            },
            Self::Ease { ms, ease } => Self::Ease { ms: scale(ms), ease },
        }
    }

    /// `from` to `to`, starting at `start_ns`, from rest.
    pub fn play(self, start_ns: u64, from: Fx, to: Fx) -> Animation {
        self.play_moving(start_ns, from, to, Velocity::ZERO)
    }

    /// As [`Self::play`], but already moving at `velocity`. Only a spring can
    /// start moving; an ease is a curve and has a fixed start.
    pub fn play_moving(self, start_ns: u64, from: Fx, to: Fx, velocity: Velocity) -> Animation {
        match self {
            Self::Instant => Animation::rest(to),
            Self::Spring { .. } => match self.as_spring() {
                Some(spring) => Animation::spring(start_ns, from, to, velocity, spring),
                None => Animation::rest(to),
            },
            Self::Ease { ms, ease } => Animation::ease(start_ns, ms as u32, from, to, ease),
        }
    }

    /// Re-aim `animation` at `to`, from wherever it is at `now`. A spring
    /// carries the speed over, so the motion bends; an ease starts again from
    /// the position it has reached, which is continuous but not smooth, so a
    /// motion that can be interrupted should be a spring.
    pub fn retarget(self, animation: &Animation, now: u64, to: Fx) -> Animation {
        match self.as_spring() {
            Some(spring) => animation.retarget(now, to, spring),
            None => self.play(now, animation.sample(now).value, to),
        }
    }

    /// `rest` is where it sits; kicked off it at `velocity`, it goes out and
    /// comes back. How a dock icon jumps: no teleport to the top, the motion
    /// starts at the floor, already going up.
    pub fn kick(self, start_ns: u64, rest: Fx, velocity: Velocity) -> Animation {
        self.play_moving(start_ns, rest, rest, velocity)
    }

    /// `text`, as `desktop.conf` writes it: `instant`, `spring RESPONSE_MS
    /// DAMPING_PERCENT`, or `ease MS CURVE` with the curve one of `linear`,
    /// `smooth`, `in`, `out`, `inout`, `standard`, or `bezier X1 Y1 X2 Y2` in
    /// hundredths.
    pub fn parse(text: &str) -> Option<Self> {
        let mut words = text.split_whitespace();
        let kind = words.next()?;
        let mut number = |most: u32| -> Option<u32> {
            let n: u32 = words.next()?.parse().ok()?;
            (n <= most).then_some(n)
        };
        let motion = match kind {
            "instant" | "none" => Self::Instant,
            "spring" => {
                let response = number(2000)?;
                let damping = number(800)?;
                if response < 20 || damping < 7 {
                    return None;
                }
                Self::spring(response as u16, damping as u16)
            }
            "ease" => {
                let ms = number(2000)?;
                if ms == 0 {
                    return None;
                }
                let name = words.next()?;
                let ease = match name {
                    "linear" => Ease::Linear,
                    "smooth" => Ease::Smooth,
                    "in" => Ease::In,
                    "out" => Ease::Out,
                    "inout" => Ease::InOut,
                    "standard" => Ease::STANDARD,
                    "bezier" => {
                        let mut point = || Some(Fx::ratio(words.next()?.parse::<i32>().ok()?.clamp(0, 100), 100));
                        Ease::Bezier {
                            x1: point()?,
                            y1: point()?,
                            x2: point()?,
                            y2: point()?,
                        }
                    }
                    _ => return None,
                };
                Self::ease(ms as u16, ease)
            }
            _ => return None,
        };
        // Nothing may trail the motion: a typo is a skipped line.
        words.next().is_none().then_some(motion)
    }
}

/// Everything on the desktop that moves, by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Name {
    /// A window arriving: its frame, shadow and body zoom up from
    /// [`WINDOW_ZOOM`] percent, about their middle.
    WindowOpen,
    /// The opacity of a window arriving, or coming back from the dock.
    WindowFade,
    /// A window closing: it shrinks a little, about its middle.
    WindowClose,
    /// The opacity of a window closing.
    WindowCloseFade,
    /// A window sent to its dock icon: it shrinks towards it.
    Minimize,
    /// The opacity of a window sent to its dock icon: it is gone as it
    /// arrives there.
    MinimizeFade,
    /// A window brought back from its dock icon.
    Restore,
    /// A window sent somewhere (zoomed, snapped, dragged to a new place).
    WindowMove,
    /// The outline of where a dragged window would snap.
    SnapPreview,
    /// The opacity of the snap outline arriving.
    SnapPreviewFade,
    /// A dock icon jumping because it started something: a spring kicked
    /// off the floor, going up.
    DockBounce,
    /// A dock icon growing or lifting under the pointer, the others making
    /// room.
    DockMagnify,
    /// The name over a dock icon coming and going.
    DockLabel,
    /// The dot under a running program's icon lighting or going out.
    DockDot,
    /// A popover (Control Center, a context menu) dropping from the menu bar.
    MenuOpen,
    /// Its opacity coming up.
    MenuFade,
    /// Its opacity going.
    MenuClose,
    /// A notification banner arriving from the right edge.
    BannerIn,
    /// ... and leaving the way it came, from wherever it is.
    BannerOut,
    /// The lock screen's cover coming up.
    LockIn,
    /// ... and going when the screen is unlocked.
    LockOut,
    /// Alt+Tab's panel appearing.
    SwitcherIn,
    /// Its highlight moving to the next window.
    SwitcherStep,
    /// Alt+Space's field appearing, and the rise into place.
    SpotlightIn,
    SpotlightRise,
    /// ... and going.
    SpotlightOut,
    /// The permission prompt: the dim and card fading in, the card rising.
    PromptFade,
    PromptIn,
    /// ... and going once answered.
    PromptOut,
    /// A window gaining or losing the keyboard: its title and shadow.
    Focus,
}

impl Name {
    /// Every one, in the order the table holds them.
    pub const ALL: [Name; 30] = [
        Name::WindowOpen,
        Name::WindowFade,
        Name::WindowClose,
        Name::WindowCloseFade,
        Name::Minimize,
        Name::MinimizeFade,
        Name::Restore,
        Name::WindowMove,
        Name::SnapPreview,
        Name::SnapPreviewFade,
        Name::DockBounce,
        Name::DockMagnify,
        Name::DockLabel,
        Name::DockDot,
        Name::MenuOpen,
        Name::MenuFade,
        Name::MenuClose,
        Name::BannerIn,
        Name::BannerOut,
        Name::LockIn,
        Name::LockOut,
        Name::SwitcherIn,
        Name::SwitcherStep,
        Name::SpotlightIn,
        Name::SpotlightRise,
        Name::SpotlightOut,
        Name::PromptFade,
        Name::PromptIn,
        Name::PromptOut,
        Name::Focus,
    ];

    /// The key `desktop.conf` uses, after `motion.`.
    pub const fn key(self) -> &'static str {
        match self {
            Name::WindowOpen => "window_open",
            Name::WindowFade => "window_fade",
            Name::WindowClose => "window_close",
            Name::WindowCloseFade => "window_close_fade",
            Name::Minimize => "minimize",
            Name::MinimizeFade => "minimize_fade",
            Name::Restore => "restore",
            Name::WindowMove => "window_move",
            Name::SnapPreview => "snap_preview",
            Name::SnapPreviewFade => "snap_preview_fade",
            Name::DockBounce => "dock_bounce",
            Name::DockMagnify => "dock_magnify",
            Name::DockLabel => "dock_label",
            Name::DockDot => "dock_dot",
            Name::MenuOpen => "menu_open",
            Name::MenuFade => "menu_fade",
            Name::MenuClose => "menu_close",
            Name::BannerIn => "banner_in",
            Name::BannerOut => "banner_out",
            Name::LockIn => "lock_in",
            Name::LockOut => "lock_out",
            Name::SwitcherIn => "switcher_in",
            Name::SwitcherStep => "switcher_step",
            Name::SpotlightIn => "spotlight_in",
            Name::SpotlightRise => "spotlight_rise",
            Name::SpotlightOut => "spotlight_out",
            Name::PromptFade => "prompt_fade",
            Name::PromptIn => "prompt_in",
            Name::PromptOut => "prompt_out",
            Name::Focus => "focus",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|name| name.key() == key)
    }

    const fn index(self) -> usize {
        self as usize
    }
}

/// How far a window starts shrunk when it opens, and ends shrunk when it
/// closes: percent of its size.
pub const WINDOW_ZOOM: i32 = 92;

/// How hard a dock icon is kicked to jump `height` pixels: units per second
/// per unit of height, for the `DockBounce` row at its default. The jump's
/// peak is checked against it in the tests, and `desktop.conf` changing the
/// row changes how high that comes out, which is the point of tuning it.
pub const BOUNCE_KICK: i32 = 29;

/// The kick that sends a dock icon up `height` pixels.
pub const fn bounce_velocity(height: i32) -> Velocity {
    Velocity::per_second(-height * BOUNCE_KICK)
}

/// The table. One row a motion, and the reason for it.
pub const DEFAULTS: [Motion; Name::ALL.len()] = [
    // WindowOpen: arrives, so a little overshoot (3.8% of an 8% travel: a
    // couple of pixels) and settles in about 0.3 s.
    Motion::spring(300, 72),
    // WindowFade: opacity is a short ease, finished before the zoom is.
    Motion::ease(140, Ease::Out),
    // WindowClose: leaves, so no overshoot; critically damped, which also
    // lets it be interrupted by whatever else moves the window.
    Motion::spring(200, 100),
    // WindowCloseFade: gone a little before the shrink has finished.
    Motion::ease(150, Ease::Out),
    // Minimize: towards the dock, not bouncing at the end.
    Motion::spring(260, 100),
    // MinimizeFade: opaque while it travels, gone as it reaches the icon.
    Motion::ease(220, Ease::In),
    // Restore: back from the dock with a hint of the arrival.
    Motion::spring(300, 82),
    // WindowMove: follows input, so quick; no overshoot, a window dragged by
    // a pointer must not swing past it.
    Motion::spring(250, 100),
    // SnapPreview: the same follow, so a preview re-aimed from the left half
    // to the right bends rather than jumps.
    Motion::spring(250, 100),
    // SnapPreviewFade: the outline comes up as it grows out of the pointer.
    Motion::ease(160, Ease::Out),
    // DockBounce: lively, well under-damped so it is seen to come back; the
    // jump is a kick, [`bounce_velocity`], so the icon never teleports.
    Motion::spring(360, 40),
    // DockMagnify: follows a pointer sweeping the dock, so quick and with no
    // overshoot: icons swinging past their size would shimmer.
    Motion::spring(230, 100),
    // DockLabel: the name is up a moment after the pointer arrives.
    Motion::ease(120, Ease::Out),
    // DockDot: a dot lights or goes out without a flash.
    Motion::ease(180, Ease::Out),
    // MenuOpen: the few pixels it drops from the menu bar, settling with a
    // whisper of overshoot (0.6% of ten pixels is nothing; the damping is
    // there so it does not stop dead).
    Motion::spring(300, 85),
    // MenuFade: up quickly, since someone is waiting for it.
    Motion::ease(120, Ease::Out),
    // MenuClose: gone faster than it came.
    Motion::ease(100, Ease::Out),
    // BannerIn: arrives, so overshoots a little (2.8% of 360 px is ten) and
    // settles: it is seen to have landed.
    Motion::spring(380, 75),
    // BannerOut: leaves the way it came on a critically damped spring, which
    // can be aimed from wherever the banner is, so one dismissed while still
    // arriving turns round without a jump.
    Motion::spring(240, 100),
    // LockIn: the screen covers over; long enough to read as a change of
    // state, short enough to be in the way of nothing.
    Motion::ease(280, Ease::Out),
    // LockOut: back to the desktop a little quicker.
    Motion::ease(200, Ease::Out),
    // SwitcherIn: the whole panel, icons and all, comes up together; short,
    // because Alt+Tab is pressed to be somewhere else.
    Motion::ease(100, Ease::Out),
    // SwitcherStep: the highlight follows the keys, re-aimed on every press
    // so a quick Tab-Tab-Tab glides rather than lurches; barely over-damped
    // so it never swings past the icon it is going to.
    Motion::spring(220, 100),
    // SpotlightIn / SpotlightRise: the field fades up and rises eight pixels
    // into place, landing with a hint of overshoot.
    Motion::ease(130, Ease::Out),
    Motion::spring(300, 80),
    // SpotlightOut: gone faster than it came.
    Motion::ease(100, Ease::Out),
    // PromptFade / PromptIn: the permission prompt is serious; it does not
    // bounce. The dim and the card fade, the card rises fourteen pixels on a
    // critically damped spring.
    Motion::ease(160, Ease::Out),
    Motion::spring(300, 100),
    // PromptOut: once answered it goes quickly: the answer is already given.
    Motion::ease(120, Ease::Out),
    // Focus: a window taking the keyboard brightens its title and deepens
    // its shadow over a tenth of a second; it was a flash.
    Motion::ease(110, Ease::Out),
];

/// The table, with whatever `desktop.conf` changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Motions([Motion; Name::ALL.len()]);

impl Motions {
    pub const DEFAULT: Self = Self(DEFAULTS);

    pub const fn get(&self, name: Name) -> Motion {
        self.0[name.index()]
    }

    pub fn set(&mut self, name: Name, motion: Motion) {
        self.0[name.index()] = motion;
    }

    /// The table `desktop.conf` describes, over the defaults: lines of
    /// `motion.NAME = MOTION`. Anything that does not parse is skipped.
    pub fn parse(text: &str) -> Self {
        let mut table = Self::DEFAULT;
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or("");
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let Some(name) = key.trim().strip_prefix("motion.").and_then(Name::from_key) else {
                continue;
            };
            if let Some(motion) = Motion::parse(value) {
                table.set(name, motion);
            }
        }
        table
    }
}

impl Default for Motions {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn real(value: Fx) -> f64 {
        value.0 as f64 / 65536.0
    }

    fn fx(value: f64) -> Fx {
        Fx((value * 65536.0).round() as i32)
    }

    fn ns(seconds: f64) -> u64 {
        (seconds * 1e9).round() as u64
    }

    /// Integrate `x'' = -w^2 (x - to) - 2 z w x'` with Runge-Kutta, knowing
    /// the physics and nothing of the closed form the animation uses.
    fn integrate(omega: f64, zeta: f64, from: f64, to: f64, v0: f64, t: f64) -> (f64, f64) {
        let accel = |x: f64, v: f64| -omega * omega * (x - to) - 2.0 * zeta * omega * v;
        let steps = (t * 20_000.0).ceil().max(1.0) as usize;
        let dt = t / steps as f64;
        let (mut x, mut v) = (from, v0);
        for _ in 0..steps {
            let (k1x, k1v) = (v, accel(x, v));
            let (k2x, k2v) = (v + 0.5 * dt * k1v, accel(x + 0.5 * dt * k1x, v + 0.5 * dt * k1v));
            let (k3x, k3v) = (v + 0.5 * dt * k2v, accel(x + 0.5 * dt * k2x, v + 0.5 * dt * k2v));
            let (k4x, k4v) = (v + dt * k3v, accel(x + dt * k3x, v + dt * k3v));
            x += dt / 6.0 * (k1x + 2.0 * k2x + 2.0 * k3x + k4x);
            v += dt / 6.0 * (k1v + 2.0 * k2v + 2.0 * k3v + k4v);
        }
        (x, v)
    }

    /// The progress an ease makes at `u`, in floating point, from the
    /// formulas written out as they are in the documentation.
    fn ease_reference(ease: Ease, u: f64) -> f64 {
        match ease {
            Ease::Linear => u,
            Ease::Smooth => 3.0 * u * u - 2.0 * u * u * u,
            Ease::In => u * u * u,
            Ease::Out => 1.0 - (1.0 - u).powi(3),
            Ease::InOut => {
                if u < 0.5 {
                    4.0 * u * u * u
                } else {
                    1.0 - 4.0 * (1.0 - u).powi(3)
                }
            }
            Ease::Bezier { x1, y1, x2, y2 } => {
                let (x1, y1, x2, y2) = (real(x1), real(y1), real(x2), real(y2));
                let curve = |a: f64, b: f64, s: f64| {
                    3.0 * (1.0 - s).powi(2) * s * a + 3.0 * (1.0 - s) * s * s * b + s.powi(3)
                };
                let (mut low, mut high) = (0.0, 1.0);
                for _ in 0..60 {
                    let s = (low + high) / 2.0;
                    if curve(x1, x2, s) < u {
                        low = s
                    } else {
                        high = s
                    }
                }
                curve(y1, y2, low)
            }
        }
    }

    /// Every row of the table, against a floating-point reference: a spring
    /// against the differential equation it solves, an ease against its
    /// formula. Position agrees to a hundredth of a pixel, as the animation
    /// tests hold it.
    #[test]
    fn every_motion_matches_its_reference() {
        for name in Name::ALL {
            let motion = Motions::DEFAULT.get(name);
            let (from, to) = (-37.0, 640.0);
            let animation = motion.play(0, fx(from), fx(to));
            match motion {
                Motion::Instant => {
                    assert!(animation.sample(0).done, "{name:?}");
                    assert_eq!(animation.sample(0).value, fx(to));
                }
                Motion::Spring { .. } => {
                    let spring = motion.as_spring().unwrap();
                    let (omega, zeta) = spring_parameters(motion);
                    let _ = spring;
                    for step in 1..60 {
                        let t = step as f64 * 0.011;
                        let sample = animation.sample(ns(t));
                        if sample.done {
                            break;
                        }
                        let (x, v) = integrate(omega, zeta, from, to, 0.0, t);
                        assert!(
                            (real(sample.value) - x).abs() < 0.01,
                            "{name:?} t={t}: position {} vs {x}",
                            real(sample.value)
                        );
                        let got_v = sample.velocity.0 as f64 / 65536.0;
                        assert!((got_v - v).abs() < 0.01 + v.abs() * 1e-5, "{name:?} t={t}: velocity");
                    }
                }
                Motion::Ease { ms, ease } => {
                    for step in 0..=40 {
                        let u = step as f64 / 40.0;
                        let sample = animation.sample(ns(u * ms as f64 / 1000.0));
                        let want = from + (to - from) * ease_reference(ease, u);
                        let got = real(sample.value);
                        assert!(
                            (got - want).abs() < 0.01,
                            "{name:?} u={u}: position {got} vs {want}"
                        );
                    }
                }
            }
        }
    }

    /// The undamped frequency and damping ratio a spring motion holds, as the
    /// quantised values `Spring` keeps: what the reference must integrate.
    fn spring_parameters(motion: Motion) -> (f64, f64) {
        let Motion::Spring { response_ms, damping } = motion else {
            unreachable!()
        };
        let omega = real(Fx(411_775 * 1000 / response_ms as i64 as i32));
        let zeta = real(Fx::ratio(damping as i32, 100));
        (omega, zeta)
    }

    /// A motion that answers input is there inside 300 ms, and one that ends
    /// is exact about it: within half a pixel at its own end, and `done`.
    #[test]
    fn every_motion_arrives_promptly_and_ends_honestly() {
        for name in Name::ALL {
            let motion = Motions::DEFAULT.get(name);
            let animation = motion.play(0, fx(0.0), fx(100.0));
            let end = animation.end_ns();
            assert!(animation.sample(end).done, "{name:?}");
            assert_eq!(animation.sample(end).value, fx(100.0), "{name:?}");
            // Never still moving when it reports done: a millisecond before
            // the end it is within two pixels (an ease-in ends at speed).
            let before = animation.sample(end.saturating_sub(1_000_000));
            assert!((real(before.value) - 100.0).abs() < 2.0, "{name:?} not at rest before its end");

            // A bounce is there to be seen ringing; it answers no input.
            if name == Name::DockBounce {
                continue;
            }
            // Within 5% of its travel by 300 ms (an arriving spring may still
            // be on the far side of it) and within 1% by 450 ms.
            let at = animation.sample(ns(0.3));
            assert!(
                at.done || (real(at.value) - 100.0).abs() <= 5.0,
                "{name:?} is {} at 300 ms",
                real(at.value)
            );
            let late = animation.sample(ns(0.45));
            assert!(
                late.done || (real(late.value) - 100.0).abs() <= 1.0,
                "{name:?} is {} at 450 ms",
                real(late.value)
            );
        }
    }

    #[test]
    fn a_kick_goes_out_and_comes_back() {
        let motion = Motion::spring(330, 45);
        let animation = motion.kick(0, fx(500.0), Velocity::per_second(-700));
        let mut lowest = 500.0f64;
        for ms in 0..1500 {
            lowest = lowest.min(real(animation.sample(ms * 1_000_000).value));
        }
        assert!(lowest < 480.0, "went up only to {lowest}");
        assert_eq!(animation.sample(animation.end_ns()).value, fx(500.0));
        // Starts at the floor: no teleport.
        assert_eq!(animation.sample(0).value, fx(500.0));
    }

    #[test]
    fn the_dock_jumps_as_high_as_asked() {
        for height in [10, 21, 30] {
            let jump = Motions::DEFAULT
                .get(Name::DockBounce)
                .kick(0, fx(500.0), bounce_velocity(height));
            let (omega, zeta) = spring_parameters(Motions::DEFAULT.get(Name::DockBounce));
            let mut peak = 0.0f64;
            let mut hops = 0;
            let mut was_up = false;
            for ms in 0..1500 {
                let t = ms as f64 / 1000.0;
                let sample = jump.sample(ns(t));
                let got = real(sample.value);
                if sample.done {
                    assert_eq!(got, 500.0);
                    continue;
                }
                // The floor is the same as the reference's, to a hundredth.
                let (x, _) = integrate(omega, zeta, 500.0, 500.0, -(height * BOUNCE_KICK) as f64, t);
                assert!((got - x).abs() < 0.01, "h={height} t={t}: {got} vs {x}");
                peak = peak.max(500.0 - got);
                let up = got < 499.0;
                if up && !was_up {
                    hops += 1;
                }
                was_up = up;
            }
            assert!(
                (peak - height as f64).abs() <= height as f64 * 0.1,
                "asked for {height}, went up {peak}"
            );
            assert!((1..=3).contains(&hops), "{hops} hops");
        }
    }

    #[test]
    fn retarget_bends_a_spring_and_restarts_an_ease() {
        let spring = Motion::spring(250, 100);
        let first = spring.play(0, fx(0.0), fx(1000.0));
        let at = ns(0.1);
        let before = first.sample(at);
        let second = spring.retarget(&first, at, fx(-200.0));
        let after = second.sample(at);
        assert!((before.value.0 - after.value.0).abs() <= 1);
        assert!((before.velocity.0 - after.velocity.0).abs() <= 4);

        let ease = Motion::ease(200, Ease::Out);
        let first = ease.play(0, fx(0.0), fx(100.0));
        let second = ease.retarget(&first, at, fx(0.0));
        assert!((real(second.sample(at).value) - real(first.sample(at).value)).abs() < 0.01);
        assert_eq!(second.sample(second.end_ns()).value, fx(0.0));
    }

    #[test]
    fn speed_scales_time_and_zero_is_instant() {
        let spring = Motion::spring(300, 80);
        assert_eq!(spring.scaled(200), Motion::spring(150, 80));
        assert_eq!(spring.scaled(50), Motion::spring(600, 80));
        let ease = Motion::ease(100, Ease::Out);
        assert_eq!(ease.scaled(100), ease);
        assert_eq!(ease.scaled(0), Motion::Instant);
        assert!(Motion::Instant.play(5, fx(0.0), fx(9.0)).sample(5).done);
        // Faster really is faster, on the same curve.
        let slow = spring.play(0, fx(0.0), fx(100.0));
        let fast = spring.scaled(200).play(0, fx(0.0), fx(100.0));
        assert!(fast.end_ns() * 19 / 10 < slow.end_ns() * 11 / 10 + slow.end_ns() / 10);
        for ms in 0..200 {
            let a = slow.sample(ms * 2_000_000).value;
            let b = fast.sample(ms * 1_000_000).value;
            assert!((a.0 - b.0).abs() < 64, "{ms}: {a:?} vs {b:?}");
        }
    }

    #[test]
    fn the_table_is_read_from_text() {
        let text = "preset = corrode\n\
                    motion.window_open = spring 500 60   # slower\n\
                    motion.window_fade = ease 90 bezier 25 10 25 100\n\
                    motion.minimize = instant\n\
                    motion.restore = spring 5 100\n\
                    motion.window_close = ease 0 out\n\
                    motion.nonsense = spring 300 80\n\
                    motion.window_move = spring 300 80 extra\n";
        let table = Motions::parse(text);
        assert_eq!(table.get(Name::WindowOpen), Motion::spring(500, 60));
        assert_eq!(
            table.get(Name::WindowFade),
            Motion::ease(
                90,
                Ease::Bezier {
                    x1: Fx::ratio(25, 100),
                    y1: Fx::ratio(10, 100),
                    x2: Fx::ratio(25, 100),
                    y2: Fx::ratio(100, 100)
                }
            )
        );
        assert_eq!(table.get(Name::Minimize), Motion::Instant);
        // What does not parse leaves the row alone.
        for name in [Name::Restore, Name::WindowClose, Name::WindowMove] {
            assert_eq!(table.get(name), DEFAULTS[name.index()], "{name:?}");
        }
        assert_eq!(Motions::parse(""), Motions::DEFAULT);
    }

    /// The curves, for the record (`cargo test -p corrode-render curves --
    /// --ignored --nocapture`): progress in percent of the travel at each
    /// 40 ms, for what each motion replaced and for its row now.
    #[test]
    #[ignore]
    fn curves_for_the_record() {
        let rows: [(&str, Motion); 6] = [
            ("window open  before: ease 250 out", Motion::ease(250, Ease::Out)),
            ("window open  now   : spring 300/72", Motions::DEFAULT.get(Name::WindowOpen)),
            ("banner in    before: spring smooth 500ms/100", Motion::spring(500, 100)),
            ("banner in    now   : spring 380/75", Motions::DEFAULT.get(Name::BannerIn)),
            ("banner out   before: ease 280 in", Motion::ease(280, Ease::In)),
            ("banner out   now   : spring 240/100", Motions::DEFAULT.get(Name::BannerOut)),
        ];
        print!("{:42}", "ms");
        for ms in (0..=480).step_by(40) {
            print!("{ms:>6}");
        }
        println!("   end");
        for (label, motion) in rows {
            let animation = motion.play(0, fx(0.0), fx(100.0));
            print!("{label:42}");
            for ms in (0..=480).step_by(40) {
                print!("{:>6.1}", real(animation.sample(ns(ms as f64 / 1000.0)).value));
            }
            println!("{:>6}ms", animation.end_ns() / 1_000_000);
        }
    }

    #[test]
    fn every_key_names_one_row() {
        for (index, name) in Name::ALL.into_iter().enumerate() {
            assert_eq!(name.index(), index);
            assert_eq!(Name::from_key(name.key()), Some(name));
        }
    }
}
