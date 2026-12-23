//! The root guest be-wasm-root-host's tests run, and be-host's host tests where one checks what
//! be-host owes any root (projects/be3/plans/host_as_platform_adapter.md, The root guest): it
//! settles one child as the compositor settles its apps. On its first frame it spawns the echo
//! guest (`CHILD_ENTRY`); each frame it asks the child to echo the frame's time, and
//! races that whole exchange against the frame's deadline. Its layer list shows its own surface,
//! and over it the child's screen only when the child echoed in time.
//!
//! It routes the window's input (`input.deliver`) as the compositor will, with be-sdk-root's
//! `Windows` (a `Router` per window over the layers it drew last), and answers once it has: what
//! lands on the child's screen goes to the child with the next frame, in the child's own
//! coordinates, and the child echoes it back. A frame then shows `HEARD_LAYER`
//! at the last point the child heard, and `TIMED_LAYER` at the time of the last input routed to
//! it that had one. Its frames ask the host for what an app on the child's screen would: the
//! crosshair while the pointer is over it, the pointer lock while it has the focus, and every
//! sample while it shows.
//!
//! Told to paint (`PAINTS`), it fills its own surface (with the `paints` feature), spawns a child
//! that paints (be-wasm-painter-testing) and shows the surface it presented, named only by the
//! instance's handle (its `instance` resource's op) and the surface's id: the root never sees the
//! pixels, which stay on the host's device.
//!
//! A frame at `WATCHES_WINDOWS` instead watches the host's program windows (`host.windows`), from
//! the first such frame on, and shows what the watch heard as `WINDOWS_LAYER`.
//!
//! Its keys (`KEYS`) have it do what a host test asks of it: open windows of its own beside the
//! host's, one drawn into a texture its own window shows, ask its host for things, or describe a
//! tree that is not one. It says what came of its windows as labels in its accessibility tree.

use std::{
    cell::{Cell, RefCell},
    future::Future,
    pin::{Pin, pin},
    rc::Rc,
    task::Poll,
};

use be_lib_geometry::{Pos2, Rect, pos2, vec2};
use be_lib_layers::{Affine, Layer, LayerId, LayerInput, LayerList, Surface, WindowLayers};
use be_lib_ui_types::{
    CursorIcon, Key, KeyChord, Modifiers, WindowId, WindowPlacement,
    clipboard::formats,
    input::{self as ui_input, Input, Timed},
};
use be_sdk_api::accesskit::{Node, NodeId, Role, Tree, TreeId, TreeUpdate};
#[cfg(feature = "paints")]
use be_sdk_root::OwnSurface;
use be_sdk_root::{Delivery, OpenedWindows, Windows};
use be_wasm_guest_abi::{Flow, Guest, Waker};
use be_wasm_ops::guest::{Executor, LocalFuture};
use be_wasm_password::Password;
use be_wasm_root_api::{
    AskedOfWindow, FrameDone, FrameRequest, Unsettled, frames, host::guest as host, input,
    paintings, status,
};
use be_wasm_sandbox_api::sandbox::{Config, Grant, Module, guest::Instance};

/// Its own module, by the path its host ships it at.
pub const ENTRY: &str = "root_testing.wasm";

/// The module it spawns, the echo guest's, by the path its host ships it at.
pub const CHILD_ENTRY: &str = "echo.wasm";

/// A frame at this time first asks the child to hang (be_wasm_guest_echo::HANG), so the child
/// never echoes and the frame ends at its deadline.
pub const HANGS_CHILD: u64 = u64::MAX;

/// A frame at this time never answers, and the root wakes itself on every step from then on, as a
/// root stuck in a busy loop of its own would.
pub const SPINS: u64 = u64::MAX - 1;

/// A frame at this time answers at once, showing the root alone, and the root wakes itself in
/// the step that answers it: it has something to step for once the frame ends.
pub const WAKES_ONCE: u64 = u64::MAX - 3;

const HANG: &[u8] = b"hang";

/// A frame at this time answers at once, showing the root and `WINDOWS_LAYER`; the first starts
/// a watch of the host's program windows (`host.windows`) that lasts the root's life.
pub const WATCHES_WINDOWS: u64 = u64::MAX - 4;

/// Fills the root's own surface with `ROOT_COLOR` and asks the painter for a frame, spawning it
/// first if need be: the next frame waits for it, and shows the surface it presented as
/// `PAINTER_LAYER` from then on. With Shift, shows it no longer.
pub const PAINTS: Key = Key::F8;

/// The painter's surface, as the root shows it, at `PAINTER_ORIGIN` in each window.
pub const PAINTER_LAYER: LayerId = LayerId(2);
pub const PAINTER_ORIGIN: (f32, f32) = (30.0, 20.0);

/// What `PAINTS` fills the root's own surface with.
pub const ROOT_COLOR: [u8; 4] = [130, 40, 90, 255];

/// The root's own surface, which every frame shows.
pub const ROOT_LAYER: LayerId = LayerId(0);

/// The child's screen, which a frame shows when the child echoed in time.
pub const CHILD_LAYER: LayerId = LayerId(1);

/// Marks the last point the child heard input at, in the child's own coordinates: its
/// transform's origin is that point. A frame shows it once the child heard any.
pub const HEARD_LAYER: LayerId = LayerId(3);

/// Marks the time of the last input routed to the child that the host timed: its transform's
/// origin's x is that time, in microseconds of the frame clock.
pub const TIMED_LAYER: LayerId = LayerId(4);

/// What a `WATCHES_WINDOWS` frame's watch heard, as its layer's origin: how many times the host
/// answered it (x), and how many windows its last answer held (y).
pub const WINDOWS_LAYER: LayerId = LayerId(5);

/// Opens its second window where the pointer is, or closes it while it is open: `SECOND_WINDOW`,
/// `SECOND_SIZE` points filled with `SECOND_COLOR`, which asks for `SECOND_CURSOR` and says where
/// each press in it landed (`SECOND_PRESSED`).
pub const OPENS_WINDOW: Key = Key::F11;

/// Opens a window by the id of its host's own (`WindowId::MAIN`), which its host refuses.
pub const OPENS_MAIN_WINDOW: Key = Key::F1;

/// Asks its host for what its clipboard holds as plain text (`host.paste`).
pub const PASTES: Key = Key::F2;

/// Has its host keep its statistics (`host.watch-statistics`), or stop once it does.
pub const WATCHES_STATISTICS: Key = Key::F3;

/// Shares `SHARED_TEXT` with its host's share sheet (`host.share`), if its host has one.
pub const SHARES: Key = Key::F4;

/// Has its host offer a picture of a surface no instance has (`host.offer-picture`) in the step
/// that draws its next frame, then shares `SHARED_TEXT` once it answered.
pub const OFFERS_A_PICTURE: Key = Key::F6;

/// Has it ask the child to hang (be_wasm_guest_echo::HANG) in the step that draws its next frame,
/// so nothing the child does steps it again, then shares `SHARED_TEXT` once the child was sent it.
pub const SENDS_AS_IT_DRAWS: Key = Key::F10;

/// What `SHARES` shares, as plain text.
pub const SHARED_TEXT: &str = "shared by the root";

/// Hands its host `STRAY_PASSWORD` twice (`host.unlock`), whether the session is locked or not.
pub const UNLOCKS_TWICE: Key = Key::F5;

/// Fills its own surface with `ROOT_COLOR` and has its host lock the session
/// (`host.lock-session`), in one frame, which says `LOCKED`. It draws no lock screen.
pub const LOCKS: Key = Key::F9;

/// Describes its window in a tree that is not one: a node its window lists as a child twice.
pub const DESCRIBES_AN_INVALID_TREE: Key = Key::F7;

/// Has its next `UNSETTLED_PASSES` frames, however many of them are passes of one of its host's, say
/// that an editor opened and ask its host something, as an app that answers every answer with
/// another call would.
pub const NEVER_SETTLES: Key = Key::F12;
pub const UNSETTLED_PASSES: u32 = 90;

async fn share_text() {
    let text = be_lib_ui_types::ClipItem::text(SHARED_TEXT);
    let _ = host::share(vec![be_wasm_ops::encode(&text)]).await;
}

/// The keys it takes ahead of its layers, wherever the focus is.
const KEYS: [(Key, Modifiers); 13] = [
    (OPENS_WINDOW, Modifiers::NONE),
    (OPENS_MAIN_WINDOW, Modifiers::NONE),
    (PASTES, Modifiers::NONE),
    (PAINTS, Modifiers::NONE),
    (PAINTS, Modifiers::SHIFT),
    (WATCHES_STATISTICS, Modifiers::NONE),
    (SHARES, Modifiers::NONE),
    (OFFERS_A_PICTURE, Modifiers::NONE),
    (SENDS_AS_IT_DRAWS, Modifiers::NONE),
    (UNLOCKS_TWICE, Modifiers::NONE),
    (LOCKS, Modifiers::NONE),
    (DESCRIBES_AN_INVALID_TREE, Modifiers::NONE),
    (NEVER_SETTLES, Modifiers::NONE),
];

/// The password `UNLOCKS_TWICE` hands over.
pub const STRAY_PASSWORD: &str = "stray";

/// Its second window.
pub const SECOND_WINDOW: u64 = 7;
pub const SECOND_LAYER: LayerId = LayerId(6);
pub const SECOND_SIZE: (u32, u32) = (160, 100);
pub const SECOND_COLOR: [u8; 4] = [40, 160, 90, 255];
pub const SECOND_CURSOR: CursorIcon = CursorIcon::Crosshair;

/// What it says of a press in its second window, before the point it landed at as `X,Y`, in that
/// window's points.
pub const SECOND_PRESSED: &str = "second-pressed:";

/// What it says of a window its host closed, or would not open, before the window's id.
pub const WINDOW_CLOSED: &str = "window-closed:";

/// What it says of files dragged over a window of its own, before `hovered`, `cancelled` or
/// `dropped`.
pub const FILES: &str = "files:";

/// What it says of its session once it had it locked.
pub const LOCKED: &str = "locked";

/// The cursor a frame asks for while the pointer is over the child's screen, by its CSS name.
pub const CHILD_CURSOR: &str = "crosshair";

/// The window's size, in points.
pub const SIZE: (u32, u32) = (200, 100);

/// Where the child's screen sits in the window: its right half.
pub const CHILD_ORIGIN: (f32, f32) = (SIZE.0 as f32 / 2.0, 0.0);

/// What starts a frame the root sends the child with input routed to it; the rest is the
/// input, encoded.
const ROUTED: &[u8] = b"routed:";

#[derive(Clone)]
struct Frames {
    child: Rc<RefCell<Option<Rc<Instance>>>>,
    painter: Rc<RefCell<Option<Rc<Instance>>>>,
    /// Whether its next frame asks the painter for one (`PAINTS`).
    asks_painter: Rc<Cell<bool>>,
    /// The painter's handle, while the root shows its surface.
    shows_painter: Rc<Cell<Option<u64>>>,
    /// The root's own surface, drawn once it is told to paint.
    #[cfg(feature = "paints")]
    own: Rc<OwnSurface>,
    spinning: Rc<Cell<bool>>,
    /// Whether the root wakes itself once more after the step it is in (`WAKES_ONCE`).
    waking: Rc<Cell<bool>>,
    /// A router per window over the layers the root drew last: who holds the pointer, the hover
    /// and the focus.
    windows: Rc<RefCell<Windows>>,
    /// The last point the child heard input at, in its own coordinates.
    heard: Rc<Cell<Option<Pos2>>>,
    /// Input routed to the child, which it is sent ahead of the next frame's ask.
    routed: Rc<RefCell<Vec<Vec<u8>>>>,
    /// The time of the last input routed to the child that the host timed, in nanoseconds.
    timed: Rc<Cell<Option<u64>>>,
    /// Whether the last frame showed the child.
    shows_child: Rc<Cell<bool>>,
    /// What its watch of the host's program windows heard, once a `WATCHES_WINDOWS` frame
    /// started it: how many answers, and how many windows the last held.
    windows_heard: Rc<Cell<Option<(u64, usize)>>>,
    /// The windows it opened beside its host's.
    opened: Rc<RefCell<OpenedWindows>>,
    /// What it says, each a label in its tree, in order.
    said: Rc<RefCell<Vec<String>>>,
    /// How many of them its host was last shown in its tree, while the host asks for it.
    described: Rc<Cell<Option<usize>>>,
    /// Whether it offers a picture as it draws its next frame (`OFFERS_A_PICTURE`).
    offers_picture: Rc<Cell<bool>>,
    /// Whether it sends the child as it draws its next frame (`SENDS_AS_IT_DRAWS`).
    sends_as_it_draws: Rc<Cell<bool>>,
    /// Whether its next frame describes a tree that is not one (`DESCRIBES_AN_INVALID_TREE`).
    invalid_tree: Rc<Cell<bool>>,
    /// Whether it has its host keep its statistics.
    watches_statistics: Rc<Cell<bool>>,
    /// How many more of its frames do not settle (`NEVER_SETTLES`).
    unsettled: Rc<Cell<u32>>,
}

impl Default for Frames {
    fn default() -> Self {
        let mut windows = Windows::new(ROOT_LAYER);
        windows.intercept(
            KEYS.map(|(key, modifiers)| KeyChord::new(key, modifiers))
                .to_vec(),
        );
        Self {
            child: Rc::default(),
            painter: Rc::default(),
            asks_painter: Rc::default(),
            shows_painter: Rc::default(),
            #[cfg(feature = "paints")]
            own: Rc::new(OwnSurface::new(0, SIZE)),
            spinning: Rc::default(),
            waking: Rc::default(),
            windows: Rc::new(RefCell::new(windows)),
            heard: Rc::default(),
            routed: Rc::default(),
            timed: Rc::default(),
            shows_child: Rc::default(),
            windows_heard: Rc::default(),
            opened: Rc::default(),
            said: Rc::default(),
            described: Rc::default(),
            offers_picture: Rc::default(),
            sends_as_it_draws: Rc::default(),
            invalid_tree: Rc::default(),
            watches_statistics: Rc::default(),
            unsettled: Rc::default(),
        }
    }
}

impl Frames {
    fn child(&self) -> Rc<Instance> {
        let mut child = self.child.borrow_mut();
        let child = child.get_or_insert_with(|| {
            Rc::new(Instance::new(
                Module::Named(CHILD_ENTRY.to_owned()),
                Config {
                    name: "settled child".to_owned(),
                    // An app links its libraries into one memory, which the base
                    // library alone fills much of.
                    memory_limit: 1 << 30,
                    grants: Vec::new(),
                    between_passes: false,
                    pure: None,
                },
            ))
        });
        Rc::clone(child)
    }
}

impl frames::exports::Guest for Frames {
    fn frame(&self, request: FrameRequest) -> LocalFuture<FrameDone> {
        let closed = self.opened.borrow_mut().heard(&request);
        for window in closed.expect("the root's host tells it of its windows") {
            self.say(format!("{WINDOW_CLOSED}{}", window.raw()));
        }
        if request.time == SPINS {
            self.spinning.set(true);
            return Box::pin(std::future::pending());
        }
        if request.time == WATCHES_WINDOWS {
            let heard = self.watch_windows();
            let mut list = layers(false);
            list.windows[0].layers.push(windows_layer(heard));
            let drawn = self.drew(&request, list);
            return Box::pin(async move { drawn });
        }
        if request.time == WAKES_ONCE {
            self.waking.set(true);
            let drawn = self.drew(&request, layers(false));
            return Box::pin(async move { drawn });
        }
        let frames = self.clone();
        if frames.asks_painter.take() {
            return Box::pin(async move {
                frames.shows_painter.set(frames.paint().await);
                frames.drew(&request, layers(false))
            });
        }
        Box::pin(async move {
            let deadline = pin!(host::deadline());
            let exchange = pin!(frames.exchange(request.time));
            let echoed = matches!(first(exchange, deadline).await, First::Left(true));
            frames.shows_child.set(echoed);
            let mut list = layers(echoed);
            if let Some(heard) = frames.heard.get() {
                list.windows[0].layers.push(heard_layer(heard));
            }
            if let Some(timed) = frames.timed.get() {
                list.windows[0].layers.push(timed_layer(timed));
            }
            frames.drew(&request, list)
        })
    }
}

impl input::exports::Guest for Frames {
    fn deliver(&self, window: Option<u64>, scale: f32, events: Vec<u8>) -> LocalFuture<()> {
        let routed = match ui_input::decode(&events) {
            Ok(mut events) => {
                for event in &mut events {
                    event.input = event.input.clone().scaled(1.0 / scale);
                }
                self.route(window, events)
            }
            Err(_) => Vec::new(),
        };
        // Answered once routed: what is for the child goes ahead of the next frame's ask.
        self.routed.borrow_mut().extend(routed);
        Box::pin(async {})
    }

    /// It says what files dragged over its windows do, and carries them no further: its child
    /// takes no drags.
    fn drag_files(&self, _window: Option<u64>, drag: input::FileDrag) -> LocalFuture<()> {
        let did = match drag {
            input::FileDrag::Hovered => "hovered",
            input::FileDrag::Cancelled => "cancelled",
            input::FileDrag::Dropped(_) => "dropped",
        };
        self.say(format!("{FILES}{did}"));
        Box::pin(async {})
    }

    /// The labels its tree holds take no action.
    fn act(&self, _window: Option<u64>, _request: Vec<u8>) -> LocalFuture<()> {
        Box::pin(async {})
    }
}

impl status::exports::Guest for Frames {
    /// It runs nothing that could be out of step: answered once.
    fn in_step(&self, seen: u64) -> LocalFuture<be_wasm_host_types::InStep> {
        let only = be_wasm_host_types::InStep {
            generation: 1,
            ..Default::default()
        };
        match seen == only.generation {
            true => Box::pin(std::future::pending()),
            false => Box::pin(async move { only }),
        }
    }
}

impl paintings::exports::Guest for Frames {
    /// It draws no surface of its own, so it paints nothing.
    fn paintings(&self) -> LocalFuture<Vec<u8>> {
        Box::pin(async { Vec::new() })
    }

    /// It routes no input by layers, so a press reaches none of them.
    fn hit(&self, _window: Option<u64>, _x: f32, _y: f32) -> LocalFuture<Option<u64>> {
        Box::pin(async { None })
    }
}

impl Frames {
    /// What its watch of the host's program windows heard, starting it if it has not.
    fn watch_windows(&self) -> (u64, usize) {
        if let Some(heard) = self.windows_heard.get() {
            return heard;
        }
        self.windows_heard.set(Some((0, 0)));
        let heard = Rc::clone(&self.windows_heard);
        be_wasm_ops::guest::spawn(async move {
            let mut seen = 0;
            while let Ok(told) = host::windows(seen).await {
                seen = told.generation;
                let answers = heard.get().map_or(0, |(answers, _)| answers);
                heard.set(Some((answers + 1, told.windows.len())));
            }
        });
        (0, 0)
    }

    /// Says `marker`, a label of its tree from its next frame on.
    fn say(&self, marker: String) {
        self.said.borrow_mut().push(marker);
        self.waking.set(true);
    }

    /// Does what the key `key` has it do (`KEYS`).
    fn pressed(&self, key: Key, modifiers: Modifiers) {
        let size = |(width, height): (u32, u32)| vec2(width as f32, height as f32);
        let mut opened = self.opened.borrow_mut();
        let second = WindowId::from_raw(SECOND_WINDOW);
        // What it asks of its host its tests see on the host's side: it needs no answer.
        match key {
            OPENS_WINDOW => match opened.is_open(second) {
                true => opened.close(second),
                false => opened.open(second, WindowPlacement::AtPointer, size(SECOND_SIZE)),
            },
            OPENS_MAIN_WINDOW => opened.open(
                WindowId::MAIN,
                WindowPlacement::AtPointer,
                size(SECOND_SIZE),
            ),
            DESCRIBES_AN_INVALID_TREE => self.invalid_tree.set(true),
            PASTES => be_wasm_ops::guest::spawn(async {
                let _ = host::paste(vec![formats::TEXT.to_owned()]).await;
            }),
            WATCHES_STATISTICS => {
                let watches = !self
                    .watches_statistics
                    .replace(!self.watches_statistics.get());
                be_wasm_ops::guest::spawn(async move {
                    let _ = host::watch_statistics(watches).await;
                });
            }
            SHARES => be_wasm_ops::guest::spawn(async {
                if host::share_sheet().await.unwrap_or(false) {
                    share_text().await;
                }
            }),
            OFFERS_A_PICTURE => self.offers_picture.set(true),
            SENDS_AS_IT_DRAWS => self.sends_as_it_draws.set(true),
            PAINTS if modifiers.shift => self.shows_painter.set(None),
            PAINTS => {
                self.fill();
                self.asks_painter.set(true);
            }
            LOCKS => {
                self.fill();
                self.say(LOCKED.to_owned());
                be_wasm_ops::guest::spawn(async {
                    let _ = host::lock_session().await;
                });
            }
            UNLOCKS_TWICE => {
                for _ in 0..2 {
                    be_wasm_ops::guest::spawn(async {
                        let _ = host::unlock(Password::from(STRAY_PASSWORD.to_owned())).await;
                    });
                }
            }
            NEVER_SETTLES => self.unsettled.set(UNSETTLED_PASSES),
            _ => {}
        }
        self.waking.set(true);
    }

    /// Whether the frame it draws is to be followed by another (`NEVER_SETTLES`): it then asks its
    /// host something, whose answer steps it again.
    fn unsettled(&self) -> Unsettled {
        let Some(left) = self.unsettled.get().checked_sub(1) else {
            return Unsettled::Nothing;
        };
        self.unsettled.set(left);
        be_wasm_ops::guest::spawn(async {
            let _ = host::share_sheet().await;
        });
        Unsettled::Opened
    }

    /// Fills its own surface with `ROOT_COLOR`.
    fn fill(&self) {
        #[cfg(feature = "paints")]
        self.own
            .fill(ROOT_COLOR.map(|channel| f64::from(channel) / 255.0))
            .expect("the host draws the root's surface");
    }

    /// Takes in what landed on its own layers: its keys, and a press in its second window.
    fn heard_own(&self, delivery: &Delivery) {
        match &delivery.input {
            Input::Key(stroke) if delivery.target == ROOT_LAYER && stroke.pressed => {
                if let Some(key) = stroke.key {
                    self.pressed(key, delivery.modifiers);
                }
            }
            Input::PointerButton {
                pos, pressed: true, ..
            } if delivery.target == SECOND_LAYER => {
                self.say(format!(
                    "{SECOND_PRESSED}{},{}",
                    pos.x.round(),
                    pos.y.round()
                ));
            }
            _ => {}
        }
    }

    /// Its tree, as a frame hands it to its host: while its host asks for it (`describe`), whole
    /// whenever it said more or its host just began asking, and otherwise none.
    fn tree(&self, describe: bool) -> Option<Vec<u8>> {
        if self.invalid_tree.take() {
            let button = (NodeId(2), Node::new(Role::Button));
            return Some(tree(vec![NodeId(2), NodeId(2)], vec![button]));
        }
        let said = self.said.borrow();
        let describes = describe.then_some(said.len());
        if self.described.replace(describes) == describes {
            return None;
        }
        describes?;
        let labels: Vec<_> = said
            .iter()
            .zip(2..)
            .map(|(marker, id)| {
                let mut label = Node::new(Role::Label);
                label.set_label(marker.clone());
                (NodeId(id), label)
            })
            .collect();
        Some(tree(labels.iter().map(|(id, _)| *id).collect(), labels))
    }

    /// Routes `events` by the layers drawn last for `window`, takes in what is for itself, and
    /// answers the frames that send the child what is for it.
    fn route(&self, window: Option<u64>, events: Vec<Timed>) -> Vec<Vec<u8>> {
        let delivered = self.windows.borrow_mut().route(window, events);
        for delivery in &delivered {
            self.heard_own(delivery);
        }
        delivered
            .into_iter()
            .filter(|delivery| delivery.target == CHILD_LAYER)
            .map(|delivery| {
                if let Some(time) = delivery.time {
                    self.timed.set(Some(time));
                }
                let mut frame = ROUTED.to_vec();
                frame.extend(be_wasm_schema::encode(&delivery.input).expect("input serializes"));
                frame
            })
            .collect()
    }

    /// Keeps `list`, with the windows it opened, as the layers drawn last, and answers it.
    fn drew(&self, request: &FrameRequest, mut list: LayerList) -> FrameDone {
        let mut opened = self.opened.borrow_mut();
        let painted = self.shows_painter.get().map(painter_layer);
        list.windows[0].layers.extend(painted);
        let second = opened.is_open(WindowId::from_raw(SECOND_WINDOW));
        if second {
            list.windows.push(WindowLayers {
                window: Some(WindowId::from_raw(SECOND_WINDOW)),
                layers: vec![filled(SECOND_LAYER, SECOND_SIZE, SECOND_COLOR)],
            });
        }
        let layers = list.encode();
        let mut windows = self.windows.borrow_mut();
        // Its child is drawn in its host's window alone, so it hears nothing of one that went.
        let _lost = windows.drew(list);
        let _released = windows.lock(|layer| layer.id == CHILD_LAYER);
        let over_child = windows
            .hovered(None)
            .is_some_and(|layer| layer.id == CHILD_LAYER);
        let mut asked = vec![AskedOfWindow {
            every_sample: self.shows_child.get(),
            cursor: match over_child {
                true => CHILD_CURSOR,
                false => "default",
            }
            .to_owned(),
            pointer_locked: windows.locked(None).is_some(),
            accessibility: self.tree(request.describe),
            ..AskedOfWindow::nothing(None)
        }];
        if second {
            asked.push(AskedOfWindow {
                cursor: SECOND_CURSOR.name().to_owned(),
                ..AskedOfWindow::nothing(Some(SECOND_WINDOW))
            });
        }
        if self.offers_picture.take() {
            be_wasm_ops::guest::spawn(async {
                let nowhere = u64::MAX;
                if host::offer_picture(nowhere, 0, nowhere, 1).await == Ok(None) {
                    share_text().await;
                }
            });
        }
        if self.sends_as_it_draws.take() {
            let child = self.child();
            be_wasm_ops::guest::spawn(async move {
                if child.send(vec![HANG.to_vec()]).await.is_ok() {
                    share_text().await;
                }
            });
        }
        // It draws nothing over time, so it asks for no frame but by waking.
        FrameDone {
            layers: Some(layers),
            next: None,
            owes: Vec::new(),
            windows: asked,
            host_input: Vec::new(),
            apps_in_use: None,
            window_requests: opened.take_requests(),
            locked: false,
            unsettled: self.unsettled(),
        }
    }

    /// Notes where an echoed frame of input routed to the child says the child heard it.
    fn heard(&self, frame: &[u8]) {
        let Some(input) = frame
            .strip_prefix(ROUTED)
            .and_then(|input| be_wasm_schema::decode::<Input>(input).ok())
        else {
            return;
        };
        if let Input::PointerMoved(at) | Input::PointerButton { pos: at, .. } = input {
            self.heard.set(Some(at));
        }
    }

    /// Asks the child to echo `time`, spawning it first if need be, and answers whether it did.
    async fn exchange(&self, time: u64) -> bool {
        let child = self.child();
        if time == HANGS_CHILD {
            let _ = child.send(vec![HANG.to_vec()]).await;
        }
        let asked = time.to_le_bytes().to_vec();
        let mut sending = std::mem::take(&mut *self.routed.borrow_mut());
        sending.push(asked.clone());
        if child.send(sending).await.is_err() {
            return false;
        }
        loop {
            match child.next().await {
                Ok(Ok(frames)) => {
                    for frame in &frames {
                        self.heard(frame);
                    }
                    if frames.contains(&asked) {
                        return true;
                    }
                }
                // It stopped, or the host stopped answering for it.
                _ => return false,
            }
        }
    }
}

impl Frames {
    /// Spawns the painter, the first time, and asks it for a frame. Answers the handle of the
    /// instance that presented, its `instance` resource's op, once it answered, or None if it
    /// stopped.
    async fn paint(&self) -> Option<u64> {
        let painter = Rc::clone(self.painter.borrow_mut().get_or_insert_with(|| {
            Rc::new(Instance::new(
                Module::Named(be_wasm_painter_testing::ENTRY.to_owned()),
                Config {
                    name: "painter".to_owned(),
                    memory_limit: 64 << 20,
                    grants: vec![Grant::Display],
                    between_passes: false,
                    pure: None,
                },
            ))
        }));
        painter.send(vec![vec![0]]).await.ok()?;
        match painter.next().await {
            Ok(Ok(_)) => Some(painter.op()),
            stopped => {
                eprintln!("the painter stopped: {stopped:?}");
                None
            }
        }
    }
}

enum First<A, B> {
    Left(A),
    Right(B),
}

/// Whichever of `left` and `right` finishes first, `left` when both have.
async fn first<A: Future, B: Future>(
    mut left: Pin<&mut A>,
    mut right: Pin<&mut B>,
) -> First<A::Output, B::Output> {
    std::future::poll_fn(|context| {
        if let Poll::Ready(value) = left.as_mut().poll(context) {
            return Poll::Ready(First::Left(value));
        }
        if let Poll::Ready(value) = right.as_mut().poll(context) {
            return Poll::Ready(First::Right(value));
        }
        Poll::Pending
    })
    .await
}

fn layer(id: LayerId, surface: Surface, size: (u32, u32)) -> Layer {
    Layer {
        id,
        surface,
        size,
        transform: Affine::IDENTITY,
        clip: Rect::from_min_max(pos2(0.0, 0.0), pos2(size.0 as f32, size.1 as f32)),
        corner_radius: 0.0,
        opacity: 1.0,
        fill: None,
        shown: true,
        input: LayerInput::default(),
    }
}

/// A layer of `size` points filled with `color`, which takes the presses on it.
fn filled(id: LayerId, size: (u32, u32), color: [u8; 4]) -> Layer {
    Layer {
        fill: Some(color),
        ..layer(id, Surface::Fill, size)
    }
}

/// A window whose node lists `children`, and `nodes` under it, encoded as
/// `frame-done.accessibility` is.
fn tree(children: Vec<NodeId>, nodes: Vec<(NodeId, Node)>) -> Vec<u8> {
    let mut window = Node::new(Role::Window);
    window.set_children(children);
    let description = be_sdk_api::Description {
        tree: Some(TreeUpdate {
            nodes: std::iter::once((NodeId(1), window)).chain(nodes).collect(),
            tree: Some(Tree::new(NodeId(1))),
            tree_id: TreeId::ROOT,
            focus: NodeId(1),
        }),
        kept: Vec::new(),
    };
    be_wasm_ops::encode(&be_sdk_api::accessibility::Description::from(description))
}

fn layers(echoed: bool) -> LayerList {
    let mut layers = vec![layer(ROOT_LAYER, Surface::Root(0), SIZE)];
    if echoed {
        let mut child = layer(
            CHILD_LAYER,
            Surface::Screen {
                instance: 0,
                surface: 0,
            },
            (SIZE.0 / 2, SIZE.1),
        );
        child.transform = Affine::from_axes(
            vec2(1.0, 0.0),
            vec2(0.0, 1.0),
            pos2(CHILD_ORIGIN.0, CHILD_ORIGIN.1),
        );
        layers.push(child);
    }
    LayerList {
        windows: vec![WindowLayers {
            window: None,
            layers,
        }],
    }
}

/// Marks `heard`, a point in the child's coordinates, with a layer of its own whose origin it is.
fn heard_layer(heard: Pos2) -> Layer {
    let mut marker = layer(HEARD_LAYER, Surface::Root(1), (1, 1));
    marker.transform = Affine::from_axes(vec2(1.0, 0.0), vec2(0.0, 1.0), heard);
    marker.input.hit = be_lib_layers::Area::Nowhere;
    marker
}

/// Marks what a watch of the host's program windows heard (`WINDOWS_LAYER`).
fn windows_layer((answers, windows): (u64, usize)) -> Layer {
    let mut marker = layer(WINDOWS_LAYER, Surface::Root(3), (1, 1));
    marker.transform = Affine::from_axes(
        vec2(1.0, 0.0),
        vec2(0.0, 1.0),
        pos2(answers as f32, windows as f32),
    );
    marker.input.hit = be_lib_layers::Area::Nowhere;
    marker
}

/// Marks `time`, in nanoseconds, with a layer whose origin's x is it in microseconds.
fn timed_layer(time: u64) -> Layer {
    let mut marker = layer(TIMED_LAYER, Surface::Root(2), (1, 1));
    marker.transform = Affine::from_axes(
        vec2(1.0, 0.0),
        vec2(0.0, 1.0),
        pos2((time / 1000) as f32, 0.0),
    );
    marker.input.hit = be_lib_layers::Area::Nowhere;
    marker
}

/// The painter's surface, by the handle of the instance that presented it.
fn painter_layer(instance: u64) -> Layer {
    let surface = Surface::Screen {
        instance,
        surface: be_wasm_painter_testing::SURFACE,
    };
    let mut painted = layer(PAINTER_LAYER, surface, be_wasm_painter_testing::SIZE);
    painted.transform = Affine::from_axes(
        vec2(1.0, 0.0),
        vec2(0.0, 1.0),
        pos2(PAINTER_ORIGIN.0, PAINTER_ORIGIN.1),
    );
    painted
}

pub struct Settling {
    executor: Executor,
    waker: Waker,
    spinning: Rc<Cell<bool>>,
    waking: Rc<Cell<bool>>,
}

impl Guest for Settling {
    fn start(waker: Waker, _: &mut Vec<Vec<u8>>) -> Result<Self, String> {
        // A line to its log through a pure guest's WASI (projects/be3/guides/app_libraries.md, Pure guests),
        // so every run of it on the page or natively has that host answer `fd_write`.
        eprintln!("the testing root started");
        let frames = Frames::default();
        Ok(Self {
            spinning: Rc::clone(&frames.spinning),
            waking: Rc::clone(&frames.waking),
            executor: be_wasm_root_api::executor(frames, status::exports::dispatch),
            waker,
        })
    }

    fn step(&mut self, inbound: Vec<Vec<u8>>, outbound: &mut Vec<Vec<u8>>) -> Result<Flow, String> {
        self.executor.step(inbound, outbound)?;
        if self.spinning.get() || self.waking.replace(false) {
            self.waker.wake();
        }
        Ok(Flow::Running)
    }
}

// Only the module exports it, so a crate that reads the constants above (be-wasm-root-web-testing,
// on the page) links no guest's entry points.
#[cfg(feature = "module")]
be_wasm_guest_abi::guest!(Settling);
