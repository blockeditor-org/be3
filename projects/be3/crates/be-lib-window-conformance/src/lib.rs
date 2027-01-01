//! The window contract's conformance suite (projects/be3/guides/beui/platforms.md, Conformance):
//! a few cases of scripted OS-level input, each with one list of what must come out of the
//! contract, the same for every platform. A platform's test puts each case's `Step`s in at its
//! OS side (XTEST under X11, trusted input through the DevTools protocol in Chromium), runs a
//! `Recorder` on the platform, and checks what it saw with `check`. A difference between
//! platforms is fixed in the platform, never by a case expecting it.

use std::borrow::Cow;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use be_lib_geometry::Vec2;
use be_lib_ui_types::{ImeEvent, Input, Key, PointerButton, ScrollDelta, WindowId};
use be_lib_window_system::app::{
    AccessibilityRequest, App, AppWindow, Frame, Lifecycle, SafeArea, Waker,
};
use be_lib_window_system::event::Event;
use be_lib_window_system::opened::OpenedWith;
use be_lib_window_system::platform::{PlatformHandle, Surface};

/// The main window's size, in logical pixels, as every case starts.
pub const WINDOW: Vec2 = Vec2::new(200.0, 150.0);

#[cfg(all(unix, not(target_os = "android")))]
pub mod unix;

/// How long a case waits for what it expects before it fails.
pub const PATIENCE: Duration = Duration::from_secs(10);

/// One thing done to the window at its OS side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// A key pressed and let go: `evdev` is its place, `code` its name in the DOM's `code`, and
    /// `text` what it types under a US layout, if anything.
    Key {
        evdev: u32,
        code: &'static str,
        text: Option<&'static str>,
    },
    /// The pointer moves to this point of the window, in logical pixels.
    Move(i32, i32),
    /// The primary button goes down where the pointer is.
    Press,
    /// The primary button comes up where the pointer is.
    Release,
    /// The wheel turns one notch towards the person, over where the pointer is.
    WheelDown,
    /// The window is resized to this many logical pixels from outside, as a person or a window
    /// manager would.
    Resize(i32, i32),
    /// The app opens `LINK`.
    OpenLink,
    /// The device goes to the time zone `name`, where the time is always `seconds` ahead of UTC.
    TimeZone { name: &'static str, seconds: i32 },
    /// The program is opened with `OPENED` while it runs: started a second time natively, and in a
    /// browser at a link to the page it is on.
    Open,
    /// The system stops the program.
    Stop,
    /// The window is asked to close from outside.
    Close,
}

/// The page `Step::OpenLink` opens.
pub const LINK: &str = "https://example.com/?a=1&b=2#c";

/// The link `Step::Open` opens the program with, whose fragment alone is the same where the page's
/// own address is the rest.
pub const OPENED: &str = "https://example.com/#opened";

/// What came out of the contract, with what differs between platforms but means the same left
/// out: positions in logical pixels, rounded, and a move to where the pointer already was not
/// at all; a scroll as its direction alone, as each system counts a notch in lines or pixels of
/// its own; and no focus, modifiers, rests or leaves.
#[derive(Clone, Debug, PartialEq)]
pub enum Seen {
    Key {
        key: Key,
        pressed: bool,
    },
    /// Text typed, whether a platform hands it with the key that typed it (`Keystroke::text`,
    /// as native platforms do), on its own (`Input::Text`) or as its input method's commit
    /// (`ImeEvent::CommitText`, as the web does, typing into the page's hidden field).
    Typed(Cow<'static, str>),
    Moved(i32, i32),
    Button {
        pressed: bool,
        at: (i32, i32),
    },
    Scrolled(Direction),
    Resized(i32, i32),
    /// The page the system was asked to open in the person's browser (`Record::opened`).
    Opened(Cow<'static, str>),
    /// How many seconds ahead of UTC the time is where the device went.
    TimeZone(i32),
    /// The fragment of the link the program was opened with.
    OpenedWith(Cow<'static, str>),
    Stopped,
    CloseRequested,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

pub struct Case {
    pub name: &'static str,
    pub steps: &'static [Step],
    pub expected: &'static [Seen],
}

const A: Step = Step::Key {
    evdev: 30,
    code: "KeyA",
    text: Some("a"),
};

const ESCAPE: Step = Step::Key {
    evdev: 1,
    code: "Escape",
    text: None,
};

/// Every case, in the order a platform's test runs them in one window: the last two are last, as
/// the system ends the program soon after it stopped it, and the close request ends the run.
pub const CASES: &[Case] = &[
    Case {
        name: "a key types its letter as it goes down",
        steps: &[A],
        expected: &[
            Seen::Key {
                key: Key::A,
                pressed: true,
            },
            Seen::Typed(Cow::Borrowed("a")),
            Seen::Key {
                key: Key::A,
                pressed: false,
            },
        ],
    },
    Case {
        name: "a key that types nothing is named all the same",
        steps: &[ESCAPE],
        expected: &[
            Seen::Key {
                key: Key::Escape,
                pressed: true,
            },
            Seen::Key {
                key: Key::Escape,
                pressed: false,
            },
        ],
    },
    Case {
        name: "the pointer moves and clicks where it is",
        steps: &[Step::Move(40, 30), Step::Press, Step::Release],
        expected: &[
            Seen::Moved(40, 30),
            Seen::Button {
                pressed: true,
                at: (40, 30),
            },
            Seen::Button {
                pressed: false,
                at: (40, 30),
            },
        ],
    },
    Case {
        name: "a wheel notch towards the person scrolls down",
        steps: &[Step::Move(100, 70), Step::WheelDown],
        expected: &[Seen::Moved(100, 70), Seen::Scrolled(Direction::Down)],
    },
    Case {
        name: "a resize from outside reports the new size",
        steps: &[Step::Resize(240, 180)],
        expected: &[Seen::Resized(240, 180)],
    },
    Case {
        name: "a link opens in the person's browser",
        steps: &[Step::OpenLink],
        expected: &[Seen::Opened(Cow::Borrowed(LINK))],
    },
    Case {
        name: "the app hears where the device goes",
        steps: &[Step::TimeZone {
            name: "Pacific/Marquesas",
            seconds: -34_200,
        }],
        expected: &[Seen::TimeZone(-34_200)],
    },
    Case {
        name: "the app hears the link it is opened with",
        steps: &[Step::Open],
        expected: &[Seen::OpenedWith(Cow::Borrowed("opened"))],
    },
    Case {
        name: "the system stops the app",
        steps: &[Step::Stop],
        expected: &[Seen::Stopped],
    },
    Case {
        name: "a close from outside asks the app",
        steps: &[Step::Close],
        expected: &[Seen::CloseRequested],
    },
];

/// Whether `seen` is what `case` expects, else what differs.
pub fn check(case: &Case, seen: &[Seen]) -> Result<(), String> {
    if seen == case.expected {
        return Ok(());
    }
    Err(format!(
        "{}:\n  expected {:?}\n  saw      {:?}",
        case.name, case.expected, seen
    ))
}

/// What a platform's `Event` is to the suite, at the scale the window was at when it came.
pub fn seen(event: &Event) -> Vec<Seen> {
    let (input, scale) = match event {
        Event::Input { input, scale, .. } => (input, scale),
        Event::Opened(opened) => {
            let fragment = |with: &OpenedWith| match with {
                OpenedWith::Link(link) => Some(link.split_once('#')?.1.to_owned()),
                _ => None,
            };
            let fragments = opened.with.iter().filter_map(fragment);
            return fragments
                .map(|fragment| Seen::OpenedWith(Cow::Owned(fragment)))
                .collect();
        }
        _ => return Vec::new(),
    };
    let at = |pos: be_lib_geometry::Pos2| {
        (
            (pos.x / scale).round() as i32,
            (pos.y / scale).round() as i32,
        )
    };
    let one = match input {
        Input::Key(stroke) => {
            let Some(key) = stroke.key else {
                return Vec::new();
            };
            let key = Seen::Key {
                key,
                pressed: stroke.pressed,
            };
            return match &stroke.text {
                Some(text) => vec![key, Seen::Typed(Cow::Owned(text.clone()))],
                None => vec![key],
            };
        }
        Input::Text(text) | Input::Ime(ImeEvent::CommitText(text)) => {
            Seen::Typed(Cow::Owned(text.clone()))
        }
        Input::PointerMoved(pos) => {
            let (x, y) = at(*pos);
            Seen::Moved(x, y)
        }
        Input::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
        } => Seen::Button {
            pressed: *pressed,
            at: at(*pos),
        },
        Input::Scroll(delta) => {
            let (ScrollDelta::Pixels(delta)
            | ScrollDelta::Lines(delta)
            | ScrollDelta::Pages(delta)) = *delta;
            Seen::Scrolled(match delta.y.abs() >= delta.x.abs() {
                true if delta.y < 0.0 => Direction::Down,
                true => Direction::Up,
                false if delta.x < 0.0 => Direction::Right,
                false => Direction::Left,
            })
        }
        _ => return Vec::new(),
    };
    vec![one]
}

#[derive(Default)]
struct State {
    /// The main window's native id (an X11 window, a Win32 handle) once it exists.
    window: Option<u64>,
    ready: bool,
    seen: Vec<Seen>,
    exited: bool,
    /// Whether the app is to open `LINK` in its next frame.
    opens: bool,
    waker: Option<Waker>,
}

/// What a `Recorder` saw, for the test putting steps in, which may be on another thread.
#[derive(Clone, Default)]
pub struct Record(Arc<(Mutex<State>, Condvar)>);

impl Record {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn change(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.state());
        self.0.1.notify_all();
    }

    fn wait<T>(&self, mut until: impl FnMut(&mut State) -> Option<T>) -> Result<T, String> {
        let deadline = Instant::now() + PATIENCE;
        let mut state = self.state();
        loop {
            if let Some(done) = until(&mut state) {
                return Ok(done);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(format!("waited {PATIENCE:?}; saw {:?}", state.seen));
            }
            state = self
                .0
                .1
                .wait_timeout(state, left)
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .0;
        }
    }

    /// Waits until the window exists, and says its native id, if it has one the suite reads.
    pub fn ready(&self) -> Result<Option<u64>, String> {
        self.wait(|state| state.ready.then_some(state.window))
    }

    /// Waits until `seen` came, then forgets everything seen so far: what a test's setup
    /// (moving the pointer in, focusing the window) leaves behind.
    pub fn settle(&self, seen: &Seen) -> Result<(), String> {
        self.wait(|state| state.seen.contains(seen).then(|| state.seen.clear()))
    }

    /// Waits for as many as `case` expects, takes them, and checks them.
    pub fn check(&self, case: &Case) -> Result<(), String> {
        let count = case.expected.len();
        let seen = self
            .wait(|state| {
                (state.seen.len() >= count).then(|| state.seen.drain(..).collect::<Vec<_>>())
            })
            .map_err(|error| format!("{}: {error}", case.name))?;
        check(case, &seen)
    }

    /// `check` for a thread that may not wait, as a browser page's: `None` until as many came
    /// as `case` expects.
    pub fn try_check(&self, case: &Case) -> Option<Result<(), String>> {
        let mut state = self.state();
        if state.seen.len() < case.expected.len() {
            return None;
        }
        let seen: Vec<Seen> = state.seen.drain(..).collect();
        Some(check(case, &seen))
    }

    /// Has the app open `LINK` in a frame of its own.
    pub fn open_link(&self) {
        self.change(|state| state.opens = true);
        self.wake();
    }

    /// The system was asked to open `url`, as the test sees at its OS side.
    pub fn opened(&self, url: String) {
        self.change(|state| state.seen.push(Seen::Opened(Cow::Owned(url))));
    }

    /// Has the app run a frame, in which a platform hears what no event tells it.
    pub fn wake(&self) {
        let waker = self.state().waker.clone();
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    /// Forgets what was seen and says what it was: a case that waited in vain leaves it.
    pub fn forget(&self) -> Vec<Seen> {
        self.state().seen.drain(..).collect()
    }

    /// Whether the window exists yet, for a thread that may not wait.
    pub fn is_ready(&self) -> bool {
        self.state().ready
    }

    /// Whether the app has exited, as a close it agreed to ends it.
    pub fn exited(&self) -> bool {
        self.state().exited
    }
}

/// An app that draws nothing and records what the contract hands it: its input as `Seen`, a
/// change of the window's size from the size it was made at and of its time zone, that the system
/// stops it, which it leaves at that, and close requests, which it agrees to.
pub struct Recorder {
    record: Record,
    /// Its one window, the main window, `WINDOW` across.
    windows: Vec<AppWindow>,
    scale: f32,
    size: Option<(u32, u32)>,
    /// Where the pointer was last seen, so a move to where it already is is not seen again.
    pointer: Option<(i32, i32)>,
    /// How far ahead of UTC the time is, once it was told.
    zone: Option<i32>,
    exited: bool,
}

impl Recorder {
    pub fn new(record: Record) -> Self {
        Self {
            record,
            windows: vec![AppWindow::new(
                WindowId::MAIN,
                be_lib_ui_types::window::WindowPlacement::AtPointer,
                WINDOW,
            )],
            scale: 1.0,
            size: None,
            pointer: None,
            zone: None,
            exited: false,
        }
    }

    fn push(&self, seen: Seen) {
        self.record.change(|state| state.seen.push(seen));
    }

    fn take_reports(&mut self) {
        if let Some(scale) = self.windows[0].reports.take_scale() {
            self.scale = scale;
        }
        if let Some(seconds) = self.windows[0].reports.take_utc_offset()
            && self.zone.replace(seconds).is_some()
        {
            self.push(Seen::TimeZone(seconds));
        }
        let Some(size) = self.windows[0].reports.take_size() else {
            return;
        };
        if self.size.replace(size).is_some_and(|before| before != size) {
            self.push(Seen::Resized(
                (size.0 as f32 / self.scale).round() as i32,
                (size.1 as f32 / self.scale).round() as i32,
            ));
        }
    }
}

fn native(surface: Option<Surface>) -> Option<u64> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let Some(Surface::Native(window)) = surface else {
        return None;
    };
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Xlib(handle) => Some(handle.window as u64),
        RawWindowHandle::Xcb(handle) => Some(handle.window.get().into()),
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get() as u64),
        _ => None,
    }
}

impl App for Recorder {
    fn app_id(&self) -> Option<String> {
        Some("be-window-conformance".to_owned())
    }

    fn windows(&self) -> &[AppWindow] {
        &self.windows
    }

    fn resumed(&mut self, platform: &mut dyn PlatformHandle) -> Result<(), String> {
        let window = native(platform.surface(WindowId::MAIN));
        self.take_reports();
        self.size = self.size.or(platform.window_size(WindowId::MAIN));
        self.record.change(|state| {
            state.window = window;
            state.waker = platform.waker();
            state.ready = true;
        });
        Ok(())
    }

    fn suspended(&mut self) {}

    fn event(&mut self, event: Event) {
        if let Event::Input { scale, .. } = &event {
            self.scale = *scale;
        }
        for seen in seen(&event) {
            if let Seen::Moved(x, y) = seen
                && self.pointer.replace((x, y)) == Some((x, y))
            {
                continue;
            }
            if let Seen::Button { at, .. } = seen {
                self.pointer = Some(at);
            }
            self.push(seen);
        }
    }

    fn has_events(&self) -> bool {
        self.windows[0].reports.pending()
    }

    fn frame(&mut self, platform: &mut dyn PlatformHandle, _safe_area: SafeArea) -> Option<Frame> {
        if self.exited {
            return None;
        }
        self.take_reports();
        if std::mem::take(&mut self.record.state().opens)
            && let Err(why) = platform.open_link(LINK)
        {
            self.record.opened(format!("nothing: {why}"));
        }
        Some(Frame {
            pending: false,
            deferred: false,
            repaint: false,
            repaint_after: Duration::MAX,
            animating: false,
            unpaced: false,
        })
    }

    fn present(&mut self) -> bool {
        false
    }

    fn lifecycle(&mut self, _change: Lifecycle) {}

    fn close_requested(&mut self) -> bool {
        self.push(Seen::CloseRequested);
        self.exit();
        true
    }

    fn stopped(&mut self, _left: Duration) {
        self.push(Seen::Stopped);
    }

    fn accessibility(&mut self, _request: AccessibilityRequest) {}

    fn refresh_interval(&self) -> Option<Duration> {
        None
    }

    fn exit(&mut self) {
        self.exited = true;
        self.record.change(|state| state.exited = true);
    }

    fn exited(&self) -> bool {
        self.exited
    }

    fn outcome(&mut self) -> Result<(), String> {
        self.exit();
        Ok(())
    }
}

#[cfg(test)]
mod tests;
