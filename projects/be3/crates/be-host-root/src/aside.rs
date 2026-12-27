//! A root on a thread of its own, apart from the host's frame thread, which steps be-root: the
//! one that shows be-root's windows in space (be-host-space), and the one that shows the reports
//! (be-host's `root::reports`). It can spawn nothing. Neither waits for the other: the host leaves
//! what it has for the root's next frame (`Aside::before`, `hand`, `ask`) and takes what it last drew
//! (`Aside::take`), under a lock held only to swap them.
//!
//! The root draws a frame once it has something new to draw it from, no sooner than a refresh of
//! the window after the last. With the frame clock held (`Pace::Turns`) it draws one for each
//! the host asks, which waits for it, so what a host frame shows does not depend on how fast
//! either thread runs.

use std::{
    collections::HashMap,
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, mpsc},
    time::{Duration, Instant},
};

use be_lib_layers::{LayerList, Surface};
use be_wasm_guest_host::thread::{Pacer, paced};
use be_wasm_host::{Clock, Display, PresentedTexture};
use be_wasm_root_api::{AskedOfWindow, Device, FrameRequest, Shows, input::FileDrag};
use be_wasm_root_host::Root;

/// How long letting go of the root waits for the frame it is drawing.
const PATIENCE: Duration = Duration::from_secs(2);

/// How often the root draws at most on a window that does not say how often it shows a frame.
const REFRESH: Duration = Duration::from_nanos(1_000_000_000 / 60);

/// What the root is started with.
pub struct Start {
    /// Its module, by its path among the files shipped with the host.
    pub app: String,
    /// The device it runs on.
    pub device: Device,
    /// What it draws on, which may be connected after it starts.
    pub display: Display,
    /// What it reads the time from, and sleeps on.
    pub clock: Clock,
    /// What paces the root's instances under `sim`.
    pub pacer: Option<Arc<dyn Pacer>>,
}

/// What the host serves the root beside what it serves every one.
pub trait Serves: 'static {
    /// What the root asks of it.
    type Asked: Send;

    fn serve(root: Root) -> Root;

    /// What the root asked since the last call, in order.
    fn take_asked(root: &mut Root) -> Vec<Self::Asked>;
}

/// Input for the root's window.
pub enum Handed {
    /// be-lib-ui-types' `input::encode`, in the window's pixels at `scale` to the point.
    Input {
        scale: f32,
        events: Vec<u8>,
    },
    Files(FileDrag),
    /// An action on its accessibility tree, as `Root::act` takes it.
    Act(Vec<u8>),
}

/// When the root draws.
#[derive(Clone, Copy)]
pub enum Pace {
    /// As it has something to draw, at most this often.
    Own(Option<Duration>),
    /// As the host asks, which waits for it: while the frame clock is held at this.
    Turns(Instant),
}

/// The host's frame, as the root's next is asked for.
pub struct Ask {
    pub request: FrameRequest,
    pub pace: Pace,
    /// The wall clock, while a test pins it.
    pub wall: Option<Duration>,
}

/// A frame of the root's.
pub struct Drawn {
    pub layers: LayerList,
    /// What each of its surfaces shows.
    pub surfaces: HashMap<u32, PresentedTexture>,
    /// Whether it draws at all: under a host that does not, its surfaces show nothing.
    pub draws: bool,
    /// What it asks of the host's window.
    pub asked: AskedOfWindow,
    /// What it has to see (`frame-done.shows`).
    pub to_see: Shows,
}

/// What came of the root since the host last asked.
pub struct Taken<A> {
    /// The last frame it drew, if it drew one.
    pub drawn: Option<Drawn>,
    /// What each of its frames changed of its accessibility tree
    /// (`AskedOfWindow::accessibility`), in order.
    pub trees: Vec<Vec<u8>>,
    /// What it asked of what it is served (`Serves::take_asked`), in order.
    pub asked: Vec<A>,
    /// The files dropped on its window that it let go of.
    pub let_go: Vec<u64>,
    /// What it painted, asked for (`Aside::ask_paintings`).
    pub painted: Option<Vec<u8>>,
    /// What a press reaches, asked for (`Aside::ask_hit`).
    pub hit: Option<Option<u64>>,
    /// How much of what was left for it (`Aside::before`) its last frame was drawn after.
    pub heard: u64,
}

impl<A> Default for Taken<A> {
    fn default() -> Self {
        Self {
            drawn: None,
            trees: Vec::new(),
            asked: Vec::new(),
            let_go: Vec::new(),
            painted: None,
            hit: None,
            heard: 0,
        }
    }
}

impl<A> Taken<A> {
    /// Whether there is anything the host is told of.
    fn tells(&self) -> bool {
        self.drawn.is_some()
            || !self.asked.is_empty()
            || !self.let_go.is_empty()
            || self.painted.is_some()
            || self.hit.is_some()
    }
}

/// The root, until it is let go of.
pub struct Aside<S: Serves> {
    shared: Arc<Shared<S::Asked>>,
    ended: mpsc::Receiver<()>,
}

struct Shared<A> {
    state: Mutex<State<A>>,
    changed: Condvar,
}

type Wake = Arc<dyn Fn() + Send + Sync>;

/// What is done to the root before a frame.
type Before = Box<dyn FnOnce(&mut Root) -> Result<(), String> + Send>;

struct State<A> {
    /// What the root has not drawn from yet.
    new: New,
    /// Whether `new` holds anything, or the root woke itself.
    owed: bool,
    /// How often something was left for it (`Aside::before`).
    left: u64,
    /// A frame drawn before the root heard this much of what was left is not shown.
    hides: u64,
    ask: Option<(Ask, Instant)>,
    /// How many turns the host asked for, and how many were drawn.
    turns: (u64, u64),
    /// When the root wants its next frame, in its time.
    next: Option<Duration>,
    drawing: bool,
    taken: Taken<A>,
    /// What tells the host of a frame.
    wake: Option<Wake>,
    let_go: bool,
    /// Why the root draws no more.
    ended: Option<String>,
}

#[derive(Default)]
struct New {
    before: Vec<Before>,
    paint: bool,
    hit: Option<(f32, f32)>,
    handed: Vec<Handed>,
}

impl<A> Default for Shared<A> {
    fn default() -> Self {
        Self {
            state: Mutex::new(State {
                new: New::default(),
                owed: false,
                left: 0,
                hides: 0,
                ask: None,
                turns: (0, 0),
                next: None,
                drawing: false,
                taken: Taken::default(),
                wake: None,
                let_go: false,
                ended: None,
            }),
            changed: Condvar::new(),
        }
    }
}

impl<A> State<A> {
    /// Whether the root draws only as the host asks.
    fn takes_turns(&self) -> bool {
        matches!(&self.ask, Some((ask, _)) if matches!(ask.pace, Pace::Turns(_)))
    }
}

impl<A> Shared<A> {
    fn state(&self) -> MutexGuard<'_, State<A>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn owe<T>(&self, change: impl FnOnce(&mut State<A>) -> T) -> T {
        let mut state = self.state();
        let changed = change(&mut state);
        state.owed = true;
        self.changed.notify_all();
        changed
    }

    /// The root woke itself, or an answer to it came.
    fn rang(&self) {
        let wake = self.owe(|state| state.wake.clone().filter(|_| state.takes_turns()));
        if let Some(wake) = wake {
            wake();
        }
    }

    fn end(&self, why: String) {
        let mut state = self.state();
        state.ended.get_or_insert(why);
        state.drawing = false;
        self.changed.notify_all();
        let wake = state.wake.clone();
        drop(state);
        if let Some(wake) = wake {
            wake();
        }
    }
}

impl Drawn {
    /// Tells what it shows from what another does.
    pub fn shows(&self) -> (Vec<(u32, u64)>, Vec<u8>, AskedOfWindow) {
        let presents = self.surfaces.iter();
        let mut presents: Vec<_> = presents.map(|(id, shown)| (*id, shown.serial)).collect();
        presents.sort_unstable();
        (presents, self.layers.encode(), self.asked.clone())
    }
}

impl<S: Serves> Aside<S> {
    /// Starts it on a thread of its own, which loads it while the host goes on.
    pub fn start(start: Start) -> Result<Self, String> {
        let shared = Arc::new(Shared::default());
        let (ending, ended) = mpsc::channel();
        let ending = Ending(Arc::clone(&shared), ending);
        std::thread::Builder::new()
            .name("root aside".to_owned())
            .spawn(move || {
                let shared = &ending.0;
                let pacer = start.pacer.clone();
                let run = || run::<S>(shared, start);
                let ran = match pacer {
                    Some(pacer) => paced(pacer, run),
                    None => run(),
                };
                if let Err(why) = ran {
                    shared.end(why);
                }
            })
            .map_err(|why| format!("its thread did not start: {why}"))?;
        Ok(Self { shared, ended })
    }

    /// Calls `wake` on the root's thread as it has something for the host (`take`).
    pub fn on_wake(&self, wake: impl Fn() + Send + Sync + 'static) {
        self.shared.state().wake = Some(Arc::new(wake));
    }

    /// Leaves `before` to be done to the root ahead of its next frame, after what was left
    /// before it. Answers how much was left with it (`Taken::heard`).
    pub fn before(
        &self,
        before: impl FnOnce(&mut Root) -> Result<(), String> + Send + 'static,
    ) -> u64 {
        self.shared.owe(|state| {
            state.new.before.push(Box::new(before));
            state.left += 1;
            state.left
        })
    }

    /// Leaves `before` as `before` does, and lets no frame drawn without it be shown from now on.
    pub fn hide(&self, before: impl FnOnce(&mut Root) -> Result<(), String> + Send + 'static) {
        self.shared.owe(|state| {
            state.new.before.push(Box::new(before));
            state.left += 1;
            state.hides = state.left;
            state.taken.drawn = None;
        });
    }

    pub fn hand(&self, handed: Vec<Handed>) {
        if !handed.is_empty() {
            self.shared.owe(|state| state.new.handed.extend(handed));
        }
    }

    pub fn ask_paintings(&self) {
        self.shared.owe(|state| state.new.paint = true);
    }

    pub fn ask_hit(&self, x: f32, y: f32) {
        self.shared.owe(|state| state.new.hit = Some((x, y)));
    }

    /// Asks for the root's frame as the host draws its own, and waits for it if they take turns.
    pub fn ask(&self, ask: Ask) {
        let mut state = self.shared.state();
        let turn = matches!(ask.pace, Pace::Turns(_));
        state.owed |= state.ask.as_ref().is_none_or(|(last, _)| !same(last, &ask));
        state.ask = Some((ask, Instant::now()));
        state.turns.0 += u64::from(turn);
        self.shared.changed.notify_all();
        let wanted = state.turns.0;
        drop(
            self.shared
                .changed
                .wait_while(state, |state| {
                    turn && state.turns.1 < wanted && state.ended.is_none()
                })
                .unwrap_or_else(PoisonError::into_inner),
        );
    }

    /// What came of it since the last call, or why it draws no more.
    pub fn take(&self) -> Result<Taken<S::Asked>, String> {
        let mut state = self.shared.state();
        let heard = state.taken.heard;
        match &state.ended {
            Some(why) => Err(why.clone()),
            None => Ok(std::mem::replace(
                &mut state.taken,
                Taken {
                    heard,
                    ..Taken::default()
                },
            )),
        }
    }

    /// Whether it draws, or has something to draw or for the host to take.
    pub fn busy(&self) -> bool {
        let state = self.shared.state();
        state.ended.is_none() && (state.owed || state.drawing || state.taken.tells())
    }

    /// When it wants the host to ask for its next frame, in its time: only if they take turns.
    pub fn next(&self) -> Option<Duration> {
        let state = self.shared.state();
        state.next.filter(|_| state.takes_turns())
    }
}

impl<S: Serves> Drop for Aside<S> {
    /// Has it stop, and waits for the frame it is drawing, but not for one that never ends.
    fn drop(&mut self) {
        let mut state = self.shared.state();
        state.let_go = true;
        state.wake = None;
        self.shared.changed.notify_all();
        drop(state);
        if let Err(mpsc::RecvTimeoutError::Timeout) = self.ended.recv_timeout(PATIENCE) {
            eprintln!("be-host: a root on a thread of its own still draws, and is left to it");
        }
    }
}

/// Says that the root's thread ended, however it did.
struct Ending<A>(Arc<Shared<A>>, mpsc::Sender<()>);

impl<A> Drop for Ending<A> {
    fn drop(&mut self) {
        self.0.end("its thread ended".to_owned());
        let _ = self.1.send(());
    }
}

/// Whether two of the host's frames ask the same of the root but at another time, and however
/// often it may draw.
fn same(left: &Ask, right: &Ask) -> bool {
    let timeless = |request: &FrameRequest| FrameRequest {
        time: 0,
        wall_clock: 0,
        ..request.clone()
    };
    std::mem::discriminant(&left.pace) == std::mem::discriminant(&right.pace)
        && left.wall.is_some() == right.wall.is_some()
        && timeless(&left.request) == timeless(&right.request)
}

/// What the root draws its next frame from.
struct Frame {
    new: New,
    request: FrameRequest,
    pace: Pace,
    wall: Option<Duration>,
    turn: u64,
    /// How much of what was left for it the root has heard with this frame.
    heard: u64,
    hides: u64,
}

/// Waits until a frame is to be drawn, no sooner than a refresh after the one that began `last`.
/// None once the host let go of the root.
fn next<A>(shared: &Shared<A>, last: Option<Instant>) -> Option<Frame> {
    let mut state = shared.state();
    loop {
        if state.let_go {
            return None;
        }
        let now = Instant::now();
        let due = state.ask.as_ref().and_then(|(ask, at)| match ask.pace {
            Pace::Turns(_) => (state.turns.1 < state.turns.0).then_some(now),
            Pace::Own(refresh) => {
                let asked = Duration::from_nanos(ask.request.time);
                let wants = state.next.map(|next| *at + next.saturating_sub(asked));
                let due = if state.owed { Some(now) } else { wants }?;
                let soonest = last.map(|last| last + refresh.unwrap_or(REFRESH));
                Some(soonest.map_or(due, |soonest| due.max(soonest)))
            }
        });
        let left = due.map(|due| due.saturating_duration_since(now));
        state = match (left, &state.ask) {
            (Some(Duration::ZERO), Some((ask, at))) => {
                let mut request = ask.request.clone();
                if let Pace::Own(_) = ask.pace {
                    let since = u64::try_from(at.elapsed().as_nanos()).unwrap_or(u64::MAX);
                    request.time = request.time.saturating_add(since);
                    request.wall_clock = request.wall_clock.saturating_add(since);
                }
                let (pace, wall) = (ask.pace, ask.wall);
                state.owed = false;
                state.drawing = true;
                return Some(Frame {
                    new: std::mem::take(&mut state.new),
                    request,
                    pace,
                    wall,
                    turn: state.turns.0,
                    heard: state.left,
                    hides: state.hides,
                });
            }
            (Some(left), _) => {
                let waited = shared.changed.wait_timeout(state, left);
                waited.unwrap_or_else(PoisonError::into_inner).0
            }
            (None, _) => {
                let waited = shared.changed.wait(state);
                waited.unwrap_or_else(PoisonError::into_inner)
            }
        };
    }
}

fn run<S: Serves>(shared: &Arc<Shared<S::Asked>>, start: Start) -> Result<(), String> {
    let mut root = S::serve(crate::start_alone(
        &start.app,
        start.device,
        start.display,
        start.clock,
    )?);
    root.prepare()?;
    let rings = Arc::clone(shared);
    root.on_wake(move || rings.rang());
    let mut last = None;
    let mut time = 0;
    let mut hides = 0;
    let mut shown = None;
    while let Some(mut frame) = next(shared, last) {
        last = Some(Instant::now());
        // The host's clock may be a little behind what its frames were counted on from.
        time = frame.request.time.max(time);
        frame.request.time = time;
        if std::mem::replace(&mut hides, frame.hides) != frame.hides {
            // The host emptied its window, so what this one shows is news whatever it is.
            shown = None;
        }
        let (turn, heard) = (frame.turn, frame.heard);
        let (mut taken, next) = draw::<S>(&mut root, frame)?;
        let mut state = shared.state();
        state.next = next;
        state.drawing = false;
        state.turns.1 = turn;
        // A frame that shows what the last did is not worth one of the host's.
        taken.drawn = taken
            .drawn
            .filter(|drawn| state.hides <= heard && shown != Some(drawn.shows()));
        let tells = taken.tells();
        if let Some(drawn) = taken.drawn {
            shown = Some(drawn.shows());
            state.taken.drawn = Some(drawn);
        }
        state.taken.trees.append(&mut taken.trees);
        state.taken.asked.append(&mut taken.asked);
        state.taken.let_go.append(&mut taken.let_go);
        state.taken.painted = taken.painted.or(state.taken.painted.take());
        state.taken.hit = taken.hit.or(state.taken.hit.take());
        state.taken.heard = heard;
        shared.changed.notify_all();
        let wake = state.wake.clone().filter(|_| tells);
        drop(state);
        if let Some(wake) = wake {
            wake();
        }
    }
    Ok(())
}

/// Draws the root's frame, and answers it and when the root wants the next.
fn draw<S: Serves>(
    root: &mut Root,
    frame: Frame,
) -> Result<(Taken<S::Asked>, Option<Duration>), String> {
    root.hold_clock(match frame.pace {
        Pace::Own(_) => None,
        Pace::Turns(at) => Some(at),
    });
    root.pin_wall_clock(frame.wall);
    for before in frame.new.before {
        before(root)?;
    }
    if frame.new.paint {
        root.ask_paintings()?;
    }
    if let Some((x, y)) = frame.new.hit {
        root.ask_hit(None, x, y)?;
    }
    for handed in frame.new.handed {
        match handed {
            Handed::Input { scale, events } => root.input(None, scale, events)?,
            Handed::Files(drag) => root.drag_files(None, drag)?,
            Handed::Act(request) => root.act(None, request)?,
        }
    }
    let done = root.frame(frame.request, Instant::now())?;
    let layers = LayerList::decode(done.layers.as_deref().unwrap_or_default())?;
    let surfaces = layers
        .windows
        .iter()
        .flat_map(|window| &window.layers)
        .filter_map(|layer| match layer.surface {
            Surface::Root(surface) => Some((surface, root.own_surface(surface)?.clone())),
            _ => None,
        })
        .collect();
    let asked = done.windows.into_iter().next();
    let tree = asked.as_ref().and_then(|asked| asked.accessibility.clone());
    let taken = Taken {
        drawn: Some(Drawn {
            layers,
            surfaces,
            draws: root.draws(),
            asked: asked.unwrap_or_else(|| AskedOfWindow::nothing(None)),
            to_see: done.shows,
        }),
        trees: tree.into_iter().collect(),
        asked: S::take_asked(root),
        let_go: root.take_dropped_let_go(),
        painted: root.take_paintings(),
        hit: root.take_hit(),
        heard: frame.heard,
    };
    Ok((taken, done.next.map(Duration::from_nanos)))
}
