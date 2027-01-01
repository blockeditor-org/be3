//! How a scroll that is asked to be somewhere shows it: the offset is there at once, and two pictures,
//! of what was shown and of what is, move for a moment. Each core draws them in one place.

use std::time::Duration;

/// The longest way, in views, that is shown as the whole way rather than as a cut.
const SHORT: f32 = 1.2;
/// How far both pictures go for a long way, in views.
const CUT: f32 = 0.4;
const SHORT_LASTS: Duration = Duration::from_millis(180);
const LONG_LASTS: Duration = Duration::from_millis(220);
/// How much of a cut is over once the old picture has faded out.
const FADED_OUT: f32 = 0.45;
/// `cubic-bezier(.2, .7, .2, 1)`, as CSS gives it.
const EASING: [f32; 4] = [0.2, 0.7, 0.2, 1.0];

/// How a scroll is moved to an offset by what drives it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OffsetMove {
    /// Along with what holds what is shown in place, as a finger, a wheel or a fling moves it: what
    /// lands above it in the same frame pushes nothing.
    Holds,
    /// To that place, whatever is laid out there.
    Puts,
    /// To that place, which someone asked to see: it is shown as a [`Jump`].
    Jumps,
    /// On from what is shown, which it holds, by a page or a step someone asked for: shown as a
    /// [`Jump`] too.
    Steps,
}

impl OffsetMove {
    /// Whether what lands above what is shown in the same frame pushes nothing.
    pub fn holds(self) -> bool {
        matches!(self, Self::Holds | Self::Steps)
    }

    /// Whether someone asked to see where it goes, so it shows how it got there.
    pub fn shows(self) -> bool {
        matches!(self, Self::Jumps | Self::Steps)
    }
}

/// The two pictures of a scroll that went somewhere.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Jump {
    /// How far both go, in the scroll's offsets.
    way: f32,
    fades: bool,
}

/// Where the two pictures are, and how much of each shows.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct JumpFrame {
    /// How far the picture of what was shown is from where it was shown, along the scroll.
    pub old: f32,
    pub old_opacity: f32,
    /// How far the picture of what is shown is from its place.
    pub new: f32,
    pub new_opacity: f32,
}

impl Jump {
    /// One `by` offsets on in a scroll that shows `view` of its content.
    pub fn new(by: f32, view: f32) -> Self {
        let fades = by.abs() > view * SHORT;
        let way = match fades {
            true => view * CUT * by.signum(),
            false => by,
        };
        Self { way, fades }
    }

    /// Whether it is too long a way for one picture to be next to the other.
    pub fn fades(self) -> bool {
        self.fades
    }

    /// The pictures `elapsed` after it began; `None` once what is shown is at its place.
    pub fn at(self, elapsed: Duration) -> Option<JumpFrame> {
        let lasts = match self.fades {
            true => LONG_LASTS,
            false => SHORT_LASTS,
        };
        if elapsed >= lasts {
            return None;
        }
        let done = eased(elapsed.as_secs_f32() / lasts.as_secs_f32());
        let (old_opacity, new_opacity) = match self.fades {
            true => ((1.0 - done / FADED_OUT).max(0.0), done),
            false => (1.0, 1.0),
        };
        Some(JumpFrame {
            old: -self.way * done,
            old_opacity,
            new: self.way * (1.0 - done),
            new_opacity,
        })
    }
}

/// How far along the curve is at `time`, both from 0 to 1.
fn eased(time: f32) -> f32 {
    let [x1, y1, x2, y2] = EASING;
    let along = |first: f32, second: f32, at: f32| {
        let left = 1.0 - at;
        3.0 * left * left * at * first + 3.0 * left * at * at * second + at * at * at
    };
    let (mut low, mut high) = (0.0f32, 1.0f32);
    for _ in 0..20 {
        let middle = (low + high) / 2.0;
        match along(x1, x2, middle) < time {
            true => low = middle,
            false => high = middle,
        }
    }
    along(y1, y2, (low + high) / 2.0)
}

/// What the person did last, as far as a scroll that goes somewhere keeps up with it instead of
/// showing how it went: what follows the hand must not lag behind it.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum KeepsUp {
    #[default]
    No,
    /// Typed: for what is revealed, and in the scrolls around what has the focus, which keep the
    /// caret in sight. What another scroll is sent to (a match found) shows how it went.
    Typing,
    /// Held a key until it repeated, or moved a pointer that is down.
    Held,
}

impl KeepsUp {
    /// Of a key pressed, `typing` where the focus is typed in.
    pub fn of_key(key: crate::Key, repeat: bool, typing: bool) -> Self {
        use crate::Key;
        let edits = matches!(key, Key::Backspace | Key::Delete | Key::Enter);
        match repeat {
            true => Self::Held,
            false if typing && edits => Self::Typing,
            false => Self::No,
        }
    }
}

/// How far a scroll goes at least to show how: less is not seen as a way, and is there at once.
pub const JUMP_LEAST: f32 = 2.0;
/// How soon after a jump began, or after the scroll first showed, another is the same one still
/// finding its place: one that goes by an estimate of rows not laid out yet, or puts a page back
/// where it was as it opens.
pub const JUMP_SETTLES: Duration = Duration::from_millis(50);

#[cfg(test)]
mod tests;
