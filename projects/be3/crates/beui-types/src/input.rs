use std::time::{Duration, Instant};

use be_lib_geometry::{Pos2, Vec2};

use crate::layout::Direction;

pub use be_lib_ui_types::input::{
    BackEdge, BackGesture, CursorIcon, ImeEvent, ImeText, Input, Key, KeyChord, KeyPress, Keyboard,
    Keystroke, Modifiers, Pen, PenPhase, PointerButton, Queued, ScrollDelta, TouchId, TouchPhase,
    TouchpadGesture, apple_keys, enqueue, set_apple_keys,
};

pub use be_lib_ui_types::PressClaim;

pub mod typing;

/// How far a mouse or pen moves while pressed before the press is a drag.
pub const DRAG_THRESHOLD: f32 = 4.0;
/// How long a finger is held still before it is a hold, which a claim that holds takes the
/// finger at (`FingerClaim::hold`): a secondary press, or a lift.
pub const LONG_PRESS_DELAY: Duration = Duration::from_millis(500);
/// How long after its last wheel a wheel gesture stays latched to the scroll that took it
/// (projects/be3/decisions/beui_wheel_latch_is_unstyled_scrolls.md).
pub const WHEEL_LATCH_TIMEOUT: Duration = Duration::from_millis(500);
pub use be_lib_ui_types::input::{TOUCH_DRAG_THRESHOLD, Tapping, WHEEL_LATCH_SLOP};

pub const MULTI_CLICK_DELAY: f32 = 0.3;
const MULTI_CLICK_DISTANCE: f32 = 6.0;
/// How far from the last tap a finger may land to tap again: less than the 100 Android gives it,
/// so that tapping one row after another seldom counts as a double tap.
const MULTI_TAP_DISTANCE: f32 = 48.0;
const MULTI_CLICK_LIMIT: u32 = 4;

#[derive(Clone, Copy, Default, Debug)]
pub struct ClickCounter {
    clicks: u32,
    last: Option<Last>,
}

/// The last press counted.
#[derive(Clone, Copy, Debug)]
struct Last {
    /// When it came, or for a finger's tap once it lifted, when that was.
    when: Instant,
    pos: Pos2,
    window: crate::window::WindowId,
    /// Whether it is a finger's, and how far that went: a drag or a hold is no tap, and the next
    /// is a first one.
    finger: Option<Tap>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tap {
    Down,
    Lifted,
    No,
}

impl ClickCounter {
    /// Counts a press at `pos` in `window`: a repeat of the last when it came soon enough and
    /// close enough in the same window. Presses in two windows are never one double-click, even
    /// at the same position: an app's views are windows of their own, and a child that takes its
    /// parent's frame shares its coordinates, so the press that went into it (replayed from the
    /// parent, `be-host`'s handoff) is not a second click.
    pub fn count(&mut self, pos: Pos2, window: crate::window::WindowId, now: Instant) -> u32 {
        self.counted(pos, window, now, None)
    }

    /// Counts a finger landing, as `count` does a press: again if it came soon after the last
    /// tap lifted, however long that tap was, and near it.
    pub fn count_tap(&mut self, pos: Pos2, window: crate::window::WindowId, now: Instant) -> u32 {
        self.counted(pos, window, now, Some(Tap::Down))
    }

    fn counted(
        &mut self,
        pos: Pos2,
        window: crate::window::WindowId,
        now: Instant,
        finger: Option<Tap>,
    ) -> u32 {
        let (before, near) = match finger {
            Some(_) => (Some(Tap::Lifted), MULTI_TAP_DISTANCE),
            None => (None, MULTI_CLICK_DISTANCE),
        };
        let repeated = self.last.is_some_and(|last| {
            last.window == window
                && last.finger == before
                && now.saturating_duration_since(last.when).as_secs_f32() <= MULTI_CLICK_DELAY
                && last.pos.distance(pos) <= near
        });
        self.clicks = match repeated {
            true => self.clicks % MULTI_CLICK_LIMIT + 1,
            false => 1,
        };
        self.last = Some(Last {
            when: now,
            pos,
            window,
            finger,
        });
        self.clicks
    }

    /// The finger last counted is at `pos`: far enough from where it landed, it taps no more.
    pub fn finger_moved(&mut self, pos: Pos2) {
        let dragged = |last: &&mut Last| last.pos.distance(pos) >= TOUCH_DRAG_THRESHOLD;
        if let Some(last) = self.last.as_mut().filter(dragged) {
            last.finger = last.finger.and(Some(Tap::No));
        }
    }

    /// The finger last counted lifted, or was `cancelled`.
    pub fn finger_lifted(&mut self, cancelled: bool, now: Instant) {
        let down = |last: &&mut Last| last.finger == Some(Tap::Down);
        if let Some(last) = self.last.as_mut().filter(down) {
            let held = now.saturating_duration_since(last.when) >= LONG_PRESS_DELAY;
            last.finger = Some(match cancelled || held {
                true => Tap::No,
                false => Tap::Lifted,
            });
            last.when = now;
        }
    }

    pub fn clicks(&self) -> u32 {
        self.clicks
    }

    pub fn scale(&mut self, scale: impl Fn(Pos2) -> Pos2) {
        self.last = self.last.map(|last| Last {
            pos: scale(last.pos),
            ..last
        });
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PointerId {
    Mouse,
    Touch(TouchId),
    Pen,
    /// The keyboard carrying a dragged item: never a pointer the cores report.
    Keyboard,
    /// A pointer another program or window relays as points, which the cores do not report:
    /// a dock bar an app's grip carries across the app protocol, one carried out of the window
    /// it was popped into, or a carry that left this program (`Carry::leaves_as`).
    Relayed,
    /// Another program's pointer, carrying an item of that program over this one, relayed as
    /// points too: beside `Relayed`, as an item that left this program can come back to it.
    Arriving,
}

pub const CONTROLLER_TOUCH_DEVICE: u64 = 0x1a5e_0000;

impl PointerId {
    pub fn is_touch(self) -> bool {
        matches!(self, Self::Touch(_))
    }

    pub fn is_controller(self) -> bool {
        matches!(self, Self::Touch(id) if id.device == CONTROLLER_TOUCH_DEVICE)
    }

    pub fn hovers(self) -> bool {
        !self.is_touch()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SoftKeyboard {
    #[default]
    OnFocus,
    OnPress,
    Held,
    Shown {
        asks: u32,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PointerStage {
    Down,
    Move,
    /// A finger held still past the long-press delay, handed to the owner of its press that
    /// takes it (`FingerClaim::hold`, or secondary presses): the finger is that owner's from now
    /// on, and the press was cancelled for every other.
    Held,
    Up,
    Cancel,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PointerInput {
    pub pointer: PointerId,
    pub button: Option<PointerButton>,
    pub stage: PointerStage,
    pub pos: Pos2,
    pub local: Pos2,
    pub size: Vec2,
    pub scale: f32,
    pub inside: bool,
    /// Whether its press has been over a window whose place in the points of the one it began in
    /// is not known: it has moved further than any threshold, though `pos` stayed.
    pub strayed: bool,
    pub modifiers: Modifiers,
    pub time: Instant,
    pub settles: Option<Direction>,
    pub unclaimed: bool,
    /// Set when the node hears this as the owner of a press it takes (`Presses`), rather than
    /// as a listener: the press as its owner sees it, with its click count, window and pen.
    pub press: Option<PointerPress>,
}

/// Which presses an `Interactive` takes (projects/be3/decisions/beui_presses_are_declared_and_press_recognises_them.md):
/// the core makes a node that takes primary or secondary ones a touch target, hands a primary
/// press's stream to the nodes that take it, routes a secondary press (a held finger's too) to
/// those that take it, and keeps a middle press from what is outside a node that takes it.
/// `unstyled::Press` sets it from the callbacks it is handed.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Presses {
    pub primary: bool,
    pub secondary: bool,
    pub middle: bool,
}

impl Presses {
    /// Takes no press.
    pub const NONE: Presses = Presses {
        primary: false,
        secondary: false,
        middle: false,
    };

    /// Takes primary presses only.
    pub const PRIMARY: Presses = Presses {
        primary: true,
        secondary: false,
        middle: false,
    };

    /// Takes the presses either takes.
    pub fn and(self, other: Presses) -> Presses {
        Presses {
            primary: self.primary || other.primary,
            secondary: self.secondary || other.secondary,
            middle: self.middle || other.middle,
        }
    }

    pub fn is_none(self) -> bool {
        self == Presses::NONE
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum WheelInput {
    Scroll(ScrollGesture),
    Zoom(ZoomGesture),
    /// How far the fingers of a trackpad pinch went together, in points.
    PinchMoved(Vec2),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PointerPress {
    /// The window the press began in, whose points `pos` is in wherever the pointer goes.
    pub window: be_lib_ui_types::window::WindowId,
    pub pos: Pos2,
    pub local: Pos2,
    pub size: Vec2,
    pub fraction: Vec2,
    pub clicks: u32,
    pub modifiers: Modifiers,
    pub touch: bool,
    pub pen: Option<Pen>,
    pub predicted: Option<Pos2>,
    pub time: Instant,
    /// Which pointer pressed: the mouse, a finger or a pen.
    pub pointer: PointerId,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PointerSample {
    pub pos: Pos2,
    pub window: be_lib_ui_types::window::WindowId,
    pub touch: bool,
    /// The pointer pressing, whose place `pos` and `window` then are; none while nothing
    /// presses, when they are the pointer's last place.
    pub pointer: Option<PointerId>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ScrollGesture {
    pub delta: Vec2,
    pub fling: Vec2,
    pub pos: Pos2,
    pub local: Pos2,
    pub size: Vec2,
    pub modifiers: Modifiers,
    pub held: bool,
    pub unclaimed: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct DragGesture {
    pub started: bool,
    pub ended: bool,
    pub cancelled: bool,
    pub delta: Vec2,
    pub velocity: Vec2,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct AutoscrollGesture {
    pub origin: Pos2,
    pub pos: Pos2,
    pub ended: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct SecondaryDrag {
    pub from: Pos2,
    pub pos: Pos2,
    pub started: bool,
    pub ended: bool,
    pub cancelled: bool,
    pub modifiers: Modifiers,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ZoomGesture {
    pub factor: f32,
    pub pos: Pos2,
    pub local: Pos2,
    pub size: Vec2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyPhase {
    Capture,
    Bubble,
    Held,
}

pub use be_lib_ui_types::files::{DroppedFile, FileSource};

#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    Focus(bool),
    /// Whether the focus shows its ring (`Input::FocusVisible`).
    FocusVisible(bool),
    Modifiers(Modifiers),
    Key {
        press: KeyPress,
        evdev: Option<u32>,
        text: Option<String>,
    },
    PointerButton {
        pos: Pos2,
        button: PointerButton,
        pressed: bool,
        modifiers: Modifiers,
    },
    PointerGone,
    PointersCancelled,
    PointerMotion(Vec2),
    PointerUnlocked,
    PointerMoved(Pos2),
    /// The pointer at this point without having moved (`Input::PointerRested`).
    PointerRested(Pos2),
    ScrollStarted,
    /// `delta` is in points. `notches` is set when a mouse wheel turned, and
    /// counts its notches (each scrolls `SCROLL_LINE` points), with the sign of
    /// `delta`.
    Scroll {
        delta: Vec2,
        notches: Option<Vec2>,
    },
    ScrollEnded,
    Text(String),
    Paste(be_lib_ui_types::clipboard::ClipItem),
    Touch {
        id: TouchId,
        phase: TouchPhase,
        pos: Pos2,
        force: Option<f32>,
    },
    Pen {
        phase: PenPhase,
        pos: Pos2,
        pen: Pen,
    },
    Predicted(Pos2),
    Time(Instant),
    Zoom(f32),
    Touchpad(TouchpadGesture),
    /// So many fingers tapped together (`Input::FingerTap`).
    FingerTap(u32),
    Ime(ImeEvent),
    FileHovered,
    FileHoverCancelled,
    FileDropped(DroppedFile),
    Back(BackGesture),
    /// A key its host took ahead of the focus for an action of `window`'s view; of any in the main
    /// window (`Document::window_in_key_view`).
    InterceptedKey {
        window: crate::window::WindowId,
        press: KeyPress,
    },
    /// As `InterceptedKey`, for a modifier tapped.
    InterceptedTap {
        window: crate::window::WindowId,
        key: Key,
    },
    PointerWindow(crate::window::WindowId),
    /// The pointer event after it, whose place is in the points of the window the pointer pressed
    /// in, is over `window`, at `pos` in that one's (`PointerEvent::over`).
    PointerOver {
        window: crate::window::WindowId,
        pos: Pos2,
    },
    /// The platform gave the window the keyboard or took it (`WindowReport::Focused`), at its
    /// place among the input: what was typed before it goes where the focus was until then.
    WindowFocused(crate::window::WindowId, bool),
    PointerOutside,
}

impl Event {
    pub fn key(press: KeyPress) -> Self {
        Self::Key {
            press,
            evdev: None,
            text: None,
        }
    }

    pub fn press(&self) -> Option<KeyPress> {
        match self {
            Self::Key { press, .. } => Some(*press),
            _ => None,
        }
    }

    pub fn is_pointer(&self) -> bool {
        matches!(
            self,
            Self::PointerButton { .. }
                | Self::PointerGone
                | Self::PointersCancelled
                | Self::PointerMotion(_)
                | Self::PointerMoved(_)
                | Self::PointerRested(_)
                | Self::ScrollStarted
                | Self::Scroll { .. }
                | Self::ScrollEnded
                | Self::Touch { .. }
                | Self::Pen { .. }
                | Self::Predicted(_)
                | Self::Time(_)
                | Self::Zoom(_)
                | Self::Touchpad(_)
                | Self::PointerWindow(_)
                | Self::PointerOver { .. }
                | Self::PointerOutside
        )
    }

    pub fn is_key(&self) -> bool {
        matches!(
            self,
            Self::Key { .. }
                | Self::Text(_)
                | Self::Ime(_)
                | Self::Modifiers(_)
                | Self::InterceptedKey { .. }
                | Self::InterceptedTap { .. }
        )
    }

    pub fn modifiers(&self) -> Option<Modifiers> {
        match self {
            Self::Key { press, .. } | Self::InterceptedKey { press, .. } => Some(press.modifiers),
            Self::Modifiers(modifiers) | Self::PointerButton { modifiers, .. } => Some(*modifiers),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PointerPhase {
    Down(PointerButton),
    Move,
    Up(PointerButton),
    Cancel,
    Gone,
    ScrollStarted,
    /// As `Event::Scroll`.
    Scroll {
        delta: Vec2,
        notches: Option<Vec2>,
    },
    ScrollEnded {
        fling: Vec2,
    },
    Zoom(f32),
    Touchpad(TouchpadGesture),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PointerEvent {
    pub pointer: PointerId,
    pub window: crate::window::WindowId,
    pub phase: PointerPhase,
    pub pos: Pos2,
    /// The window it is over and where in that one's points, where a host that knows both told it
    /// in the points of the one it pressed in (`window`, `pos`).
    pub over: Option<(crate::window::WindowId, Pos2)>,
    pub modifiers: Modifiers,
    pub clicks: u32,
    pub force: Option<f32>,
    pub pen: Option<Pen>,
    pub predicted: Option<Pos2>,
    pub time: Instant,
    pub source: usize,
    /// A `Move` of a pointer that stayed where it was while what is under it moved or
    /// appeared (`Event::PointerRested`).
    pub rested: bool,
}

impl PointerEvent {
    /// The window it is over, and where in that one's points.
    pub fn under(&self) -> (crate::window::WindowId, Pos2) {
        self.over.unwrap_or((self.window, self.pos))
    }
}

#[cfg(test)]
mod tests;
