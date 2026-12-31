//! What a root guest links to embed apps (projects/be3/plans/host_as_platform_adapter.md, The root guest):
//! the host's half of the app protocol (be-sdk-app-host) run inside the root, over the channel
//! of each app it spawns with the sandbox (`be3:sandbox`), with no GUI framework.
//!
//! - `Embedded` is one app the root spawned: a `Wire` over the instance's channel and a `Run`
//!   with its session, pacing and holds. It opens the editor and its screens once the app says
//!   hello, asks it for a frame when its pacing says one is due and waits for the present, and
//!   names each screen it painted by handle as a layer (`Embedded::layer`), whose pixels stay on
//!   the host's device.
//! - `Windows` routes each window's raw input with be-lib-input-router's `Router` over the
//!   layers the root drew last.
//! - `OwnSurface` is a surface of the root's own, which it draws on the host's device as an app
//!   draws its screens and names in its layer list as `Surface::Root`, below, between or above
//!   the screens it embeds.
//! - `Embedded::spawn_block` embeds a block's editor the stack's instance opens and serves
//!   (projects/be3/decisions/a_roots_embedded_editors_are_served_by_the_stacks_instance.md): `be3:stack`'s
//!   `editor-of` names the app, `stack.open-editor` opens the editor, and the app reads and
//!   writes it over a grant of the stack's (`Grant::Sibling`), whose frames never reach the root.
//! - `Children` shows the block children the editors of an embedded app place: each is its
//!   block's editor, opened by the stack's instance in the one app running its staged app
//!   (`Embedded::open_editor`) and composited where it was placed, with its own children
//!   likewise; the stack's instance tells each placer how they are (`stack.show-children`).
//! - `Embedding` holds the `Embedded`s and `Windows`: what is routed to an app's screen reaches
//!   the app as `AppCall::Input`, in the screen's points; what lands on the root's own surfaces
//!   the root gets back. What its apps ask of their windows (a cursor shape, the pointer lock,
//!   every sample) it answers as the window's (`Embedding::requests`). What an editor drags
//!   out of itself (`shell-message.drag`) the router of its window carries over the views under
//!   the pointer (`Windows::start_drag`), and each hears it from the root (`tell_editor`,
//!   `surface-event.drag`); the root draws it (`Embedding::carried`, `take_landed`).
//! - The views an app's editors anchor outside their groups (menus, popovers, sheets), in the
//!   anchor space each screen is asked for with, are `Surface::Anchored` layers
//!   (`Embedded::anchored`) the root draws over what it places (`Children::anchored_layers`).
//!   One asking for the keyboard hands it to the child placed in it, else leaves it with the
//!   screen of the view it hangs from, which takes it back once it closes; a press closes what
//!   be-sdk-app-host's `anchored::dismissed_by_press` says (`input-batch.dismissed`), as be-host
//!   does. While one that blocks its owner shows (`anchored-placement.blocks-owner`, a menu or a
//!   modal dialog), every layer placed within the view it hangs from takes no pointer and no
//!   keyboard from a press, the view's own document shutting presses out itself
//!   (`Root::blocked`).
//! - `stack::Stack` is the block stack's instance, spawned with its grants, which the root asks
//!   `be3:stack`'s calls of.
//!
//! `settings` is the settings for the device itself, as the stack resolves them: what the root
//! has its host set up, and what it does itself.
//!
//! An app it embeds copies through the stack's instance (`shell-message.copy`, which the root
//! relays as its shell would) and has pastes read for it by the root: the paste shortcut routed to one of its
//! screens, or a paste one of its editors asks for (`shell-message.paste`) while a screen of it
//! has the keyboard, reads the clipboard through the root's own `host.paste` in the formats
//! that screen's window takes (`Embedded::paste_shortcut`). What it brings reaches that screen
//! only if it still has the keyboard once the read lands, so no paste reaches a view that did
//! not ask for it. A host that delivers the paste shortcut itself (`host.paste-shortcut`, a
//! page's browser) hands it over as input, which the router routes to the focus; one for a
//! window that takes the clipboard's keys hears Ctrl+V alone (`page_paste_kept`).
//!
//! The root stays single-threaded and never blocks: each app's frames are heard by a task on
//! the root's executor (`be_wasm_ops::guest::spawn`), and a frame awaits the present as ordinary
//! async code, so the root races it against its deadline (`be3:root`'s `host.deadline`).
//!
//! A root links it as any guest links a be-sdk crate: be-wasm crates may depend only on be-wasm
//! ones (projects/monorepo/buck/rust/layers.bzl), but a root is not one. A root that links this is an app's
//! module, as be-root is, or for tests a guest of its own (be-wasm-root-testing). A root draws its own surfaces with
//! beui through be-sdk-beui-root, beside this.

mod camera;
mod changes;
pub use changes::{Kept, changed};
mod children;
mod desktop;
pub use desktop::{DisplayWindow, Piece};
mod embedded;
mod floating;
pub use floating::{DisplayRoom, WindowRoom};
mod handoff;
pub mod headless;
mod held;
mod intercept;
mod opened;
pub use opened::OpenedWindows;
mod own;
pub mod settings;
pub mod stack;
pub mod staged;
mod unheard;
#[cfg(test)]
mod visits;
mod windows;

pub use children::{
    ALREADY_OPEN_ABOVE, Answers, Around, Children, DockAsk, Escaping, FRAME_ROUNDS, KeyboardMove,
    NOT_SHOWN_YET, OUTERMOST, PanelPlace, PanelReport, RootBody, Spawning, WindowAsk, apps_in_use,
    child_screen, closes_answered, closing_app, display_screen, embed_pooled, frame_rounds,
    framing_screen, gives_up_next, input_taken, let_go_of_apps, main_screen, preview_screen,
    preview_screen_of, release_pooled, set_host_popups, set_memory_pressure, set_window,
    settle_pictures, stop_idle_apps, stops::take_unsaid, waits_for_apps, warm_app,
};
pub use embedded::{
    AnchoredView, BlockSpawn, Embedded, Hosted, Kind, ScreenShown, SpawnFailure, Wants,
    frame_after, next_document, next_frame, now, phone, set_clock, set_drive, set_preferences,
    staged_apps, take_in_deferred, tell_editor, when_apps_change,
};
pub use intercept::Interceptor;
pub use own::OwnSurface;
use unheard::Unheard;
pub use windows::{Delivery, Windows};

use be_lib_geometry::{Pos2, Rect, Vec2, pos2};
use be_lib_input_router::{Drag, Pointer};
use be_lib_layers::{Layer, LayerId, LayerList, PressAreas, Surface, WindowLayers};
use be_lib_stable_hash::{HashMap, HashSet};
use be_lib_ui_types::input::BackGesture;
use be_lib_ui_types::{CursorIcon, ImeArea, KeyChord, Masked, WindowRequests, input};
use be_sdk_api::{
    ClipItem, DropAction, EditorInstanceId, Pos2 as ViewPos2,
    clipboard::{ClipFormat, StoredFile, StoredFiles},
    shell_types::{DragEnd, DragOver, DragPointer, DragStart, EditorNotice, SurfaceEvent},
};
use be_sdk_app_host::anchored::{Hung, dismissed_by_press};
use be_sdk_app_host::pacing::just_after;

/// One of the root's own surfaces, as the root shows it (`Embedding::own_surfaces`).
pub struct OwnShown {
    /// Its id, which its layers name as `Surface::Root`.
    pub surface: u32,
    /// Which surface this is: one made in place of another under its id is another serial.
    pub serial: u64,
    /// Whether what it shows goes back on the system's back.
    pub handles_back: bool,
    pub presses: PressAreas,
}

/// One of the root's own surfaces as `Embedding::describe` hears it: its id, which its layers
/// name (`Surface::Root`), its serial, which a surface made in place of another under the same
/// id changes (`OwnShown::serial`), and what each frame since last heard changed of its tree.
pub struct OwnTree {
    pub surface: u32,
    pub serial: u64,
    pub updates: Vec<be_sdk_api::accesskit::TreeUpdate>,
}

/// The apps a root embeds and the routing of its windows' input to them.
pub struct Embedding {
    apps: Vec<Embedded>,
    /// The names of the apps that did not finish closing an editor, for the root to say so once
    /// (`take_given_up`).
    given_up: Vec<String>,
    /// The cameras of the pan-and-zoom editors shown with a frame of their own (`camera`).
    cameras: camera::Cameras,
    /// The press that promotes a child, replayed in it (`handoff`).
    handoff: handoff::Handoff,
    windows: Windows,
    /// The root's own surfaces as it last said (`own_surfaces`).
    own_surfaces: Vec<OwnShown>,
    /// The windows showing parts of the one space the root lays out as its host's own window's
    /// (`show_in`).
    desktop: desktop::Desktop,
    /// What an app's editor drags out of itself, or files dragged over a window from outside it,
    /// carried over the screens under the pointer until it is dropped and answered
    /// (`Embedding::carry`).
    carried: Option<Carried>,
    opens: Option<std::rc::Rc<dyn Opens>>,
    /// Where the last one carried went, until the root shows it (`take_landed`).
    landed: Option<Landed>,
    /// Files dropped on an editor's view, until its root stored them (`take_dropped`).
    dropped: Vec<Dropped>,
    /// The anchored views that ask for the keyboard (`anchored-placement.keyboard`), while
    /// their apps keep them open.
    keyed: Vec<Keyed>,
    /// The windows apps opened that ask for the keyboard and were given it, each in its window
    /// with the layer that had it before, which takes it back once the window no longer asks
    /// (`key_windows`).
    wanting: Vec<(Option<u64>, LayerId, Option<LayerId>)>,
    /// The trees of the root's own surfaces, by surface, with the serial of the surface each
    /// is of, as `describe` last grafted them.
    own_trees: be_lib_stable_hash::HashMap<u32, (u64, be_sdk_app_host::accessibility::Graft)>,
    /// What each window's tree holds, as `describe` last made it.
    trees: be_lib_stable_hash::HashMap<Option<u64>, WindowTree>,
    /// The layers last drawn (`drew`), and the list its host was handed of them.
    drawn: changes::Standing<LayerList>,
    sent: Vec<u8>,
    /// How often that list changed.
    listed: u64,
    /// What was routed to surfaces the host owns (`Surface::Host`: program windows) since it
    /// was last taken (`take_host_input`), in order.
    host_input: Vec<ToHost>,
    /// Where the pointer or a finger last was on the desktop.
    pointer: Option<Pos2>,
    /// Where the back gesture under way in each window goes, from its start to its end.
    going_back: Vec<(Option<u64>, LayerId, Surface)>,
    /// The chords taken ahead of the focus: the root's own, and the session's editor's
    /// (`Embedding::intercept_for`).
    intercepting: intercept::Intercepting,
    /// Whether the root's host delivers the paste shortcut as a paste itself
    /// (`host.paste-shortcut`), so the root asks for none for an app's screen
    /// (`set_paste_shortcut`).
    paste_shortcut: bool,
    /// The app surface the paste shortcut last reached while its window takes the clipboard's
    /// keys itself, whose paste from a host that delivers the shortcut is not for it
    /// (`page_paste_kept`).
    owned_paste: Option<(u64, u32)>,
}

/// An anchored view that asks for the keyboard, as be-host gives it: to the child placed in it,
/// once that shows, else to the screen of the view it hangs from, which hands its keys on to
/// the views it anchored; the layer that had it before, or that screen once that is gone, takes it
/// back once the view closes.
struct Keyed {
    instance: u64,
    screen: be_sdk_api::ScreenId,
    window: Option<u64>,
    /// The layer showing the view it hangs from.
    owner: Option<LayerId>,
    /// The layer that had the keyboard as it was given this one, which a chord may have opened it
    /// from: until then the keyboard may still be on its way to what asked for it.
    before: Option<LayerId>,
    /// Whether it was given yet: only once, so one drawn again after a frame without it does
    /// not take it again.
    given: bool,
}

/// What is dragged over the screens: the router of the window the pointer is in carries it
/// (`Windows::start_drag`, `Windows::carry_in`), and the views under the pointer that take a drag
/// hear it.
struct Carried {
    from: Origin,
    /// Where the pointer that carries it is, in its window's points.
    at: Pos2,
    /// The editor's view it is over and where in it, and the layer showing it, which hears it
    /// (`surface-event.drag`).
    over: Option<(Over, ViewPos2)>,
    /// Whether it is where `Opens` takes it, over no view then.
    opens: bool,
    /// What `Opens` made of it, dropped there and taken.
    opened: Option<DragEnd>,
    /// Whether it was dropped on what it is over.
    dropped: bool,
}

/// The root's own surface that shows what the session opens (its dock), which takes what an editor
/// drags out of itself as the tab the session says it is (`drag-start.opens`).
pub trait Opens {
    /// What is numbered `lifted` is carried over it at `at`, in the main window's points: whether it
    /// takes it there.
    fn over(&self, lifted: u64, at: Pos2, modifiers: input::Modifiers) -> bool;

    /// It is carried over it no more: what became of it, if it was `dropped`.
    fn end(&self, dropped: bool) -> DragEnd;
}

/// The accessibility tree of a window as its host was last told it (`Embedding::describe`).
#[derive(Default)]
struct WindowTree {
    /// What it stands for: how often the layers changed until then (`Embedding::listed`), and the
    /// surface with the keyboard.
    standing: changes::Standing<(u64, Option<Surface>)>,
    shown: Vec<Pane>,
}

/// A layer a window's tree shows.
struct Pane {
    /// The surface it is of, and the layer showing it in the window, in its points.
    own: Surface,
    layer: Layer,
    /// Its node in the tree, once what it shows is described, and the node in it with the focus.
    root: Option<be_sdk_api::accesskit::NodeId>,
    focus: Option<be_sdk_api::accesskit::NodeId>,
}

/// What a program window the host owns is handed (`Embedding::take_host_input`).
enum ToHost {
    Input(Delivery),
    /// What files dragged from outside do over the window.
    Files(u64, be_wasm_root_api::input::FileDrag),
}

/// Where what is carried came from.
enum Origin {
    /// An app's editor dragged it out of itself: the root draws it (`Embedding::carried`), and
    /// the editor it is dropped on says where it put it (`answer`).
    Editor {
        source: Embedded,
        editor: EditorInstanceId,
        start: DragStart,
        /// Where the item was as it was lifted, in its window's points.
        home: Rect,
        answer: Option<Option<Rect>>,
    },
    /// Files dragged over `window` from outside it (`input.drag-files`), which the view they are
    /// over hears with none named until its root stored them (`Embedding::take_dropped`).
    Outside {
        window: Option<u64>,
        files: Vec<be_wasm_root_api::input::DroppedFile>,
        /// The program window they are over, which hears of them what the root did, and takes
        /// those dropped on it itself.
        program: Option<u64>,
    },
}

impl Carried {
    /// Whether `over` is a view of the editor it was dragged out of.
    fn is_from(&self, over: &Over) -> bool {
        match &self.from {
            Origin::Editor { source, editor, .. } => {
                (over.app.instance(), over.editor) == (source.instance(), *editor)
            }
            Origin::Outside { .. } => false,
        }
    }

    /// What the view it comes over hears of it.
    fn items(&self) -> Vec<ClipItem> {
        match &self.from {
            Origin::Editor { start, .. } => start.items.clone(),
            Origin::Outside { .. } => {
                vec![ClipFormat::to_item(&StoredFiles { files: Vec::new() })]
            }
        }
    }

    /// Takes `put` as the answer of the editor it was dropped on, unless it answered.
    fn answered(&mut self, put: Option<Rect>) {
        if let Origin::Editor { answer, .. } = &mut self.from {
            answer.get_or_insert(put);
        }
    }

    /// Tells the view it is over that it left it without being dropped.
    fn leave(&mut self) {
        if let Some((over, _)) = self.over.take() {
            over.leave();
        }
    }
}

/// Where something an editor dragged out of itself goes once it is carried no more: from the
/// pointer to where the editor it was dropped on put it, or back where it came from when none
/// took it (`Embedding::take_landed`).
pub struct Landed {
    pub from: Pos2,
    pub to: Rect,
}

/// The view of an editor something is dragged over.
struct Over {
    layer: LayerId,
    app: Embedded,
    editor: EditorInstanceId,
    view: be_sdk_api::ViewId,
    unheard: Unheard,
}

impl Over {
    fn same(&self, other: &Self) -> bool {
        (self.app.instance(), self.editor, self.view)
            == (other.app.instance(), other.editor, other.view)
    }

    /// Tells the editor `drag`, the first of what `source`'s editor `from` dragged over it, its
    /// items naming their blocks by the ids this editor knows them by, which differ within a
    /// checkout: the stack is asked for those, and the editor hears where it is by then.
    fn enter(&self, drag: DragOver, source: &Embedded, from: EditorInstanceId) {
        let blocks = self.unheard.enter(drag);
        let (instance, editor, unheard) = (self.app.instance(), self.editor, self.unheard.clone());
        let hear = move |known| {
            if let Some(drag) = unheard.named(known) {
                tell_editor(instance, editor, SurfaceEvent::Drag(Some(drag)));
            }
        };
        if blocks.is_empty() {
            hear(blocks);
            return;
        }
        let asked = stack::reached(|stack| {
            stack.known_as(blocks, (source.instance(), from.0), (instance, editor.0))
        });
        be_wasm_ops::guest::spawn(async move {
            // A host that stopped answering stops the root too.
            if let Ok(known) = asked.await {
                hear(known);
            }
        });
    }

    /// Tells the editor `drag`, after what it is yet to hear.
    fn tell(&self, drag: DragOver) {
        if let Some(drag) = self.unheard.moved(drag) {
            tell_editor(
                self.app.instance(),
                self.editor,
                SurfaceEvent::Drag(Some(drag)),
            );
        }
    }

    /// Tells the editor what is dragged over it left without being dropped, if it heard of it.
    fn leave(&self) {
        if self.unheard.left() {
            tell_editor(self.app.instance(), self.editor, SurfaceEvent::Drag(None));
        }
    }
}

/// Files dropped on the view of an app's editor (`Embedding::drag_files`), which its root
/// stores as parts of the block the editor edits (`Dropped::block`) before the editor hears
/// them (`Embedding::deliver_dropped`).
pub struct Dropped {
    /// The editor's view they were dropped on and where, or none where no editor takes them.
    over: Option<(Over, ViewPos2)>,
    pub files: Vec<be_wasm_root_api::input::DroppedFile>,
}

impl Dropped {
    /// The editor they were dropped on, with the handle of the app running it.
    pub fn editor(&self) -> Option<(u64, EditorInstanceId)> {
        let (over, _) = self.over.as_ref()?;
        Some((over.app.instance(), over.editor))
    }
}

/// Where an assistive technology's action went (`Embedding::act`).
#[derive(Debug)]
pub enum Acted {
    /// To a node of the root's own surface `surface`, in that surface's own ids, which the root
    /// does there: what the layers the keyboard left and went to hear if it moved.
    Own(u32, be_sdk_api::accesskit::ActionRequest, Vec<Delivery>),
    /// To an app's view, which the app heard: what the layers the keyboard left and went to hear
    /// if it moved.
    App(Vec<Delivery>),
    /// Nowhere: its node is not in the tree.
    Nothing,
}

/// What a window's input did (`Embedding::input`).
#[derive(Debug, Default)]
pub struct Routed {
    /// What the root's own surfaces hear of it.
    pub own: Vec<Delivery>,
    /// The presses and Escapes in it, in order, each with the layer it reached (an app's screen
    /// or the root's own): what takes back active children (`Children::revoke`).
    pub pressed: Vec<Pressed>,
}

/// A press, of a pointer, a finger or a pen, or Escape pressed, and the layer it reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pressed {
    pub layer: LayerId,
    /// Escape pressed, not a pointer's press.
    pub escape: bool,
}

impl Embedding {
    /// Routes the keys the root intercepts and the system's gestures to `compositor`, the
    /// root's own layer.
    pub fn new(compositor: LayerId) -> Self {
        Self {
            apps: Vec::new(),
            given_up: Vec::new(),
            cameras: camera::Cameras::default(),
            handoff: handoff::Handoff::default(),
            windows: Windows::new(compositor),
            desktop: desktop::Desktop::default(),
            carried: None,
            opens: None,
            landed: None,
            dropped: Vec::new(),
            keyed: Vec::new(),
            wanting: Vec::new(),
            own_trees: Default::default(),
            own_surfaces: Vec::new(),
            trees: Default::default(),
            drawn: Default::default(),
            sent: Vec::new(),
            listed: 0,
            host_input: Vec::new(),
            pointer: None,
            going_back: Vec::new(),
            intercepting: intercept::Intercepting::default(),
            paste_shortcut: false,
            owned_paste: None,
        }
    }

    /// Whether the root's host delivers the paste shortcut (Ctrl+V) as a paste itself, as its
    /// `host.paste-shortcut` answers: then the paste reaches the focused screen as input, and
    /// the root reads none for it. Otherwise the root reads one for the app's screen the key
    /// reaches (`Embedded::paste_shortcut`).
    pub fn set_paste_shortcut(&mut self, delivers: bool) {
        self.paste_shortcut = delivers;
    }

    /// Has `windows` each show the part of one space, the desktop, its area covers, the host's
    /// own first: what the root draws, routes and focuses as its host's own window's (none) is
    /// then the desktop's, in its points, and shows in each window it is in the area of. Until
    /// this is called the host's own window is the only one, and its points the space's.
    pub fn show_in(&mut self, windows: Vec<DisplayWindow>) {
        self.desktop.show_in(windows);
    }

    /// The root's surface `whole` is drawn in `pieces` from now on, one for each window showing
    /// part of it: its layers go on naming it, and so input reaches it whole, but its host shows
    /// the pieces. Whole again with none.
    pub fn show_pieces(&mut self, whole: u32, pieces: Vec<Piece>) {
        self.desktop.show_pieces(whole, pieces);
    }

    /// Where the windows its apps open are kept from now on, which moves those it keeps out of
    /// where they were wanted, or lets them back.
    pub fn set_window_room(&mut self, room: WindowRoom) {
        if floating::set_window_room(room) {
            for app in &self.apps {
                app.keep_windows();
            }
        }
    }

    /// Embeds `app`: input routed to its screens reaches it.
    pub fn embed(&mut self, app: Embedded) {
        self.apps.push(app);
        embedded::apps_changed();
    }

    /// Keeps a camera for each editor `specs` names (`camera`), and moves each as its editor
    /// asked since the last settle.
    pub(crate) fn keep_cameras(&mut self, specs: Vec<camera::CameraSpec>) {
        let changes = self
            .apps
            .iter()
            .flat_map(|app| {
                let instance = app.instance();
                app.take_view_changes()
                    .into_iter()
                    .map(move |(editor, change)| (instance, editor, change))
            })
            .collect();
        let live: Vec<u64> = self.apps.iter().map(Embedded::instance).collect();
        let (apps, windows) = (&self.apps, &self.windows);
        let cancels = self.cameras.keep(
            specs,
            changes,
            &live,
            |layer| windows.layer(None, layer),
            |layer| laid_view(apps, windows, layer),
            |instance, editor| {
                apps.iter()
                    .find(|app| app.instance() == instance)?
                    .told_view(editor)
            },
        );
        self.tell_views();
        // The layer holding a press an editor handed its camera hears it cancelled.
        self.forward(cancels);
    }

    /// The frame at the frame clock's `now` starts: the cameras on their way (a zoom command's
    /// glide, a pinch catching up with the fingers) go on, and their editors hear it.
    pub fn step_cameras(&mut self, now: std::time::Duration) {
        self.handoff.follow(now);
        self.cameras.step(now);
        self.tell_views();
    }

    /// Tells each editor whose camera moved the part of its world it shows, at once
    /// (`Embedded::set_view`).
    fn tell_views(&mut self) {
        for (instance, editor, view) in self.cameras.take_placed() {
            if let Some(app) = self.apps.iter().find(|app| app.instance() == instance) {
                app.set_view(editor, view, true);
            }
        }
    }

    /// The window's points the layer `layer` showed in, as the main window was drawn last.
    pub(crate) fn layer_bounds(&self, layer: LayerId) -> Option<Rect> {
        self.windows.layer(None, layer).map(Layer::bounds)
    }

    /// A child shown on `layer`, which showed `within` in the window's points, was promoted, to
    /// be drawn `size` pixels: the press that went down there is replayed in it, and one still
    /// held goes on to it, its placer hearing it cancelled (`handoff`).
    /// A child handed a new view of its world as it is promoted (`new_view`: one taking its
    /// placer's frame that pans and zooms) hears it once it laid out with that view.
    pub(crate) fn hand_down(
        &mut self,
        within: Rect,
        layer: LayerId,
        size: (f32, f32),
        new_view: bool,
    ) {
        // One that never said what view it laid out with is not waited for.
        let laid = new_view
            .then(|| laid_view(&self.apps, &self.windows, layer))
            .filter(Option::is_some);
        let Some(held) = self.handoff.hand(within, layer, size, laid) else {
            return;
        };
        // It takes the keyboard as a press on it would.
        let mut told = self.windows.focus(None, Some(layer));
        if let Some(pointer) = held {
            told.extend(self.windows.hand_down(None, pointer, layer));
            self.cameras.forget_presses();
        }
        self.forward(told);
        let (apps, windows) = (&self.apps, &self.windows);
        let replay = self.handoff.replay(
            |layer| windows.layer(None, layer),
            |layer| laid_view(apps, windows, layer),
        );
        self.forward(replay);
    }

    /// The program window `layer` has `to`, which it is placed in, go on with the press it holds,
    /// if it holds one: `tell` tells that what for before the press reaches it. Answers what the
    /// root's own surfaces hear.
    pub fn hand_over(&mut self, layer: LayerId, to: LayerId, tell: impl FnOnce()) -> Vec<Delivery> {
        let told = self.windows.hand_over(layer, to);
        if told.is_empty() {
            return told;
        }
        tell();
        self.forward(told).own
    }

    /// Lets go of the app with the handle `instance`: once no other `Embedded` of it is left,
    /// its instance stops.
    pub fn remove(&mut self, instance: u64) {
        let before = self.apps.len();
        let given_up = &mut self.given_up;
        self.apps.retain(|app| {
            let kept = app.instance() != instance;
            if !kept {
                changes::forget_described(instance);
                app.let_go();
                if app.failure().is_some() && !app.ended() && app.closes_any() {
                    given_up.push(app.in_words());
                }
            }
            kept
        });
        if self.apps.len() != before {
            embedded::apps_changed();
        }
    }

    /// The root gave up on `app` finishing closing an editor (`Embedded::give_up_closes`).
    fn gave_up_on(&mut self, app: &Embedded) {
        self.given_up.push(app.in_words());
        embedded::apps_changed();
    }

    /// The names of the apps that did not finish closing an editor, in time or before they
    /// stopped, since this was last asked: their last changes may be lost.
    pub fn take_given_up(&mut self) -> Vec<String> {
        std::mem::take(&mut self.given_up)
    }

    /// The apps embedded, in the order they were.
    pub fn apps(&self) -> &[Embedded] {
        &self.apps
    }

    /// What the root's apps want of its frames (`Embedded::wants`): the earliest next frame
    /// any of them wants, the one a task waits for (`next_frame`, `frame_after`), the next
    /// one while a camera moves (`step_cameras`), and
    /// whether any owes the root something now, as `be3:root`'s `frame-done` carries them
    /// (`next`, `owed`).
    pub fn wants(&self) -> Wants {
        let moving = self.cameras.moving();
        let awaited = Wants {
            next: embedded::frame_awaited()
                .into_iter()
                // The next frame, as an app that animates wants it.
                .chain(moving.then(|| just_after(embedded::now())))
                .min(),
            owed: false,
        };
        self.apps
            .iter()
            .map(Embedded::wants)
            .fold(awaited, |all, app| Wants {
                next: match (all.next, app.next) {
                    (Some(left), Some(right)) => Some(left.min(right)),
                    (left, right) => left.or(right),
                },
                owed: all.owed || app.owed,
            })
    }

    /// What the root's apps owe it now (`Embedded::owes`), each in words naming its app, as
    /// `be3:root`'s `frame-done.owes` carries them: empty when `wants` owes nothing.
    pub fn owes(&self) -> Vec<String> {
        let mut owes: Vec<String> = self
            .apps
            .iter()
            .flat_map(|app| {
                let id = app.app();
                app.owes().into_iter().map(move |why| format!("{id} {why}"))
            })
            .collect();
        // What an app the root frames no more holds for the root's next frame
        // (`take_in_deferred`), which the next frame takes in all the same.
        for owed in embedded::deferred_owes() {
            if !owes.contains(&owed) {
                owes.push(owed);
            }
        }
        owes
    }

    /// Routes `window`'s input (`events`, be-lib-ui-types' `input::encode`, in the window's
    /// physical pixels at `scale` to a point, as `be3:root`'s `input.deliver` carries it), read in
    /// points, over the layers drawn last: what lands on an app's screen goes
    /// to the app, at the time it was sampled; what lands on the root's own surfaces is
    /// answered, for the root to take in. A window showing part of the desktop (`show_in`) is
    /// routed as the desktop.
    pub fn input(
        &mut self,
        window: Option<u64>,
        scale: f32,
        events: &[u8],
    ) -> Result<Routed, String> {
        let mut events = input::decode(events)?;
        if (events.iter()).any(|event| matches!(event.input, input::Input::Pen { .. })) {
            settings::saw_pen();
        }
        if scale != 1.0 {
            for event in &mut events {
                event.input = event.input.clone().scaled(1.0 / scale);
            }
        }
        if self.desktop.shows(window) {
            events.retain(|event| self.desktop.hears(window, &event.input));
            for event in &mut events {
                event.input = event.input.clone().translated(self.origin(window));
            }
        }
        Ok(self.route(self.space(window), events))
    }

    /// Where the pointer or a finger last was on the desktop.
    pub fn pointer(&self) -> Option<Pos2> {
        self.pointer
    }

    /// Routes `events`, in the points of `window`, whose layers are its own (`space`), as `input`
    /// says.
    fn route(&mut self, window: Option<u64>, mut events: Vec<input::Timed>) -> Routed {
        // Where the pointer is on the desktop, where a window an app opens at the pointer
        // opens and a move or resize of one follows it; the moves that move or resize one the
        // root takes itself (`Embedded::follow_held`).
        if window.is_none() {
            let holding: Vec<Embedded> = self
                .apps
                .iter()
                .filter(|app| app.holds())
                .cloned()
                .collect();
            events.retain(|event| {
                if let input::Input::PointerMoved(at)
                | input::Input::PointerButton { pos: at, .. }
                | input::Input::Touch { pos: at, .. }
                | input::Input::Pen { pos: at, .. } = &event.input
                {
                    self.pointer = Some(*at);
                    for app in &self.apps {
                        app.note_pointer(*at);
                    }
                }
                !holding.iter().any(|app| app.follow_held(&event.input))
            });
        }
        let blocked = self.blocked(window);
        self.dismiss_outside(window, &events);
        // A drop its app never answers holds nothing up: the next press lets go of it.
        if events.iter().any(|event| presses(&event.input).is_some())
            && let Some(carried) = &mut self.carried
            && carried.dropped
        {
            carried.answered(None);
            self.land();
        }
        let lifted = self.lift();
        // Each event is routed by itself, so what the root's layer hands on of it (the chords the
        // session's editor intercepts) keeps its place among the rest.
        let mut routed = Vec::new();
        for event in events {
            let mut delivered = self.keyboard_home(window, &event.input);
            delivered.extend(self.windows.route(window, vec![event.clone()]));
            delivered.retain(|delivery| {
                !(points(&delivery.input) && blocked.contains(&delivery.target))
            });
            if !blocked.is_empty() {
                self.windows.unheard(window, &blocked);
            }
            let delivered = self.hand_intercepted(window, &event, delivered);
            if delivered.is_empty() {
                self.hand_unfocused(window, &event.input);
            }
            let mut delivered = self.hand_back(window, delivered);
            // The gestures over a camera's content move it, and reach no app (`camera`).
            if window.is_none() {
                let windows = &self.windows;
                delivered = self
                    .cameras
                    .gestures(&event.input, delivered, |layer| windows.layer(None, layer));
                let modifiers = delivered
                    .first()
                    .map_or(input::Modifiers::NONE, |delivery| delivery.modifiers);
                self.handoff.heard(&event.input, modifiers);
                let windows = &self.windows;
                delivered = delivered
                    .into_iter()
                    .filter_map(|delivery| {
                        self.handoff
                            .hold(delivery, |layer| windows.layer(None, layer))
                    })
                    .collect();
            }
            routed.extend(delivered);
        }
        self.cameras.read_pinches();
        self.tell_views();
        routed.splice(0..0, lifted);
        self.carry();
        self.forward(routed)
    }

    /// Hands the system's back (`Input::Back`), which the router gives the root's own layer, to
    /// the topmost screen shown in `window` whose app takes it (`window-requests.handles-back`),
    /// as be-host gives it to the topmost view that handles it, or to the root's own surface that
    /// shows what the apps are in (`intercept_by`), which goes back once nothing in it does. A
    /// surface of the root's own that captures presses (a dialog, the lock screen) takes it from
    /// everything beneath, and while an editor presents, the root's layer answers for it. All of
    /// a gesture goes where its start went, though what goes back changes as it moves: a page
    /// sliding away shows the one beneath, which may go back itself. A surface that comes to
    /// capture presses meanwhile takes the rest, and what had the gesture hears it cancelled.
    fn hand_back(&mut self, window: Option<u64>, delivered: Vec<Delivery>) -> Vec<Delivery> {
        let compositor = self.windows.compositor();
        let mut handed = Vec::with_capacity(delivered.len());
        for delivery in delivered {
            let input::Input::Back(gesture) = delivery.input else {
                handed.push(delivery);
                continue;
            };
            let to = |(target, surface), input| Delivery {
                target,
                surface,
                input,
                ..delivery.clone()
            };
            let at = |layer: &Layer| (layer.id, layer.surface);
            let started = matches!(gesture, BackGesture::Started { .. });
            let under_way = self.going_back.iter().position(|going| going.0 == window);
            let going = under_way.map(|index| {
                let (_, target, surface) = self.going_back.remove(index);
                (target, surface)
            });
            let over = self.windows.own_capturing(window).map(at);
            let takes = match going {
                Some(going) if !started && over.is_none_or(|over| over == going) => Some(going),
                _ => self.takes_back(window).map(at),
            };
            if let Some(left) = going.filter(|going| started || Some(*going) != takes) {
                handed.push(to(left, input::Input::Back(BackGesture::Cancelled)));
            }
            let takes = takes.unwrap_or((compositor, delivery.surface));
            if !matches!(gesture, BackGesture::Cancelled | BackGesture::Invoked) {
                self.going_back.push((window, takes.0, takes.1));
            }
            handed.push(to(takes, input::Input::Back(gesture)));
        }
        handed
    }

    /// Whether something in `window` goes back on the system's back now: a layer
    /// (`takes_back`), or the presenting, which it ends. A surface of the root's own over
    /// everything answers for itself: the accounts someone signs in at have nowhere to go back to,
    /// so back leaves the program.
    pub fn handles_back(&self, window: Option<u64>) -> bool {
        if let Some(over) = self.windows.own_capturing(window) {
            let mut own = self.own_surfaces.iter();
            return own.any(|own| own.handles_back && over.surface == Surface::Root(own.surface));
        }
        self.takes_back(window).is_some() || self.apps.iter().any(Embedded::is_presenting)
    }

    /// The layer in `window` the system's back goes to, if one goes back: a surface of the root's
    /// own over everything, else, while no app presents, the root's dock while it carries something
    /// or a page of it is on its way back, or something open in it shuts out the apps, else the
    /// topmost app, or panel of the root's own in one, that goes back, else the dock. One only to be
    /// looked at takes none.
    fn takes_back(&self, window: Option<u64>) -> Option<&Layer> {
        if let Some(over) = self.windows.own_capturing(window) {
            return Some(over);
        }
        if self.apps.iter().any(Embedded::is_presenting) {
            return None;
        }
        let by_layer = |by: &Interceptor| {
            let mut shown = self.windows.layers(window).iter();
            shown.find(|layer| layer.shown && layer.id == by.layer)
        };
        let by = self.intercepting.by.as_ref();
        if let Some(layer) = by
            .filter(|by| by.carries || by.holds_back)
            .and_then(by_layer)
        {
            return Some(layer);
        }
        let goes_back = |layer: &Layer| match layer.surface {
            // A panel of the root's own that an app placed (the host's menu).
            Surface::Root(surface) => {
                let mut own = self.own_surfaces.iter();
                layer.input.placer.is_some()
                    && own.any(|own| own.handles_back && own.surface == surface)
            }
            surface => app_surface(surface).is_some_and(|(instance, surface)| {
                let mut apps = self.apps.iter();
                apps.find(|app| app.instance() == instance)
                    .and_then(|app| app.window(surface))
                    .is_some_and(|requests| requests.handles_back)
            }),
        };
        let mut shown = self.windows.layers(window).iter().rev();
        let taker = shown.find(|layer| layer.shown && !layer.input.inert && goes_back(layer));
        taker.or_else(|| by.filter(|by| by.handles_back).and_then(by_layer))
    }

    /// The surface of the root's own that captures presses over everything in `window` (a dialog,
    /// the lock screen), if one does.
    pub fn own_capturing(&self, window: Option<u64>) -> Option<&Layer> {
        self.windows.own_capturing(window)
    }

    /// The layers in `window` a view an app anchored that blocks its owner
    /// (`anchored-placement.blocks-owner`, a menu or a modal dialog) keeps the pointer from while
    /// it shows: every layer placed within the view its chain hangs from, any number of levels
    /// deep. The view itself still hears presses, which its document shuts out itself, a dimmed
    /// sheet's outside press closing it; the anchored views take them as ever. Taken before a press
    /// closes the view, so the press that closes it reaches nothing placed under it either; nor
    /// does a press there give those layers the keyboard (`Root::drew`).
    fn blocked(&self, window: Option<u64>) -> Vec<LayerId> {
        self.blocked_in(self.windows.layers(window))
    }

    /// `blocked` among the layers `drawn` of one window.
    fn blocked_in(&self, drawn: &[Layer]) -> Vec<LayerId> {
        let mut owners = Vec::new();
        for app in &self.apps {
            for chain in anchored_chains(app.anchored()) {
                let blocks = chain.views.iter().any(|view| {
                    view.placement.blocks_owner
                        && drawn.iter().any(|layer| layer.id == view.layer.id)
                });
                if blocks && let Some(screen) = app.screen_of(chain.editor, chain.parent) {
                    owners.push(app.layer_id(screen));
                }
            }
        }
        let mut blocked: Vec<LayerId> = Vec::new();
        // Each pass takes the layers the last placed: no deeper than there are layers.
        for _ in 0..drawn.len() {
            let placed: Vec<LayerId> = drawn
                .iter()
                .filter(|layer| {
                    !blocked.contains(&layer.id)
                        && !owners.contains(&layer.id)
                        && layer.input.placer.is_some_and(|placer| {
                            owners.contains(&placer) || blocked.contains(&placer)
                        })
                })
                .map(|layer| layer.id)
                .collect();
            if placed.is_empty() {
                break;
            }
            blocked.extend(placed);
        }
        blocked
    }

    /// Closes the anchored views a press in `window`'s `events` closes, as be-host does
    /// (be-sdk-app-host's `anchored::dismissed_by_press`, over each chain's views in the order
    /// they opened, where they take presses): the app hears which closed on the screen of the
    /// view the chain hangs from (`input-batch.dismissed`), before the press, which still
    /// reaches what it landed on. One beneath a layer that captures presses (the lock screen)
    /// stays open.
    fn dismiss_outside(&self, window: Option<u64>, events: &[input::Timed]) {
        let presses: Vec<Pos2> = events
            .iter()
            .filter_map(|event| match &event.input {
                input::Input::PointerButton {
                    pos, pressed: true, ..
                } => Some(*pos),
                input::Input::Touch {
                    pos,
                    phase: input::TouchPhase::Start,
                    ..
                } => Some(*pos),
                input::Input::Pen {
                    pos,
                    phase: input::PenPhase::Down(_),
                    ..
                } => Some(*pos),
                _ => None,
            })
            .collect();
        if presses.is_empty() {
            return;
        }
        for app in &self.apps {
            for chain in anchored_chains(app.anchored()) {
                let shown = |view: &AnchoredView| self.windows.keyable(window, view.layer.id);
                if !chain.views.iter().any(shown) {
                    continue;
                }
                let hung: Vec<Hung> = chain
                    .views
                    .iter()
                    .map(|view| Hung {
                        id: view.view,
                        parent: chain
                            .views
                            .iter()
                            .any(|held| held.view == view.placement.parent)
                            .then_some(view.placement.parent),
                        floating: match view.floating.is_empty() {
                            true => vec![view.layer.bounds()],
                            false => view.floating.clone(),
                        },
                        dismiss_on_outside_press: view.placement.dismiss_on_outside_press,
                        trigger: view.placement.trigger,
                        blocks_owner: view.placement.blocks_owner,
                    })
                    .collect();
                let mut dismissed = Vec::new();
                for at in &presses {
                    for view in dismissed_by_press(&hung, *at) {
                        if !dismissed.contains(&view) {
                            dismissed.push(view);
                        }
                    }
                }
                if !dismissed.is_empty()
                    && let Some(screen) = app.screen_of(chain.editor, chain.parent)
                {
                    app.dismiss(screen, dismissed);
                }
            }
        }
    }

    /// Gives the keyboard to each window an app opened that asks for it
    /// (`window-requests.wants-keyboard`, a settings window, a dialog) once it shows, the latest to
    /// ask taking it; once one no longer asks or goes, the layer that had the keyboard before takes
    /// it back, if nothing has it then. `asking` are the layers of those that ask. Answers what the
    /// root's own surfaces hear of it.
    fn key_windows(&mut self, asking: Vec<LayerId>) -> Vec<Delivery> {
        let mut told = Vec::new();
        for (window, layer, before) in std::mem::take(&mut self.wanting) {
            if asking.contains(&layer) && self.windows.layer(window, layer).is_some() {
                self.wanting.push((window, layer, before));
                continue;
            }
            let shown = before.filter(|before| self.windows.layer(window, *before).is_some());
            if let Some(before) = shown
                && let keyed = self.windows.keyed_with(window, before)
                && keyed.is_none_or(|keyed| keyed == layer)
            {
                told.extend(self.windows.give_back(window, before));
            }
        }
        for layer in asking {
            if self.wanting.iter().any(|(_, held, _)| *held == layer) {
                continue;
            }
            let Some(window) = self.windows.window_of(layer) else {
                continue;
            };
            let before = self.windows.keyed_with(window, layer);
            self.wanting.push((window, layer, before));
            told.extend(self.windows.hand(window, layer));
        }
        told
    }

    /// Gives the keyboard as the anchored views that ask for it open and close: to the child placed in one, once it shows, else to
    /// the screen of the view it hangs from, which keeps it; once one closes, the layer that had
    /// it before, or that screen once that is gone, takes it back if nothing has it. Answers what
    /// the root's own surfaces hear of it.
    fn key_anchored(&mut self) -> Vec<Delivery> {
        let mut told = Vec::new();
        for keyed in std::mem::take(&mut self.keyed) {
            let open = self
                .apps
                .iter()
                .find(|app| app.instance() == keyed.instance)
                .is_some_and(|app| app.hangs(keyed.screen));
            if open {
                self.keyed.push(keyed);
                continue;
            }
            // Had by none, as one opened by a chord of the window's, it goes back to none.
            let Some(before) = keyed.before else {
                continue;
            };
            let shown = self.windows.layer(keyed.window, before).is_some();
            if let Some(back) = Some(before).filter(|_| shown).or(keyed.owner)
                && self.windows.keyed_with(keyed.window, back).is_none()
            {
                told.extend(self.windows.give_back(keyed.window, back));
            }
        }
        let mut giving = Vec::new();
        for app in &self.apps {
            let views = app.anchored();
            for view in views.iter().filter(|view| view.placement.keyboard) {
                let Some(window) = self.windows.window_of(view.layer.id) else {
                    continue;
                };
                let at = match self.keyed.iter().position(|keyed| {
                    (keyed.instance, keyed.screen) == (app.instance(), view.screen)
                }) {
                    Some(at) => at,
                    None => {
                        let owner = app
                            .screen_of(view.editor, hung_from(&views, view))
                            .and_then(|screen| app.layer(screen, pos2(0.0, 0.0)))
                            .map(|layer| layer.id);
                        self.keyed.push(Keyed {
                            instance: app.instance(),
                            screen: view.screen,
                            window,
                            owner,
                            before: None,
                            given: false,
                        });
                        self.keyed.len() - 1
                    }
                };
                let keyed = &mut self.keyed[at];
                if keyed.given {
                    continue;
                }
                let target = match app.places_in(view.editor, view.view) {
                    // Its child, once it shows.
                    true => self
                        .windows
                        .layers(window)
                        .iter()
                        .find(|layer| layer.input.placer == Some(view.layer.id))
                        .map(|layer| layer.id),
                    false => keyed.owner,
                };
                if let Some(target) = target {
                    keyed.given = true;
                    keyed.before = self.windows.keyed_with(window, view.layer.id);
                    let focused = self.windows.focused(window).map(|layer| layer.id);
                    if focused != Some(target) {
                        giving.push((window, target));
                    }
                }
            }
        }
        for (window, target) in giving {
            told.extend(self.windows.hand(window, target));
        }
        told
    }

    /// Lifts what an app's editor began to drag out of itself: the window whose layer showing
    /// the view it was pressed in holds that pointer's press carries it from then on
    /// (`Windows::start_drag`), and that press ends cancelled there. One that arrives once the
    /// pointer lifted, or while another is carried, is told it ended. One taken back, or whose
    /// editor or app is gone, is put down. Answers what the layers hear of it.
    fn lift(&mut self) -> Vec<Delivery> {
        let said: Vec<(Embedded, EditorInstanceId, Option<DragStart>)> = self
            .apps
            .iter()
            .flat_map(|app| {
                let drags = app.take_drags().into_iter();
                drags.map(|(editor, start)| (app.clone(), editor, start))
            })
            .collect();
        let gone = self.carried.as_ref().is_some_and(|carried| {
            let Origin::Editor { source, editor, .. } = &carried.from else {
                return false;
            };
            !self.runs(source)
                || said.iter().any(|(app, of, start)| {
                    start.is_none() && (app.instance(), of) == (source.instance(), editor)
                })
        });
        if gone {
            self.windows.put_down();
            self.carry();
        }
        let mut delivered = Vec::new();
        for (source, editor, start) in said {
            let Some(start) = start else {
                continue;
            };
            let pointer = match start.pointer {
                DragPointer::Mouse => Pointer::Mouse,
                DragPointer::Pen => Pointer::Pen,
                DragPointer::Touch(id) => Pointer::Touch(id),
            };
            let home = self.in_window(&source, editor, start.view, start.rect);
            let surface = source.view_surface(editor, start.view);
            let lifted = match (&self.carried, home, surface) {
                (None, Some(home), Some((surface, _))) => self
                    .windows
                    .start_drag(surface, pointer)
                    .map(|cancelled| (cancelled, home)),
                _ => None,
            };
            let Some((cancelled, home)) = lifted else {
                tell_editor(
                    source.instance(),
                    editor,
                    SurfaceEvent::DragEnded(DragEnd::PutDown),
                );
                continue;
            };
            if let Pointer::Touch(id) = pointer {
                self.cameras.forget_finger(id);
            }
            delivered.extend(cancelled);
            self.carried = Some(Carried {
                at: self.windows.carried_at().unwrap_or(home.center()),
                from: Origin::Editor {
                    source,
                    editor,
                    start,
                    home,
                    answer: None,
                },
                over: None,
                dropped: false,
                opens: false,
                opened: None,
            });
        }
        delivered
    }

    /// Has `opens` open what an editor drags out of itself.
    pub fn open_by(&mut self, opens: std::rc::Rc<dyn Opens>) {
        self.opens = Some(opens);
    }

    /// The session said more of what `opens` takes: what an editor drags out of itself is heard once
    /// more where it is held, which may be a place for it only now.
    pub fn hear_opens(&mut self) {
        let asks = self.carried.as_ref().is_some_and(|carried| {
            matches!(&carried.from, Origin::Editor { start, .. } if start.opens.is_some())
                && !carried.opens
        });
        if asks {
            self.windows.hear_carry();
            self.carry();
        }
    }

    /// Whether what is carried would be taken where `dragged` has it. The editor it is from keeps it
    /// over its own views, as it does until it first leaves them.
    fn opens_at(&self, dragged: &windows::Dragged) -> bool {
        let (Some(carried), Some(opens)) = (&self.carried, &self.opens) else {
            return false;
        };
        let (Origin::Editor { start, .. }, Drag::Over(at) | Drag::Dropped(at)) =
            (&carried.from, &dragged.drag)
        else {
            return false;
        };
        let view = self.drag_view(dragged.target, dragged.surface, *at);
        let own = view.is_some_and(|(over, _)| carried.is_from(&over));
        let layer = self.windows.layer(None, dragged.target);
        let (Some(layer), Some(lifted), false) = (layer, start.opens, own) else {
            return false;
        };
        opens.over(lifted, layer.transform.apply(*at), dragged.modifiers)
    }

    /// What is carried is where it would be taken no more, without being dropped there.
    fn opens_nowhere(&mut self) {
        if let Some(opens) = &self.opens {
            opens.end(false);
        }
        if let Some(carried) = &mut self.carried {
            carried.opens = false;
        }
    }

    /// Whether `app` is still embedded and runs.
    fn runs(&self, app: &Embedded) -> bool {
        self.apps
            .iter()
            .any(|held| held.instance() == app.instance())
            && app.failure().is_none()
    }

    /// `rect`, in the points of the view `view` of `app`'s editor `editor`, in the points of the
    /// window that shows it.
    fn in_window(
        &self,
        app: &Embedded,
        editor: EditorInstanceId,
        view: be_sdk_api::ViewId,
        rect: Rect,
    ) -> Option<Rect> {
        let (surface, raster) = app.view_surface(editor, view)?;
        let to_window = self.windows.showing(surface)?.transform;
        let corner = |at: Pos2| to_window.apply(pos2(at.x * raster, at.y * raster));
        Some(Rect::from_points(&[corner(rect.min), corner(rect.max)]))
    }

    /// The view of an app's editor that takes a drag (`Embedded::drop_site`) at the point `at` of
    /// `surface`, which `layer` shows, and that point in the view's points.
    fn drag_view(&self, layer: LayerId, surface: Surface, at: Pos2) -> Option<(Over, ViewPos2)> {
        let Surface::Screen { instance, surface } = surface else {
            return None;
        };
        let app = self.apps.iter().find(|app| app.instance() == instance)?;
        let (editor, view, at) = app.drop_site(surface, at)?;
        let over = Over {
            layer,
            app: app.clone(),
            editor,
            view,
            unheard: Unheard::default(),
        };
        Some((over, ViewPos2 { x: at.x, y: at.y }))
    }

    /// Tells the views what is dragged was carried over what the router saw of it
    /// (`Windows::take_dragged`): the view under the pointer that takes a drag (`drag_view`) hears
    /// it there (`surface-event.drag`), with what the keys held make of a drop, and once the
    /// pointer is released over it, that it was dropped there (files once their root stored them,
    /// `deliver_dropped`); the view it left, or that Escape put it down over, hears it left.
    /// Where it would be opened (`Opens`), no view hears it. Once it is carried no more its source
    /// hears so (`drag-ended`).
    fn carry(&mut self) {
        if let (Some(carried), Some(at)) = (&mut self.carried, self.windows.carried_at()) {
            carried.at = at;
        }
        for app in &self.apps {
            for (editor, put) in app.take_dropped() {
                if let Some(carried) = &mut self.carried
                    && carried.dropped
                    && carried.over.as_ref().is_some_and(|(over, _)| {
                        (over.app.instance(), over.editor) == (app.instance(), editor)
                    })
                {
                    carried.answered(put);
                }
            }
        }
        let mut left = false;
        for dragged in self.windows.take_dragged() {
            left = dragged.drag == Drag::Left;
            // What a view shown over it keeps the pointer from, it keeps a drag from too.
            let blocked = self
                .windows
                .window_of(dragged.target)
                .is_some_and(|window| self.blocked(window).contains(&dragged.target));
            self.over_program(&dragged, blocked);
            let (at, dropped) = match dragged.drag {
                Drag::Over(at) => (at, false),
                Drag::Dropped(at) => (at, true),
                Drag::Left => {
                    if let Some(carried) = &mut self.carried
                        && let Some((over, _)) = &carried.over
                        && over.layer == dragged.target
                    {
                        carried.leave();
                    }
                    continue;
                }
            };
            let opens = !blocked && self.opens_at(&dragged);
            if !opens {
                self.opens_nowhere();
            } else if let Some(carried) = &mut self.carried {
                carried.leave();
                carried.opens = true;
                let opens = self.opens.as_ref().filter(|_| dropped);
                let end = opens.map(|opens| opens.end(true));
                carried.opened = end.filter(|end| *end != DragEnd::PutDown);
                carried.dropped = carried.opened.is_some();
                continue;
            }
            let at_view = match blocked {
                true => None,
                false => self.drag_view(dragged.target, dragged.surface, at),
            };
            let Some(carried) = &mut self.carried else {
                continue;
            };
            // Over another view than before, the one it was over hears it left, by view as well
            // as by layer: moving from an editor's main view to a view of its dock is leaving.
            let left = carried
                .over
                .as_ref()
                .is_some_and(|(was, _)| at_view.as_ref().is_none_or(|(over, _)| !was.same(over)));
            if left {
                carried.leave();
            }
            carried.dropped = dropped;
            let Some((mut over, pos)) = at_view else {
                continue;
            };
            let own = carried.is_from(&over);
            let enters = carried.over.is_none();
            let outside = matches!(carried.from, Origin::Outside { .. });
            let drag = DragOver {
                view: over.view,
                pos,
                items: (enters && !own).then(|| carried.items()),
                action: match outside {
                    true => DropAction::Copy,
                    false => DropAction::of(dragged.modifiers),
                },
                dropped,
                own,
            };
            if let Some((was, _)) = &carried.over {
                over.unheard = was.unheard.clone();
            }
            match &carried.from {
                Origin::Outside { .. } if dropped => {}
                Origin::Editor { source, editor, .. } if enters => {
                    over.enter(drag, source, *editor);
                }
                _ => over.tell(drag),
            }
            carried.over = Some((over, pos));
        }
        if left {
            self.opens_nowhere();
        }
        if !self.windows.carrying() {
            self.land();
        }
    }

    /// Files from outside the host over a program window are the program's to take: it hears where
    /// the pointer is with them, and that they came over it or left it, as they do once it is
    /// `blocked`.
    fn over_program(&mut self, dragged: &windows::Dragged, blocked: bool) {
        use be_wasm_root_api::input::FileDrag;
        let Some(Carried {
            from: Origin::Outside { program, .. },
            ..
        }) = &mut self.carried
        else {
            return;
        };
        let heard = |input| {
            ToHost::Input(Delivery {
                target: dragged.target,
                surface: dragged.surface,
                input,
                time: None,
                modifiers: dragged.modifiers,
                over: None,
            })
        };
        let at = match (dragged.surface, &dragged.drag) {
            (Surface::Host(window), Drag::Over(at) | Drag::Dropped(at)) if !blocked => {
                Some((window, *at))
            }
            (Surface::Host(_), _) => {
                self.host_input.push(heard(be_sdk_api::Input::PointerLeft));
                None
            }
            _ => None,
        };
        let was = std::mem::replace(program, at.map(|(window, _)| window));
        if let Some(was) = was.filter(|was| Some(*was) != *program) {
            self.host_input
                .push(ToHost::Files(was, FileDrag::Cancelled));
        }
        if let Some((window, at)) = at {
            self.host_input
                .push(heard(be_sdk_api::Input::PointerMoved(at)));
            if was != Some(window) {
                (self.host_input).push(ToHost::Files(window, FileDrag::Hovered));
            }
        }
    }

    /// Ends the carry its pointer let go of: at once when it was put down or dropped where no
    /// editor takes a drag, else once the editor it was dropped on says where it put it, or goes,
    /// or a new press lets go of it (`route`). Files dropped are the root's to store.
    fn land(&mut self) {
        if let Some(opens) = &self.opens {
            opens.end(false);
        }
        let Some(mut carried) = self.carried.take() else {
            return;
        };
        if !carried.dropped {
            carried.leave();
        }
        let (source, editor, home, answer) = match carried.from {
            Origin::Outside {
                files,
                program: Some(program),
                ..
            } => {
                use be_wasm_root_api::input::FileDrag;
                let drag = match carried.dropped {
                    true => FileDrag::Dropped(files),
                    false => FileDrag::Cancelled,
                };
                self.host_input.push(ToHost::Files(program, drag));
                return;
            }
            Origin::Outside { files, .. } => {
                if !files.is_empty() {
                    let over = carried.over;
                    self.dropped.push(Dropped { over, files });
                }
                return;
            }
            Origin::Editor {
                ref source,
                editor,
                home,
                answer,
                ..
            } => (source.instance(), editor, home, answer),
        };
        let put = match (&carried.over, answer) {
            (Some((over, _)), None) if self.runs(&over.app) => {
                self.carried = Some(carried);
                return;
            }
            // Taken by a view that shows no more, it goes nowhere from the pointer.
            (Some((over, _)), Some(Some(put))) => Some(
                self.in_window(&over.app, over.editor, over.view, put)
                    .unwrap_or(Rect::from_min_size(carried.at, Vec2::ZERO)),
            ),
            (None, _) if carried.opened.is_some() => {
                Some(Rect::from_min_size(carried.at, Vec2::ZERO))
            }
            _ => None,
        };
        // Let go of before the editor it was dropped on heard of it, it is not dropped there.
        if let Some((over, _)) = &carried.over {
            over.unheard.left();
        }
        let end = carried.opened.unwrap_or(match put {
            Some(_) => DragEnd::Taken,
            None => DragEnd::PutDown,
        });
        tell_editor(source, editor, SurfaceEvent::DragEnded(end));
        self.landed = Some(Landed {
            from: carried.at,
            to: put.unwrap_or(home),
        });
    }

    /// What an editor dragged out of itself while it is carried, or until the editor it was
    /// dropped on answers: its label, and where the pointer is, in the window's points. None over
    /// that editor's own views, which draw it themselves.
    pub fn carried(&self) -> Option<(&str, Pos2)> {
        let carried = self.carried.as_ref()?;
        let Origin::Editor { start, .. } = &carried.from else {
            return None;
        };
        let over = carried.over.as_ref();
        let at_home = over.is_some_and(|(over, _)| carried.is_from(over));
        (!at_home).then_some((&*start.label, carried.at))
    }

    /// Where what was carried went, once, since the last call.
    pub fn take_landed(&mut self) -> Option<Landed> {
        self.landed.take()
    }

    /// Takes files dragged over `window` from outside it, as the host says
    /// (`input.drag-files`): from when they are over it they are carried as what an editor drags
    /// is (`carry`), until they are dropped, put down or gone. Nothing carries them while an
    /// editor's is carried.
    pub fn drag_files(&mut self, window: Option<u64>, drag: be_wasm_root_api::input::FileDrag) {
        use be_wasm_root_api::input::FileDrag;
        let window = self.space(window);
        let ends = matches!(drag, FileDrag::Cancelled);
        match &mut self.carried {
            Some(Carried {
                from: Origin::Outside { window: over, .. },
                ..
            }) if ends || *over != window => {
                self.windows.put_down();
                self.carry();
            }
            // A drop its app never answers holds these up no more than a press.
            Some(carried) if carried.dropped => {
                carried.answered(None);
                self.land();
            }
            _ => {}
        }
        if ends {
            return;
        }
        // A host may say only the drop.
        if self.carried.is_none() {
            self.carried = Some(Carried {
                from: Origin::Outside {
                    window,
                    files: Vec::new(),
                    program: None,
                },
                at: Pos2::ZERO,
                over: None,
                dropped: false,
                opens: false,
                opened: None,
            });
            self.windows.carry_in(window);
        }
        if let FileDrag::Dropped(dropped) = drag {
            match &mut self.carried {
                Some(Carried {
                    from: Origin::Outside { files, .. },
                    ..
                }) => {
                    *files = dropped;
                    self.windows.drop_in(window);
                }
                // Dropped where no editor takes them, they are only let go of.
                _ => self.dropped.push(Dropped {
                    over: None,
                    files: dropped,
                }),
            }
        }
        self.carry();
    }

    /// The files dropped on an editor's view since the last call, which the root stores
    /// (`stack.store-dropped`), then hands the editor (`deliver_dropped`).
    pub fn take_dropped(&mut self) -> Vec<Dropped> {
        std::mem::take(&mut self.dropped)
    }

    /// Hands the editor `dropped` was dropped on the files its root stored, as a copy dropped
    /// where they were, and ends the drag; a drop of nothing stored ends it where it is.
    pub fn deliver_dropped(dropped: Dropped, files: Vec<StoredFile>) {
        let Some((over, at)) = dropped.over else {
            return;
        };
        if files.is_empty() {
            over.leave();
            return;
        }
        let dropped = DragOver {
            view: over.view,
            pos: at,
            items: Some(vec![ClipFormat::to_item(&StoredFiles { files })]),
            action: DropAction::Copy,
            dropped: true,
            own: false,
        };
        over.tell(dropped);
    }

    /// The editor whose view has the keyboard in `window`, with the app running it and the screen
    /// showing that view, the session's own while the root's dock or nothing has it: what the root's
    /// command palette lists the actions of first.
    pub fn focused_editor(
        &self,
        window: Option<u64>,
    ) -> Option<(Embedded, EditorInstanceId, be_sdk_api::ScreenId)> {
        let focused = match self.focused(window) {
            Some(focused) => self.acting_for(window, focused.id),
            None => self.session_screen(window)?.0,
        };
        self.apps.iter().find_map(|app| {
            let (editor, screen) = app.screen_at(focused)?;
            Some((app.clone(), editor, screen))
        })
    }

    /// The app embedded as the sandbox instance `instance`.
    pub fn app_of(&self, instance: u64) -> Option<Embedded> {
        self.apps
            .iter()
            .find(|app| app.instance() == instance)
            .cloned()
    }

    /// The palette an embedded editor asked the root to open (`shell-message.open-palette`),
    /// with the app running it, once.
    pub fn take_palette_ask(&self) -> Option<(Embedded, EditorInstanceId)> {
        self.apps.iter().find_map(|app| {
            let editor = app.take_palette_ask()?;
            Some((app.clone(), editor))
        })
    }

    /// What the embedded editors have the root say to the person (`shell-message.notify`), each
    /// with the instance of its app: once each.
    pub fn take_notices(&self) -> Vec<(u64, EditorInstanceId, EditorNotice)> {
        let of = |app: &Embedded| {
            let notices = app.take_notices().into_iter();
            let instance = app.instance();
            notices.map(move |(editor, notice)| (instance, editor, notice))
        };
        self.apps.iter().flat_map(of).collect()
    }

    /// Hands `chords` to the root's own layer (the compositor `new` names) in every window, ahead
    /// of the layer focused there, in place of those it took before (`Windows::intercept`): the
    /// root's own shortcuts, and Escape while a dialog of its own is open.
    pub fn intercept(&mut self, chords: Vec<KeyChord>) {
        self.intercepting.own = chords;
        self.reintercept();
    }

    /// The layer focused in `window`, as it was drawn last: the one its keys, text and input
    /// method go to.
    pub fn focused(&self, window: Option<u64>) -> Option<&Layer> {
        self.windows.focused(window)
    }

    /// The layer that has the keyboard in `window`, or gets it once the surface of the root's own
    /// over it goes (`Windows::keyed`).
    pub fn keyed(&self, window: Option<u64>) -> Option<LayerId> {
        self.windows.keyed(window)
    }

    /// The layers drawn last, as its host was handed them (`drew`).
    pub fn sent(&self) -> &[u8] {
        &self.sent
    }

    /// The layer a mouse press at `at` in `window` would reach now, as the window's router
    /// would route it, changing nothing (`Windows::reaches`): what drive's `hit` asks.
    pub fn reaches(&self, window: Option<u64>, at: be_lib_geometry::Pos2) -> Option<LayerId> {
        let origin = self.origin(window);
        self.windows.reaches(self.space(window), at + origin)
    }

    /// The window whose routing `window` shares: the host's own for each showing the desktop.
    fn space(&self, window: Option<u64>) -> Option<u64> {
        window.filter(|_| !self.desktop.shows(window))
    }

    /// What was routed to the surfaces the host owns since the last call (`Surface::Host`
    /// layers: program windows), for the host to hand them (`frame-done`'s `host-input`): each
    /// run of one surface's, in order.
    pub fn take_host_input(&mut self) -> Vec<be_wasm_root_api::HostInput> {
        let delivered = std::mem::take(&mut self.host_input);
        delivered
            .chunk_by(|left, right| match (left, right) {
                (ToHost::Input(left), ToHost::Input(right)) => {
                    let over = |delivery: &Delivery| delivery.over.map(|(over, _)| over);
                    (left.surface, over(left)) == (right.surface, over(right))
                }
                _ => false,
            })
            .filter_map(|run| {
                let first = match &run[0] {
                    ToHost::Input(first) => first,
                    ToHost::Files(surface, drag) => {
                        return Some(be_wasm_root_api::HostInput {
                            surface: *surface,
                            events: input::encode(&[]),
                            over: None,
                            files: Some(drag.clone()),
                        });
                    }
                };
                let Surface::Host(surface) = first.surface else {
                    return None;
                };
                let over = match first.over {
                    Some((Surface::Host(over), _)) => Some(over),
                    _ => None,
                };
                let events: Vec<input::Timed> = run
                    .iter()
                    .filter_map(|delivered| match delivered {
                        ToHost::Input(delivery) => Some(input::Timed {
                            input: delivery.input.clone(),
                            time: delivery.time,
                        }),
                        ToHost::Files(..) => None,
                    })
                    .collect();
                Some(be_wasm_root_api::HostInput {
                    surface,
                    events: input::encode(&events),
                    over,
                    files: None,
                })
            })
            .collect()
    }

    /// Moves the keyboard in `window` to the layer `target`, or takes it from every layer there
    /// (`Windows::focus`): a layer that captures presses (a dialog, the lock screen) takes it once
    /// drawn, and holds it from every layer beneath until it goes. An app whose screen lost or got
    /// it hears so; what the root's own surfaces hear of it is answered.
    pub fn focus(&mut self, window: Option<u64>, target: Option<LayerId>) -> Vec<Delivery> {
        let told = self.windows.focus(window, target);
        self.forward(told).own
    }

    /// Takes in the root's own surfaces, `own`, before what the root drew with them (`drew`). One
    /// made in place of another under its id, such as a dialog a question replaced, heard nothing of
    /// its layer's input: it is told of the keyboard if the layer has it, which is answered.
    pub fn own_surfaces(&mut self, own: Vec<OwnShown>) -> Vec<Delivery> {
        let before = std::mem::take(&mut self.own_surfaces);
        let mut told = Vec::new();
        for OwnShown {
            surface, serial, ..
        } in &own
        {
            let mut before = before.iter();
            if before.any(|before| before.surface == *surface && before.serial != *serial) {
                told.extend(self.windows.remade(*surface));
            }
        }
        self.own_surfaces = own;
        self.forward(told).own
    }

    /// Moves the keyboard in `window` to the next app's screen that takes it, in the order the
    /// layers drawn last show them, or the previous while `back`, wrapping, as F6 and
    /// Shift+F6 move it between the views of be-host's apps (beui's `forward::cycle_focus`):
    /// from another surface of the root's own, or from none, to the first or the last. Only
    /// screens and `dock`, the layer of the root's dock standing in for its session's view, count:
    /// a view anchored to one (a popup, a menu, a sheet: `Surface::Anchored`) is skipped, as is a
    /// layer hidden, one that never takes the keyboard or one no pointer lands on
    /// (`Layer::reached`). Over a layer that captures presses (a modal dialog, a menu), only the
    /// screens from it up take part, as beui cycles only the views of its topmost focus-trapping
    /// layer.
    /// Nothing moves while no screen takes the keyboard.
    pub fn cycle_focus(&mut self, window: Option<u64>, dock: LayerId, back: bool) -> Vec<Delivery> {
        let layers = self.windows.layers(window);
        let screens: Vec<LayerId> = layers
            .iter()
            .filter(|layer| {
                (layer.id == dock || matches!(layer.surface, Surface::Screen { .. }))
                    && self.windows.keyable(window, layer.id)
                    && layer.shown
                    && layer.input.focuses
                    && layer.reached()
            })
            .map(|layer| layer.id)
            .collect();
        if screens.is_empty() {
            return Vec::new();
        }
        let count = screens.len();
        let focused = self.focused(window).map(|layer| layer.id);
        let next = match focused.and_then(|focused| screens.iter().position(|id| *id == focused)) {
            Some(index) if back => (index + count - 1) % count,
            Some(index) => (index + 1) % count,
            None if back => count - 1,
            None => 0,
        };
        self.focus(window, Some(screens[next]))
    }

    /// Moves the keyboard in `window` on from the layer `from`, a surface of the root's own
    /// whose document Tab went past its end `past` (`window-requests.tabbed-past`): to the next
    /// layer that takes the keyboard in the order the layers drawn last show them, or the
    /// previous past its first, wrapping, as Tab in be-host's window walks from its own controls
    /// into an app's view and on. An app's screen or another surface of the root's own counts,
    /// as `cycle_focus` counts a layer, and over a layer that captures presses only those from it
    /// up. Says which of the root's own surfaces it went to, for its caller to focus at the end
    /// Tab came in by (`TabEnd::First` going on, `Last` going back), with what the layers it
    /// left and went to hear.
    pub fn tab_on(
        &mut self,
        window: Option<u64>,
        from: LayerId,
        past: be_lib_ui_types::window::TabEnd,
    ) -> (Vec<Delivery>, Option<u32>) {
        let layers = self.windows.layers(window);
        let order: Vec<&Layer> = layers
            .iter()
            .filter(|layer| {
                layer.id == from
                    || matches!(layer.surface, Surface::Screen { .. } | Surface::Root(_))
                        && self.windows.keyable(window, layer.id)
                        && layer.shown
                        && layer.input.focuses
                        && layer.reached()
            })
            .collect();
        let Some(at) = order.iter().position(|layer| layer.id == from) else {
            return (Vec::new(), None);
        };
        let count = order.len();
        let back = past == be_lib_ui_types::window::TabEnd::First;
        let next = match back {
            true => order[(at + count - 1) % count],
            false => order[(at + 1) % count],
        };
        let (id, surface) = (next.id, next.surface);
        let told = self.focus(window, Some(id));
        let own = match surface {
            Surface::Root(surface) => Some(surface),
            _ => None,
        };
        (told, own)
    }

    /// Takes in the trees of the root's own surfaces, `own`: every surface it has now with what
    /// its frames changed (`BeuiSurface::take_descriptions`), each kept whether its layer shows or
    /// not, for `describe` to graft in the windows showing them.
    pub fn own_described(&mut self, own: Vec<OwnTree>) {
        use be_sdk_app_host::accessibility::Graft;
        // A surface that went lets its tree go; one made in place of another under its id is a
        // new tree.
        self.own_trees.retain(|surface, (serial, _)| {
            own.iter()
                .any(|tree| (tree.surface, tree.serial) == (*surface, *serial))
        });
        for tree in own {
            let (_, graft) = self.own_trees.entry(tree.surface).or_insert_with(|| {
                // In place of what its id showed, or empty until it is described.
                changes::described(None, tree.surface);
                (tree.serial, Graft::new(embedded::next_document()))
            });
            // The root's own document describes it: a tree that is not one is the root's
            // failure, which stops it.
            if !tree.updates.is_empty() {
                changes::described(None, tree.surface);
            }
            for update in tree.updates {
                if let Err(invalid) = graft.update(update, &[]) {
                    panic!(
                        "the root's own surface described an accessibility tree that is not one: {invalid}"
                    );
                }
            }
        }
    }

    /// What changed of the root's accessibility tree for `window`, `size` points large, in its
    /// points: a window node whose children are what each layer drawn last shows, in z-order, each
    /// grafted in a document of its own (be-sdk-app-host's `Graft`), and what changed of those, the
    /// whole of a graft the first time it is sent or once its layer comes back. While the layers
    /// stand as they were, only the trees that changed are looked at. The trees are the root's own
    /// surfaces' (`own_described`) and those of the screens its apps described. A layer of the desktop is in the tree of the window it shows
    /// most in alone, and one beneath a layer that captures presses (a dialog, the lock screen) in
    /// none. Its focus is the node an app's screen with the keyboard says is focused (one
    /// in a view it anchored over the focused layer's), else the focused layer's. What the root
    /// hands its host (`frame-done.accessibility`) for drive and screen readers.
    pub fn describe(
        &mut self,
        window: Option<u64>,
        size: Vec2,
    ) -> be_sdk_api::accesskit::TreeUpdate {
        use be_sdk_api::accesskit::{
            Node, NodeId, Rect as AccessRect, Role, Tree, TreeId, TreeUpdate,
        };
        use be_sdk_app_host::accessibility::Placing;
        let space = self.space(window);
        let focused = self.focused(space).map(|layer| layer.surface);
        let WindowTree {
            mut standing,
            shown: before,
        } = self.trees.remove(&window).unwrap_or_default();
        let stands = standing.stands(&(self.listed, focused));
        let held: be_lib_stable_hash::HashSet<Surface> = before
            .iter()
            .filter(|pane| pane.root.is_some())
            .map(|pane| pane.layer.surface)
            .collect();
        let mut shown = match stands {
            true => before,
            false => self.panes(window),
        };
        let mut nodes = Vec::new();
        for pane in &mut shown {
            let surface = pane.layer.surface;
            if !changes::take_described(surface) && stands {
                continue;
            }
            #[cfg(test)]
            visits::note(|visits| visits.described += 1);
            // A surface's pixel (0, 0) is drawn at its layer's origin: each screen and each of
            // the root's own surfaces is a surface of its own.
            let placing = Placing {
                title: None,
                area: pane.layer.bounds(),
                transform: graft_transform(&pane.layer.transform),
            };
            // One the tree held no frame before is sent whole: the host's tree let its nodes go.
            let left_out = !held.contains(&surface);
            let grafted = match surface {
                Surface::Root(surface) => self.own_trees.get_mut(&surface).map(|(_, graft)| {
                    let full = left_out || !graft.grafted_yet();
                    graft.grafted(placing, focused == Some(pane.own), full)
                }),
                Surface::Screen { instance, surface } | Surface::Anchored { instance, surface } => {
                    self.apps
                        .iter()
                        .find(|app| app.instance() == instance)
                        .and_then(|app| app.grafted(surface, placing, left_out))
                }
                Surface::Host(_) | Surface::Fill => None,
            };
            pane.root = grafted.as_ref().map(|grafted| grafted.root);
            pane.focus = grafted.as_ref().and_then(|grafted| grafted.focus);
            nodes.extend(grafted.into_iter().flat_map(|grafted| grafted.nodes));
        }
        // The node an app's screen says has its focus, while that screen has the keyboard: one
        // in a view it anchored when the focused layer is the view it hangs from (a dialog
        // over a workspace). The window's router moves the keyboard with `Input::Focus`, false
        // to the layer it leaves before true to the one it enters, so one screen in the window
        // has it at most, and only that screen and the views it anchored name a focus (a
        // graft's focus counts only while its screen has the keyboard, `has_keyboard`): of
        // those, the one grafted last, drawn over the rest, holds it.
        let inner = shown.iter().rev().find_map(|pane| pane.focus);
        // Of a surface shown in pieces, only the piece holding the focus says it has it.
        let mut on = shown.iter().filter(|pane| focused == Some(pane.own));
        let on = on.find(|pane| self.desktop.pieces(pane.own).is_empty());
        let focus = on.and_then(|pane| pane.root);
        let children: Vec<NodeId> = shown.iter().filter_map(|pane| pane.root).collect();
        debug_assert!(
            children.iter().collect::<HashSet<_>>().len() == children.len(),
            "a graft's pane is a child of the window once"
        );
        self.trees.insert(window, WindowTree { standing, shown });
        let root = NodeId(0);
        let mut node = Node::new(Role::Window);
        node.set_bounds(AccessRect::new(0.0, 0.0, size.x.into(), size.y.into()));
        node.set_children(children);
        nodes.insert(0, (root, node));
        TreeUpdate {
            nodes,
            tree: Some(Tree::new(root)),
            tree_id: TreeId::ROOT,
            focus: inner.or(focus).unwrap_or(root),
        }
    }

    /// The layers `window`'s tree shows, in its points, but those a press could not reach, as the
    /// lock screen is over them: of the desktop, those it shows most of.
    fn panes(&self, window: Option<u64>) -> Vec<Pane> {
        let space = self.space(window);
        let origin = self.origin(window);
        // A surface drawn in several layers is all in the window of its first.
        let mut told = be_lib_stable_hash::HashSet::default();
        self.windows
            .layers(space)
            .iter()
            .filter(|layer| layer.shown && self.windows.keyable(space, layer.id))
            .filter(|layer| told.insert(layer.surface))
            .filter(|layer| !self.desktop.shows(window) || self.desktop.describes(window, layer))
            .map(|layer| {
                let mut shown = self.desktop.pieced(window, layer);
                shown.transform.x -= origin.x;
                shown.transform.y -= origin.y;
                Pane {
                    own: layer.surface,
                    layer: shown,
                    root: None,
                    focus: None,
                }
            })
            .collect()
    }

    /// Does an assistive technology's action (`be3:root`'s `input.act`) on the node of the tree
    /// `describe` gave for `window` that `request` targets, where that node is: on an app's
    /// screen, or on a surface of the root's own, which its caller hands it (`Acted::Own`).
    /// Either takes the keyboard first for an action that focuses, as be-host gives an app's
    /// view the keyboard for one (`description`'s `request_focus`), if its layer takes the
    /// keyboard as a press on it would (`LayerInput::focuses`). Nothing for a node the tree no
    /// longer holds, or one on a layer beneath one that captures presses (a dialog, the lock
    /// screen), which a press would not reach either.
    pub fn act(
        &mut self,
        window: Option<u64>,
        request: be_sdk_api::accesskit::ActionRequest,
    ) -> Acted {
        use be_sdk_api::accesskit::Action;
        self.cameras.used();
        let window = self.space(window);
        let focuses = matches!(
            request.action,
            Action::Focus | Action::Click | Action::SetValue | Action::ReplaceSelectedText
        );
        // The keyboard into `layer` for an action that focuses, before the action is done, as
        // under be-host: what the layers it left and went to hear.
        let take_keyboard = |embedding: &mut Self, layer: &Layer| {
            let held = embedding.focused(window).map(|held| held.id);
            match focuses && layer.input.focuses && held != Some(layer.id) {
                true => embedding.focus(window, Some(layer.id)),
                false => Vec::new(),
            }
        };
        let layers: Vec<Layer> = self
            .windows
            .layers(window)
            .iter()
            .filter(|layer| layer.shown && self.windows.keyable(window, layer.id))
            .cloned()
            .collect();
        for layer in layers {
            match layer.surface {
                Surface::Root(surface) => {
                    let pieces = self.desktop.pieces(layer.surface).iter();
                    let mapped = pieces
                        .map(|piece| piece.surface)
                        .chain([surface])
                        .filter_map(|shown| self.own_trees.get(&shown))
                        .find_map(|(_, graft)| graft.app_request(request.clone()));
                    if let Some(mapped) = mapped {
                        let told = take_keyboard(self, &layer);
                        return Acted::Own(surface, mapped, told);
                    }
                }
                Surface::Screen { instance, surface } | Surface::Anchored { instance, surface } => {
                    let Some(app) = self
                        .apps
                        .iter()
                        .find(|app| app.instance() == instance)
                        .cloned()
                    else {
                        continue;
                    };
                    let Some((screen, mapped)) = app.described_request(surface, request.clone())
                    else {
                        continue;
                    };
                    let told = take_keyboard(self, &layer);
                    app.node_action(screen, mapped);
                    return Acted::App(told);
                }
                Surface::Host(_) | Surface::Fill => {}
            }
        }
        Acted::Nothing
    }

    /// The input method's area in `window`, in its points: the field the app focused there
    /// edits, as its screen asked, placed where the layers drawn last show that screen. None
    /// while the root's own surface has the focus, or the focused app edits no text.
    pub fn ime(&self, window: Option<u64>) -> Option<ImeArea> {
        let layer = self.windows.focused(window)?;
        // A program window's points are its layer's.
        let (area, raster) = match layer.surface {
            Surface::Host(_) => (asks(&self.apps, layer.surface)?.ime?, 1.0),
            surface => {
                let (instance, surface) = app_surface(surface)?;
                let app = self.apps.iter().find(|app| app.instance() == instance)?;
                app.ime(surface)?
            }
        };
        Some(ime_in_window(area, raster, layer))
    }

    /// The clipboard formats the focused surface in `window` takes a paste in, preferred first,
    /// while it is an app's screen, as the screen asks of its window (`window-requests.pastes`):
    /// what `be3:root`'s `frame-done.pastes` carries, which its host reads the clipboard as when
    /// it delivers the paste shortcut itself. None while the focus is on a surface of the root's
    /// own, whose document says what it takes.
    pub fn pastes(&self, window: Option<u64>) -> Option<Vec<String>> {
        let layer = self.windows.focused(window)?;
        let (instance, surface) = app_surface(layer.surface)?;
        let app = self.apps.iter().find(|app| app.instance() == instance)?;
        Some(
            app.window(surface)
                .map(|asked| asked.pastes)
                .unwrap_or_default(),
        )
    }

    /// What `window` asks of its host for the apps it shows, as `be3:root`'s `frame-done`
    /// carries it: the cursor shape of the screen under the pointer, the pointer lock while the
    /// focused screen holds it (`drew` grants it), every sample of the pointer's moves while a
    /// screen it shows asks for them, and whether one shows a field a secret is typed in. `own` says
    /// what a surface of the root's own asks.
    pub fn requests(
        &self,
        window: Option<u64>,
        own: impl Fn(u32) -> Option<WindowRequests>,
    ) -> Requests {
        let mut requests = requests(&self.windows, window, |surface| match surface {
            Surface::Root(surface) => own(*surface),
            surface => asks(&self.apps, *surface),
        });
        // Something carried over an editor that takes it shows that it would land there.
        let accepted = self.carried.as_ref().is_some_and(|carried| {
            let over = carried.over.as_ref();
            let taken = over.is_some_and(|(over, _)| {
                self.windows
                    .layers(window)
                    .iter()
                    .any(|layer| layer.id == over.layer)
                    && over.app.said(over.editor, |said| said.accepts_drag)
            });
            taken || carried.opens && window.is_none()
        });
        if accepted {
            requests.cursor = CursorIcon::Alias;
        }
        requests
    }

    /// Takes `list` as the layers drawn last, which input is routed by from now on, and answers
    /// it as `be3:root`'s `frame-done` carries it (`LayerList::encode`). The focused screen in
    /// each window gets the pointer lock if it asks for it, and one that stopped asking or lost
    /// the focus loses it. An app focused in a window the list leaves out hears it lost the
    /// focus; the root's own surfaces are answered what they hear of these.
    pub fn drew(&mut self, mut list: LayerList) -> Drawn {
        let mut layers = None;
        self.color_scrims(&mut list);
        if !self.drawn.stands(&list) {
            let encoded = self.encode_with_kept(&mut list);
            if self.sent != encoded {
                self.sent.clone_from(&encoded);
                self.listed += 1;
                layers = Some(encoded);
            }
        }
        // A press on what a view blocking its owner covers gives it no keyboard (`blocked`).
        let mut shut = Vec::new();
        for window in &mut list.windows {
            let blocked = self.blocked_in(&window.layers);
            for layer in &mut window.layers {
                if blocked.contains(&layer.id) {
                    layer.input.focuses = false;
                }
            }
            shut.extend(blocked);
        }
        let mut told = self.windows.drew(list);
        self.take_presses();
        // A press handed to a child that took its placer's frame is replayed once it is drawn
        // at its new size.
        let windows = &self.windows;
        let apps = &self.apps;
        told.extend(self.handoff.replay(
            |layer| windows.layer(None, layer),
            |layer| laid_view(apps, windows, layer),
        ));
        // A drag an app began since the last input is lifted as soon as it is heard, over the
        // layers just drawn.
        told.extend(self.lift());
        self.carry();
        told.extend(self.key_anchored());
        let asking = self.apps.iter();
        let asking = asking
            .flat_map(Embedded::windows_wanting_keyboard)
            .collect();
        told.extend(self.key_windows(asking));
        told.extend(self.windows.settle_focus());
        if self.windows.take_covered(None) {
            // What follows a pointer without the router ends with the presses it cancelled.
            for app in &self.apps {
                app.follow_held(&input::Input::PointersCancelled);
            }
            self.cameras.let_go(true);
            self.handoff.let_go();
            self.carry();
        }
        told.extend(self.windows.rest(&shut));
        self.carry();
        self.follow_interceptors();
        let apps = &self.apps;
        let taken_back = self.intercepting.taken_back.map(|(_, layer)| layer);
        self.windows.lock(|layer| {
            taken_back != Some(layer.id)
                && asks(apps, layer.surface).is_some_and(|asks| asks.pointer_locked)
        });
        Drawn {
            layers,
            own: self.forward(told).own,
            moved: self.windows.take_moved(None),
        }
    }

    /// Has what the anchored views dim be as dark as their apps last said.
    fn color_scrims(&self, list: &mut LayerList) {
        let colors: HashMap<LayerId, [u8; 4]> = (self.apps.iter())
            .flat_map(Embedded::scrim_colors)
            .collect();
        if colors.is_empty() {
            return;
        }
        for window in &mut list.windows {
            fill_scrims(&mut window.layers, &colors);
        }
    }

    /// Has the layers drawn last take presses where the surfaces they show last said.
    fn take_presses(&mut self) {
        let mut apps: HashMap<LayerId, PressAreas> = HashMap::default();
        for app in &self.apps {
            apps.extend(app.press_areas());
        }
        let own = &self.own_surfaces;
        self.windows.take_presses(|layer| match layer.surface {
            Surface::Root(surface) => own
                .iter()
                .find(|own| own.surface == surface)
                .map(|own| own.presses.clone()),
            _ => apps.get(&layer.id).cloned(),
        });
    }

    /// Where the points of `window` start on the desktop (`show_in`), which its input method's
    /// area is moved by: at none for a window that shows none of it.
    pub fn origin(&self, window: Option<u64>) -> Vec2 {
        self.desktop.origin(window).unwrap_or(Vec2::ZERO)
    }

    /// `list` as `frame-done` carries it, naming besides, not shown, the last frame each app keeps
    /// of a view it left out, and each view its layout places, that the list does not show
    /// (`Embedded::kept_layers`): its host keeps
    /// what a surface the list names shows, so the view shows its last frame at once when it is
    /// shown again (projects/be3/guides/apps/runtime.md, Layout and present commits). They go in the main
    /// window, the one the list names as none; hidden, they show in none. `list` is left as it was,
    /// which input is routed by.
    fn encode_with_kept(&self, list: &mut LayerList) -> Vec<u8> {
        let named: HashSet<LayerId> = list
            .windows
            .iter()
            .flat_map(|window| window.layers.iter().map(|layer| layer.id))
            .collect();
        let kept: Vec<Layer> = self
            .apps
            .iter()
            .flat_map(Embedded::kept_layers)
            .filter(|layer| !named.contains(&layer.id))
            .collect();
        if kept.is_empty() {
            return self.desktop.spread(list).encode();
        }
        let named_main = list
            .windows
            .iter()
            .position(|window| window.window.is_none());
        let main = named_main.unwrap_or_else(|| {
            list.windows.push(WindowLayers {
                window: None,
                layers: Vec::new(),
            });
            list.windows.len() - 1
        });
        let shown = list.windows[main].layers.len();
        list.windows[main].layers.extend(kept);
        let encoded = self.desktop.spread(list).encode();
        list.windows[main].layers.truncate(shown);
        // A main window the list did not name goes again.
        if named_main.is_none() {
            list.windows.pop();
        }
        encoded
    }

    /// Sends each app what is for its screens, and answers the rest.
    fn forward(&mut self, deliveries: Vec<Delivery>) -> Routed {
        let mut own = Vec::new();
        let mut pressed = Vec::new();
        for delivery in deliveries {
            if let Some(escape) = presses(&delivery.input) {
                pressed.push(Pressed {
                    layer: delivery.target,
                    escape,
                });
            }
            if let Surface::Host(_) = delivery.surface {
                self.host_input.push(ToHost::Input(delivery));
                continue;
            }
            let Some((instance, surface)) = app_surface(delivery.surface) else {
                own.push(delivery);
                continue;
            };
            if let Some(app) = self.apps.iter().find(|app| app.instance() == instance) {
                let shortcut = pastes(&delivery);
                if self.paste_shortcut
                    && !page_paste_kept(
                        &mut self.owned_paste,
                        (instance, surface),
                        &delivery.input,
                        shortcut,
                        || {
                            app.window(surface)
                                .is_some_and(|window| window.clipboard_keys)
                        },
                    )
                {
                    continue;
                }
                let over = delivery.over.and_then(|(over, pos)| match over {
                    Surface::Screen { surface, .. } => Some((surface, pos)),
                    _ => None,
                });
                app.input(surface, delivery.input, delivery.time, over);
                // The app hears the key, and, unless the root's host delivers the paste shortcut
                // itself (`host.paste-shortcut`, a page's browser), the paste it asks for.
                if let Some(plain) = shortcut.filter(|_| !self.paste_shortcut) {
                    app.paste_shortcut(surface, plain);
                }
            }
        }
        for app in &self.apps {
            app.send_input();
        }
        Routed { own, pressed }
    }
}

/// Whether `input`, routed to `target` by a root whose host delivers the paste shortcut as a
/// paste of its own (`host.paste-shortcut`, a page's browser), reaches it. A window that takes
/// the clipboard's keys itself (`window-requests.clipboard-keys`, a terminal's) hears Ctrl+V
/// alone, as natively, so the paste the host delivers for it (and its pieces) does not; after
/// Ctrl+Shift+V it does, as a page without a root lets that paste through to such a window
/// (beui-web-input's `prevents_default`). `owned` holds the target the last key press was such
/// a Ctrl+V for, which the next key press or the paste ends.
fn page_paste_kept<T: PartialEq>(
    owned: &mut Option<T>,
    target: T,
    input: &input::Input,
    shortcut: Option<bool>,
    takes_clipboard_keys: impl FnOnce() -> bool,
) -> bool {
    match input {
        input::Input::Key(stroke) if stroke.pressed => {
            *owned = (shortcut == Some(false) && takes_clipboard_keys()).then_some(target);
            true
        }
        input::Input::PastePiece(_) => owned.as_ref() != Some(&target),
        input::Input::Paste(_) => {
            let kept = owned.as_ref() != Some(&target);
            *owned = None;
            kept
        }
        _ => true,
    }
}

/// Whether `delivery` is the paste shortcut pressed, and whether for plain text: Ctrl+V, or
/// Ctrl+Shift+V, without Alt, as beui's `interact` reads it.
fn pastes(delivery: &Delivery) -> Option<bool> {
    let input::Input::Key(stroke) = &delivery.input else {
        return None;
    };
    let modifiers = delivery.modifiers;
    (stroke.pressed
        && stroke.key == Some(be_lib_ui_types::Key::V)
        && modifiers.ctrl
        && !modifiers.alt)
        .then_some(modifiers.shift)
}

/// The view the editor shown on `layer` last laid out with (`Embedded::laid_view_on`).
fn laid_view(apps: &[Embedded], windows: &Windows, layer: LayerId) -> Option<Rect> {
    let (instance, surface) = app_surface(windows.layer(None, layer)?.surface)?;
    apps.iter()
        .find(|app| app.instance() == instance)?
        .laid_view_on(surface)
}

/// The views one editor anchored that hang, one from another, from one of its other views.
struct Chain {
    editor: EditorInstanceId,
    /// The view the chain hangs from.
    parent: be_sdk_api::ViewId,
    views: Vec<AnchoredView>,
}

/// The view of its editor's that is not anchored that `view` hangs from, through the other
/// `views` it hangs from.
fn hung_from(views: &[AnchoredView], view: &AnchoredView) -> be_sdk_api::ViewId {
    let mut parent = view.placement.parent;
    // Each step is another view of the same editor: no more than it anchored.
    for _ in 0..views.len() {
        match views
            .iter()
            .find(|held| held.editor == view.editor && held.view == parent)
        {
            Some(held) => parent = held.placement.parent,
            None => break,
        }
    }
    parent
}

/// `views` as the chains they hang in: each view with the views it hangs from, back to the
/// editor's view that is not anchored, in the order they opened.
fn anchored_chains(mut views: Vec<AnchoredView>) -> Vec<Chain> {
    views.sort_by_key(|view| view.opened);
    let mut chains: Vec<Chain> = Vec::new();
    for view in &views {
        let parent = hung_from(&views, view);
        match chains
            .iter_mut()
            .find(|chain| (chain.editor, chain.parent) == (view.editor, parent))
        {
            Some(chain) => chain.views.push(view.clone()),
            None => chains.push(Chain {
                editor: view.editor,
                parent,
                views: vec![view.clone()],
            }),
        }
    }
    chains
}

/// What `surface` asks of its window: a screen of one of `apps`, as its last layout applied
/// said, or a program window, as its host last told. The root's own ask nothing here.
pub(crate) fn asks(apps: &[Embedded], surface: Surface) -> Option<WindowRequests> {
    if let Surface::Host(window) = surface {
        return children::windows::asks(window);
    }
    let (instance, surface) = app_surface(surface)?;
    apps.iter()
        .find(|app| app.instance() == instance)?
        .window(surface)
}

/// The app instance and its surface a layer showing `surface` shows: one of its screens, or a
/// view it anchored, which hears input as a screen does.
fn app_surface(surface: Surface) -> Option<(u64, u32)> {
    match surface {
        Surface::Screen { instance, surface } | Surface::Anchored { instance, surface } => {
            Some((instance, surface))
        }
        Surface::Root(_) | Surface::Host(_) | Surface::Fill => None,
    }
}

/// Whether `input` comes of a pointer, a finger or a pen over a layer (its moves, presses,
/// scrolls and gestures), which a view blocking its owner keeps from it (`Root::blocked`).
fn points(input: &input::Input) -> bool {
    use input::Input;
    matches!(
        input,
        Input::PointerMoved(_)
            | Input::PointerRested(..)
            | Input::PointerMotion(..)
            | Input::PointerButton { .. }
            | Input::ScrollStarted
            | Input::Scroll(..)
            | Input::ScrollEnded
            | Input::Zoom(..)
            | Input::Touchpad(..)
            | Input::Touch { .. }
            | Input::FingerTap(..)
            | Input::Pen { .. }
            | Input::Predicted(..)
    )
}

/// Whether `input` is a press, of a pointer, a finger or a pen (`Some(false)`), or Escape
/// pressed (`Some(true)`): what takes an active child back from its placer.
fn presses(input: &input::Input) -> Option<bool> {
    use input::{Input, Key, PenPhase, TouchPhase};
    match input {
        Input::PointerButton { pressed: true, .. } => Some(false),
        Input::Touch {
            phase: TouchPhase::Start,
            ..
        } => Some(false),
        Input::Pen {
            phase: PenPhase::Down(_),
            ..
        } => Some(false),
        Input::Key(stroke)
            if stroke.pressed && !stroke.repeat && stroke.key == Some(Key::Escape) =>
        {
            Some(true)
        }
        _ => None,
    }
}

/// What a window asks of its host for the surfaces it shows (`Embedding::requests`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Requests {
    /// The cursor shape the window shows.
    pub cursor: CursorIcon,
    /// Whether the pointer is locked to the window.
    pub pointer_locked: bool,
    /// Whether the window hands the root every sample of the pointer's moves, rather than
    /// merging a frame's into its last.
    pub every_sample: bool,
    /// Whether a surface it shows says it shows a masked field.
    pub masked: Masked,
    /// The program window the pointer is over (a surface the host owns), whose own cursor the
    /// host shows in place of `cursor`.
    pub cursor_window: Option<u64>,
}

/// What `window` asks for its layers, given what the surface each shows asks of its window
/// (`asks`; none for one that asks nothing, such as the root's own).
pub(crate) fn requests(
    windows: &Windows,
    window: Option<u64>,
    asks: impl Fn(&Surface) -> Option<WindowRequests>,
) -> Requests {
    let hovered = windows.hovered(window);
    let cursor = hovered
        .and_then(|layer| asks(&layer.surface))
        .map_or(CursorIcon::Default, |asked| asked.cursor);
    let cursor_window = hovered.and_then(|layer| match layer.surface {
        Surface::Host(window) => Some(window),
        _ => None,
    });
    let pointer_locked = windows
        .locked(window)
        .is_some_and(|layer| asks(&layer.surface).is_some_and(|asked| asked.pointer_locked));
    let every_sample = windows
        .layers(window)
        .iter()
        .filter(|layer| layer.shown)
        .any(|layer| asks(&layer.surface).is_some_and(|asked| asked.every_sample));
    let mut layers = windows.layers(window).iter();
    let masked = layers.any(|layer| asks(&layer.surface).is_some_and(|asked| asked.masked.0));
    Requests {
        cursor,
        masked: Masked(masked),
        pointer_locked,
        every_sample,
        cursor_window,
    }
}

/// How many pixels cover `length` points at `raster` pixels a point. A length laid out on whole
/// pixels is a hair off them once it was subtracted, and is not to be covered by one more: an app
/// would lay itself out at a slightly different scale.
pub fn pixels_over(length: f32, raster: f32) -> u32 {
    const HAIR: f32 = 1.0 / 64.0;
    (length * raster - HAIR).ceil().max(1.0) as u32
}

/// `area`, an input method's area in a surface's points, in the window's points: the surface
/// is painted at `raster` pixels per point and shown by `layer`. An app's screen's area
/// (`Embedding::ime`), or a field in a document of the root's own.
pub fn ime_in_window(area: ImeArea, raster: f32, layer: &Layer) -> ImeArea {
    let pixels = |rect: Rect| {
        layer.to_window(Rect::from_min_max(
            pos2(rect.min.x * raster, rect.min.y * raster),
            pos2(rect.max.x * raster, rect.max.y * raster),
        ))
    };
    ImeArea {
        rect: pixels(area.rect),
        cursor: pixels(area.cursor),
        ..area
    }
}

/// A layer's transform, from its surface's pixels to the window's points, as an accessibility
/// tree's: a turned layer's tree is turned with it.
fn graft_transform(transform: &be_lib_layers::Affine) -> be_sdk_api::accesskit::Affine {
    let be_lib_layers::Affine {
        xx,
        xy,
        yx,
        yy,
        x,
        y,
    } = *transform;
    be_sdk_api::accesskit::Affine::new([xx, xy, yx, yy, x, y].map(f64::from))
}

/// A frame the root drew, as `Embedding::drew` takes it.
pub struct Drawn {
    /// The layer list, as `be3:root`'s `frame-done` carries it, if it changed.
    pub layers: Option<Vec<u8>>,
    /// What the root's own surfaces hear of it: the focus a window that went took with it.
    pub own: Vec<Delivery>,
    /// Whether the keyboard went where something asked it to go in the host's own window: a view
    /// or a window an app opened asked for it, or what covered the layer it was moved to
    /// (`Embedding::focus`) went. Otherwise a layer that came took it or one that went gave it back.
    pub moved: bool,
}

/// Fills each of `layers` that is a scrim with its colour in `colors`, but for what one over all
/// of it dims already: where two sheets show, as while one takes the other's place, what lies
/// under both is as dark as under the darker.
fn fill_scrims(layers: &mut [Layer], colors: &HashMap<LayerId, [u8; 4]>) {
    let mut over: Vec<(Rect, u8)> = Vec::new();
    for layer in layers.iter_mut().rev() {
        let Some([red, green, blue, said]) = colors.get(&layer.id).copied() else {
            continue;
        };
        let bounds = layer.bounds();
        let covers = over.iter().filter(|(rect, _)| rect.contains_rect(bounds));
        let above = covers.map(|(_, alpha)| *alpha).max().unwrap_or(0);
        let alpha = match said > above {
            true => {
                let left = f32::from(255 - said) / f32::from(255 - above);
                (255.0 * (1.0 - left)).round() as u8
            }
            false => 0,
        };
        layer.fill = Some([red, green, blue, alpha]);
        over.push((bounds, said.max(above)));
    }
}

#[cfg(test)]
mod tests;
