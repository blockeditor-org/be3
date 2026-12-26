//! The thread a root that shows another's windows runs on (be-space, under `BEUI_LAYERS=space`;
//! projects/be3/guides/beui/space.md), apart from the host's frame thread, which steps that
//! other root, the compositor. Neither waits for the other: the host leaves what it has for
//! Space's next frame (`Space::hand`, `show`, `ask`) and takes what Space last drew
//! (`Space::take`), each the latest of its kind, under a lock held only to swap them.
//!
//! Space draws a frame once it has something new to draw it from, no sooner than a refresh of
//! the window after the last. With the frame clock held (`Pace::Turns`) it draws one for each
//! the host asks, which waits for it, so what a host frame shows does not depend on how fast
//! either thread runs.
//!
//! A picture is one texture, which the host draws again in place: both threads submit to the
//! device's one queue, which runs one submit after another, and the host draws a picture and its
//! mipmaps in one, as Space does its frame. So Space's frame samples each picture as one of the
//! compositor's frames left it, and none is ever handed back to be drawn into. One the host
//! withdraws (`Space::offer`) it is given back to empty and free (`Taken::withdrawn`) once Space
//! drew without it: Space hears at once of the pictures that take its place.
#![cfg(not(target_arch = "wasm32"))]

use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, mpsc},
    time::{Duration, Instant},
};

use be_lib_layers::LayerList;
use be_lib_ui_types::window::WindowRequest;
use be_wasm_guest_host::thread::{Pacer, paced};
use be_wasm_host::{Clock, Display, PresentedTexture};
use be_wasm_root_api::{AskedOfWindow, Device, FrameRequest, Picture, input::FileDrag};
use be_wasm_root_host::{Asked, Root};

/// How long letting go of Space waits for the frame it is drawing.
const PATIENCE: Duration = Duration::from_secs(2);

/// How often Space draws at most on a window that does not say how often it shows a frame.
const REFRESH: Duration = Duration::from_nanos(1_000_000_000 / 60);

/// What Space is started with.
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

/// Input for Space's window.
pub enum Handed {
    /// be-lib-ui-types' `input::encode`, in the window's pixels at `scale` to the point.
    Input {
        scale: f32,
        events: Vec<u8>,
    },
    Files(FileDrag),
}

/// When Space draws.
#[derive(Clone, Copy)]
pub enum Pace {
    /// As it has something to draw, at most this often.
    Own(Option<Duration>),
    /// As the host asks, which waits for it: while the frame clock is held at this.
    Turns(Instant),
}

/// The host's frame, as Space's next is asked for.
pub struct Ask {
    pub request: FrameRequest,
    pub pace: Pace,
    /// The wall clock, while a test pins it.
    pub wall: Option<Duration>,
}

/// A frame of Space's.
pub struct Drawn {
    pub layers: LayerList,
    /// What each of its surfaces shows.
    pub surfaces: HashMap<u32, PresentedTexture>,
    /// Whether it draws at all: under a host that does not, its surfaces show nothing.
    pub draws: bool,
    /// What it asks of the host's window.
    pub asked: AskedOfWindow,
}

/// What came of Space since the host last asked.
#[derive(Default)]
pub struct Taken {
    /// The last frame it drew, if it drew one.
    pub drawn: Option<Drawn>,
    /// What it asked of the compositor's windows, in order.
    pub asked: Vec<Asked>,
    /// The files dropped on its window that it let go of.
    pub let_go: Vec<u64>,
    /// What it painted, asked for (`Space::ask_paintings`).
    pub painted: Option<Vec<u8>>,
    /// What a press reaches, asked for (`Space::ask_hit`).
    pub hit: Option<Option<u64>>,
    /// The images withdrawn that it drew without since, for the host to empty: Space may have
    /// kept one.
    pub withdrawn: Vec<wgpu::Texture>,
}

pub struct Space {
    shared: Arc<Shared>,
    ended: mpsc::Receiver<()>,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    changed: Condvar,
}

type Wake = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct State {
    /// What Space has not drawn from yet.
    new: New,
    /// Whether `new` holds anything, or Space woke itself.
    owed: bool,
    /// The compositor's windows, as Space was last shown them.
    pictures: Vec<Picture>,
    /// What was offered and withdrawn since, which Space hears with the pictures.
    offers: Vec<(u64, Option<wgpu::Texture>)>,
    /// How often Space was shown anything.
    shown: u64,
    offered: BTreeMap<u64, wgpu::Texture>,
    /// The images withdrawn, each with the `shown` Space hears it by.
    withdrawn: Vec<(u64, wgpu::Texture)>,
    ask: Option<(Ask, Instant)>,
    /// How many turns the host asked for, and how many were drawn.
    turns: (u64, u64),
    /// When Space wants its next frame, in its time.
    next: Option<Duration>,
    drawing: bool,
    /// How often the pictures were taken away: a frame begun before the last is not shown.
    concealed: u64,
    taken: Taken,
    /// What tells the host of a frame.
    wake: Option<Wake>,
    let_go: bool,
    /// Why Space draws no more.
    ended: Option<String>,
}

#[derive(Default)]
struct New {
    handed: Vec<Handed>,
    offers: Vec<(u64, Option<wgpu::Texture>)>,
    pictures: Option<Vec<Picture>>,
    requests: Vec<WindowRequest>,
    paint: bool,
    hit: Option<(f32, f32)>,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn owe(&self, change: impl FnOnce(&mut State)) {
        let mut state = self.state();
        change(&mut state);
        state.owed = true;
        self.changed.notify_all();
    }

    /// Space woke itself, or an answer to it came.
    fn rang(&self) {
        let mut state = self.state();
        state.owed = true;
        self.changed.notify_all();
        // It draws only as the host asks.
        let turns = matches!(&state.ask, Some((ask, _)) if matches!(ask.pace, Pace::Turns(_)));
        let wake = state.wake.clone().filter(|_| turns);
        drop(state);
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
    fn shows(&self) -> (Vec<(u32, u64)>, Vec<u8>, AskedOfWindow) {
        let presents = self.surfaces.iter();
        let mut presents: Vec<_> = presents.map(|(id, shown)| (*id, shown.serial)).collect();
        presents.sort_unstable();
        (presents, self.layers.encode(), self.asked.clone())
    }
}

impl Space {
    /// Starts it on a thread of its own, which loads it while the host goes on.
    pub fn start(start: Start) -> Result<Self, String> {
        let shared = Arc::new(Shared::default());
        let (ending, ended) = mpsc::channel();
        let ending = Ending(Arc::clone(&shared), ending);
        std::thread::Builder::new()
            .name("space".to_owned())
            .spawn(move || {
                let shared = &ending.0;
                let run = || run(shared, start.app, start.device, start.display, start.clock);
                let ran = match start.pacer {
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

    /// Calls `wake` on Space's thread as it has something for the host (`take`).
    pub fn on_wake(&self, wake: impl Fn() + Send + Sync + 'static) {
        self.shared.state().wake = Some(Arc::new(wake));
    }

    /// Offers Space the image `image`, or withdraws it, as it is next shown the windows (`show`).
    pub fn offer(&self, image: u64, texture: Option<wgpu::Texture>) {
        let mut state = self.shared.state();
        let shown = state.shown + 1;
        match &texture {
            Some(texture) => state.offered.insert(image, texture.clone()),
            None => state.offered.remove(&image),
        }
        .into_iter()
        .for_each(|old| state.withdrawn.push((shown, old)));
        state.offers.push((image, texture));
    }

    /// Every image Space may draw: those offered, and those withdrawn the host was not given back.
    pub fn images(&self) -> Vec<wgpu::Texture> {
        let state = self.shared.state();
        let withdrawn = state.withdrawn.iter().map(|(_, image)| image);
        let given_back = state.taken.withdrawn.iter();
        let offered = state.offered.values();
        offered
            .chain(withdrawn)
            .chain(given_back)
            .cloned()
            .collect()
    }

    /// Shows Space the compositor's windows as they are now, and what the compositor asked of
    /// them, if anything.
    pub fn show(&self, pictures: Vec<Picture>, requests: Vec<WindowRequest>) {
        // The compositor's every frame shows them, most of which change none.
        let state = self.shared.state();
        if requests.is_empty() && state.offers.is_empty() && state.pictures == pictures {
            return;
        }
        drop(state);
        self.shared.owe(|state| {
            state.shown += 1;
            state.new.offers.append(&mut state.offers);
            state.pictures.clone_from(&pictures);
            state.new.pictures = Some(pictures);
            state.new.requests.extend(requests);
        });
    }

    /// Takes every image away, which the host emptied (`images`), and lets no frame begun before
    /// now be shown.
    pub fn conceal(&self) {
        self.shared.owe(|state| {
            state.concealed += 1;
            state.taken.drawn = None;
            state.taken.withdrawn.clear();
            state.withdrawn.clear();
            state.pictures.clear();
            state.new.pictures = Some(Vec::new());
            state.new.offers.append(&mut state.offers);
            let offered = std::mem::take(&mut state.offered).into_keys();
            state.new.offers.extend(offered.map(|image| (image, None)));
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

    /// Asks for Space's frame as the host draws its own, and waits for it if they take turns.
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
    pub fn take(&self) -> Result<Taken, String> {
        let mut state = self.shared.state();
        match &state.ended {
            Some(why) => Err(why.clone()),
            None => Ok(std::mem::take(&mut state.taken)),
        }
    }

    /// Whether it draws, or has something to draw or for the host to take.
    pub fn busy(&self) -> bool {
        let state = self.shared.state();
        let Taken {
            drawn,
            asked,
            let_go,
            painted,
            hit,
            withdrawn: _,
        } = &state.taken;
        let taken = drawn.is_none()
            && asked.is_empty()
            && let_go.is_empty()
            && painted.is_none()
            && hit.is_none();
        state.ended.is_none() && (state.owed || state.drawing || !taken)
    }

    /// When it wants the host to ask for its next frame, in its time: only if they take turns.
    pub fn next(&self) -> Option<Duration> {
        let state = self.shared.state();
        let turns = matches!(&state.ask, Some((ask, _)) if matches!(ask.pace, Pace::Turns(_)));
        state.next.filter(|_| turns)
    }
}

impl Drop for Space {
    /// Has it stop, and waits for the frame it is drawing, but not for one that never ends.
    fn drop(&mut self) {
        let mut state = self.shared.state();
        state.let_go = true;
        state.wake = None;
        self.shared.changed.notify_all();
        drop(state);
        if let Err(mpsc::RecvTimeoutError::Timeout) = self.ended.recv_timeout(PATIENCE) {
            eprintln!("be-host: the root in space still draws a frame, and is left to it");
        }
    }
}

/// Says that Space's thread ended, however it did.
struct Ending(Arc<Shared>, mpsc::Sender<()>);

impl Drop for Ending {
    fn drop(&mut self) {
        self.0.end("its thread ended".to_owned());
        let _ = self.1.send(());
    }
}

/// Whether two of the host's frames ask the same of Space but at another time, and however often
/// it may draw.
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

/// What Space draws its next frame from.
struct Frame {
    new: New,
    request: FrameRequest,
    pace: Pace,
    wall: Option<Duration>,
    turn: u64,
    concealed: u64,
    shown: u64,
}

/// Waits until a frame is to be drawn, no sooner than a refresh after the one that began `last`.
/// None once the host let go of Space.
fn next(shared: &Shared, last: Option<Instant>) -> Option<Frame> {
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
                    concealed: state.concealed,
                    shown: state.shown,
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

fn run(
    shared: &Arc<Shared>,
    app: String,
    device: Device,
    display: Display,
    clock: Clock,
) -> Result<(), String> {
    let mut root = be_host_root::start_over(&app, device, display, clock)?;
    root.prepare()?;
    let rings = Arc::clone(shared);
    root.on_wake(move || rings.rang());
    let mut last = None;
    let mut time = 0;
    let mut concealed = 0;
    let mut shown = None;
    while let Some(mut frame) = next(shared, last) {
        last = Some(Instant::now());
        // The host's clock may be a little behind what its frames were counted on from.
        time = frame.request.time.max(time);
        frame.request.time = time;
        if std::mem::replace(&mut concealed, frame.concealed) != frame.concealed {
            root.forget_own_surfaces();
            // The host emptied its window, so what this one shows is news whatever it is.
            shown = None;
        }
        let (turn, began, heard) = (frame.turn, frame.concealed, frame.shown);
        let (mut taken, next) = draw(&mut root, frame)?;
        let mut state = shared.state();
        state.next = next;
        state.drawing = false;
        state.turns.1 = turn;
        // A frame that shows what the last did is not worth one of the host's.
        let drawn = taken
            .drawn
            .take()
            .filter(|drawn| began == state.concealed && shown != Some(drawn.shows()));
        let tells = drawn.is_some()
            || !taken.asked.is_empty()
            || !taken.let_go.is_empty()
            || taken.painted.is_some()
            || taken.hit.is_some();
        if let Some(drawn) = drawn {
            shown = Some(drawn.shows());
            state.taken.drawn = Some(drawn);
        }
        state.taken.asked.append(&mut taken.asked);
        state.taken.let_go.append(&mut taken.let_go);
        state.taken.painted = taken.painted.or(state.taken.painted.take());
        state.taken.hit = taken.hit.or(state.taken.hit.take());
        let without = state.withdrawn.extract_if(.., |(shown, _)| *shown <= heard);
        let mut without: Vec<_> = without.map(|(_, image)| image).collect();
        state.taken.withdrawn.append(&mut without);
        shared.changed.notify_all();
        let wake = state.wake.clone().filter(|_| tells);
        drop(state);
        if let Some(wake) = wake {
            wake();
        }
    }
    Ok(())
}

/// Draws Space's frame, and answers it and when Space wants the next.
fn draw(root: &mut Root, frame: Frame) -> Result<(Taken, Option<Duration>), String> {
    root.hold_clock(match frame.pace {
        Pace::Own(_) => None,
        Pace::Turns(at) => Some(at),
    });
    root.pin_wall_clock(frame.wall);
    for (image, texture) in frame.new.offers {
        root.offer_image(image, texture);
    }
    if let Some(pictures) = frame.new.pictures {
        let requests = frame.new.requests;
        let requests = (!requests.is_empty()).then(|| WindowRequest::encode_all(&requests));
        root.show_pictures(pictures, requests);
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
        }
    }
    let done = root.frame(frame.request, Instant::now())?;
    let layers = LayerList::decode(done.layers.as_deref().unwrap_or_default())?;
    let surfaces = layers
        .windows
        .iter()
        .flat_map(|window| &window.layers)
        .filter_map(|layer| match layer.surface {
            be_lib_layers::Surface::Root(surface) => Some(surface),
            _ => None,
        })
        .filter_map(|surface| Some((surface, root.own_surface(surface)?.clone())))
        .collect();
    let asked = done.windows.into_iter().next();
    let taken = Taken {
        drawn: Some(Drawn {
            layers,
            surfaces,
            draws: root.draws(),
            asked: asked.unwrap_or_else(|| AskedOfWindow::nothing(None)),
        }),
        asked: root.take_asked_of_compositor(),
        let_go: root.take_dropped_let_go(),
        painted: root.take_paintings(),
        hit: root.take_hit(),
        withdrawn: Vec::new(),
    };
    Ok((taken, done.next.map(Duration::from_nanos)))
}

#[cfg(test)]
mod tests;
