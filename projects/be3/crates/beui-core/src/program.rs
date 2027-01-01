use std::time::{Duration, Instant};

use crate::context::Context;
use beui_types::Rect;
use beui_types::TouchPhase;
use beui_types::{Event, Input, WindowId};

pub mod accessibility_dump;

use be_lib_window_system::app::{Lifecycle, Setup};
pub use be_lib_window_system::window::Refreshed;

/// What a window showed: its pixels as sRGB red, green, blue and alpha.
#[derive(Clone)]
pub struct Capture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

pub trait Program: std::any::Any {
    /// Runs a frame in the program's window, `rect`. What the platform keeps clear of it (the
    /// system's bars, a notch, the soft keyboard) is `Windows::safe_area`, which
    /// `Document::show` lays out clear of.
    fn update(&mut self, context: &Context, rect: Rect);

    fn setup(&mut self, _setup: &Setup) {}

    fn renderer_replaced(&mut self, _setup: &Setup) {}

    fn close_requested(&mut self) -> bool {
        true
    }

    /// The system stops the program (`App::stopped`), once: whether it closes its window itself
    /// (`Windows::close`) once it has saved what it holds, which it has `left` to. Its window
    /// closes then whatever it does, and at once if it answers that it does not.
    fn stopped(&mut self, _left: Duration) -> bool {
        false
    }

    /// The last it hears, once. `failed` says that a panic of its own ends it, in whichever of
    /// these that was, or that its renderer did not load, and not its window's close.
    fn exiting(&mut self, _failed: bool) {}

    /// Whether the program takes `input` for `window` itself, before beui makes the document's
    /// events of it: the platform's input after the layers' (`Layer::input`), each offered once,
    /// in order, with `time`, when the platform sampled it if it said (pens and touches mostly
    /// do). It is in the window contract's terms (`be_lib_window_system::event::Event::Input`),
    /// whether the platform or a layer (drive's) made it: positions and pixel scrolls in the
    /// window's physical pixels, at `scale` physical pixels per point, the document's unit. It is the intake's queue, so a run of moves is merged to
    /// its last within a frame unless the window asks for every sample
    /// (`Windows::want_every_sample`). What it takes no document hears, though the intake still
    /// follows the pointer, its buttons and the modifiers through it. A program that routes its windows'
    /// input itself (be-host's root) takes all of it: IME composition, touches and pens as the
    /// platform reported them, and every window's. A pointer on the on-screen keyboard is never
    /// offered, nor one pressed there until it is let go: the program hears `PointerLeft` (a pen's
    /// `Gone`) as it goes there (`SoftwareKeyboard::route`).
    ///
    /// A program that takes only part of a stream leaves its document's view of it
    /// inconsistent: under touch emulation, a press the document heard whose release or
    /// `PointersCancelled` the program took leaves the emulated finger down with no end or
    /// cancel; and a taken `Modifiers` or `Focus(false)` leaves the document's modifiers as
    /// they were until it next hears them change.
    fn input(
        &mut self,
        _window: WindowId,
        _input: &Input,
        _scale: f32,
        _time: Option<Instant>,
    ) -> bool {
        false
    }

    /// Files dragged over its window `window` from outside it, as the platform said: a program that
    /// routes its windows' input itself (be-host's root) takes them, and its document hears
    /// none (`Event::FileHovered`, `FileHoverCancelled`, `FileDropped`). Answers whether it took
    /// `drag`.
    fn file_drag(
        &mut self,
        _window: WindowId,
        _drag: &be_lib_window_system::event::FileDrag,
    ) -> bool {
        false
    }

    /// The program is opened with `opened`, as it starts, before its first frame, or while it
    /// runs: whether it took it. Else its document hears it (`reactive::on_opened`).
    fn opened(&mut self, _opened: &be_lib_window_system::opened::Opened) -> bool {
        false
    }

    fn lifecycle(&mut self, _change: Lifecycle) {}

    /// Whether it wants what its own window shows as this frame ends (`captured`), read back from
    /// the gpu while the frame waits.
    fn wants_capture(&self) -> bool {
        false
    }

    /// None from a renderer that draws nothing.
    fn captured(&mut self, _capture: Option<Capture>) {}

    fn busy(&self) -> Vec<String> {
        Vec::new()
    }

    /// Whether everything `busy` names waits on something outside the process (a server's
    /// answer), or on what waits on that: nothing in the process has work to do for it, so only
    /// that answer, or the clock reaching a timer such as a connection being declared lost, ends
    /// it. A stopped clock's `pause` moves on past it rather than waiting.
    fn waits_on_outside(&self) -> bool {
        false
    }

    /// What the program still waits on outside its window before it is in step with it, one
    /// reason each: `None` for a program with nothing outside to keep in step with (be-host
    /// names its server). drive's `synced` waits until it gives none.
    fn out_of_step(&self) -> Option<Vec<String>> {
        None
    }

    /// Whether the program knows it is not connected to what it keeps in step with outside its
    /// window, which it does not while it has yet to hear: `None` for a program with nothing
    /// outside. drive's `offline` waits until it is.
    fn offline(&self) -> Option<bool> {
        None
    }

    /// While the frame clock is stopped, when the soonest of the program's own timers for
    /// keeping in step comes due on it (a save after a quiet spell, a retry's backoff), which
    /// cannot happen until the clock gets there: drive's `synced` moves a stopped clock to it
    /// once the program is quiet but still out of step.
    fn in_step_due(&self) -> Option<Instant> {
        None
    }

    fn environment(&self) -> Vec<(String, String)> {
        Vec::new()
    }

    /// The ids of the apps it runs that `drive hold` can hold back (be-host's running apps);
    /// drive refuses `hold` with any other name.
    fn holdable(&self) -> Vec<String> {
        Vec::new()
    }

    /// Holds back one call of its apps' under a test's rounds (`drive hold APP METHOD CALL
    /// ROUNDS`, the words of `hold`): the CALLth call of METHOD the app APP starts reaches what
    /// it called ROUNDS rounds late. A program that steps nothing in rounds refuses it.
    fn hold_call(&mut self, hold: &str) -> Result<(), String> {
        Err(format!(
            "hold {hold}: the program steps nothing in rounds, so it holds no calls"
        ))
    }

    /// Whether what it holds back under a test's rounds lands within the frame that held it
    /// (`drive holds within-frame`, `across-frames`), for a test that counts frames. A program
    /// that steps nothing in rounds refuses it.
    fn hold_within_frame(&mut self, within: bool) -> Result<(), String> {
        let _ = within;
        Err("holds: the program steps nothing in rounds, so it holds no calls".to_owned())
    }

    /// What the program runs, one line each, that drive's `running` lists: `None` for a
    /// program with nothing of its own to list (be-host names each editor its root opened).
    fn running(&self) -> Option<Vec<String>> {
        None
    }

    /// The memory the program holds, one line each as `NAME BYTES`, that drive's `memory`
    /// lists: `None` for a program that reads none (be-host: its process's resident memory,
    /// then each wasm guest's linear memory, then the pictures it keeps of its apps' views).
    fn memory(&self) -> Option<Vec<String>> {
        None
    }

    /// Asks what a press at `at`, in the main window's points, reaches of what the program
    /// composites itself rather than drawing in its document (be-host under a root: the layer
    /// the root's router routes it to, and its placers), which it answers later (`take_hit`),
    /// as drive's `hit` says it. False leaves `hit` to the document.
    fn ask_hit(&mut self, _at: beui_types::Pos2) -> bool {
        false
    }

    /// What `ask_hit` asked, once the program has it.
    fn take_hit(&mut self) -> Option<String> {
        None
    }

    fn drawing(&self) -> bool {
        false
    }

    fn request_painting(&mut self) {}

    /// Whether a painting asked for (`request_painting`) has yet to be answered: a program that
    /// paints what something else draws (be-host under a root) answers a frame or more later.
    /// drive takes the painting only once answered, even under `--no-settle`.
    fn painting_pending(&self) -> bool {
        false
    }

    /// What the program's documents show out of bounds now, by window, for a driver that asks
    /// (`Document::window_overflows`): computed when asked rather than every frame.
    ///
    /// Overflows have two paths. A program drive taps directly (be-host, the root, beui-demo)
    /// reports them through its frame while drive reads them (`Drive::set_overflows_wanted`, set by
    /// beui-layer-drive's painting phase), so they come with the painting drive takes of that
    /// frame. An app is asked by its host only when the host gathers paintings (be-sdk's
    /// `Screens::paintings`), between its frames, so it answers here instead; it never turns on
    /// the per-frame path, which ran over its whole document every frame it was described.
    fn overflows(&self) -> Vec<(WindowId, String)> {
        Vec::new()
    }

    /// How the last frame went, told once it is presented, or as the next begins where it had
    /// nothing to: what that takes holds up no frame. One drawn while the clock was stopped, whose
    /// times say nothing, is not told of.
    fn framed(&mut self, _frame: &FrameTiming) {}

    /// How its last frames went, as text to send whoever looks into why they were late, which
    /// drive's `performance` prints: `None` for a program that keeps none.
    fn performance(&self) -> Option<String> {
        None
    }

    fn other_frames(&mut self) -> Vec<(String, FrameTimes)> {
        Vec::new()
    }
}

/// When a frame began and what each part of it took, as the runner that ran it saw it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameTiming {
    /// The display's refresh it began for, if the platform said.
    pub refreshed: Option<Refreshed>,
    pub started: Instant,
    /// How long until the program and the layers had made what it shows, from `started`.
    pub updated: Duration,
    /// How long drawing that took, encoding it for the GPU.
    pub prepared: Duration,
    /// How long presenting it took: waiting for the surface's next texture, submitting and
    /// handing it over. Zero for a frame that showed nothing new.
    pub presented: Duration,
    /// The display's refreshes that passed since the frame before while something moved, in a
    /// window in sight.
    pub missed: u32,
    /// Whether something still moves after it: an animation, or a scroll.
    pub moves: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameTimes {
    pub count: u64,
    pub longest: Duration,
    /// How many pixels they painted, where that is counted, apart from those copied.
    pub painted: u64,
}

impl FrameTimes {
    pub fn add(&mut self, took: Duration) {
        self.count += 1;
        self.longest = self.longest.max(took);
    }

    pub fn merge(&mut self, other: Self) {
        self.count += other.count;
        self.longest = self.longest.max(other.longest);
        self.painted += other.painted;
    }
}

/// The most keys a frame hears. What a tool types at once, or what piled up behind a slow frame,
/// can be thousands, each of which costs what an edit costs: heard in one frame, nothing would show
/// until the last of them, and an app's host would take it for hung.
const KEYS_A_FRAME: usize = 64;

/// Takes from `pending` what the next frame hears, and leaves the rest to the frames after it: it
/// ends before a press that follows typing, so what was typed is laid out by the time it is
/// pressed, and after `KEYS_A_FRAME` keys.
pub fn next_batch(pending: &mut Vec<Event>) -> Vec<Event> {
    let typed = pending.iter().position(|event| match event {
        Event::Key { press, .. } => !press.key.is_modifier(),
        Event::Text(_) | Event::Paste(_) | Event::Ime(_) => true,
        _ => false,
    });
    let press = typed.and_then(|start| {
        pending[start..]
            .iter()
            .position(|event| {
                matches!(
                    event,
                    Event::PointerButton { pressed: true, .. }
                        | Event::Touch {
                            phase: TouchPhase::Start,
                            ..
                        }
                        | Event::Pen {
                            phase: beui_types::PenPhase::Down(_),
                            ..
                        }
                )
            })
            .map(|offset| start + offset)
    });
    let beyond = pending
        .iter()
        .enumerate()
        .filter(|(_, event)| match event {
            Event::Key { press, .. } => press.pressed && !press.key.is_modifier(),
            Event::Ime(_) => true,
            _ => false,
        })
        .nth(KEYS_A_FRAME)
        .map(|(at, _)| at);
    match press.into_iter().chain(beyond).min() {
        Some(at) => {
            let rest = pending.split_off(at);
            std::mem::replace(pending, rest)
        }
        None => std::mem::take(pending),
    }
}

#[cfg(test)]
mod tests;
