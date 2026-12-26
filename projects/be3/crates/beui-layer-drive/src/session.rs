use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use be_lib_window_system::app::{Frame, Lifecycle};
use be_lib_window_system::clip::Clip;
use be_lib_window_system::clipboard::PasteAnswer;
use be_lib_window_system::event::FileDrag;
use be_lib_window_system::file_picker::{FilePickAnswer, FilePickRequest};
use be_lib_window_system::file_saver::{FileSaveAnswer, FileSaveRequest};
use be_lib_window_system::platform::PlatformHandle;
use be_lib_window_system::window::{Resize, WindowSize, WindowState};
use beui_core::context::Context;
use beui_core::frame_output::{FrameOutput, WindowOutput};
use beui_core::program::FrameTimes;
use beui_core::program::accessibility_dump::{ACTIONS, AccessibilityDump, Line, Rendered};
use beui_core::window::WindowHosting;
use beui_runner::Units;
use beui_runner::renderer::Capture;
use beui_runner::{Above, Incoming, Layer, LayerFrame, Shown};
use beui_types::ActionGroup;
use beui_types::ClipItem;
use beui_types::DroppedFile;
use beui_types::FileSave;
use beui_types::Keyboard;
use beui_types::WindowId;
use beui_types::clipboard::formats;
use beui_types::drive;
use beui_types::{Input, PointerButton, TouchPhase, WindowReport};
use beui_types::{Pos2, Rect, Vec2, pos2};

use crate::gestures::{Frames, Gestures};
use crate::record::Recording;
use crate::target::{coordinates, hidden, locate, node, place, point, scaled, shown_part};
use crate::{Inbox, Reply, Request, changes};

/// What a `close` answers once the program closed its window.
const CLOSED: &str = "The window closed.\n";

const CHANGES: usize = 60;
const NOTHING_OUTSIDE: &str = "this program has nothing outside its window to keep in step with";
const NOTHING_RUNNING: &str = "this program lists nothing it runs";
const NOTHING_KEPT: &str = "this program opens the pages it is asked to, and keeps none to list";
const NO_MEMORY: &str = "this program reads no memory of its own";
const NO_FRAMES_KEPT: &str = "this program keeps no report of its frames";
const FRAME: Duration = Duration::from_micros(16_667);

/// The frames a long pause is divided into, before the last few of a frame interval each.
const PAUSE_FRAMES: u32 = 64;
const CLIPBOARD_WAIT: Duration = Duration::from_secs(5);

pub const USAGE: &str = "Session:
  settle                    wait until nothing is left to draw
  pause MILLISECONDS        let that much time pass, by the program's clock
  clock stop / clock run    stop the program's clock, so time passes only with pause, frame by frame
  hurry off / hurry on      stop or start the program's shortcuts for a driven run, such as saving at once,
                            so it waits as it does for a person
  present late / present now  take in what the program's own programs present (be-host's apps)
                            only at the next frame, so a frame is drawn between an app's layout
                            and its present; or as soon as it comes
  hold NAME / hold off      hold back everything the program's own program NAME sends it (a be-host
                            app, by its id) as though it were slow to answer, counting it settled,
                            until hold off hands it all over in order
  hold APP METHOD CALL ROUNDS  under a test's rounds (be-host in process), hold back the CALLth call
                            of METHOD (package/interface#method) the app APP starts: it reaches what
                            it called ROUNDS rounds late, and what APP sends after it waits behind it
  holds within-frame / holds across-frames  under a test's rounds, have what is held back land
                            within the frame that held it, and no frame end early, for a test that
                            counts frames; or let a seed's frame deadlines leave it for a later frame
  step on / step off        with the clock stopped, run no frame between commands, so each command
                            runs only its own frames; or run the frames the program asks for
  frames                    how many frames ran since the last frames, and how long the longest one
                            took: the window's in wall time, and those the program ran elsewhere,
                            such as be-host's apps' steps, each in the CPU time of its thread; and
                            how long after input what shows first and last changed, in frames after
                            its own and in wall time
  record start DIR / record stop   draw every frame and keep each that changes what shows in DIR,
                            with frames.tsv saying when, whether it animated, whether input was
                            held and where the pen touched; `drive epaper DIR` says what an
                            e-paper panel would flash
  lose-gpu                  destroy the device the window draws with, as a lost GPU is, and settle
                            once the program goes on on the device the renderer opens in its place
                            (Program::renderer_replaced); the wgpu renderer only
  close                     ask the window to close, as its close button does; a program that stays
                            open, to ask about unsaved changes, answers with what changed
  synced                    wait until the program has settled and says it waits on nothing outside
                            its window (Program::out_of_step), such as be-host connected with
                            nothing left to send and everything it missed asked for; an error for a
                            program with nothing outside to keep in step with
  offline                   wait until the program says it is not connected to what it keeps in step
                            with (Program::connected), as after its network went away
  help                      this
Reading the program:
  tree                      the accessibility tree, one node per line
  ids                       every test id on screen, with where it is
  find TARGET [reveal|shown]   where TARGET is; reveal scrolls it into view when a scroll cuts or
                            hides it, as input does, and says where it shows, ending in revealed
                            when it scrolled; shown says where the part of it that shows is,
                            without scrolling
  comps [--internals]       component tree, optionally including component internals
  hit TARGET                what a press at TARGET would reach: the Interactives along its path,
                            the components that made them and what each handles; under a root,
                            the topmost of the root's layers there and its placers
  actions [all]             the actions the command palette would list (all: every one)
  act ID [PANE]             run the action ID as the command palette would, in PANE's app when given
  a11y TARGET               the node a screen reader would act on, and the actions it offers
  a11y TARGET ACTION [VALUE]   do what a screen reader does: click, focus, increment, set VALUE, ...
  wait [not] TEXT|#TEST_ID [over X,Y]   wait until a line of the tree contains TEXT, or the test id
                            is on screen, with its node over the point X,Y if given; with not,
                            until it is not. reveal, shown and not are words of their own: quote a
                            target that contains them
  env                       NAME=VALUE lines a program needs to show its windows inside the program,
                            such as WAYLAND_DISPLAY; empty when the program hosts no programs
  windows                   the program's windows, each one's number and size
  paint FILE.paint|FILE.png [TARGET] [in WINDOW]   what a window of the program paints (the main
                            one unless WINDOW names another), apps included, of TARGET only when
                            given, as a paint snapshot, or drawn into a PNG with what an app draws
                            itself left as placeholders;
                            in platform, what reaches the platform instead, below the layers that
                            compose the program's windows, such as space's 3D scene
  overflows                 what the program shows out of bounds, apps included, one per line:
                            cut off where nothing scrolls to it, drawn outside its own box, or
                            with its outline cut while its box shows
  running                   what the program runs, one per line: be-host's editors its root
                            opened, each as its app and block
  opened                    the pages the program was asked to open in a browser, one per
                            line, which a test's in-process be-host keeps rather than opens
  memory                    the memory the program holds, NAME BYTES per line: be-host's resident
                            memory, then each wasm guest's linear memory
  performance               how the program's last frames went, second by second and the worst
                            apart: be-host's report, as its Copy performance report copies it
The platform's side:
  shot FILE.png [TARGET] [in WINDOW]   a screenshot of what the platform shows, of TARGET only
                            when given (the main window unless in WINDOW names another display's)
  resize WIDTHxHEIGHT[@SCALE]   resize the headless window, and its scale when given
  resize screen WIDTHxHEIGHT    the screen a fullscreen headless window fills
  focus / blur              the window gains or loses focus; blur cancels the pointers and lets go of held keys
  network                   the platform says the network changed, as when it comes back, so a
                            program waiting to reconnect tries at once
  background / foreground   the platform puts the program out of sight, as a phone does with an app
                            left for another, or brings it back
  clipboard [TEXT]          read the clipboard, or put TEXT on it
  upload FILE [TARGET]      answer the file dialog with FILE once one opens, clicking TARGET
                            first to open it
  save FILE [TARGET]        answer the save dialog by writing what it saves to FILE once one
                            opens, clicking TARGET first to open it
  dismiss                   cancel the oldest open file or save dialog
  grab FILE...              drag FILEs in from outside, over where the pointer is; move carries them
  drop [TARGET]             drop the grabbed files; ungrab takes them away again. These too may end
                            with in WINDOW, for the window they are over
  xr HAND pose X Y Z [YAW PITCH]   a controller, as a layer that shows windows in 3D (space) reads
                            it: HAND (left or right) at X, Y, Z metres, its laser turned YAW
                            degrees left and PITCH up from straight ahead (-Z)
  xr HAND point TARGET      aim HAND's laser, from where the hand is, at TARGET in the program's tree
  xr HAND trigger VALUE / xr HAND squeeze VALUE   pull the trigger or the grip, from 0 to 1
  xr HAND click TARGET      point at TARGET, then pull and let go of the trigger
  xr HAND lost              the controller is no longer tracked
Input (it reaches the program, unless --into=LAYER before the command sends it into LAYER from below,
where the platform's input would come from; state is what that place sees). Any of these may end
with in WINDOW, a number `windows` lists: its targets are then found among that window's nodes and
its input goes to that window, in its points:
  state                     window, cursor, pointer, fingers, held keys, input method, dialogs
  click TARGET [right|middle|double]
  move TARGET               move the pointer onto TARGET (hover)
  down TARGET [BUTTON] / up [TARGET] [BUTTON]   press and let go, for any gesture; BUTTON is
                            right, middle, back, forward or button:CODE (an evdev code,
                            such as button:0x115)
  drag FROM TO [STEPS] [BUTTON]   press BUTTON (left), move in STEPS (2), let go
  wheel TARGET TICKS [XTICKS]   turn a mouse wheel, down (right) when positive
  scroll TARGET DY [DX]     a touchpad scroll of DY pixels, down when positive
  zoom TARGET FACTOR        a touchpad pinch, such as 2 to zoom in or 0.5 out
  leave                     the pointer leaves the window
  motion DX DY              a mouse moving DX, DY pixels with the pointer locked, as a game's look
                            or a host's steering reads it
  tap TARGET [FINGER]
  swipe FROM TO [FINGER]
  pinch TARGET FACTOR       two fingers spreading (FACTOR > 1) or closing around TARGET
  touch down|move|up|cancel [FINGER=]TARGET...   fingers 0, 1, ... step by step, all in one
                            frame; cancel is the system taking a finger back, as for a gesture
  touch up / touch cancel   lift or cancel every finger
  pen move TARGET [PRESSURE [STEPS [PER_FRAME]]]   the pen hovers over TARGET, or moves there
                            pressed down with PRESSURE, in STEPS (1) samples, PER_FRAME (1) in
                            each frame
  pen down TARGET [PRESSURE]   the tip touches TARGET, PRESSURE from 0 to 1 (0.5)
  pen up [TARGET]           the tip lifts; the pen stays in range
  pen draw FROM TO [STEPS [PER_FRAME]]   the tip down at FROM, along in STEPS (8) with the
                            pressure rising and falling, PER_FRAME (1) samples in each frame, and
                            up at TO
  pen leave                 the pen goes out of range
  back                      the system back gesture, whole
  back [left|right] / back PROGRESS / back commit|cancel   step by step, PROGRESS from 0 to 1
  type TEXT                 type TEXT key by key, as a US keyboard would (a newline presses Enter);
                            a character no key makes arrives as text alone
  key CHORD...              press and let go of each chord, such as ctrl+z or Enter
  keydown KEY... / keyup KEY...   hold keys down and let go; keydown on a held key repeats it
  ime compose TEXT / ime commit [TEXT] / ime cancel   an input method's composition
A TARGET is #TEST_ID, #TEST_ID+X,Y (that far from its top left corner), X,Y or X,Y,WIDTH,HEIGHT
in the tree's pixels, or text found in one line of the tree. Below another layer (--into, or a
shot under one), a named target is found in the program and carried down to where it shows there,
while X,Y and X,Y,WIDTH,HEIGHT are that place's own pixels, such as the platform window's.
Every command that gives input waits for the program to settle and answers with what changed in the tree,
at most 60 lines of it; before the command, --changes=N|all changes that (--changes=0 answers with
nothing, without comparing the trees), and --no-settle answers after the frame that took the input
instead of waiting. On a session command (settle, clock, hurry, present and the like), --no-settle
answers after one frame instead of once the program settles.";

pub const PANE: char = '\u{1f}';

const PLATFORM: u64 = u64::MAX;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Session,
    Reading,
    Platform,
    Input,
}

fn kind(command: &str) -> Option<Kind> {
    Some(match command {
        "help" | "settle" | "pause" | "clock" | "hurry" | "present" | "store" | "pastes"
        | "hold" | "holds" | "step" | "frames" | "record" | "close" | "synced" | "offline"
        | "network" | "background" | "foreground" | "lose-gpu" => Kind::Session,
        "tree" | "ids" | "find" | "comps" | "hit" | "actions" | "act" | "a11y" | "wait" | "env"
        | "windows" | "paint" | "overflows" | "running" | "opened" | "memory" | "performance" => {
            Kind::Reading
        }
        // Old names, here only so the parser refuses them with a pointer to the new forms.
        "gone" | "reveal" | "shown" => Kind::Reading,
        "shot" | "resize" | "focus" | "blur" | "clipboard" | "upload" | "save" | "dismiss"
        | "grab" | "drop" | "ungrab" | "xr" => Kind::Platform,
        "state" | "click" | "move" | "down" | "up" | "drag" | "wheel" | "scroll" | "zoom"
        | "leave" | "motion" | "tap" | "swipe" | "pinch" | "touch" | "pen" | "back" | "type"
        | "key" | "keydown" | "keyup" | "ime" => Kind::Input,
        _ => return None,
    })
}

/// The drive layer: a [`Layer`] in the stack every platform's runner carries, so its input
/// lands among the platform's own events and everything above it runs as it does in a window.
///
/// [`Drive::taps`] makes one tap under each layer `under` names, all sharing one [`Session`].
/// The session takes each command in the lowest tap's `input`, starts it in the `input` of the
/// tap it goes to (`--into=LAYER`), steps its clock in the lowest tap's `now`, and answers from
/// the lowest tap's hooks. A tap under a layer carries a named target down through the layers
/// above it (`Above::from_program`) and sends physical pixels, as a platform does. The lowest
/// tap also stands in for the file and save dialogs and reaches the clipboard and resizing
/// through the services below it.
///
/// It keeps the accessibility tree from what each frame says changed of it, as a screen reader
/// does (`tree`), and writes it out as text only when a command reads it, and then describes only
/// the nodes that changed or moved again.
pub struct Drive {
    session: Rc<RefCell<Session>>,
    tap: usize,
    context: Option<Context>,
}

impl Drive {
    pub fn new(inbox: Inbox) -> Self {
        Self::taps(inbox, &[None]).remove(0)
    }

    pub fn taps(inbox: Inbox, under: &[Option<&str>]) -> Vec<Self> {
        let names = under.iter().map(|name| name.map(str::to_owned)).collect();
        let session = Rc::new(RefCell::new(Session::new(inbox, names)));
        (0..under.len())
            .map(|tap| Self {
                session: Rc::clone(&session),
                tap,
                context: None,
            })
            .collect()
    }

    fn bottom(&self) -> bool {
        self.tap == 0
    }

    /// The accessibility tree of the last frame, which goes on as later ones run.
    pub fn tree(&self) -> AccessibilityDump {
        self.session.borrow().tree.clone()
    }
}

impl Layer for Drive {
    fn attach(&mut self, context: &Context) {
        context.drive().set_automated(true);
        self.context = Some(context.clone());
    }

    fn setup(&mut self, setup: &be_lib_window_system::app::Setup) {
        self.session.borrow().inbox.set_waker(setup.waker.clone());
    }

    fn now(&mut self, now: Instant) -> Instant {
        match (self.bottom(), &self.context) {
            (true, Some(context)) => self.session.borrow().step_clock(now, context),
            _ => now,
        }
    }

    fn input(&mut self, incoming: &mut Vec<Incoming>, frame: &mut LayerFrame<'_>) {
        let mut session = self.session.borrow_mut();
        let context = frame.context;
        let tree = session.tree.clone();
        let view = View::of(&tree, frame);
        if self.bottom() {
            session.begin(&view, frame);
        }
        session.start_pending(self.tap, &view, frame);
        if self.bottom() {
            context.drive().set_waits(session.waits());
        }
        context
            .drive()
            .set_overflows_wanted(session.reading_overflows(self.tap));
        session.push_steps(self.tap, incoming, frame.started);
        if self.bottom()
            && let Some(recording) = &mut session.recording
        {
            recording.delivered(incoming);
        }
    }

    fn output(&mut self, shown: &mut Shown, output: &FrameOutput, _frame: &mut LayerFrame<'_>) {
        let mut session = self.session.borrow_mut();
        session.shown[self.tap] = shown.main().cloned();
        if self.bottom() {
            session.tree.follow(output);
        }
    }

    fn framed(&mut self, run: &mut Frame, output: &FrameOutput, frame: &mut LayerFrame<'_>) {
        if !self.bottom() {
            return;
        }
        let mut session = self.session.borrow_mut();
        let tree = session.tree.clone();
        let view = View::of(&tree, frame);
        session.end(&view, run, output, frame);
    }

    fn holds_frames(&self) -> bool {
        self.bottom() && self.session.borrow().holds_frames()
    }

    fn wants_sight(&self) -> bool {
        self.bottom() && self.session.borrow().wants_sight()
    }

    fn wants_capture(&self, window: WindowId, drawn: bool) -> bool {
        self.bottom() && self.session.borrow().wants_capture(window, drawn)
    }

    fn captured(&mut self, window: WindowId, capture: Option<Capture>) {
        self.session.borrow_mut().captured(window, capture);
    }

    fn take_device_loss(&mut self) -> bool {
        self.bottom() && self.session.borrow_mut().take_device_loss()
    }

    fn device_lost(&mut self, lost: bool) {
        self.session.borrow_mut().device_lost(lost);
    }

    fn pick_file(
        &mut self,
        request: FilePickRequest,
        answer: FilePickAnswer,
        below: &mut dyn PlatformHandle,
    ) {
        match self.bottom() && !cfg!(target_arch = "wasm32") {
            true => self.session.borrow_mut().pick_file(request, answer),
            false => below.pick_file(request, answer),
        }
    }

    fn save_file(
        &mut self,
        request: FileSaveRequest,
        answer: FileSaveAnswer,
        below: &mut dyn PlatformHandle,
    ) {
        match self.bottom() && !cfg!(target_arch = "wasm32") {
            true => self.session.borrow_mut().save_file(request, answer),
            false => below.save_file(request, answer),
        }
    }
}

struct View<'a> {
    accessibility: &'a AccessibilityDump,
    pixels_per_point: f32,
    now: Instant,
    platform: Vec2,
    program: Vec2,
    fullscreen: bool,
}

impl<'a> View<'a> {
    fn of(accessibility: &'a AccessibilityDump, frame: &LayerFrame<'_>) -> Self {
        let pixels_per_point = frame.view.pixels_per_point;
        let platform = frame.view.platform / pixels_per_point;
        Self {
            accessibility,
            pixels_per_point,
            now: frame.context.clock().now(),
            platform,
            program: frame
                .context
                .windows()
                .size(WindowId::MAIN)
                .unwrap_or(platform),
            fullscreen: frame.context.windows().fullscreen(),
        }
    }

    fn rendered(&self) -> Rc<Rendered> {
        self.accessibility.rendered()
    }
}

struct Settled {
    busy: Vec<String>,
    drawing: bool,
    /// Whether a painting asked of the program has yet to be answered (`painting_pending`).
    painting: bool,
    /// While `synced` waits: what keeps the program from being in step with its server.
    out_of_step: Vec<String>,
    /// While `offline` waits: whether the program is connected.
    connected: Option<bool>,
    /// What the program answered a `hit` asked of it, once it did (`Program::take_hit`).
    hit: Option<String>,
}

/// How far a pause with `remaining` left moves a stopped clock for the next frame: a frame
/// interval, or more while a long pause has many left, so a pause takes a bounded number of
/// frames. Each is run once the apps have answered the one before, so a minute of frames
/// would otherwise take as many round trips as it has frame intervals.
fn pause_step(remaining: Duration) -> Duration {
    remaining.min(FRAME.max(remaining / PAUSE_FRAMES))
}

fn frame_busy(run: &Frame, clock_stopped: bool) -> Vec<String> {
    let mut reasons = Vec::new();
    if run.deferred {
        reasons.push("input or events wait to be handled".to_owned());
    }
    if !clock_stopped && (run.repaint || run.repaint_after.is_zero()) {
        reasons.push(
            match run.animating {
                true => "an animation runs",
                false => "a frame asks for another",
            }
            .to_owned(),
        );
    }
    reasons
}

fn frame_held(run: &Frame, clock_stopped: bool) -> Option<String> {
    (clock_stopped && (run.repaint || run.repaint_after.is_zero())).then(|| {
        format!(
            "{} waits for the stopped clock: `pause` lets time pass",
            match run.animating {
                true => "an animation",
                false => "a frame",
            }
        )
    })
}

enum Phase {
    Input {
        steps: VecDeque<Vec<Incoming>>,
        before: Rc<Rendered>,
        then: Option<Box<Phase>>,
    },
    Settling {
        before: Option<Rc<Rendered>>,
    },
    /// A `close` the program put off (to close what it shows first, or to ask about unsaved
    /// changes): answered as it settles, with what changed, or, should the program close its
    /// window meanwhile, as closed (`Drop for Session`).
    Closing {
        before: Option<Rc<Rendered>>,
    },
    Syncing,
    Offline,
    Waiting {
        text: String,
        present: bool,
        over: Option<Pos2>,
    },
    Pausing {
        until: Instant,
    },
    Acting {
        id: String,
        before: Rc<Rendered>,
    },
    Actions {
        all: bool,
    },
    Windows,
    Hitting,
    /// `hit` of what the program composites itself, which it answers once it has it
    /// (`Program::take_hit`).
    ProgramHitting,
    Components,
    Uploading {
        file: PathBuf,
        before: Rc<Rendered>,
    },
    Saving {
        file: PathBuf,
        before: Rc<Rendered>,
    },
    Capturing {
        window: WindowId,
        target: Option<String>,
        crop: Option<Rect>,
        drawn: bool,
    },
    /// `lose-gpu`, until the runner asked the renderer to lose its device (`take_device_loss`).
    LosingDevice,
    Painting {
        asked: bool,
        ready: bool,
        target: Option<String>,
        crop: Option<[f32; 4]>,
        window: u64,
        overflows: bool,
    },
    Reading {
        pasted: std::sync::mpsc::Receiver<ClipItem>,
        until: Instant,
    },
    Revealing {
        revealed: Vec<accesskit::NodeId>,
        before: Rc<Rendered>,
    },
}

struct Active {
    request: Request,
    phase: Phase,
    tap: usize,
    immediate: bool,
    changes: Option<usize>,
    skipped: usize,
}

struct Pending {
    request: Request,
    tap: usize,
    immediate: bool,
    changes: Option<usize>,
    skipped: usize,
    revealed: Vec<accesskit::NodeId>,
    before: Option<Rc<Rendered>>,
}

enum Started {
    Done(Reply),
    Phase(Phase),
}

/// A window of the program, where it shows more than one, as its last frame drew it.
#[derive(Clone)]
struct Window {
    id: WindowId,
    /// Its nodes in the accessibility tree, which a target named `in WINDOW` is among.
    nodes: Rc<be_lib_stable_hash::HashSet<accesskit::NodeId>>,
    state: WindowState,
    size: Vec2,
    scale: f32,
}

impl Window {
    fn lines(&self, rendered: &Rendered) -> Vec<Rc<Line>> {
        let lines = rendered.lines().iter();
        lines
            .filter(|line| self.nodes.contains(&line.id))
            .cloned()
            .collect()
    }
}

/// One drive session, shared by every tap of a stack.
///
/// While the clock is stopped (`clock stop`), a frame drive asks for (a `pause`, a gesture's
/// steps, waiting input) runs at once instead of at the next 60 Hz tick, as does a frame the
/// program asks for while a command waits on it and the program says it is busy; any other
/// frame the program asks for on its own is still paced, so a program that animates forever
/// does not spin.
struct Session {
    inbox: Inbox,
    taps: Vec<Option<String>>,
    active: Option<Active>,
    pending: Option<Pending>,
    flush: Option<(usize, Vec<Incoming>)>,
    gestures: Vec<Gestures>,
    grabbed: Vec<DroppedFile>,
    clock_stopped: bool,
    /// Whether the program had nothing to wait for as of the last frame. A pause moves a
    /// stopped clock on only then, so each frame it runs has been answered by the apps (which
    /// work on threads of their own) before the next, and what a pause runs does not depend on
    /// how fast they are.
    quiet: bool,
    /// Whether all the program is busy with waits outside it (`Program::waits_on_outside`), a
    /// server's answer, which a stopped clock's pause moves past as it would a quiet program:
    /// its arrival comes when it comes, and the clock may be what ends it (a connection
    /// declared lost).
    outside: bool,
    /// While `synced` waits on a stopped clock: when the program's own timers for keeping in
    /// step next come due on it (`Program::in_step_due`), which the clock is moved to once the
    /// program is quiet.
    in_step_due: Option<Instant>,
    unhurried: bool,
    presents_late: bool,
    held: Option<String>,
    /// `step on`: with the clock stopped, frames run only for commands (`holds_frames`).
    stepping: bool,
    focused: bool,
    /// The window last pressed in.
    keyboard_in: WindowId,
    picks: Vec<(u64, FilePickRequest, FilePickAnswer)>,
    saves: Vec<(u64, FileSaveRequest, FileSaveAnswer)>,
    dialogs: u64,
    frames: FrameTimes,
    answers: Answers,
    other_frames: BTreeMap<String, FrameTimes>,
    shown: Vec<Option<WindowOutput>>,
    /// The program's accessibility tree, kept from what each frame says changed of it.
    tree: AccessibilityDump,
    windows: Vec<Window>,
    recording: Option<Recording>,
}

/// How soon what shows changed after input, since `frames` was last asked.
#[derive(Default)]
struct Answers {
    /// When the input no picture answered yet came, and in how many frames since.
    waiting: Option<(Instant, usize)>,
    /// The longest an input waited for the first frame that changed what shows, in frames after
    /// its own and in wall time.
    slowest: Option<(usize, Duration)>,
    /// When the last input came, and how long after it the last changed picture did.
    last: Option<(Instant, Duration)>,
}

impl Answers {
    fn input(&mut self, at: Instant) {
        self.waiting.get_or_insert((at, 0));
        self.last = Some((at, Duration::ZERO));
    }

    fn framed(&mut self, changed: bool) {
        if !changed {
            if let Some((_, frames)) = &mut self.waiting {
                *frames += 1;
            }
            return;
        }
        if let Some((at, after)) = &mut self.last {
            *after = at.elapsed();
        }
        if let Some((at, frames)) = self.waiting.take() {
            let (most, longest) = self.slowest.unwrap_or_default();
            self.slowest = Some((most.max(frames), longest.max(at.elapsed())));
        }
    }

    fn describe(&self) -> String {
        let ms = |time: Duration| time.as_secs_f64() * 1000.0;
        let mut text = String::new();
        if let Some((frames, longest)) = self.slowest {
            text.push_str(&format!(
                "input: what shows changed at most {frames} frames and {:.3} ms after it",
                ms(longest)
            ));
        }
        if let (Some((_, after)), Some(_)) = (self.last, self.slowest) {
            text.push_str(&format!(", last {:.3} ms after the last one\n", ms(after)));
        }
        if self.waiting.is_some() {
            text.push_str("input: nothing that shows changed after the last one\n");
        }
        text
    }
}

/// A program that closes its window while a `close` it put off waits (`Phase::Closing`) drops
/// its layers, this session among them, before it exits: the `close` is answered as closed, as
/// one the program closed at once is.
impl Drop for Session {
    fn drop(&mut self) {
        if let Some(active) = self
            .active
            .take_if(|active| matches!(active.phase, Phase::Closing { .. }))
        {
            (active.request.reply)(Reply::Text(CLOSED.to_owned()));
        }
    }
}

impl Session {
    fn new(inbox: Inbox, taps: Vec<Option<String>>) -> Self {
        Self {
            inbox,
            gestures: taps.iter().map(|_| Gestures::default()).collect(),
            shown: taps.iter().map(|_| None).collect(),
            tree: AccessibilityDump::new(),
            taps,
            active: None,
            pending: None,
            flush: None,
            grabbed: Vec::new(),
            clock_stopped: false,
            quiet: true,
            outside: false,
            in_step_due: None,
            unhurried: false,
            presents_late: false,
            held: None,
            stepping: false,
            focused: true,
            keyboard_in: WindowId::MAIN,
            picks: Vec::new(),
            saves: Vec::new(),
            dialogs: 0,
            frames: FrameTimes::default(),
            answers: Answers::default(),
            other_frames: BTreeMap::new(),
            windows: Vec::new(),
            recording: None,
        }
    }

    fn top(&self) -> usize {
        self.taps.len() - 1
    }

    fn tap(&self, command: &str, into: Option<&str>) -> Result<usize, String> {
        let kind = kind(command).ok_or_else(|| format!("unknown command {command}\n{USAGE}"))?;
        match (kind, into) {
            (Kind::Session | Kind::Platform, None) => Ok(0),
            (Kind::Reading, None) | (Kind::Input, None) => Ok(self.top()),
            (Kind::Session, Some(_)) => Err(format!("{command} is the session's; it takes no --into")),
            (Kind::Platform, Some(_)) => Err(format!(
                "{command} goes to the platform, below every layer; it takes no --into"
            )),
            (Kind::Reading, Some(_)) => {
                Err(format!("{command} reads the program itself; it takes no --into"))
            }
            (Kind::Input, Some(into)) => self
                .taps
                .iter()
                .position(|name| name.as_deref() == Some(into))
                .ok_or_else(|| {
                    let names: Vec<&str> = self.taps.iter().flatten().map(String::as_str).collect();
                    match names.is_empty() {
                        true => format!(
                            "--into={into} names no layer: no other layer is stacked, so input goes straight to the program"
                        ),
                        false => format!(
                            "--into takes a layer with a drive tap under it ({}), not {into}",
                            names.join(", ")
                        ),
                    }
                }),
        }
    }

    /// Under `step on` with the clock stopped, the program runs no frame between commands: each
    /// frame is one a command runs, so what a command sees never depends on how soon the next one
    /// came. Off by default: a program that serves others while no command runs (a device whose
    /// hosted block another device in the test joins) needs its frames.
    fn holds_frames(&self) -> bool {
        self.stepping
            && self.clock_stopped
            && self.active.is_none()
            && self.pending.is_none()
            && self.flush.is_none()
            && !self.inbox.waiting()
    }

    /// Whether it waits for the program to be done (`Drive::waits`): while hurried always, as
    /// each frame then comes as soon as the last is done, and else while a command waits that did
    /// not say `--no-settle`, or that waits for the server whatever it said.
    fn waits(&self) -> bool {
        let pending = self
            .pending
            .as_ref()
            .is_some_and(|pending| !pending.immediate);
        let active = self.active.as_ref().is_some_and(|active| {
            !active.immediate || matches!(active.phase, Phase::Syncing | Phase::Offline)
        });
        !self.unhurried || pending || active
    }

    fn take_frames(&mut self) -> String {
        let window = std::mem::take(&mut self.frames);
        let others = std::mem::take(&mut self.other_frames);
        std::iter::once(("window".to_owned(), window))
            .chain(others)
            .map(|(name, times)| {
                let painted = match times.painted {
                    0 => String::new(),
                    pixels => format!(", {pixels} pixels painted"),
                };
                format!(
                    "{name}: {} frames, the longest {:.3} ms{painted}\n",
                    times.count,
                    times.longest.as_secs_f64() * 1000.0
                )
            })
            .chain([std::mem::take(&mut self.answers).describe()])
            .collect()
    }

    fn step_clock(&self, now: Instant, context: &Context) -> Instant {
        if let Some(Active {
            phase: Phase::Pausing { until },
            ..
        }) = &self.active
            && self.clock_stopped
            && (self.quiet || self.outside)
        {
            let step = pause_step(until.saturating_duration_since(context.clock().now()));
            context.clock().advance(step);
            return now + step;
        }
        // Quiet but out of step, the program waits on its own timers (a save after a quiet
        // spell, a retry's backoff), which a stopped clock never brings: it moves to the soonest.
        if let Some(Active {
            phase: Phase::Syncing,
            ..
        }) = &self.active
            && self.clock_stopped
            && self.quiet
            && let Some(due) = self.in_step_due
        {
            let step = due.saturating_duration_since(context.clock().now());
            context.clock().advance(step);
            return now + step;
        }
        now
    }

    fn begin(&mut self, view: &View<'_>, frame: &mut LayerFrame<'_>) {
        if self
            .active
            .as_ref()
            .is_some_and(|active| active.request.cancelled.load(Ordering::SeqCst))
            && let Some(active) = self.active.take()
            && let Phase::Input { steps, .. } = active.phase
        {
            self.flush = Some((active.tap, steps.into_iter().flatten().collect()));
        }
        while self.active.is_none() && self.pending.is_none() {
            let Some(request) = self.inbox.take() else {
                break;
            };
            if request.cancelled.load(Ordering::SeqCst) {
                continue;
            }
            let mut immediate = false;
            let mut changes = Some(CHANGES);
            let mut into = None;
            let mut skipped = 0;
            let mut failed = None;
            for word in &request.words {
                if word == "--no-settle" {
                    immediate = true;
                } else if let Some(layer) = word.strip_prefix("--into=") {
                    into = Some(layer.to_owned());
                } else if let Some(count) = word.strip_prefix("--changes=") {
                    changes = match count {
                        "all" => None,
                        count => match count.parse() {
                            Ok(count) => Some(count),
                            Err(_) => {
                                failed =
                                    Some(format!("--changes takes a number or all, not {count}"));
                                break;
                            }
                        },
                    };
                } else {
                    break;
                }
                skipped += 1;
            }
            let tap = match (failed, request.words.get(skipped)) {
                (Some(error), _) => Err(error),
                (None, None) => Err(USAGE.to_owned()),
                (None, Some(command)) => self.tap(command, into.as_deref()),
            };
            match tap {
                Ok(tap) => {
                    self.pending = Some(Pending {
                        request,
                        tap,
                        immediate,
                        changes,
                        skipped,
                        revealed: Vec::new(),
                        before: None,
                    });
                    self.start_pending(0, view, frame);
                }
                Err(error) => (request.reply)(Reply::Error(error)),
            }
        }
    }

    fn start_pending(&mut self, tap: usize, view: &View<'_>, frame: &mut LayerFrame<'_>) {
        let Some(pending) = self.pending.take_if(|pending| pending.tap == tap) else {
            return;
        };
        let words = &pending.request.words[pending.skipped..];
        match self.start(tap, words, &pending.revealed, view, frame) {
            Ok(Started::Done(reply)) => (pending.request.reply)(reply),
            Ok(Started::Phase(mut phase)) => {
                match (&mut phase, pending.before) {
                    (Phase::Revealing { revealed, before }, earlier) => {
                        revealed.extend(pending.revealed);
                        if let Some(earlier) = earlier {
                            *before = earlier;
                        }
                    }
                    (Phase::Input { before, .. }, Some(earlier)) => *before = earlier,
                    _ => {}
                }
                self.active = Some(Active {
                    request: pending.request,
                    phase,
                    tap,
                    immediate: pending.immediate,
                    changes: pending.changes,
                    skipped: pending.skipped,
                });
            }
            Err(error) => (pending.request.reply)(Reply::Error(error)),
        }
        if let Some(Active {
            phase: Phase::Painting { asked, .. },
            ..
        }) = &mut self.active
            && !*asked
        {
            *asked = true;
            frame.program.request_painting();
        }
    }

    fn push_steps(&mut self, at: usize, incoming: &mut Vec<Incoming>, started: Instant) {
        if let Some((_, events)) = self.flush.take_if(|(tap, _)| *tap == at) {
            incoming.extend(events);
        }
        let Some(Active {
            phase: Phase::Input { steps, .. },
            tap,
            ..
        }) = &mut self.active
        else {
            return;
        };
        if *tap != at {
            return;
        }
        let Some(step) = steps.pop_front() else {
            return;
        };
        if !step.is_empty() {
            self.answers.input(started);
        }
        for event in step {
            if let Incoming::Input { window, input, .. } = &event {
                match input {
                    Input::Focus(focused) => self.focused = *focused,
                    // As a platform gives the window pressed in the keyboard.
                    Input::PointerButton { pressed: true, .. }
                    | Input::Touch {
                        phase: TouchPhase::Start,
                        ..
                    } if self.keyboard_in != *window => {
                        let left = std::mem::replace(&mut self.keyboard_in, *window);
                        incoming.extend([(left, false), (*window, true)].map(
                            |(window, focused)| {
                                Incoming::Window(WindowReport::Focused { window, focused })
                            },
                        ));
                    }
                    _ => {}
                }
            }
            incoming.push(event);
        }
    }

    fn pick_file(&mut self, request: FilePickRequest, answer: FilePickAnswer) {
        self.dialogs += 1;
        self.picks.push((self.dialogs, request, answer));
    }

    fn save_file(&mut self, request: FileSaveRequest, answer: FileSaveAnswer) {
        self.dialogs += 1;
        self.saves.push((self.dialogs, request, answer));
    }

    fn wants_frame(&self, now: Instant) -> Option<Duration> {
        let stopped = self.clock_stopped;
        let Some(active) = &self.active else {
            return (self.pending.is_some() || self.inbox.waiting()).then_some(Duration::ZERO);
        };
        match &active.phase {
            Phase::Input { steps, .. } if !steps.is_empty() => Some(Duration::ZERO),
            Phase::Pausing { .. } if stopped && (self.quiet || self.outside) => {
                Some(Duration::ZERO)
            }
            Phase::Pausing { .. } if stopped => None,
            Phase::Pausing { until } => Some(until.saturating_duration_since(now)),
            Phase::Syncing
                if stopped && self.quiet && self.in_step_due.is_some_and(|due| due > now) =>
            {
                Some(Duration::ZERO)
            }
            Phase::Reading { .. } => Some(FRAME),
            _ => None,
        }
    }

    fn end(
        &mut self,
        view: &View<'_>,
        run: &mut Frame,
        output: &FrameOutput,
        frame: &mut LayerFrame<'_>,
    ) {
        let took = frame.started.elapsed();
        self.frames.add(took);
        self.answers.framed(output.shows_anew());
        if let Some(recording) = &mut self.recording {
            recording.framed(view.now, run.animating, view.pixels_per_point);
        }
        self.windows = match output.windows.len() > 1 {
            true => output
                .windows
                .iter()
                .map(|window| {
                    let tree = output.window_accessibility_tree(window.id, "", window.size);
                    Window {
                        id: window.id,
                        nodes: Rc::new(tree.nodes.into_iter().map(|(id, _)| id).collect()),
                        state: window.window.clone(),
                        size: window.size,
                        scale: window.pixels_per_point,
                    }
                })
                .collect(),
            false => Vec::new(),
        };
        for (name, times) in frame.program.other_frames() {
            self.other_frames.entry(name).or_default().merge(times);
        }
        let mut busy = frame_busy(run, self.clock_stopped);
        // Only the program's own reasons may wait outside it: a frame drive is owed never does.
        self.outside = busy.is_empty() && frame.program.waits_on_outside();
        busy.extend(frame.program.busy());
        // A command waits until nothing is busy, so a reason that names nothing leaves a hang
        // that cannot be read.
        debug_assert!(
            busy.iter().all(|reason| !reason.trim().is_empty()),
            "a program was busy for a reason that names nothing: {busy:?}"
        );
        let out_of_step = match &self.active {
            Some(Active {
                phase: Phase::Syncing,
                ..
            }) => frame.program.out_of_step().unwrap_or_default(),
            _ => Vec::new(),
        };
        self.in_step_due = match self.clock_stopped && !out_of_step.is_empty() {
            true => frame.program.in_step_due(),
            false => None,
        };
        // A wait for the server is no frame owed, so it is only named if `synced` times out.
        let named: Vec<String> = busy.iter().chain(&out_of_step).cloned().collect();
        self.inbox.note_frame(
            &named,
            // A pause is what lets the stopped clock move: it is not the held frame that
            // keeps it from replying.
            frame_held(run, self.clock_stopped).filter(|_| {
                !matches!(
                    self.active.as_ref().map(|a| &a.phase),
                    Some(Phase::Pausing { .. })
                )
            }),
        );
        let owed = !busy.is_empty();
        let settled = Settled {
            busy,
            drawing: frame.program.drawing(),
            painting: frame.program.painting_pending(),
            out_of_step,
            connected: match &self.active {
                Some(Active {
                    phase: Phase::Offline,
                    ..
                }) => frame.program.connected(),
                _ => None,
            },
            hit: frame.program.take_hit(),
        };
        self.settle(view, settled, output, &frame.above);
        run.unpaced |= self.clock_stopped && owed && self.active.is_some();
        let wanted = self.wants_frame(view.now);
        if let Some(after) = wanted {
            run.repaint |= after.is_zero();
            run.repaint_after = run.repaint_after.min(after);
        }
        run.unpaced |= self.clock_stopped && (run.deferred || wanted == Some(Duration::ZERO));
        if let Some(window) = self.wants_painting() {
            let shown = match window {
                PLATFORM => self.shown[0].as_ref(),
                window => output.windows.iter().find(|shown| shown.id.raw() == window),
            };
            let painting = match shown {
                Some(shown) => beui_core::painting::painting(
                    shown,
                    shown.size,
                    view.pixels_per_point,
                    shown.window.appearance.clear_color.into(),
                    beui_core::painting::Punches::Erase,
                ),
                None => Err(format!(
                    "the program has no window {window}; `windows` lists them"
                )),
            };
            self.painted(painting);
        }
        if self.wants_overflows() {
            self.overflowed(beui_core::painting::overflows(
                output,
                view.pixels_per_point,
            ));
        }
    }

    fn settle(
        &mut self,
        view: &View<'_>,
        mut settled: Settled,
        output: &FrameOutput,
        above: &Above<'_>,
    ) {
        let quiet = settled.busy.is_empty();
        self.quiet = quiet;
        if quiet
            && let Some(Active {
                request,
                phase: Phase::Revealing { revealed, before },
                tap,
                immediate,
                changes,
                skipped,
            }) = self
                .active
                .take_if(|active| matches!(active.phase, Phase::Revealing { .. }))
        {
            self.pending = Some(Pending {
                request,
                tap,
                immediate,
                changes,
                skipped,
                revealed,
                before: Some(before),
            });
            return;
        }
        let Some(active) = &mut self.active else {
            return;
        };
        let settling = |before: &mut Rc<Rendered>| Phase::Settling {
            before: Some(Rc::clone(before)),
        };
        let mut failed = None;
        let immediate = active.immediate;
        match &mut active.phase {
            Phase::Capturing {
                window,
                target,
                crop,
                drawn,
            } => {
                *drawn = !settled.drawing;
                if *drawn && let Some(target) = target {
                    let shown = self.windows.iter().find(|shown| shown.id == *window);
                    match shown_at(target, shown, self.taps[0].as_deref(), view, above) {
                        Ok(rect) => *crop = Some(rect),
                        Err(error) => failed = Some(error),
                    }
                }
            }
            Phase::Painting {
                asked: true,
                ready,
                target,
                crop,
                window,
                ..
            } => {
                // Under `--no-settle`, the frame after the ask, as it is, once the program
                // answered it.
                *ready = (quiet || immediate) && !settled.painting;
                if *ready && let Some(target) = target {
                    let placed = match *window {
                        PLATFORM => shown_at(target, None, self.taps[0].as_deref(), view, above),
                        _ => shown_part(target, view.rendered().lines()),
                    };
                    match placed {
                        Ok(rect) => *crop = Some(in_points(rect, view.pixels_per_point)),
                        Err(error) => failed = Some(error),
                    }
                }
            }
            _ => {}
        }
        match &mut active.phase {
            Phase::Input {
                steps,
                before,
                then,
            } if steps.is_empty() => {
                active.phase = match then.take() {
                    Some(then) => *then,
                    None => settling(before),
                };
            }
            Phase::Acting { id, before } => {
                match output.unran_actions.iter().any(|unran| unran == id) {
                    true => {
                        let named = id.replace(PANE, " in ");
                        failed = Some(format!(
                            "no action is called {named}; `actions all` lists them"
                        ));
                    }
                    false => active.phase = settling(before),
                }
            }
            _ => {}
        }
        if let Phase::Uploading { file, before } = &mut active.phase {
            let picked = (!self.picks.is_empty()).then(|| self.picks.remove(0));
            match picked {
                // Answered with the file where it is, as a native dialog answers.
                Some((_, _, answer)) => match std::fs::metadata(&*file) {
                    Ok(metadata) if metadata.is_file() => {
                        let name = file
                            .file_name()
                            .map(|name| name.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        answer.send(Ok(Some(DroppedFile {
                            name,
                            path: Some(file.clone()),
                            bytes: None,
                            kept: None,
                        })));
                        active.phase = settling(before);
                        return;
                    }
                    Ok(_) => {
                        answer.send(Ok(None));
                        failed = Some(format!("{} is not a file", file.display()));
                    }
                    Err(error) => {
                        answer.send(Ok(None));
                        failed = Some(format!("could not read {}: {error}", file.display()));
                    }
                },
                None if quiet => {
                    failed = Some("no file dialog opened".to_owned());
                }
                None => {}
            }
        }
        if let Phase::Saving { file, before } = &mut active.phase {
            let saved = (!self.saves.is_empty()).then(|| self.saves.remove(0));
            match saved {
                Some((_, request, answer)) => match std::fs::write(&*file, &request.file.data) {
                    Ok(()) => {
                        answer.send(FileSave::Saved);
                        active.phase = settling(before);
                        return;
                    }
                    Err(error) => {
                        let error = format!("could not write {}: {error}", file.display());
                        answer.send(FileSave::Failed(error.clone()));
                        failed = Some(error);
                    }
                },
                None if quiet => {
                    failed = Some("no save dialog opened".to_owned());
                }
                None => {}
            }
        }
        let immediate = active.immediate;
        let limit = active.changes;
        let reply = match failed {
            Some(error) => Some(Reply::Error(error)),
            None => match &mut active.phase {
                // A session command under `--no-settle` answers after one frame.
                Phase::Settling { before } if quiet || immediate => {
                    Some(Reply::Text(match (before.as_deref(), limit) {
                        (None, _) | (Some(_), Some(0)) => String::new(),
                        (Some(before), limit) => {
                            capped(changes(before.text(), view.rendered().text()), limit)
                        }
                    }))
                }
                // It closed its window by itself in this frame.
                Phase::Closing { .. } if output.close_requested => {
                    Some(Reply::Text(CLOSED.to_owned()))
                }
                Phase::Closing { before } if quiet || (immediate && before.is_some()) => {
                    Some(Reply::Text(match (before.as_deref(), limit) {
                        (None, _) | (Some(_), Some(0)) => String::new(),
                        (Some(before), limit) => {
                            capped(changes(before.text(), view.rendered().text()), limit)
                        }
                    }))
                }
                Phase::Syncing if quiet && settled.out_of_step.is_empty() => {
                    Some(Reply::Text(String::new()))
                }
                Phase::Offline if settled.connected == Some(false) => {
                    Some(Reply::Text(String::new()))
                }
                Phase::Waiting {
                    text,
                    present,
                    over,
                } if drive::waited(view.rendered().lines(), text, *over).is_some() == *present => {
                    Some(Reply::Text(String::new()))
                }
                Phase::Pausing { until }
                    if view.now >= *until && (quiet || self.outside || !self.clock_stopped) =>
                {
                    Some(Reply::Text(String::new()))
                }
                Phase::Components => output
                    .comps
                    .as_deref()
                    .map(|trees| Reply::Text(trees.join("\n"))),
                Phase::ProgramHitting => settled.hit.take().map(Reply::Text),
                Phase::Hitting => output.hits.as_deref().map(|hits| {
                    Reply::Text(match hits.is_empty() {
                        true => "nothing in the window is there\n".to_owned(),
                        false => hits.join("\n"),
                    })
                }),
                Phase::Actions { all } => Some(Reply::Text(actions(&output.actions, *all))),
                Phase::Windows => Some(Reply::Text(
                    output
                        .windows
                        .iter()
                        .map(|window| {
                            format!(
                                "window {}{} {}x{}\n",
                                window.id.raw(),
                                if window.id.is_main() { " main" } else { "" },
                                (window.size.x * view.pixels_per_point).round(),
                                (window.size.y * view.pixels_per_point).round()
                            )
                        })
                        .collect(),
                )),
                Phase::Reading { pasted, until } => match clipboard_text(pasted) {
                    Some(text) => Some(Reply::Text(text)),
                    None if view.now >= *until => Some(Reply::Error(
                        "the window did not answer with its clipboard in time".to_owned(),
                    )),
                    None => None,
                },
                _ => None,
            },
        };
        if let Some(reply) = reply {
            self.finish(reply);
        }
    }

    fn wants_sight(&self) -> bool {
        self.recording.is_some()
            || matches!(
                self.active,
                Some(Active {
                    phase: Phase::Capturing { .. },
                    ..
                })
            )
    }

    fn wants_capture(&self, window: WindowId, drawn: bool) -> bool {
        let records = |recording: &Recording| recording.wants(drawn);
        window.is_main() && self.recording.as_ref().is_some_and(records)
            || matches!(
                self.active,
                Some(Active {
                    phase: Phase::Capturing { drawn: true, window: wanted, .. },
                    ..
                }) if wanted == window
            )
    }

    fn wants_painting(&self) -> Option<u64> {
        match self.active {
            Some(Active {
                phase:
                    Phase::Painting {
                        ready: true,
                        overflows: false,
                        window,
                        ..
                    },
                ..
            }) => Some(window),
            _ => None,
        }
    }

    fn wants_overflows(&self) -> bool {
        matches!(
            self.active,
            Some(Active {
                phase: Phase::Painting {
                    ready: true,
                    overflows: true,
                    ..
                },
                ..
            })
        )
    }

    fn reading_overflows(&self, tap: usize) -> bool {
        matches!(
            self.active,
            Some(Active {
                phase: Phase::Painting {
                    overflows: true,
                    ..
                },
                tap: reading,
                ..
            }) if reading == tap
        )
    }

    fn overflowed(&mut self, found: Vec<String>) {
        if self.wants_overflows() {
            self.finish(Reply::Text(
                found.into_iter().map(|line| line + "\n").collect(),
            ));
        }
    }

    fn painted(&mut self, painting: Result<beui_core::painting::Painting, String>) {
        let Some(Active {
            phase: Phase::Painting { crop, .. },
            ..
        }) = &self.active
        else {
            return;
        };
        let crop = *crop;
        self.finish(match painting {
            Ok(painting) => match crop {
                Some(crop) => Reply::Painting(painting.cropped(crop).encode()),
                None => Reply::Painting(painting.encode()),
            },
            Err(error) => Reply::Error(error),
        });
    }

    /// Whether a `lose-gpu` waits for the renderer to lose its device, which it then does.
    fn take_device_loss(&mut self) -> bool {
        matches!(
            self.active,
            Some(Active {
                phase: Phase::LosingDevice,
                ..
            })
        )
    }

    /// The renderer lost its device as `lose-gpu` asked, or had none: once lost, the frame that
    /// follows opens a new one, and the command settles after it.
    fn device_lost(&mut self, lost: bool) {
        let Some(active) = &mut self.active else {
            return;
        };
        if !matches!(active.phase, Phase::LosingDevice) {
            return;
        }
        match lost {
            true => active.phase = Phase::Settling { before: None },
            false => self.finish(Reply::Error(
                "this renderer has no device to lose; run the program headless with the wgpu renderer".to_owned(),
            )),
        }
    }

    fn captured(&mut self, window: WindowId, capture: Option<Capture>) {
        if window.is_main()
            && let Some(recording) = &mut self.recording
            && let Some(capture) = &capture
        {
            recording.captured(capture);
        }
        let Some(Active {
            phase:
                Phase::Capturing {
                    crop,
                    window: wanted,
                    drawn: true,
                    ..
                },
            ..
        }) = &self.active
        else {
            return;
        };
        if *wanted != window {
            return;
        }
        let reply = match capture {
            Some(capture) => cropped(capture, *crop),
            None => Reply::Error(
                "this renderer cannot take screenshots; run the program headless with the wgpu renderer, or use paint".to_owned(),
            ),
        };
        self.finish(reply);
    }

    fn finish(&mut self, reply: Reply) {
        if let Some(active) = self.active.take() {
            (active.request.reply)(reply);
        }
    }

    fn start(
        &mut self,
        tap: usize,
        words: &[String],
        revealed: &[accesskit::NodeId],
        view: &View<'_>,
        frame: &mut LayerFrame<'_>,
    ) -> Result<Started, String> {
        let (command, arguments) = words.split_first().ok_or_else(|| USAGE.to_owned())?;
        let reveal = Cell::new(None);
        let started = match drive::parse(command, arguments) {
            Some(parsed) => self.shared(parsed?, view, frame, revealed, &reveal),
            None if kind(command) == Some(Kind::Session) => {
                return self.session(tap, command, arguments, view, frame);
            }
            None => self.command(tap, command, arguments, view, frame, revealed, &reveal),
        };
        let Some(id) = reveal.get() else {
            return started;
        };
        frame
            .context
            .accessibility()
            .action(accesskit::ActionRequest {
                action: accesskit::Action::ScrollIntoView,
                target_tree: accesskit::TreeId::ROOT,
                target_node: id,
                data: None,
            });
        Ok(Started::Phase(Phase::Revealing {
            revealed: vec![id],
            before: view.rendered(),
        }))
    }

    fn shared(
        &mut self,
        command: drive::Command,
        view: &View<'_>,
        frame: &mut LayerFrame<'_>,
        revealed: &[accesskit::NodeId],
        reveal: &Cell<Option<accesskit::NodeId>>,
    ) -> Result<Started, String> {
        let rendered = view.rendered();
        let lines = rendered.lines();
        let text = |text: String| Ok(Started::Done(Reply::Text(text)));
        let shown = |target: &str| {
            let scrolled = if revealed.is_empty() { "" } else { " revealed" };
            text(format!("{}{scrolled}\n", place(shown_part(target, lines)?)))
        };
        match command {
            drive::Command::Help => text(format!("{USAGE}\n")),
            drive::Command::Settle => Ok(Started::Phase(Phase::Settling { before: None })),
            drive::Command::Clock(running) => {
                match running {
                    true => frame.context.clock().run(),
                    false => frame.context.clock().stop(),
                }
                self.clock_stopped = !running;
                Ok(Started::Phase(Phase::Settling { before: None }))
            }
            drive::Command::Pause(by) => Ok(Started::Phase(Phase::Pausing {
                until: view.now + by,
            })),
            drive::Command::Tree => text(rendered.text().to_owned()),
            drive::Command::Ids => text(drive::ids(lines)),
            drive::Command::Find(target) => text(format!("{}\n", place(locate(&target, lines)?))),
            drive::Command::Reveal(target) => match hidden(&target, lines) {
                Some(id) if !revealed.contains(&id) => {
                    reveal.set(Some(id));
                    Err(format!("{target} is revealed first"))
                }
                _ => shown(&target),
            },
            drive::Command::Shown(target) => shown(&target),
            drive::Command::Wait {
                text,
                over,
                present,
            } => Ok(Started::Phase(Phase::Waiting {
                text,
                present,
                over: over
                    .map(|at| locate(&at, lines).map(|rect| rect.center()))
                    .transpose()?,
            })),
        }
    }

    fn session(
        &mut self,
        tap: usize,
        command: &str,
        arguments: &[String],
        view: &View<'_>,
        frame: &mut LayerFrame<'_>,
    ) -> Result<Started, String> {
        let argument = |index: usize| -> Result<&str, String> {
            arguments
                .get(index)
                .map(String::as_str)
                .ok_or_else(|| format!("{command} needs more arguments\n{USAGE}"))
        };
        match command {
            "frames" => Ok(Started::Done(Reply::Text(self.take_frames()))),
            "record" => match argument(0)? {
                "start" => {
                    let dir = PathBuf::from(argument(1)?);
                    self.recording = Some(Recording::start(dir, view.now)?);
                    Ok(Started::Done(Reply::Text(String::new())))
                }
                "stop" => match self.recording.take() {
                    Some(recording) => Ok(Started::Done(Reply::Text(recording.stop()))),
                    None => Err("record stop: nothing is being recorded".to_owned()),
                },
                other => Err(format!("record takes start DIR or stop, not {other}")),
            },
            "close" => match frame.program.close_requested() {
                true => {
                    frame.close();
                    Ok(Started::Done(Reply::Text(CLOSED.to_owned())))
                }
                false => Ok(Started::Phase(Phase::Closing {
                    before: Some(view.rendered()),
                })),
            },
            "lose-gpu" => Ok(Started::Phase(Phase::LosingDevice)),
            "synced" => match frame.program.out_of_step() {
                Some(_) => Ok(Started::Phase(Phase::Syncing)),
                None => Err(NOTHING_OUTSIDE.to_owned()),
            },
            "offline" => match frame.program.connected() {
                Some(_) => Ok(Started::Phase(Phase::Offline)),
                None => Err(NOTHING_OUTSIDE.to_owned()),
            },
            "network" | "background" | "foreground" => {
                let change = match command {
                    "network" => Lifecycle::NetworkChanged,
                    "background" => Lifecycle::Background { may_end: true },
                    _ => Lifecycle::Foreground,
                };
                let lets_go = self.gestures[tap].lifecycle(change);
                let lets_go = lets_go.into_iter().map(Incoming::points).collect();
                self.flush = Some((tap, lets_go));
                frame.program.lifecycle(change);
                Ok(Started::Phase(Phase::Settling { before: None }))
            }
            "hurry" => {
                self.unhurried = match argument(0)? {
                    "on" => false,
                    "off" => true,
                    other => return Err(format!("hurry takes on or off, not {other}")),
                };
                frame.context.drive().set_hurried(!self.unhurried);
                Ok(Started::Phase(Phase::Settling { before: None }))
            }
            "store" => {
                let held = match argument(0)? {
                    "hold" => true,
                    "now" => false,
                    other => return Err(format!("store takes hold or now, not {other}")),
                };
                frame.context.drive().set_store_held(held);
                match held {
                    // What it holds never settles: it returns at once, the next frame telling
                    // the program.
                    true => Ok(Started::Done(Reply::Text(String::new()))),
                    false => Ok(Started::Phase(Phase::Settling { before: None })),
                }
            }
            "pastes" => {
                let held = match argument(0)? {
                    "hold" => true,
                    "now" => false,
                    other => return Err(format!("pastes takes hold or now, not {other}")),
                };
                frame.context.drive().set_pastes_held(held);
                // A read held waits for no frame: it returns at once.
                match held {
                    true => Ok(Started::Done(Reply::Text(String::new()))),
                    false => Ok(Started::Phase(Phase::Settling { before: None })),
                }
            }
            "present" => {
                self.presents_late = match argument(0)? {
                    "late" => true,
                    "now" => false,
                    other => return Err(format!("present takes late or now, not {other}")),
                };
                frame.context.drive().set_presents_late(self.presents_late);
                Ok(Started::Phase(Phase::Settling { before: None }))
            }
            "holds" => {
                let within = match argument(0)? {
                    "within-frame" => true,
                    "across-frames" => false,
                    other => {
                        return Err(format!(
                            "holds takes within-frame or across-frames, not {other}"
                        ));
                    }
                };
                frame.program.hold_within_frame(within)?;
                Ok(Started::Phase(Phase::Settling { before: None }))
            }
            "hold" if arguments.len() == 4 => {
                frame.program.hold_call(&arguments.join(" "))?;
                Ok(Started::Phase(Phase::Settling { before: None }))
            }
            "hold" => {
                self.held = match argument(0)? {
                    "off" => None,
                    name => {
                        let holdable = frame.program.holdable();
                        if !holdable.iter().any(|running| running == name) {
                            return Err(match holdable.is_empty() {
                                true => format!("hold {name}: the program runs nothing to hold"),
                                false => format!(
                                    "hold {name}: not a running app's id; hold takes off or one of {}",
                                    holdable.join(", ")
                                ),
                            });
                        }
                        Some(name.to_owned())
                    }
                };
                frame.context.drive().set_held(self.held.clone());
                Ok(Started::Phase(Phase::Settling { before: None }))
            }
            "step" => {
                self.stepping = match argument(0)? {
                    "on" => true,
                    "off" => false,
                    other => return Err(format!("step takes on or off, not {other}")),
                };
                Ok(Started::Phase(Phase::Settling { before: None }))
            }
            other => Err(format!("unknown command {other}\n{USAGE}")),
        }
    }

    fn command(
        &mut self,
        tap: usize,
        command: &String,
        arguments: &[String],
        view: &View<'_>,
        frame: &mut LayerFrame<'_>,
        revealed: &[accesskit::NodeId],
        reveal: &Cell<Option<accesskit::NodeId>>,
    ) -> Result<Started, String> {
        let gesture = tap;
        let under = self.taps[tap].clone();
        let (arguments, window) = match arguments {
            [rest @ .., word, window] if word == "in" && takes_window(command) => {
                let raw: u64 = window.parse().map_err(|_| {
                    format!("{command} takes in WINDOW, a number `windows` lists, not {window}")
                })?;
                let found = self
                    .windows
                    .iter()
                    .find(|window| window.id.raw() == raw)
                    .cloned()
                    .ok_or_else(|| format!("no window {raw} is open; `windows` lists them"))?;
                (rest, Some(found))
            }
            arguments => (arguments, None),
        };
        let argument = |index: usize| -> Result<&str, String> {
            arguments
                .get(index)
                .map(String::as_str)
                .ok_or_else(|| format!("{command} needs more arguments\n{USAGE}"))
        };
        let rendered = view.rendered();
        let within = window.as_ref().map(|window| window.lines(&rendered));
        let lines = within.as_deref().unwrap_or(rendered.lines());
        let shown_in = window.as_ref().map(|window| window.id);
        let scale = view.pixels_per_point;
        let above = &frame.above;
        let entered = std::cell::Cell::new(None);
        let reveal_first = |target: &str, lines: &[Rc<Line>]| -> Result<(), String> {
            match hidden(target, lines) {
                Some(id) if !revealed.contains(&id) => {
                    reveal.set(Some(id));
                    Err(format!("{target} is revealed first"))
                }
                _ => Ok(()),
            }
        };
        let at = |target: &str| -> Result<Pos2, String> {
            reveal_first(target, lines)?;
            let Some(under) = &under else {
                return point(target, lines, scale);
            };
            if let Some(rect) = coordinates(target) {
                if shown_in.is_some() {
                    return Err(format!(
                        "in WINDOW finds named targets in that window of the program; under {under}, X,Y is in the pixels where the input enters"
                    ));
                }
                return Ok(Pos2::new(rect.center().x / scale, rect.center().y / scale));
            }
            let (window, at) = above
                .from_program(
                    shown_in.unwrap_or(WindowId::MAIN),
                    point(target, lines, scale)?,
                )
                .ok_or_else(|| format!("{target} does not show under {under}"))?;
            match entered.get() {
                Some(earlier) if earlier != window => Err(format!(
                    "{target} shows in another window under {under} than the targets before it"
                )),
                _ => {
                    entered.set(Some(window));
                    Ok(at)
                }
            }
        };
        let program_point = |target: &str| point(target, lines, scale);
        let entering = |steps: Vec<Vec<Incoming>>| -> VecDeque<Vec<Incoming>> {
            let window = match under {
                Some(_) => entered.get(),
                None => shown_in,
            };
            let enter = |incoming: Incoming| {
                let incoming = match (&under, incoming) {
                    (
                        Some(_),
                        Incoming::Input {
                            units: Units::Points,
                            window,
                            input,
                            at,
                        },
                    ) => Incoming::Input {
                        units: Units::Physical,
                        window,
                        input: input.scaled(scale),
                        at,
                    },
                    (_, incoming) => incoming,
                };
                match window {
                    Some(window) => incoming.in_window(window),
                    None => incoming,
                }
            };
            steps
                .into_iter()
                .map(|step| step.into_iter().map(enter).collect())
                .collect()
        };
        let incoming = |steps: Vec<Vec<Incoming>>| {
            Ok(Started::Phase(Phase::Input {
                steps: entering(steps),
                before: view.rendered(),
                then: None,
            }))
        };
        let input = |frames: Frames| incoming(points(frames));
        // As a phone, whose back reaches the program only while it said something goes back.
        let goes_back = self.shown[gesture]
            .as_ref()
            .is_some_and(|shown| shown.window.requests.handles_back);
        if command == "back" && self.gestures[gesture].back.is_none() && !goes_back {
            return Err("nothing goes back here: a phone's back leaves the app".to_owned());
        }
        if let Some(frames) =
            crate::plan::plan(&mut self.gestures[gesture], command, arguments, scale, &at)?
        {
            return input(frames);
        }
        match command.as_str() {
            "comps" => {
                if arguments.len() > 1 || arguments.first().is_some_and(|arg| arg != "--internals")
                {
                    return Err("usage: comps [--internals]".to_owned());
                }
                frame.context.drive().request_comps(!arguments.is_empty());
                Ok(Started::Phase(Phase::Components))
            }
            "hit" => {
                let at = program_point(argument(0)?)?;
                if frame.program.ask_hit(at) {
                    return Ok(Started::Phase(Phase::ProgramHitting));
                }
                frame.context.drive().request_hit(at);
                Ok(Started::Phase(Phase::Hitting))
            }
            "state" => Ok(Started::Done(Reply::Text(self.state(
                tap,
                window.as_ref(),
                view,
            )))),
            "running" => match frame.program.running() {
                Some(running) => Ok(Started::Done(Reply::Text(
                    running.into_iter().map(|line| line + "\n").collect(),
                ))),
                None => Err(NOTHING_RUNNING.to_owned()),
            },
            "opened" => match frame.program.opened() {
                Some(pages) => Ok(Started::Done(Reply::Text(
                    pages.into_iter().map(|page| page + "\n").collect(),
                ))),
                None => Err(NOTHING_KEPT.to_owned()),
            },
            "memory" => match frame.program.memory() {
                Some(memory) => Ok(Started::Done(Reply::Text(
                    memory.into_iter().map(|line| line + "\n").collect(),
                ))),
                None => Err(NO_MEMORY.to_owned()),
            },
            "performance" => match frame.program.performance() {
                Some(report) => Ok(Started::Done(Reply::Text(report))),
                None => Err(NO_FRAMES_KEPT.to_owned()),
            },
            "env" => Ok(Started::Done(Reply::Text(
                frame
                    .program
                    .environment()
                    .into_iter()
                    .map(|(name, value)| format!("{name}={value}\n"))
                    .collect(),
            ))),
            "actions" => Ok(Started::Phase(Phase::Actions {
                all: arguments.first().map(String::as_str) == Some("all"),
            })),
            "windows" => Ok(Started::Phase(Phase::Windows)),
            "act" => {
                let id = match arguments.get(1) {
                    Some(pane) => format!("{pane}{PANE}{}", argument(0)?),
                    None => argument(0)?.to_owned(),
                };
                frame.context.actions().request(id.clone());
                Ok(Started::Phase(Phase::Acting {
                    id,
                    before: view.rendered(),
                }))
            }
            "xr" => incoming(controller(arguments, program_point)?),
            "resize" => {
                let resize = match argument(0)? {
                    "screen" => Resize::Screen(
                        WindowSize::parse(argument(1)?)
                            .ok_or("resize screen takes WIDTHxHEIGHT")?
                            .size,
                    ),
                    size => Resize::Window(
                        WindowSize::parse(size)
                            .ok_or("resize takes WIDTHxHEIGHT or WIDTHxHEIGHT@SCALE")?,
                    ),
                };
                frame.below.resize(resize)?;
                input(vec![Vec::new()])
            }
            "clipboard" => {
                if !arguments.is_empty() {
                    frame.below.copy(Clip::text(arguments.join(" ")));
                    return Ok(Started::Done(Reply::Text(String::new())));
                }
                let (sender, pasted) = std::sync::mpsc::channel();
                frame
                    .below
                    .paste(&[formats::TEXT.to_owned()], PasteAnswer::new(sender, None));
                match clipboard_text(&pasted) {
                    Some(text) => Ok(Started::Done(Reply::Text(text))),
                    None => Ok(Started::Phase(Phase::Reading {
                        pasted,
                        until: view.now + CLIPBOARD_WAIT,
                    })),
                }
            }
            "upload" => {
                let file = PathBuf::from(argument(0)?);
                let before = view.rendered();
                match arguments.get(1) {
                    Some(target) => {
                        let at = at(target)?;
                        Ok(Started::Phase(Phase::Input {
                            steps: entering(points(self.gestures[gesture].click(
                                at,
                                PointerButton::Primary,
                                1,
                            ))),
                            before: before.clone(),
                            then: Some(Box::new(Phase::Uploading { file, before })),
                        }))
                    }
                    // A dialog an earlier input asked for may open later still: answered once
                    // it does, or failing once the program goes quiet without one.
                    None => Ok(Started::Phase(Phase::Uploading { file, before })),
                }
            }
            "save" => {
                let file = PathBuf::from(argument(0)?);
                let before = view.rendered();
                match arguments.get(1) {
                    Some(target) => {
                        let at = at(target)?;
                        Ok(Started::Phase(Phase::Input {
                            steps: entering(points(self.gestures[gesture].click(
                                at,
                                PointerButton::Primary,
                                1,
                            ))),
                            before: before.clone(),
                            then: Some(Box::new(Phase::Saving { file, before })),
                        }))
                    }
                    None => Ok(Started::Phase(Phase::Saving { file, before })),
                }
            }
            "dismiss" => {
                let pick = self.picks.first().map(|(opened, ..)| *opened);
                let save = self.saves.first().map(|(opened, ..)| *opened);
                match (pick, save) {
                    (None, None) => return Err("no file or save dialog is open".to_owned()),
                    (Some(pick), save) if save.is_none_or(|save| pick < save) => {
                        let (_, _, answer) = self.picks.remove(0);
                        answer.send(Ok(None));
                    }
                    _ => {
                        let (_, _, answer) = self.saves.remove(0);
                        answer.send(FileSave::Cancelled);
                    }
                }
                input(vec![Vec::new()])
            }
            "grab" => {
                if arguments.is_empty() {
                    return Err("grab needs at least one FILE".to_owned());
                }
                self.grabbed = arguments
                    .iter()
                    .map(|path| {
                        let path = PathBuf::from(path);
                        DroppedFile {
                            name: path
                                .file_name()
                                .map(|name| name.to_string_lossy().into_owned())
                                .unwrap_or_default(),
                            path: Some(path),
                            bytes: None,
                            kept: None,
                        }
                    })
                    .collect();
                incoming(vec![vec![
                    Incoming::points(Input::PointerMoved(self.gestures[gesture].pointer)),
                    dragging(FileDrag::Hovered),
                ]])
            }
            "drop" => {
                if self.grabbed.is_empty() {
                    return Err("nothing is grabbed: grab FILE first".to_owned());
                }
                if let Some(target) = arguments.first() {
                    self.gestures[gesture].pointer = at(target)?;
                }
                let files = std::mem::take(&mut self.grabbed);
                incoming(vec![
                    vec![Incoming::points(Input::PointerMoved(
                        self.gestures[gesture].pointer,
                    ))],
                    files
                        .into_iter()
                        .map(|file| dragging(FileDrag::Dropped(file)))
                        .collect(),
                ])
            }
            "ungrab" => {
                if std::mem::take(&mut self.grabbed).is_empty() {
                    return Err("nothing is grabbed".to_owned());
                }
                incoming(vec![vec![dragging(FileDrag::Cancelled)]])
            }
            "a11y" => {
                let rendered = view.rendered();
                let line = node(argument(0)?, rendered.lines())?;
                let offered = || {
                    line.actions
                        .iter()
                        .map(|action| action_name(*action))
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                let Some(name) = arguments.get(1) else {
                    return Ok(Started::Done(Reply::Text(format!(
                        "{}\nactions: {}\n",
                        line.text,
                        offered()
                    ))));
                };
                let action = ACTIONS
                    .into_iter()
                    .find(|action| action_name(*action) == name)
                    .ok_or_else(|| {
                        let names: Vec<&str> = ACTIONS.into_iter().map(action_name).collect();
                        format!("{name} is not one of {}", names.join(", "))
                    })?;
                if !line.actions.contains(&action) {
                    return Err(format!(
                        "{:?} does not offer {name}; it offers {}",
                        line.text,
                        offered()
                    ));
                }
                let value = arguments[2..].join(" ");
                let data = match action {
                    accesskit::Action::SetValue => Some(match value.parse::<f64>() {
                        Ok(number) => accesskit::ActionData::NumericValue(number),
                        Err(_) => accesskit::ActionData::Value(value.into()),
                    }),
                    accesskit::Action::ReplaceSelectedText => {
                        Some(accesskit::ActionData::Value(value.into()))
                    }
                    _ => None,
                };
                frame
                    .context
                    .accessibility()
                    .action(accesskit::ActionRequest {
                        action,
                        target_tree: accesskit::TreeId::ROOT,
                        target_node: line.id,
                        data,
                    });
                input(vec![Vec::new()])
            }
            "shot" => {
                let shown = shown_in.unwrap_or(WindowId::MAIN);
                let hosting = frame.context.windows().window_hosting();
                if !shown.is_main() && hosting != WindowHosting::Placed {
                    return Err(
                        "the platform shows one window; `paint` takes the others".to_owned()
                    );
                }
                let target = arguments.first().cloned();
                let crop = match &target {
                    Some(target) => {
                        reveal_first(target, lines)?;
                        let under = under.as_deref();
                        Some(shown_at(target, window.as_ref(), under, view, above)?)
                    }
                    None => None,
                };
                Ok(Started::Phase(Phase::Capturing {
                    window: shown,
                    target,
                    crop,
                    drawn: false,
                }))
            }
            "paint" => {
                let (target, window) = match arguments {
                    [target @ .., word, window] if word == "in" && window == "platform" => {
                        (target, PLATFORM)
                    }
                    [target @ .., word, window] if word == "in" => (
                        target,
                        window.parse().map_err(|_| {
                            format!(
                                "paint takes in WINDOW, a number `windows` lists or platform, not {window}"
                            )
                        })?,
                    ),
                    target => (target, WindowId::MAIN.raw()),
                };
                let target = match target {
                    [] => None,
                    [target] => Some(target.clone()),
                    _ => {
                        return Err(
                            "usage: paint FILE.paint|FILE.png [TARGET] [in WINDOW|platform]"
                                .to_owned(),
                        );
                    }
                };
                if let Some(target) = &target {
                    reveal_first(target, rendered.lines())?;
                }
                let crop = match (&target, window) {
                    (Some(target), window) if window != PLATFORM => Some(in_points(
                        shown_part(target, rendered.lines())?,
                        view.pixels_per_point,
                    )),
                    _ => None,
                };
                Ok(Started::Phase(Phase::Painting {
                    asked: false,
                    ready: false,
                    target,
                    crop,
                    window,
                    overflows: false,
                }))
            }
            "overflows" => Ok(Started::Phase(Phase::Painting {
                asked: false,
                ready: false,
                target: None,
                crop: None,
                window: WindowId::MAIN.raw(),
                overflows: true,
            })),
            other => Err(format!("unknown command {other}\n{USAGE}")),
        }
    }

    /// What `state` prints of the window `shown` where it names one, else of the main one.
    fn state(&self, tap: usize, shown: Option<&Window>, view: &View<'_>) -> String {
        let gestures = &self.gestures[tap];
        let screen = tap == 0;
        let fallback = WindowState::default();
        let (window, size) = match (shown, &self.shown[tap]) {
            (Some(shown), _) => (&shown.state, shown.size),
            (None, Some(shown)) if !screen => (&shown.window, shown.size),
            (None, Some(shown)) => (&shown.window, view.platform),
            (None, None) if screen => (&fallback, view.platform),
            (None, None) => (&fallback, view.program),
        };
        let yes = |value: bool| if value { "yes" } else { "no" };
        let mut text = String::new();
        let scale = view.pixels_per_point;
        text.push_str(&format!(
            "window {}x{} at scale {scale}, fullscreen {}, focused {}\n",
            size.x,
            size.y,
            yes(view.fullscreen),
            yes(self.focused),
        ));
        match &window.cursor_image {
            Some(image) => text.push_str(&format!(
                "cursor image {}x{} pixels, hotspot {},{} (else {:?})\n",
                image.width, image.height, image.hotspot.0, image.hotspot.1, window.requests.cursor
            )),
            None => text.push_str(&format!("cursor {:?}\n", window.requests.cursor)),
        }
        let held: Vec<String> = gestures
            .buttons
            .iter()
            .map(|button| format!("{button:?}"))
            .chain(gestures.fingers.iter().map(|(finger, pos)| {
                format!(
                    "finger {finger} at {},{}",
                    (pos.x * scale).round(),
                    (pos.y * scale).round()
                )
            }))
            .chain(gestures.pen.map(|(pos, down)| {
                format!(
                    "the pen {} at {},{}",
                    if down { "down" } else { "in range" },
                    (pos.x * scale).round(),
                    (pos.y * scale).round()
                )
            }))
            .collect();
        text.push_str(&format!(
            "pointer {},{}{}\n",
            (gestures.pointer.x * scale).round(),
            (gestures.pointer.y * scale).round(),
            match held.is_empty() {
                true => String::new(),
                false => format!(", holding {}", held.join(", ")),
            }
        ));
        let modifiers = [
            ("shift", gestures.held.shift),
            ("ctrl", gestures.held.ctrl),
            ("alt", gestures.held.alt),
            ("super", gestures.held.logo),
        ]
        .into_iter()
        .filter(|(_, held)| *held)
        .map(|(name, _)| name)
        .collect::<Vec<_>>();
        let keys: Vec<String> = modifiers
            .iter()
            .map(|name| (*name).to_owned())
            .chain(gestures.keys.iter().map(|key| format!("{key:?}")))
            .collect();
        if !keys.is_empty() {
            text.push_str(&format!("keys down {}\n", keys.join(", ")));
        }
        match (&gestures.composing, window.requests.ime.as_ref()) {
            (Some(composing), _) => text.push_str(&format!("composing {composing:?}\n")),
            (None, Some(area)) => text.push_str(&format!(
                "the program asks for an input method, its caret {}, {}\n",
                place(scaled(area.cursor, scale)),
                match area.keyboard {
                    Keyboard::Shown { asks } => format!("its keyboard shown (ask {asks})"),
                    Keyboard::Held => "its keyboard held back".to_owned(),
                }
            )),
            (None, None) => {}
        }
        if screen && !self.grabbed.is_empty() {
            let names: Vec<&str> = self.grabbed.iter().map(|file| file.name.as_str()).collect();
            text.push_str(&format!("dragging the files {}\n", names.join(", ")));
        }
        if self.clock_stopped {
            text.push_str("clock stopped: time passes only with pause\n");
        }
        match self.inbox.busy().as_slice() {
            [] => text.push_str("settled\n"),
            busy => text.push_str(&format!("busy: {}\n", busy.join("; "))),
        }
        if let Some(held) = self.inbox.held() {
            text.push_str(&format!("{held}\n"));
        }
        if self.unhurried {
            text.push_str("hurry off: the program waits as it does for a person\n");
        }
        if self.presents_late {
            text.push_str("present late: apps' presents are taken in at the next frame\n");
        }
        if let Some(held) = &self.held {
            text.push_str(&format!("hold {held}: what it sends is held back\n"));
        }
        if self.stepping {
            text.push_str("step on: with the clock stopped, frames run only for commands\n");
        }
        if let Some(progress) = gestures.back {
            text.push_str(&format!("back gesture at {progress}\n"));
        }
        text.push_str(&format!(
            "wants the keyboard {}, pointer locked {}\n",
            yes(window.requests.wants_keyboard),
            yes(window.requests.pointer_locked)
        ));
        for (_, pick, _) in self.picks.iter().filter(|_| screen) {
            let filter = &pick.filter;
            text.push_str(&format!(
                "file dialog open for {} ({})\n",
                match filter.name.is_empty() {
                    true => "any file",
                    false => &filter.name,
                },
                filter.extensions.join(", ")
            ));
        }
        for (_, save, _) in self.saves.iter().filter(|_| screen) {
            text.push_str(&format!(
                "save dialog open for {} ({}, {} bytes)\n",
                save.file.name,
                save.file.mime_type,
                save.file.data.len()
            ));
        }
        text
    }
}

/// Whether `command` may end with `in WINDOW`: what goes in through a window (`state`, which reads
/// what goes in, too).
fn takes_window(command: &str) -> bool {
    kind(command) == Some(Kind::Input) || matches!(command, "grab" | "drop" | "ungrab" | "shot")
}

/// Files dragged over the main window, whose pointer drive moves.
fn dragging(drag: FileDrag) -> Incoming {
    Incoming::FileDrag {
        window: WindowId::MAIN,
        drag,
    }
}

fn action_name(action: accesskit::Action) -> &'static str {
    match action {
        accesskit::Action::Click => "click",
        accesskit::Action::Focus => "focus",
        accesskit::Action::Blur => "blur",
        accesskit::Action::Expand => "expand",
        accesskit::Action::Collapse => "collapse",
        accesskit::Action::Increment => "increment",
        accesskit::Action::Decrement => "decrement",
        accesskit::Action::SetValue => "set",
        accesskit::Action::ReplaceSelectedText => "replace",
        accesskit::Action::ScrollUp => "scroll-up",
        accesskit::Action::ScrollDown => "scroll-down",
        accesskit::Action::ScrollLeft => "scroll-left",
        accesskit::Action::ScrollRight => "scroll-right",
        accesskit::Action::ScrollIntoView => "scroll-into-view",
        accesskit::Action::ShowContextMenu => "context-menu",
        accesskit::Action::ShowTooltip => "tooltip",
        _ => "other",
    }
}

fn clipboard_text(pasted: &std::sync::mpsc::Receiver<ClipItem>) -> Option<String> {
    match pasted.try_recv() {
        Ok(item) => Some(format!("{}\n", item.as_text().unwrap_or_default())),
        Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(String::new()),
        Err(std::sync::mpsc::TryRecvError::Empty) => None,
    }
}

fn capped(changes: String, limit: Option<usize>) -> String {
    let Some(limit) = limit else {
        return changes;
    };
    let total = changes.lines().count();
    if total <= limit {
        return changes;
    }
    let mut text: String = changes
        .lines()
        .take(limit)
        .flat_map(|line| [line, "\n"])
        .collect();
    text.push_str(&format!(
        "... and {} more changed lines; --changes=all prints them, and `drive tree` the whole tree\n",
        total - limit
    ));
    text
}

fn controller(
    arguments: &[String],
    at: impl Fn(&str) -> Result<Pos2, String>,
) -> Result<Vec<Vec<Incoming>>, String> {
    use be_lib_window_system::controller::{Controller, Hand, HandPose};
    let usage = "xr takes HAND pose X Y Z [YAW PITCH], HAND point TARGET, HAND trigger VALUE, \
                 HAND squeeze VALUE, HAND click TARGET or HAND lost, where HAND is left or right";
    let word = |index: usize| arguments.get(index).map(String::as_str).ok_or(usage);
    let number = |index: usize, default: Option<f32>| -> Result<f32, String> {
        match (arguments.get(index), default) {
            (Some(text), _) => text
                .parse::<f32>()
                .ok()
                .filter(|value| value.is_finite())
                .ok_or_else(|| format!("{text} is not a number")),
            (None, Some(default)) => Ok(default),
            (None, None) => Err(usage.to_owned()),
        }
    };
    let hand = Hand::named(word(0)?).ok_or(usage)?;
    let value = |index: usize| {
        number(index, None).and_then(|value| match (0.0..=1.0).contains(&value) {
            true => Ok(value),
            false => Err(format!("{value} is not from 0 to 1")),
        })
    };
    let once = |controller: Controller| vec![vec![Incoming::Controller(controller)]];
    Ok(match word(1)? {
        "pose" => {
            let position = [number(2, None)?, number(3, None)?, number(4, None)?];
            let (yaw, pitch) = (
                number(5, Some(0.0))?.to_radians() / 2.0,
                number(6, Some(0.0))?.to_radians() / 2.0,
            );
            let orientation = [
                yaw.cos() * pitch.sin(),
                yaw.sin() * pitch.cos(),
                -yaw.sin() * pitch.sin(),
                yaw.cos() * pitch.cos(),
            ];
            let pose = HandPose {
                position,
                orientation,
            };
            once(Controller::Pose {
                hand,
                aim: pose,
                grip: pose,
            })
        }
        "point" => once(Controller::Toward {
            hand,
            window: WindowId::MAIN,
            at: at(word(2)?)?,
        }),
        "trigger" => once(Controller::Trigger {
            hand,
            value: value(2)?,
        }),
        "squeeze" => once(Controller::Squeeze {
            hand,
            value: value(2)?,
        }),
        "click" => {
            let toward = Controller::Toward {
                hand,
                window: WindowId::MAIN,
                at: at(word(2)?)?,
            };
            [
                toward,
                Controller::Trigger { hand, value: 1.0 },
                Controller::Trigger { hand, value: 0.0 },
            ]
            .map(|controller| vec![Incoming::Controller(controller)])
            .into()
        }
        "lost" => once(Controller::Lost { hand }),
        _ => return Err(usage.to_owned()),
    })
}

fn actions(groups: &[ActionGroup], all: bool) -> String {
    let mut text = String::new();
    for group in groups.iter().filter(|group| group.window.is_none()) {
        let listed: Vec<_> = group
            .actions
            .iter()
            .filter(|action| all || action.live)
            .collect();
        if listed.is_empty() {
            continue;
        }
        let indent = match group.name.is_empty() {
            true => "",
            false => {
                text.push_str(&format!("Pane {:?}:\n", group.name));
                "  "
            }
        };
        for action in listed {
            text.push_str(&format!("{indent}{} {:?}", action.id, action.label));
            if let Some(shortcut) = action.shortcut {
                text.push_str(&format!(" {}", shortcut.label()));
            }
            if let Some(checked) = action.checked {
                text.push_str(&format!(" checked={checked}"));
            }
            if !action.enabled {
                text.push_str(" disabled");
            }
            if !action.live {
                text.push_str(" (not live where the focus is)");
            }
            text.push('\n');
        }
    }
    text
}

fn in_points(rect: Rect, scale: f32) -> [f32; 4] {
    [
        rect.min.x / scale,
        rect.min.y / scale,
        rect.max.x / scale,
        rect.max.y / scale,
    ]
}

fn cropped(capture: Capture, crop: Option<Rect>) -> Reply {
    let Some(crop) = crop else {
        return Reply::Image {
            width: capture.width,
            height: capture.height,
            rgba: capture.rgba,
        };
    };
    let x0 = (crop.min.x.floor().max(0.0) as u32).min(capture.width);
    let y0 = (crop.min.y.floor().max(0.0) as u32).min(capture.height);
    let x1 = (crop.max.x.ceil().max(0.0) as u32).clamp(x0, capture.width);
    let y1 = (crop.max.y.ceil().max(0.0) as u32).clamp(y0, capture.height);
    if x1 == x0 || y1 == y0 {
        return Reply::Error("the target has no area on screen".to_owned());
    }
    let stride = capture.width as usize * 4;
    let mut rgba = Vec::with_capacity((x1 - x0) as usize * (y1 - y0) as usize * 4);
    for row in y0..y1 {
        let start = row as usize * stride + x0 as usize * 4;
        rgba.extend_from_slice(&capture.rgba[start..start + (x1 - x0) as usize * 4]);
    }
    Reply::Image {
        width: x1 - x0,
        height: y1 - y0,
        rgba,
    }
}

fn points(frames: Frames) -> Vec<Vec<Incoming>> {
    frames
        .into_iter()
        .map(|frame| frame.into_iter().map(Incoming::points).collect())
        .collect()
}

/// Where `target` shows in `window`, one the program has beside others, or what its one shows, in
/// the pixels of a shot of it.
fn shown_at(
    target: &str,
    window: Option<&Window>,
    under: Option<&str>,
    view: &View<'_>,
    above: &Above<'_>,
) -> Result<Rect, String> {
    if let Some(window) = window.filter(|window| !window.id.is_main()) {
        let shown = shown_part(target, &window.lines(&view.rendered()))?;
        let [left, top, right, bottom] =
            in_points(shown, view.pixels_per_point).map(|at| at * window.scale);
        return Ok(Rect::from_min_max(pos2(left, top), pos2(right, bottom)));
    }
    let Some(under) = under else {
        return shown_part(target, view.rendered().lines());
    };
    if let Some(rect) = coordinates(target) {
        return Ok(rect);
    }
    let rect = shown_part(target, view.rendered().lines())?;
    let scale = view.pixels_per_point;
    let corners = [
        rect.min,
        rect.max,
        pos2(rect.min.x, rect.max.y),
        pos2(rect.max.x, rect.min.y),
    ];
    let mut shown: Option<Rect> = None;
    for corner in corners {
        let (_, at) = above
            .from_program(WindowId::MAIN, pos2(corner.x / scale, corner.y / scale))
            .ok_or_else(|| format!("{target} does not show under {under}"))?;
        let at = pos2(at.x * scale, at.y * scale);
        shown = Some(match shown {
            Some(shown) => shown.union(Rect::from_min_max(at, at)),
            None => Rect::from_min_max(at, at),
        });
    }
    Ok(shown.unwrap_or(rect))
}

#[cfg(test)]
mod tests;
