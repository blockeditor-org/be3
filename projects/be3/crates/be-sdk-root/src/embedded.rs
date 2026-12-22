//! One app a root guest spawned, run as its host: the app protocol's host half over the
//! instance's channel.

use std::{
    cell::{Cell, RefCell},
    future::Future,
    pin::pin,
    rc::{Rc, Weak},
    task::{Poll, Waker},
    time::Duration,
};

use be_lib_geometry::{Pos2, Rect, Vec2, pos2, vec2};
use be_lib_layers::{Affine, Area, Layer, LayerId, LayerInput, Surface};
use be_lib_stable_hash::{HashMap, HashSet};
use be_lib_ui_types::input::{Input, PenPhase, TouchPhase};
use be_sdk_api::AnchorSpace;
use be_sdk_api::AnchoredPlacement;
use be_sdk_api::Catalog;
use be_sdk_api::ChildPlacement;
use be_sdk_api::ChildPlacements;
use be_sdk_api::DebugTemplate;
use be_sdk_api::DockMessage;
use be_sdk_api::EditorInstanceId;
use be_sdk_api::Fonts;
use be_sdk_api::HostTransform;
use be_sdk_api::ImeArea;
use be_sdk_api::InputBatch;
use be_sdk_api::Insets;
use be_sdk_api::Opening;
use be_sdk_api::Pos2 as ViewPos2;
use be_sdk_api::Preferences;
use be_sdk_api::ScreenId;
use be_sdk_api::ScreenPlacement;
use be_sdk_api::ScreenRequest;
use be_sdk_api::SurfaceSpec;
use be_sdk_api::TimedInput;
use be_sdk_api::Vec2 as ViewVec2;
use be_sdk_api::ViewId;
use be_sdk_api::ViewPlacement;
use be_sdk_api::ViewSize;
use be_sdk_api::ViewportMetrics;
use be_sdk_api::WindowRequests;
use be_sdk_api::accessibility::Color;
use be_sdk_api::app::EditorEvent;
use be_sdk_api::shell::embed::Call as ShellCall;
use be_sdk_api::shell_types::DragStart;
use be_sdk_api::shell_types::{ChildCreation, ShellMessage};
use be_sdk_app_host::{
    accessibility::{Graft, Placing},
    anchored,
    calls::{AppCall, Heard, Outbound},
    holds::Held,
    pacing::{Ask, Asking, FRAME_TIMEOUT, Pacing},
    run::{Run, Telling},
    sent::Sent,
    session::{LOAD_TIMEOUT, Session, SessionFailure, SessionState},
    wire::Wire,
};
use be_wasm_root_api::host::guest as host;
use be_wasm_stack_api::{Shown, ShownBlock};

use crate::floating::{self, Floating};
use be_wasm_sandbox_api::{
    guest::sandbox::Instance,
    sandbox::{Config, ExtensionGrant, Grant, Module, SandboxGrant},
};
use presenting::Presenting;

/// The host's name an embedded app hears with its hello.
const HOST_NAME: &str = "be3 root";

/// The most memory an app's instance may hold: an app links its libraries into one shared
/// memory, which the base library alone fills much of.
const APP_MEMORY: u64 = 1 << 30;

/// How many instances an app may have at once, of its workers and the modules it compiles, with
/// the compiles it has under way, and the most bytes their memories may hold together.
const APP_INSTANCES: u32 = 16;
const APP_INSTANCES_MEMORY: u64 = 16 << 30;

/// How many of its layout commits a pick from an editor's frame menu lets it open the palette
/// for, as be-host-runtime's.
const MENU_PICK_COMMITS: u32 = 2;

/// What `Embedded::spawn` starts: a staged app's entry point, the editor it opens and the
/// screens it asks of it.
pub struct Spawn {
    /// The staged app, by the id its manifest gives it.
    pub app: String,
    /// Its entry point, as its manifest names it.
    pub module: String,
    pub opening: Opening,
    pub screens: Vec<ScreenRequest>,
    /// The surface the app draws to, granted if its hello asks for one.
    pub surface: SurfaceSpec,
    /// The fonts the app is told once it runs, which it draws its text in: those its root's
    /// host bundles (`be3:root`'s `host.fonts`), shared by every app the root spawns.
    pub fonts: Rc<Fonts>,
}

/// What `Embedded::spawn_block` starts: the editor of a block, which the stack's instance opens and
/// serves (`be3:stack`'s `open-editor`), in the app it names (`stack.editor-of`).
pub struct BlockSpawn {
    /// The block, and the editor and view block its placement names, if any.
    pub shown: ShownBlock,
    /// The screens asked of the editor, given the instance the host opened it as.
    pub screens: Box<dyn FnOnce(EditorInstanceId) -> Vec<ScreenRequest>>,
    /// The surface the app draws to, granted if its hello asks for one.
    pub surface: SurfaceSpec,
    /// The fonts the app is told once it runs (`Spawn::fonts`).
    pub fonts: Rc<Fonts>,
}

/// A block's editor its root's host opened, in the app `Embedded::spawn_block` spawned.
pub struct Hosted {
    pub app: Embedded,
    /// The editor's instance, which its screens name.
    pub editor: EditorInstanceId,
    /// The app's name, in words.
    pub name: String,
    /// Whether the editor draws a preview of its block (`stack.editor-of`'s `preview`).
    pub preview: bool,
    /// Whether the editor pans and zooms its own world (`stack.editor-of`'s `pan-and-zoom`).
    pub pan_and_zoom: bool,
    /// Which gestures over its content move its camera (`stack.editor-of`'s `pan`).
    pub pan: be_wasm_stack_api::PanMode,
    /// The editor, as its app's manifest names it (`stack.editor-of`'s `editor`).
    pub shows: [u8; 16],
    /// Whether the stack's instance shows the windows it opens from its main view as its own, which the
    /// root floats (`stack.editor-of`'s `hosts-windows`).
    pub hosts_windows: bool,
}

/// Why `Embedded::spawn_block` spawned nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpawnFailure {
    /// The name of the app that edits the block, once the host named it.
    pub name: Option<String>,
    pub why: String,
}

/// What an editor open in an app needs granted: the instance holds the union of its open
/// editors' (`Embedded::regrant`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A block's editor shown as itself: in a tab, a window or a child's place.
    Editor,
    /// The session's editor, which runs its shell: an editor's grants, and the shell's watches
    /// and calls (`extension-grant.shell`).
    Shell,
    /// A preview of a block: no sound, and no platform extension.
    Preview,
    /// An editor with no view (an artifact's exporter, a hosted block's component): the platform
    /// extensions, and no sound.
    Headless,
}

/// What an instance is granted beside what it was spawned with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GrantsHeld {
    pub(crate) audio: bool,
    /// Its manifest's extensions, the shell's parts too while `Some(true)`.
    pub(crate) extensions: Option<bool>,
}

/// How the session's block opens in `editor`: as the session's shell, whose instance is granted
/// the shell's part of its extensions, only in one of the editors a session opens in
/// (`SESSION_EDITORS`). The host serves the shell to whichever instance the root grants it, so
/// another type's editor opened for the session's block is an editor like any other.
pub(crate) fn session_kind(editor: uuid::Uuid) -> Kind {
    match be_sdk_manifest::SESSION_EDITORS.contains(&editor) {
        true => Kind::Shell,
        false => Kind::Editor,
    }
}

impl GrantsHeld {
    /// What editors of `kinds` need, together.
    pub(crate) fn of<'a>(kinds: impl Iterator<Item = &'a Kind>) -> Self {
        let kinds: Vec<Kind> = kinds.copied().collect();
        let any = |wanted: &[Kind]| kinds.iter().any(|kind| wanted.contains(kind));
        Self {
            audio: any(&[Kind::Editor, Kind::Shell]),
            extensions: any(&[Kind::Editor, Kind::Shell, Kind::Headless])
                .then(|| any(&[Kind::Shell])),
        }
    }

    /// The grants given (true) and taken back (false) to go from this to `wanted`.
    pub(crate) fn changes(self, wanted: Self, extensions: &[String]) -> Vec<(Grant, bool)> {
        let mut changes = Vec::new();
        if self.audio != wanted.audio {
            changes.push((Grant::Audio, wanted.audio));
        }
        if self.extensions != wanted.extensions {
            for name in extensions {
                changes.push(match wanted.extensions {
                    Some(shell) => (
                        Grant::Extension(ExtensionGrant {
                            name: name.clone(),
                            shell,
                        }),
                        true,
                    ),
                    None => (
                        Grant::Extension(ExtensionGrant {
                            name: name.clone(),
                            shell: false,
                        }),
                        false,
                    ),
                });
            }
        }
        changes
    }
}

/// The editor an app opens once it says hello.
enum Opened {
    /// One the root opened itself, whose host serves it nothing: what it asks of a host is
    /// refused.
    Root(Opening),
    /// Those the root's host opens in it (`Embedded::open_editor`), by the frames that open
    /// each, which the root relays as they are; everything the app then sends under them the
    /// root forwards to the stack's instance (`stack.forward`), and what the stack's instance answers it relays
    /// (`stack.forwarded`).
    Host,
}

/// An app the root spawned and runs as its host. Clones are the same app. It stops when the
/// last clone goes (`Embedding::remove` lets go of the embedding's), or with the root.
#[derive(Clone)]
pub struct Embedded {
    state: Rc<RefCell<State>>,
    /// The instance's `instance` resource's op: the handle the root and its host both know it by.
    instance: u64,
}

struct State {
    instance: Rc<Instance>,
    /// The staged app it runs, by its id.
    app: String,
    /// The platform's extensions its manifest names, which the root grants it and the host serves
    /// (projects/be3/decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md).
    extensions: Vec<String>,
    /// What each editor it has open needs granted (`Kind`).
    kinds: HashMap<EditorInstanceId, Kind>,
    /// What the instance was last granted (`Embedded::regrant`).
    grants: GrantsHeld,
    /// The app's name, once its host opened an editor in it (`open_editor`): the label of the
    /// pane each of its screens' trees hangs under, as be-host labels its own.
    name: Option<String>,
    wire: Wire,
    /// What the app sent from its first present on, kept while the root's host takes presents
    /// in late (`set_drive`, `drive present late`) until the root's next frame hears it first,
    /// so a frame is drawn between the app's layout and its present.
    late: Vec<Heard>,
    /// What the app sent after the frame the root asked of it was answered, while the root's
    /// host has its clock stopped (`Deferred`).
    deferred: Deferred,
    /// The part of its world each of its editors that pans and zooms shows, as the root keeps
    /// its camera (`Embedded::set_view`), which its screens are asked for with
    /// (`screen-request.view-frame`).
    views: HashMap<EditorInstanceId, be_sdk_api::ViewFrame>,
    /// What the app sent while the root's host holds it back (`set_drive`, `drive hold`),
    /// heard in order, after `late`, once the hold ends.
    withheld: Vec<Heard>,
    /// The app's run: its session, pacing, holds and layout. The root holds no answers for a
    /// later poll, so its holds keep only layouts.
    run: Run<()>,
    /// The fonts it is told once it runs.
    fonts: Rc<Fonts>,
    /// The generation of the host's catalog it was told last (`tell_types`): 0 for none.
    told_types: u64,
    /// The frames that open the editors its root's host opened, and whatever else the host sent
    /// it after them, relayed in order once the app says hello: what follows an opening (a
    /// creation's commit) must not reach the app ahead of it.
    opening: Vec<Vec<u8>>,
    /// Whether the app said hello: one that stops after it stopped, one that stops before it
    /// could not start.
    started: bool,
    /// Whether its instance started (`instance.started`): its session starts with the next
    /// frame, which gives it its while to say hello from then.
    loaded: bool,
    /// The frame clock's time it was spawned at, which its load is bounded from (`LOAD_TIMEOUT`).
    spawned: Duration,
    /// What the app answered it painted (`Embedded::paintings`), until taken.
    painted_answer: Option<Vec<u8>>,
    /// Whether the root let go of the app (`Embedding::remove`): it is framed no more, so what
    /// it sends after its last frame was answered waits for a frame that never comes
    /// (`deferred`), and its paintings are not waited for.
    let_go: bool,
    /// The frame clock's time, as the last frame was asked for.
    now: Duration,
    /// The root's frames so far, the pass the app's pacing counts.
    pass: u64,
    /// What each screen showed when the app last painted it.
    painted: HashMap<ScreenId, ScreenPlacement>,
    /// The anchor space each screen was asked with, with the raster it was laid out at, by the
    /// `configure` serial that went with it, as be-host keeps them: a view the app anchored is
    /// moved by how far its view's space moved since the layout that placed it
    /// (be-sdk-app-host's `anchored::anchor_shift`).
    spaces: HashMap<ScreenId, Sent<Option<(be_sdk_api::AnchorSpace, f32)>>>,
    /// The serial of the last `configure` sent, and of the one the app's last layout commit
    /// answered.
    configured: u64,
    laid_serial: u64,
    /// The number of each laid-out screen's latest present, which names each picture of a
    /// preview anew (`Embedded::presented`), drawn from `present_serial`.
    presents: HashMap<ScreenId, u64>,
    /// The presents the app made of all its screens so far: a screen laid out again never
    /// reuses an earlier one's number.
    present_serial: u64,
    /// The screens whose last frame was painted while their view still waited for something it
    /// shows (`presented-frame.loading`).
    loading: HashSet<ScreenId>,
    /// The screen each surface showed when last painted, kept once the screen goes, so the
    /// release of a press on it still reaches the app.
    surfaces: HashMap<u32, ScreenPlacement>,
    /// What each screen asks of its window (its input method's area, its cursor), as its
    /// last layout applied said.
    windows: HashMap<ScreenId, WindowRequests>,
    /// Counts the windows' requests the app's layouts changed, which say when to read them
    /// again (`Embedded::window_changes`).
    window_changes: u64,
    /// The children each of its editors' views placed, as its last layout applied said
    /// (`Embedded::placed`).
    placed: Vec<ChildPlacements>,
    /// Whether what its views placed changed since the root last read it (`Embedded::placed`):
    /// the root owes its host the frame that shows that.
    placing: bool,
    /// What its docks said since the root last read it (`Embedded::take_docks`), in order,
    /// each applied once the children of the commit it came in are.
    docks: Vec<DockMessage>,
    /// What its editors told the shell around them that the root acts on (their menus, asks for
    /// their details, picks from their children's menus, and asks to leave the frame), in order,
    /// until taken (`Embedded::take_told`).
    told: Vec<(EditorInstanceId, ShellMessage)>,
    /// The actions each screen last described (`frame-report.actions`), which the root's
    /// command palette lists.
    actions: HashMap<ScreenId, Vec<be_sdk_api::DescribedAction>>,
    /// The palette an editor of it asked the root to open (`shell-message.open-palette`),
    /// until the root takes it.
    palette_asked: Option<(EditorInstanceId, be_sdk_api::PaletteMode)>,
    /// The screens whose layer has the keyboard, as the root's router last said.
    keyboard: HashSet<ScreenId>,
    /// Itself, for what the root's host answers after (a paste read for one of its screens,
    /// `ask_paste`) to reach it while it runs.
    this: Weak<RefCell<State>>,
    /// Each screen's accessibility tree, as its reports described it while the root's host asks
    /// for the root's (`describing`), grafted into the root's in a document of its own.
    described: HashMap<ScreenId, Graft>,
    /// Whether the app was told to describe its screens, as `describing` said when it last was.
    told_describing: bool,
    /// The editors the person picked from a frame menu of, each with how many of its layout
    /// commits the pick still lets it open the palette (`MENU_PICK_COMMITS`).
    menu_picked: HashMap<EditorInstanceId, u32>,
    /// The block one of its editors began to drag out of itself, until its root carries it.
    drag: Option<DragStart>,
    /// The editors that take the block dragged over them, as they last said.
    accepting: HashSet<EditorInstanceId>,
    /// Whether which of its editors take the block dragged over them changed since the root last
    /// asked it for a frame: the cursor over them changes, which the root owes a frame for.
    restyled: bool,
    /// The size each editor's content wants, as it last told the shell
    /// (`shell-message.intrinsic-size`).
    intrinsics: HashMap<EditorInstanceId, be_lib_geometry::Vec2>,
    /// The editors shown as dialogs that said they answer a dismissal themselves
    /// (`HandlesDismiss`), which a placer's `dismiss-child` is passed to.
    dismissing: HashSet<EditorInstanceId>,
    /// What its editors asked of their cameras (`shell-message.change-view`), in order, until
    /// its root's cameras take it (`Embedded::take_view_changes`).
    view_changes: Vec<(EditorInstanceId, be_sdk_api::ViewChange)>,
    /// Where each of its editors last said its focus is (`shell-message.focused`), which its
    /// root walks down from the session's editor to the block focused (`Children::tell_focus`).
    focus_reports: HashMap<EditorInstanceId, be_sdk_api::shell_types::Focus>,
    /// Its editors that present (`shell-message.present`), which the root shows over the whole
    /// window (`Escaping::presented`), and those it closed, whose word no longer counts.
    presenting: Presenting,
    /// The focus its root last told its host as its shell's (`Embedded::tell_focus`).
    focus_told: Option<be_sdk_api::shell_types::Focus>,
    /// The screens showing a bar of a joined dock (`Embedded::note_bar`), which hold no content
    /// and are named no pane.
    bars: HashSet<ScreenId>,
    /// Where each screen holds its editor's content, as its last layout's frame report said:
    /// none for a view that holds none (a dock bar of its tools).
    contents: HashMap<ScreenId, Option<Insets>>,
    /// Where each screen's overlays take input (its floating chrome, dock bars), in its points,
    /// as its last layout's frame report said (`frame-report.floating`).
    floats: HashMap<ScreenId, Vec<Rect>>,
    /// What each screen's overlays paint, less its marks, in its points, as its last layout's
    /// frame report said (`frame-report.floating-painted`): drawn over the windows it opens.
    overlays: HashMap<ScreenId, Vec<Rect>>,
    /// Where each screen takes a press while modifiers are held, ahead of the children it
    /// places, in its points, as its last layout's frame report said (`frame-report.claims`).
    claims: HashMap<ScreenId, Vec<be_sdk_api::PressClaim>>,
    /// The view each screen's editor was handed when it last laid the screen out, in its points
    /// (`frame-report.laid-view`).
    laid_views: HashMap<ScreenId, (Rect, f32)>,
    /// The opaque color each screen's view is cleared to, as its last report said
    /// (`frame-report.backdrop`), and that of the last report of a view it does not anchor, which
    /// backs a screen not reported yet (`Embedded::backdrop`), as be-host backs it.
    backdrops: HashMap<ScreenId, Option<Color>>,
    last_backdrop: Option<Color>,
    /// The room each screen asked for to fit its content (`screen-request.fit`) used, in its
    /// points, as its layouts said (`layout-commit.sizes`).
    used: HashMap<ScreenId, Vec2>,
    /// How each view the app anchored hangs (`frame-report.anchored`), by the screen it opened
    /// for it, as its last layout's report said: it closes once a layout no longer lists it.
    anchored: HashMap<ScreenId, Hanging>,
    /// The screens the root asks for (`Embedded::show`), without the windows it floats.
    asked: Vec<ScreenRequest>,
    /// The windows the app opened from a screen asked with windows, which the root floats
    /// (`floating`), bottom first: each asked for besides `asked`.
    floating: Vec<Floating>,
    /// The last press on one of those windows, which a move or resize it asks for starts from.
    pressed: Option<floating::Pressed>,
    /// The move or resize of one of them under way, which follows the main window's pointer
    /// until it is released (`Embedded::follow_held`).
    held: Option<floating::Held>,
    /// Whether it runs with no editor open in it, waiting to stop or to be used again
    /// (`set_idle`).
    idle: bool,
    /// The band a window moved past where its grip can be reached is pulled on, and springs
    /// back on once let go.
    spring: floating::Sprung,
    /// Where each screen keeps the windows opened from it, as its last layout's frame report
    /// said (`frame-report.work-area`).
    work_areas: HashMap<ScreenId, Insets>,
    /// Where the pointer last was in the root's main window, in its points
    /// (`Embedded::note_pointer`): where one of them opened at the pointer opens.
    pointer: Pos2,
    /// Why the app stopped, once it did: it is asked for nothing again.
    failure: Option<String>,
    /// The frames waiting for the app to say hello or present.
    waiting: Vec<Waker>,
    /// Stops the task hearing the app once the state goes.
    stop: Rc<Stop>,
}

/// Tells the task hearing an app that its last `Embedded` went, so it lets go of the instance,
/// which stops it, even while the app sends nothing.
#[derive(Default)]
struct Stop {
    stopped: Cell<bool>,
    waker: RefCell<Option<Waker>>,
}

impl Drop for State {
    fn drop(&mut self) {
        // The app stops with it: the stack lets go of the editors it opened there.
        if let Some(stack) = crate::stack::reach() {
            stack.let_go(self.instance.op());
        }
        self.stop.stopped.set(true);
        if let Some(waker) = self.stop.waker.take() {
            waker.wake();
        }
    }
}

/// A screen an app shows, as a Running Apps panel lists it (`Embedded::screens_shown`).
#[derive(Clone, Debug, PartialEq)]
pub struct ScreenShown {
    pub editor: EditorInstanceId,
    pub view: ViewId,
    pub screen: ScreenId,
    /// Its size in points, as it was asked for.
    pub logical: be_lib_geometry::Vec2,
    pub scale_factor: f32,
    /// The room a screen sized to its content used, in points.
    pub used: Option<Vec2>,
    /// The size in pixels it was last painted at, once it was.
    pub painted: Option<(u32, u32)>,
    /// The surface it was last painted on and that present's number among the app's.
    pub presented: Option<(u32, u64)>,
    /// Whether that painting still waited for something it shows.
    pub loading: bool,
}

impl Embedded {
    /// Spawns `spawn`'s app at the frame clock's `now` and opens its editor once it says hello.
    /// Call it on the root's executor, from a frame or an input: the app is heard by a task of
    /// its own there.
    pub fn spawn(spawn: Spawn, now: Duration) -> Self {
        let app = spawn.app.clone();
        // An app spawned by its id alone (a test root's) is granted no extension: `spawn_block`
        // grants those `editor-of` names.
        let instance = instance(spawn.app, spawn.module);
        Self::start(
            instance,
            app,
            Vec::new(),
            Opened::Root(spawn.opening),
            spawn.screens,
            spawn.surface,
            spawn.fonts,
            now,
        )
    }

    /// Runs the app that edits `spawn`'s block, as the stack's instance names it (`stack.editor-of`),
    /// and has the stack's instance open the block's editor in it (`stack.open-editor`), which it serves from
    /// then on. The app is the children's pool's (`children::reserve_app`): the children the
    /// editor places that the same staged app edits run in it too, and it stops once neither
    /// holds it (`release_pooled`). Call it on the root's executor at the frame clock's `now`; it
    /// answers once the host did, or with why the host would not.
    pub async fn spawn_block(spawn: BlockSpawn, now: Duration) -> Result<Hosted, SpawnFailure> {
        let editor =
            crate::stack::reached(|stack| stack.editor_of(Shown::Block(spawn.shown.clone())))
                .await
                .map_err(|error| {
                    format!("the host did not answer which app edits the block: {error}")
                })
                .and_then(|editor| editor)
                .map_err(|why| SpawnFailure { name: None, why })?;
        let name = editor.name;
        let preview = editor.preview;
        let pan_and_zoom = editor.pan_and_zoom;
        let pan = editor.pan;
        let hosts_windows = editor.hosts_windows;
        let shows = editor.editor;
        let app = crate::children::reserve_app(
            editor.app,
            editor.module,
            editor.extensions,
            &crate::children::SpawnWith {
                surface: spawn.surface,
                fonts: spawn.fonts,
                now,
            },
        );
        let editor = match app
            .open_editor(
                Shown::Block(spawn.shown),
                session_kind(uuid::Uuid::from_bytes(shows)),
            )
            .await
        {
            Ok(editor) => editor,
            Err(why) => {
                crate::children::release_app(&app);
                return Err(SpawnFailure {
                    name: Some(name.clone()),
                    why,
                });
            }
        };
        app.show_editor(editor, (spawn.screens)(editor));
        Ok(Hosted {
            app,
            editor,
            name,
            preview,
            pan_and_zoom,
            pan,
            shows,
            hosts_windows,
        })
    }

    /// Spawns the staged app `app`'s entry point `module` at the frame clock's `now`, to run
    /// the editors its root's host opens in it (`open_editor`), asked for no screens yet. Call it
    /// on the root's executor.
    pub fn spawn_app(
        app: String,
        module: String,
        extensions: Vec<String>,
        surface: SurfaceSpec,
        fonts: Rc<Fonts>,
        now: Duration,
    ) -> Self {
        Self::start(
            instance(app.clone(), module),
            app,
            extensions,
            Opened::Host,
            Vec::new(),
            surface,
            fonts,
            now,
        )
    }

    /// Has the stack's instance open `shown`'s editor in this app (`stack.open-editor`), which must
    /// run the app that edits it, and serve it from then on: the editor's instance, once the
    /// frames that open it are on their way to the app, or why the host would not.
    pub async fn open_editor(&self, shown: Shown, kind: Kind) -> Result<EditorInstanceId, String> {
        let opened = crate::stack::reached(|stack| stack.open_editor(self.instance, shown))
            .await
            .map_err(|error| format!("the host did not open the block's editor: {error}"))
            .and_then(|opened| opened)?;
        let editor = EditorInstanceId(opened.editor);
        // Granted what it needs before the frames that open it reach the app.
        self.state.borrow_mut().kinds.insert(editor, kind);
        self.regrant();
        let mut state = self.state.borrow_mut();
        if let Some(failure) = &state.failure {
            return Err(failure.clone());
        }
        state.name = Some(opened.name);
        // Before the hello the frames wait with the rest that open its editors.
        state.relay(opened.frames);
        Ok(editor)
    }

    /// Has the stack open the headless editor `key` (`be3:stack`'s `open-headless`) in this
    /// app, which it serves from then on with no view: its instance, once the frames that open
    /// it are on their way to the app, or why the stack would not.
    pub async fn open_headless(&self, key: u64) -> Result<EditorInstanceId, String> {
        let opened = crate::stack::reached(|stack| stack.open_headless(self.instance, key))
            .await
            .map_err(|error| format!("the stack did not open the headless editor: {error}"))
            .and_then(|opened| opened)?;
        let editor = EditorInstanceId(opened.editor);
        self.state.borrow_mut().kinds.insert(editor, Kind::Headless);
        self.regrant();
        let mut state = self.state.borrow_mut();
        if let Some(failure) = &state.failure {
            return Err(failure.clone());
        }
        state.name = Some(opened.name);
        state.relay(opened.frames);
        Ok(editor)
    }

    /// Keeps the instance granted the union of what its open editors need (`Kind`), limited to
    /// the extensions its manifest names: what an editor that opened brings is granted, and what
    /// no editor still open needs is taken back
    /// (projects/be3/decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md, "Required").
    /// A host that cannot change what a running instance holds (the web, for now) keeps what it
    /// was granted at spawn.
    fn regrant(&self) {
        let (instance, changes) = {
            let mut state = self.state.borrow_mut();
            let kinds = state.kinds.values();
            let wanted = GrantsHeld::of(kinds);
            let held = std::mem::replace(&mut state.grants, wanted);
            (
                Rc::clone(&state.instance),
                held.changes(wanted, &state.extensions),
            )
        };
        for (grant, given) in changes {
            let instance = Rc::clone(&instance);
            be_wasm_ops::guest::spawn(async move {
                // One refused is one the host cannot change while the app runs.
                let _ = match given {
                    true => instance.grant(grant).await,
                    false => instance.revoke(grant).await,
                };
            });
        }
    }

    /// Asks the app for `screens` of its editor `editor` in place of those of it it was asked
    /// for, keeping its other editors' (`show`).
    pub fn show_editor(&self, editor: EditorInstanceId, screens: Vec<ScreenRequest>) {
        self.show(with_editors_screens(self.screens(), editor, screens));
    }

    /// Tells the stack's instance what its editor `editor` was told as the shell would hear it
    /// (`stack.tell-shell`): a dialog's pick or answer, or the creation its placer committed.
    pub(crate) fn tell_shell(&self, editor: EditorInstanceId, messages: Vec<ShellMessage>) {
        let op = self.state.borrow().instance.op();
        let told = crate::stack::reached(|stack| {
            stack.tell_shell(op, editor.0, be_wasm_ops::encode(&messages))
        });
        be_wasm_ops::guest::spawn(async move {
            // A host that stopped answering stops the root too.
            let _ = told.await;
        });
    }

    /// Closes its editor `editor`: the app is asked for none of its screens, and the stack's instance
    /// stops serving it and closes it in the app (`stack.close-editor`). The app keeps running
    /// its other editors.
    pub fn close_editor(&self, editor: EditorInstanceId) {
        self.show_editor(editor, Vec::new());
        {
            // One that presented presents no more, which no host is told: it is gone, and what
            // it says from now on is not heard (`hear_tell`), so what it said before is
            // forgotten with it.
            let mut state = self.state.borrow_mut();
            state.presenting.close(editor);
            state.views.remove(&editor);
            state.dismissing.remove(&editor);
            state.intrinsics.remove(&editor);
            state.accepting.remove(&editor);
            state.focus_reports.remove(&editor);
            state.menu_picked.remove(&editor);
            state.kinds.remove(&editor);
        }
        if self.state.borrow().failure.is_some() {
            return;
        }
        self.regrant();
        let closed = crate::stack::reached(|stack| stack.close_editor(self.instance, editor.0));
        be_wasm_ops::guest::spawn(async move {
            // A host that stopped answering stops the root too.
            let _ = closed.await;
        });
    }

    /// Asks the app for `screens` in place of those it was asked for, as when the window it
    /// shows in is resized: at once once it runs, else with the rest it is sent once it says
    /// hello.
    /// The windows the app opened that the root floats are asked for besides them.
    pub fn show(&self, screens: Vec<ScreenRequest>) {
        let mut state = self.state.borrow_mut();
        if state.failure.is_some() {
            return;
        }
        let floating: Vec<ScreenId> = state.floating.iter().map(|window| window.screen).collect();
        state.asked = screens
            .into_iter()
            .filter(|screen| !floating.contains(&screen.screen))
            .collect();
        state.ask_screens();
    }

    /// Sets the part of its world the editor `editor`, which pans and zooms, shows: its view's
    /// rect and the scale it shows its world at, as the root keeps its camera. Its screens are
    /// asked for with it (`screen-request.view-frame`): next time they are, or at once if
    /// `now`, as be-host's runtime asks for them, so the app lays the view out against the
    /// content its frame shows.
    pub(crate) fn set_view(
        &self,
        editor: EditorInstanceId,
        view: be_sdk_api::ViewFrame,
        now: bool,
    ) {
        let mut state = self.state.borrow_mut();
        state.views.insert(editor, view);
        if now {
            state.ask_moved();
        }
    }

    /// Notes where the pointer is in the root's main window, in its points.
    pub(crate) fn note_pointer(&self, at: Pos2) {
        self.state.borrow_mut().pointer = at;
    }

    /// Whether one of the windows it opened that the root floats is being moved or resized.
    pub(crate) fn holds(&self) -> bool {
        self.state.borrow().held.is_some()
    }

    /// Follows the move or resize of one of its windows under way with the main window's
    /// `input`, as be-host's desktop does: the window follows the pointer, which nothing else
    /// hears meanwhile, until it is released, which the app hears. Answers whether the root
    /// takes `input` itself.
    pub(crate) fn follow_held(&self, input: &Input) -> bool {
        let mut state = self.state.borrow_mut();
        let Some(held) = state.held else {
            return false;
        };
        // Only the pointer that pressed it, a mouse, a finger or a pen, as be-host's desktop
        // follows a gesture's own pointer: another's input goes where it would have.
        if !held.follows(input) {
            return false;
        }
        match input {
            Input::PointerMoved(at)
            | Input::Touch {
                phase: TouchPhase::Move,
                pos: at,
                ..
            }
            | Input::Pen {
                phase: PenPhase::Move,
                pos: at,
                ..
            } => {
                let areas = state.window_areas();
                let now = state.now;
                let state = &mut *state;
                if floating::drag(
                    &mut state.floating,
                    held,
                    *at,
                    &mut state.spring,
                    &areas,
                    now,
                ) {
                    state.ask_moved();
                    state.wake();
                }
                true
            }
            // Released, a window moved springs back from where it was let go, and is then kept
            // within its work area again; a move or resize asked for later starts from a press
            // of its own.
            input if ends(input) => {
                state.held = None;
                state.pressed = None;
                let now = state.now;
                state.spring.release(now);
                state.ask_screens();
                state.wake();
                false
            }
            _ => false,
        }
    }

    /// The windows the app opened that the root floats, bottom first: each the screen it is
    /// asked for, and the layer showing it where it floats, in the window's points, once the app
    /// painted it.
    pub fn window_layers(&self) -> Vec<(ScreenRequest, Layer)> {
        let floating = self.state.borrow().floating.clone();
        floating
            .iter()
            .filter_map(|window| {
                Some((
                    window.request(),
                    self.layer(window.screen, window.rect.min)?,
                ))
            })
            .collect()
    }

    /// The layers of the windows it opened that ask for the keyboard
    /// (`window-requests.wants-keyboard`), as its last layouts said, bottom first.
    pub fn windows_wanting_keyboard(&self) -> Vec<LayerId> {
        let screens: Vec<ScreenId> = self
            .state
            .borrow()
            .floating
            .iter()
            .map(|window| window.screen)
            .collect();
        screens
            .into_iter()
            .filter(|screen| {
                self.screen_window(*screen)
                    .is_some_and(|(_, requests)| requests.wants_keyboard)
            })
            .map(|screen| self.layer_id(screen))
            .collect()
    }

    /// What the app paints its screens with now, as it answers a host's `paintings` for its
    /// tests (be-sdk-api's `ScreenPaintings`, encoded): none for an app that does not run, or
    /// that the root let go of, even while it waits for the answer (`let_go`).
    pub async fn paintings(&self) -> Option<Vec<u8>> {
        {
            let mut state = self.state.borrow_mut();
            if state.failure.is_some() || state.let_go || !state.run.session.running() {
                return None;
            }
            state.painted_answer = None;
            state.wire.app_call(AppCall::Paintings);
            state.flush();
        }
        std::future::poll_fn(|context| {
            let mut state = self.state.borrow_mut();
            if let Some(painted) = state.painted_answer.take() {
                return Poll::Ready(Some(painted));
            }
            if state.failure.is_some() || state.let_go {
                return Poll::Ready(None);
            }
            if !state
                .waiting
                .iter()
                .any(|waker| waker.will_wake(context.waker()))
            {
                state.waiting.push(context.waker().clone());
            }
            Poll::Pending
        })
        .await
    }

    /// The root let go of the app: it is framed no more, and stops once nothing holds it. What
    /// still waits for its paintings hears none: they would come only with its next frame
    /// while the clock is stopped (`Deferred`).
    /// Marks it idle, kept running with no editor open in it until the root stops it
    /// (`children::stop_idle_apps`): asked for no screens, it wants no frame and owes the root
    /// nothing, whatever it lays out or places meanwhile.
    pub(crate) fn set_idle(&self, idle: bool) {
        self.state.borrow_mut().idle = idle;
    }

    pub(crate) fn let_go(&self) {
        let mut state = self.state.borrow_mut();
        state.let_go = true;
        state.wake();
    }

    /// Whether the app said hello: one that stops after it stopped, one that stops before it
    /// could not start.
    pub fn started(&self) -> bool {
        self.state.borrow().started
    }

    fn start(
        instance: Rc<Instance>,
        app: String,
        extensions: Vec<String>,
        opened: Opened,
        screens: Vec<ScreenRequest>,
        surface: SurfaceSpec,
        fonts: Rc<Fonts>,
        now: Duration,
    ) -> Self {
        // Its session starts once the instance did (`hear`): how long the host takes to load and
        // link its module is not the app's to answer for, as be-host-runtime starts an app's once
        // its backend is ready.
        let mut run = Run::new(Session::new(HOST_NAME, Some(surface)), false, preferences());
        run.screens.clone_from(&screens);
        let hosted = matches!(opened, Opened::Host);
        let open = match opened {
            Opened::Root(opening) => Some(Outbound::Open(Box::new(opening))),
            Opened::Host => None,
        };
        // Held until the hello: the session does not run yet.
        let _ = run.queue(open.into_iter().chain([AppCall::Screens(screens).into()]));
        run.pacing.need();
        let handle = instance.op();
        let stop = Rc::new(Stop::default());
        let state = Rc::new(RefCell::new(State {
            instance: Rc::clone(&instance),
            app,
            extensions,
            kinds: HashMap::default(),
            grants: GrantsHeld {
                audio: true,
                extensions: None,
            },
            name: None,
            wire: Wire::default(),
            late: Vec::new(),
            deferred: Deferred::default(),
            views: HashMap::default(),
            withheld: Vec::new(),
            run,
            fonts,
            told_types: 0,
            opening: Vec::new(),
            started: false,
            loaded: false,
            spawned: now,
            painted_answer: None,
            let_go: false,
            now,
            pass: 0,
            painted: HashMap::default(),
            spaces: HashMap::default(),
            configured: 0,
            laid_serial: 0,
            presents: HashMap::default(),
            present_serial: 0,
            loading: HashSet::default(),
            surfaces: HashMap::default(),
            windows: HashMap::default(),
            window_changes: 0,
            placed: Vec::new(),
            placing: false,
            docks: Vec::new(),
            told: Vec::new(),
            actions: HashMap::default(),
            palette_asked: None,
            keyboard: HashSet::default(),
            this: Weak::new(),
            described: HashMap::default(),
            told_describing: false,
            menu_picked: HashMap::default(),
            drag: None,
            accepting: HashSet::default(),
            restyled: false,
            intrinsics: HashMap::default(),
            dismissing: HashSet::default(),
            view_changes: Vec::new(),
            focus_reports: HashMap::default(),
            presenting: Presenting::default(),
            focus_told: None,
            bars: HashSet::default(),
            contents: HashMap::default(),
            floats: HashMap::default(),
            overlays: HashMap::default(),
            claims: HashMap::default(),
            laid_views: HashMap::default(),
            backdrops: HashMap::default(),
            last_backdrop: None,
            used: HashMap::default(),
            anchored: HashMap::default(),
            asked: Vec::new(),
            floating: Vec::new(),
            pressed: None,
            held: None,
            spring: floating::Sprung::default(),
            idle: false,
            pointer: Pos2::ZERO,
            work_areas: HashMap::default(),
            failure: None,
            waiting: Vec::new(),
            stop: Rc::clone(&stop),
        }));
        state.borrow_mut().this = Rc::downgrade(&state);
        if hosted {
            relay_to(handle, &state);
        }
        tell_types_to(&state);
        be_wasm_ops::guest::spawn(hear(Rc::downgrade(&state), instance, stop));
        Self {
            state,
            instance: handle,
        }
    }

    /// The id of the layer that shows its screen `screen` (`layer`), painted or not.
    pub fn layer_id(&self, screen: ScreenId) -> LayerId {
        screen_layer(self.instance, screen)
    }

    /// The children its editors' views placed, each view's as its last layout applied said:
    /// what a root shows of them is its own (`Children`).
    pub fn placed(&self) -> Vec<ChildPlacements> {
        let mut state = self.state.borrow_mut();
        state.placing = false;
        state.placed.clone()
    }

    /// What its editors' docks said since the last call, in order (be-sdk-api's `DockMessage`):
    /// what a root's docks hear of the app (`Children`), once it took in what it placed with
    /// them.
    pub fn take_docks(&self) -> Vec<DockMessage> {
        std::mem::take(&mut self.state.borrow_mut().docks)
    }

    /// The block one of its editors began to drag out of itself since the last call, if any.
    pub(crate) fn take_drag(&self) -> Option<DragStart> {
        self.state.borrow_mut().drag.take()
    }

    /// Whether its editor `editor` takes the block dragged over it, as it last said; forgotten
    /// once that drag left it or was dropped (`end_drag`).
    pub(crate) fn accepts(&self, editor: EditorInstanceId) -> bool {
        self.state.borrow().accepting.contains(&editor)
    }

    /// Forgets whether `editor` takes a block, once the drag over it left or was dropped, as
    /// be-host does.
    pub(crate) fn end_drag(&self, editor: EditorInstanceId) {
        self.state.borrow_mut().accepting.remove(&editor);
    }

    /// The view a block dragged over the point `local` of its surface `surface` (in the
    /// surface's pixels) is over: the editor, the view and the point in the view's points, when
    /// that view holds its editor's content (its main view, or a view of its dock framed for
    /// it), the only one that takes a drag, as under be-host. None over a preview or a bar.
    pub(crate) fn drop_site(
        &self,
        surface: u32,
        local: Pos2,
    ) -> Option<(EditorInstanceId, be_sdk_api::ViewId, Pos2)> {
        let state = self.state.borrow();
        let placement = state
            .painted
            .values()
            .find(|placement| placement.surface == surface)?;
        let request = state
            .run
            .screens
            .iter()
            .find(|screen| screen.screen == placement.screen)?;
        let content = request.view == be_sdk_api::ViewId::MAIN
            || (request.placement == be_sdk_api::ViewPlacement::Dock && request.frame.is_some());
        if !content {
            return None;
        }
        let points = 1.0 / raster(placement);
        Some((
            request.instance,
            request.view,
            pos2(local.x * points, local.y * points),
        ))
    }

    /// The program window `editor` placed as its child `child` (`ChildContent::Window`), if it
    /// placed one so.
    pub(crate) fn placed_window(
        &self,
        editor: EditorInstanceId,
        child: be_sdk_api::ChildId,
    ) -> Option<u64> {
        let state = self.state.borrow();
        let placements = state
            .placed
            .iter()
            .find(|placements| placements.instance == editor)?;
        placements.children.iter().find_map(|placed| {
            match (placed.child == child, &placed.content) {
                (true, be_sdk_api::ChildContent::Window(window)) => Some(window.0),
                _ => None,
            }
        })
    }

    /// What its editors told the shell around them that the root acts on since the last call, in
    /// order: each editor's menus, asks for its details, picks from its children's menus, closes
    /// of their children, and asks to leave the frame it takes.
    pub fn take_told(&self) -> Vec<(EditorInstanceId, ShellMessage)> {
        std::mem::take(&mut self.state.borrow_mut().told)
    }

    /// The creations its editors committed (`commit-child`) since the last call, in order, taken
    /// from what they told (`take_told`) ahead of the rest.
    pub fn take_commits(&self) -> Vec<(EditorInstanceId, ChildCreation)> {
        let mut state = self.state.borrow_mut();
        let mut commits = Vec::new();
        state.told.retain(|(editor, message)| match message {
            ShellMessage::CommitChild(creation) => {
                commits.push((*editor, creation.clone()));
                false
            }
            _ => true,
        });
        commits
    }

    /// The room its screen `screen`, asked for to fit its content (`screen-request.fit`), used,
    /// in its points, as its last layout said.
    pub fn used(&self, screen: ScreenId) -> Option<Vec2> {
        self.state.borrow().used.get(&screen).copied()
    }

    /// Whether `editor`, shown as a dialog, said it answers a dismissal itself
    /// (`HandlesDismiss`).
    pub(crate) fn handles_dismiss(&self, editor: EditorInstanceId) -> bool {
        self.state.borrow().dismissing.contains(&editor)
    }

    /// The size its editor `editor`'s content wants, as it last told the shell.
    pub fn intrinsic(&self, editor: EditorInstanceId) -> Option<be_lib_geometry::Vec2> {
        self.state.borrow().intrinsics.get(&editor).copied()
    }

    /// Where its screen `screen` holds its editor's content, in the screen's points, as its last
    /// layout said: none for a view that holds none, or one not laid out yet.
    pub fn content(&self, screen: ScreenId) -> Option<Insets> {
        self.state.borrow().contents.get(&screen).copied().flatten()
    }

    /// Whether its screen `screen` holds its editor's content: its last layout said where, or
    /// none was laid out yet, as be-host's camera reads `HostFrame::holds_content`. A
    /// pan-and-zoom editor is handed a view only on one that does.
    pub(crate) fn holds_content(&self, screen: ScreenId) -> bool {
        self.state
            .borrow()
            .contents
            .get(&screen)
            .is_none_or(Option::is_some)
    }

    /// Where its screen `screen`'s overlays take input (its floating chrome), in the screen's
    /// points, as its last layout said: a camera takes no gesture over them.
    pub fn floating(&self, screen: ScreenId) -> Vec<Rect> {
        self.state
            .borrow()
            .floats
            .get(&screen)
            .cloned()
            .unwrap_or_default()
    }

    /// Its screen `screen`'s overlays (its dock's bars, its panels) drawn again over the windows
    /// it opens, as be-host draws a view's overlays over its windows and its marks under them
    /// (`frame-report.floating-painted`): `base`, the screen's layer, clipped to each. Each takes
    /// presses where it shows, but for the holes the children under it show through, so a press
    /// on a bar a window is carried over reaches the screen; it leaves the keyboard where it is.
    pub fn overlay_layers(&self, screen: ScreenId, base: &Layer) -> Vec<Layer> {
        let state = self.state.borrow();
        let Some(placement) = state.painted.get(&screen) else {
            return Vec::new();
        };
        let raster = raster(placement);
        state
            .overlays
            .get(&screen)
            .into_iter()
            .flatten()
            .enumerate()
            .filter_map(|(at, painted)| {
                let clip = painted.scaled(raster).intersect(base.clip);
                clip.is_positive().then(|| Layer {
                    id: overlay_layer(base.id, at),
                    clip,
                    // Its holes, where the children placed under it show, stay the children's.
                    input: LayerInput {
                        focuses: false,
                        placer: None,
                        claims: Vec::new(),
                        ..base.input.clone()
                    },
                    ..base.clone()
                })
            })
            .collect()
    }

    /// The view the editor was handed when it last laid out the screen its surface `surface`
    /// shows, in the screen's points (`frame-report.laid-view`).
    pub fn laid_view_on(&self, surface: u32) -> Option<Rect> {
        let state = self.state.borrow();
        let screen = state.surfaces.get(&surface)?.screen;
        state.laid_views.get(&screen).map(|(view, _)| *view)
    }

    /// The view, with its scale, the editor was handed when it last laid out its screen
    /// `screen` (`frame-report.laid-view`).
    pub fn laid_view(&self, screen: ScreenId) -> Option<(Rect, f32)> {
        self.state.borrow().laid_views.get(&screen).copied()
    }

    /// Each screen it was asked for last as it shows now, as be-host's Running Apps panel listed
    /// a runtime's: its size and scale, and what it last painted where.
    pub fn screens_shown(&self) -> Vec<ScreenShown> {
        self.screens()
            .into_iter()
            .map(|request| ScreenShown {
                editor: request.instance,
                view: request.view,
                screen: request.screen,
                logical: request.metrics.logical,
                scale_factor: request.metrics.scale_factor,
                used: self.used(request.screen),
                painted: self.painted_size(request.screen),
                presented: self.presented(request.screen),
                loading: self.loading(request.screen),
            })
            .collect()
    }

    /// The screens it was asked for last.
    pub fn screens(&self) -> Vec<ScreenRequest> {
        self.state.borrow().run.screens.clone()
    }

    /// The instance's handle, which a layer naming one of its surfaces carries
    /// (`Surface::Screen`'s `instance`) and the root's host resolves.
    pub fn instance(&self) -> u64 {
        self.instance
    }

    /// Hands the stack's instance what the app sent it and the root holds still
    /// (`stack.forward`), unless drive holds the app: a call of the stack's made after this
    /// reaches it after them, as calls go out in the order they are made. What the root asks
    /// before counting what is unsaved (a close) calls it first.
    pub fn forward_held(&self) {
        let mut state = self.state.borrow_mut();
        if !state.held() {
            state.forward();
        }
    }

    /// Why the app stopped, if it did.
    pub fn failure(&self) -> Option<String> {
        self.state.borrow().failure.clone()
    }

    /// The staged app it runs, by its id (`be3.workspace-ui`).
    pub fn app(&self) -> String {
        self.state.borrow().app.clone()
    }

    /// The app's name in words, once its host opened an editor in it (`open_editor`).
    pub fn name(&self) -> Option<String> {
        self.state.borrow().name.clone()
    }

    /// Stops the app, for `why`, as be-host's Running Apps panel kills or crashes one of its
    /// own: it is let go of at once, and stopped for `why` from then on (`failure`).
    pub fn stop(&self, why: String) {
        stop(&self.state, why);
    }

    /// Asks the app for a frame for the frame clock's `now`, if its pacing says one is due, and
    /// answers once it presented, or at once when none is due. A frame asked for earlier and not
    /// yet presented is waited for instead. Before the app says hello it waits for that first.
    /// The root races it against its deadline: dropped, the frame asked for is still taken in
    /// when the app presents it.
    pub async fn frame(&self, now: Duration) {
        {
            let mut state = self.state.borrow_mut();
            state.now = now;
            state.pass += 1;
            // The frame asked for now shows the cursor as it is.
            state.restyled = false;
            // What came after its last frame was answered while the clock is stopped is taken in
            // first, in the order it came (`receive`); an app that stopped acts on none of it.
            let deferred = state.deferred.next_frame();
            if !deferred.is_empty() && state.failure.is_none() {
                state.receive(deferred);
            }
            if state.loaded && *state.run.session.state() == SessionState::Idle {
                state.run.session.start(millis(now));
            } else if !state.loaded
                && state.failure.is_none()
                && now.saturating_sub(state.spawned) >= LOAD_TIMEOUT
            {
                state.fail(format!("its module did not load within {LOAD_TIMEOUT:?}"));
            }
            state.run.session.tick(millis(now));
            // What a late present or a hold kept is heard as the frame starts, after what it
            // asked its host meanwhile goes on.
            if !state.held() {
                state.forward();
            }
            state.take_in(Vec::new(), false);
            state.spring_back();
            state.failed_session();
            state.flush();
            // Asked to describe its screens while the root's host asks for the root's tree, and
            // told the person's preferences as they change.
            let telling =
                state.told_describing != describing() || state.run.preferences() != preferences();
            if state.run.session.running() && telling {
                state.tell();
                state.run.pacing.need();
                if !describing() {
                    state.described.clear();
                }
            }
        }
        // Asked once the session runs, and again while the app has yet to take in its input.
        let mut asked = None;
        std::future::poll_fn(|context| {
            let mut state = self.state.borrow_mut();
            if state.failure.is_some() {
                return Poll::Ready(());
            }
            if state.run.session.running() {
                if matches!(asked, None | Some(Ask::AfterInput)) {
                    asked = Some(state.ask());
                }
                // Held back, or its present kept for the next frame, it is not waited for.
                if state.held() || !state.late.is_empty() {
                    state.deferred.answered(clock_stopped());
                    return Poll::Ready(());
                }
                // The pacing says whether a frame is in flight, this one's or an earlier one's
                // (asked again past `FRAME_TIMEOUT`).
                if asked != Some(Ask::AfterInput) && !state.run.pacing.in_flight() {
                    state.deferred.answered(clock_stopped());
                    return Poll::Ready(());
                }
            }
            if !state
                .waiting
                .iter()
                .any(|waker| waker.will_wake(context.waker()))
            {
                state.waiting.push(context.waker().clone());
            }
            Poll::Pending
        })
        .await;
    }

    /// The frame clock's time the app wants its next frame drawn for, and whether it owes the
    /// root something now (`Wants`), as of the last frame: at once and owed while what it
    /// placed changed and the root has yet to read it (`placed`). None and nothing once it
    /// stopped.
    pub fn wants(&self) -> Wants {
        let state = self.state.borrow();
        // Held back, it counts as settled until the hold ends; idle, it shows nothing.
        if state.failure.is_some() || state.held() || state.idle {
            return Wants::default();
        }
        let mut wants = wants(
            state.run.session.state(),
            state.draws(),
            &state.run.pacing,
            state.now,
        );
        // A window springing back is stepped a frame later, as an animation asks for frames.
        if state.spring.moving() {
            let springing = state.now.saturating_add(SPRING_FRAME);
            wants.next = Some(wants.next.map_or(springing, |next| next.min(springing)));
        }
        match state.read_owed().is_empty() {
            true => Wants {
                // What it owes is what `owes` words, so the two agree.
                owed: !state.owes().is_empty(),
                ..wants
            },
            false => Wants {
                next: Some(state.now),
                owed: true,
            },
        }
    }

    /// What the app owes the root now, each in words, as be-host words what its own apps owe
    /// it (drive's `state`): empty when `wants` owes nothing.
    pub fn owes(&self) -> Vec<&'static str> {
        self.state.borrow().owes()
    }

    /// The surface its screen `screen` was last painted on, and the number of that present among
    /// all the app's, once it was: what a picture of a preview names (be-sdk-root's `Children`).
    pub fn presented(&self, screen: ScreenId) -> Option<(u32, u64)> {
        let state = self.state.borrow();
        let surface = state.painted.get(&screen)?.surface;
        Some((
            surface,
            state.presents.get(&screen).copied().unwrap_or_default(),
        ))
    }

    /// The size in pixels its screen `screen` was last painted at, once it was.
    pub fn painted_size(&self, screen: ScreenId) -> Option<(u32, u32)> {
        let state = self.state.borrow();
        let painted = state.painted.get(&screen)?;
        Some((painted.width, painted.height))
    }

    /// Whether its screen `screen` was last painted while its view still waited for something
    /// it shows: a picture of it to keep (a thumbnail) waits for a frame that did not.
    pub fn loading(&self, screen: ScreenId) -> bool {
        self.state.borrow().loading.contains(&screen)
    }

    /// The layer showing `screen` with its top left at `origin` in its window's points, once
    /// the app painted it: the surface it painted, by handle, scaled from its pixels to the
    /// screen's points. Its id is the same every frame for the same instance and screen.
    pub fn layer(&self, screen: ScreenId, origin: Pos2) -> Option<Layer> {
        self.state.borrow().layer(self.instance, screen, origin)
    }

    /// The opaque color the view on `screen` is cleared to, which the root fills the view's laid
    /// box with under it (be-host's `Backdrop`), so the room it grew into shows that color, not
    /// what is behind it, until the app draws there: as its last report said, or before it
    /// reported, as the app's last report of a view it does not anchor said. None for a view
    /// that shows what is behind it.
    pub fn backdrop(&self, screen: ScreenId) -> Option<Color> {
        let state = self.state.borrow();
        match state.backdrops.get(&screen) {
            Some(backdrop) => backdrop.clone(),
            None => state.last_backdrop.clone(),
        }
    }

    /// The layers of the last frames it keeps of views its layout left out that the root may
    /// show again (`State::keeps`), and of the views its layout still places, each painted, not
    /// shown: the root names those its list does not show in it, so its host keeps what their
    /// surfaces show after the app let them go, and a view shown again shows its last frame at
    /// once (`layer`) until the app draws it anew. A view the root stops showing (its tab left)
    /// is named from its layout until the frame that takes in the layout leaving it out keeps
    /// it: a host that hears the app let go of its surface before the root takes that layout
    /// in (the page, whose apps' workers say so as they step) never finds it named by neither.
    pub fn kept_layers(&self) -> Vec<Layer> {
        let state = self.state.borrow();
        kept_screens(&state.run, |screen| state.anchored.contains_key(&screen))
            .into_iter()
            .filter_map(|screen| {
                let mut layer = state.layer(self.instance, screen, Pos2::ZERO)?;
                layer.shown = false;
                Some(layer)
            })
            .collect()
    }

    /// The views its editors anchored (menus, popovers, sheets), each once painted: the layer
    /// showing it at its rect, which is in host coordinates, the window's points, as its anchor
    /// space said, with how it hangs. Its layer shows its surface as `Surface::Anchored`, and
    /// its id is the same every frame for the same screen.
    /// The views of its editors anchored to an edge of their owners' (sheets), by editor and
    /// view, as their layout says: known with the layout that places their children, before
    /// they paint, so a dialog placed in one opens as a sheet from the first.
    pub(crate) fn sheet_views(&self) -> Vec<(EditorInstanceId, be_sdk_api::ViewId)> {
        let state = self.state.borrow();
        sheet_views(
            state
                .anchored
                .iter()
                .map(|(screen, hanging)| (*screen, &hanging.placement)),
            |screen| {
                let placement = state.run.placement(screen)?;
                Some((placement.instance, placement.view))
            },
        )
    }

    /// Whether a popover or other layer of its editor `editor`'s that takes the keyboard is
    /// open, as its last frame said: a view it anchored (a menu or a popover it opened), or one
    /// in a screen of its own, which the root does not see but as the screen asking for the
    /// keyboard (`window-requests.wants-keyboard`), as be-host's `WANTING_KEYBOARD` counts it.
    pub fn traps_keyboard(&self, editor: EditorInstanceId) -> bool {
        let state = self.state.borrow();
        let of_editor = |screen: &ScreenId| {
            state
                .painted
                .get(screen)
                .is_some_and(|painted| painted.instance == editor)
        };
        state.anchored.keys().any(of_editor)
            || state
                .windows
                .iter()
                .any(|(screen, window)| window.wants_keyboard && of_editor(screen))
    }

    pub fn anchored(&self) -> Vec<AnchoredView> {
        let state = self.state.borrow();
        let mut anchored: Vec<(&ScreenId, &Hanging)> = state.anchored.iter().collect();
        // In the order they opened: one opened later is drawn over and hangs from the earlier.
        anchored.sort_by_key(|(_, hanging)| hanging.opened);
        // The view of its editor's that is not anchored that the view on `screen` hangs from.
        let hung_from = |painted: &ScreenPlacement, placement: &AnchoredPlacement| {
            let mut parent = placement.parent;
            for _ in 0..state.anchored.len() {
                let above = state.anchored.iter().find_map(|(screen, hanging)| {
                    let shown = state.painted.get(screen)?;
                    ((shown.instance, shown.view) == (painted.instance, parent))
                        .then_some(hanging.placement.parent)
                });
                match above {
                    Some(above) => parent = above,
                    None => break,
                }
            }
            parent
        };
        anchored
            .into_iter()
            .filter_map(|(screen, hanging)| {
                let painted = state.painted.get(screen)?;
                let raster = raster(painted);
                let points = 1.0 / raster;
                // Within the bounds of the view it hangs from, as that view's space says, and
                // moved as far as that space moved since the layout that placed it.
                let owner = hung_from(painted, &hanging.placement);
                let asked =
                    state.run.screens.iter().find(|request| {
                        (request.instance, request.view) == (painted.instance, owner)
                    });
                let bounds = asked
                    .and_then(|request| request.anchor_space)
                    .map(|space| space.bounds);
                let shift = asked
                    .and_then(|request| {
                        let now = request.anchor_space?;
                        let laid = state
                            .spaces
                            .get(&request.screen)
                            .and_then(|spaces| spaces.at(state.laid_serial))
                            .copied()
                            .flatten();
                        Some(anchored::anchor_shift(now, laid, request.metrics.raster).0)
                    })
                    .map_or(Vec2::ZERO, |shift| {
                        anchored::shifted(&hanging.placement, shift)
                    });
                let mut placement = hanging.placement.clone();
                placement.rect = placement.rect.translate(shift);
                placement.trigger = placement.trigger.map(|rect| rect.translate(shift));
                let placement = &placement;
                let size = placement.rect.size();
                let request = ScreenRequest {
                    screen: *screen,
                    instance: painted.instance,
                    view: painted.view,
                    placement: ViewPlacement::Anchored,
                    frame: None,
                    metrics: ViewportMetrics {
                        logical: ViewVec2 {
                            x: size.x,
                            y: size.y,
                        },
                        visible: ViewPos2::ZERO,
                        pixel_width: painted.width,
                        pixel_height: painted.height,
                        scale_factor: raster,
                        raster,
                    },
                    windows: false,
                    host_place: None,
                    docked: false,
                    anchor_space: bounds.map(|bounds| AnchorSpace {
                        to_host: HostTransform {
                            origin: ViewPos2 {
                                x: placement.rect.min.x,
                                y: placement.rect.min.y,
                            },
                            scale: ViewVec2 { x: 1.0, y: 1.0 },
                        },
                        bounds,
                    }),
                    fit: false,
                    origin: None,
                    view_frame: None,
                };
                let size = (painted.width, painted.height);
                // It takes presses where its overlays do (`frame-report.floating`), as under
                // be-host: in its pixels for its layer, in the window's points for dismissal.
                let floating: Vec<Rect> = hanging
                    .floating
                    .iter()
                    .map(|rect| rect.translate(placement.rect.min.to_vec2()))
                    .collect();
                let hit = match hanging.floating.is_empty() {
                    true => Area::Whole,
                    false => Area::Region(
                        hanging
                            .floating
                            .iter()
                            .map(|rect| {
                                Rect::from_min_max(
                                    pos2(rect.min.x * raster, rect.min.y * raster),
                                    pos2(rect.max.x * raster, rect.max.y * raster),
                                )
                            })
                            .collect(),
                    ),
                };
                let layer = Layer {
                    id: screen_layer(self.instance, *screen),
                    surface: Surface::Anchored {
                        instance: self.instance,
                        surface: painted.surface,
                    },
                    size,
                    transform: Affine::from_axes(
                        vec2(points, 0.0),
                        vec2(0.0, points),
                        placement.rect.min,
                    ),
                    clip: Rect::from_min_max(pos2(0.0, 0.0), pos2(size.0 as f32, size.1 as f32)),
                    corner_radius: 0.0,
                    opacity: 1.0,
                    fill: None,
                    shown: true,
                    // A press on it leaves the keyboard where it is: with the screen of the view
                    // it hangs from, which hands its keys on, or a child placed in it
                    // (`Embedding::key_anchored`).
                    input: LayerInput {
                        hit,
                        focuses: false,
                        ..LayerInput::default()
                    },
                };
                Some(AnchoredView {
                    layer,
                    placement: placement.clone(),
                    screen: *screen,
                    editor: painted.instance,
                    view: painted.view,
                    request,
                    opened: hanging.opened,
                    floating,
                })
            })
            .collect()
    }

    /// Whether the view it opened `screen` for is anchored and open, as its last layout said.
    pub(crate) fn hangs(&self, screen: ScreenId) -> bool {
        self.state.borrow().anchored.contains_key(&screen)
    }

    /// Whether its editor `editor`'s view `view` places any children, as its last layout applied
    /// said.
    pub(crate) fn places_in(&self, editor: EditorInstanceId, view: be_sdk_api::ViewId) -> bool {
        self.state.borrow().placed.iter().any(|placements| {
            (placements.instance, placements.view) == (editor, view)
                && !placements.children.is_empty()
        })
    }

    /// The screen showing the view `view` of its editor `editor`, as it painted it last.
    pub fn screen_of(
        &self,
        editor: EditorInstanceId,
        view: be_sdk_api::ViewId,
    ) -> Option<ScreenId> {
        let state = self.state.borrow();
        state
            .painted
            .values()
            .find(|placement| (placement.instance, placement.view) == (editor, view))
            .map(|placement| placement.screen)
    }

    /// The editor and screen the layer `layer` shows, as it painted it last.
    pub fn screen_at(&self, layer: LayerId) -> Option<(EditorInstanceId, ScreenId)> {
        let state = self.state.borrow();
        state
            .painted
            .values()
            .find(|placement| self.layer_id(placement.screen) == layer)
            .map(|placement| (placement.instance, placement.screen))
    }

    /// The actions every screen of its editor `editor` its layout has last described, those of
    /// `first` first, each with the screen that runs it: an id listed once. A screen painted
    /// nothing counts too, as be-host's `offers_actions` keeps a main view's: an editor whose
    /// content a joined dock's tab shows may never paint its main view, which describes its
    /// frame's actions (File details).
    pub fn actions_of(
        &self,
        editor: EditorInstanceId,
        first: Option<ScreenId>,
    ) -> Vec<(ScreenId, be_sdk_api::DescribedAction)> {
        let state = self.state.borrow();
        // A failed app runs nothing its screens described.
        if state.failure.is_some() {
            return Vec::new();
        }
        let mut screens: Vec<ScreenId> = state
            .actions
            .keys()
            .copied()
            .filter(|screen| {
                state
                    .run
                    .placement(*screen)
                    .is_some_and(|placement| placement.instance == editor)
            })
            .collect();
        screens.sort_by_key(|screen| (Some(*screen) != first, screen.0));
        let mut listed = HashSet::default();
        screens
            .into_iter()
            .flat_map(|screen| {
                state.actions[&screen]
                    .iter()
                    .map(move |action| (screen, action.clone()))
            })
            .filter(|(_, action)| listed.insert(action.id.clone()))
            .collect()
    }

    /// Runs the action `id` of the view shown on `screen` (`app.run-action`), as be-host runs
    /// one its palette lists: only while the screen still describes it (be-host's
    /// `action_screen`), so a row chosen after its view went or dropped it runs nothing.
    pub fn run_action(&self, screen: ScreenId, id: String) {
        let mut state = self.state.borrow_mut();
        if state.failure.is_some() || !state.run.session.running() {
            return;
        }
        let describes = state.run.placement(screen).is_some()
            && state
                .actions
                .get(&screen)
                .is_some_and(|actions| actions.iter().any(|action| action.id == id));
        if !describes {
            return;
        }
        let send = state
            .run
            .send_for_frame(vec![AppCall::RunAction { screen, id }.into()], Some);
        state.wire.send(send);
        state.flush();
    }

    /// Of the tree its screen showing on `surface` described (`grafted`), the screen and an
    /// action on one of its nodes in the app's own terms (`Graft::app_request`), if `request`
    /// targets one of that tree's.
    pub(crate) fn described_request(
        &self,
        surface: u32,
        request: be_sdk_api::accesskit::ActionRequest,
    ) -> Option<(ScreenId, be_sdk_api::accesskit::ActionRequest)> {
        let state = self.state.borrow();
        if state.failure.is_some() || !state.run.session.running() {
            return None;
        }
        let screen = state.surfaces.get(&surface)?.screen;
        let request = state.described.get(&screen)?.app_request(request)?;
        Some((screen, request))
    }

    /// Does an assistive technology's action on a node of the screen `screen`, in the app's
    /// ids (`described_request`): the app hears it there (`app.node-action`), as be-host's apps
    /// hear theirs.
    pub(crate) fn node_action(
        &self,
        screen: ScreenId,
        request: be_sdk_api::accesskit::ActionRequest,
    ) {
        let mut state = self.state.borrow_mut();
        if state.failure.is_some() || !state.run.session.running() {
            return;
        }
        let action = AppCall::NodeAction {
            screen,
            request: request.into(),
        };
        let send = state.run.send_for_frame(vec![action.into()], Some);
        state.wire.send(send);
        state.flush();
    }

    /// What changed of the tree its screen showing on `surface` described, placed at `placing`,
    /// in the root's ids, the whole of it the first time and when `whole` (the root's tree left
    /// it out since it was last grafted): its focus only while that screen has
    /// the keyboard. None
    /// while it described nothing, or the surface shows no screen. `placing.scale` is how many
    /// window points a pixel of the surface is drawn at, which the screen's raster turns into
    /// its points'. Its pane is labelled with the app's name
    /// (`placing.title` is not read), but that of a view it anchored or of a dock bar.
    pub(crate) fn grafted(
        &self,
        surface: u32,
        placing: Placing,
        whole: bool,
    ) -> Option<be_sdk_app_host::accessibility::Grafted> {
        let mut state = self.state.borrow_mut();
        let placement = state.surfaces.get(&surface)?;
        let (screen, raster) = (placement.screen, raster(placement));
        let focused = state.has_keyboard(screen);
        // A pane named for the app, as be-host names each of its views but a view it anchored
        // and a dock bar (`note_bar`).
        let titled = !state.anchored.contains_key(&screen) && !state.bars.contains(&screen);
        let State {
            described, name, ..
        } = &mut *state;
        let graft = described.get_mut(&screen)?;
        let full = whole || !graft.grafted_yet();
        Some(graft.grafted(
            Placing {
                title: name.as_deref().filter(|_| titled),
                transform: placing.transform * be_sdk_api::accesskit::Affine::scale(raster.into()),
                ..placing
            },
            focused,
            full,
        ))
    }

    /// Whether any of its editors presents (`shell-message.present`).
    pub fn is_presenting(&self) -> bool {
        self.state.borrow().presenting.any()
    }

    /// The editor of it that began presenting last, which is drawn over the others.
    pub fn presenting_last(&self) -> Option<EditorInstanceId> {
        self.state.borrow().presenting.last()
    }

    /// Whether its editor `editor` presents.
    pub(crate) fn presents(&self, editor: EditorInstanceId) -> bool {
        self.state.borrow().presenting.presents(editor)
    }

    /// Stops its editor `editor` presenting, as Escape or the system back does over a
    /// presentation: its host tells it so (`editor-event.presenting-changed`).
    pub fn stop_presenting(&self, editor: EditorInstanceId) {
        if !self.state.borrow_mut().presenting.stop(editor) {
            return;
        }
        self.tell_shell(editor, vec![ShellMessage::Present(false)]);
    }

    /// Where its editor `editor` last said its focus is (`shell-message.focused`).
    pub(crate) fn focus_report(
        &self,
        editor: EditorInstanceId,
    ) -> Option<be_sdk_api::shell_types::Focus> {
        self.state.borrow().focus_reports.get(&editor).cloned()
    }

    /// Tells its host where the focus is, as its shell `shell` reports it
    /// (`shell-message.focused`), once that changed: the host takes the shell's as the focus
    /// every editor it serves hears (`Forwarded::shell_focus`).
    pub(crate) fn tell_focus(
        &self,
        shell: EditorInstanceId,
        focus: be_sdk_api::shell_types::Focus,
    ) {
        let mut state = self.state.borrow_mut();
        if state.focus_told.as_ref() == Some(&focus) {
            return;
        }
        state.focus_told = Some(focus.clone());
        drop(state);
        self.tell_shell(shell, vec![ShellMessage::Focused(focus)]);
    }

    /// What its editors asked of their cameras since last taken (`shell-message.change-view`).
    pub(crate) fn take_view_changes(&self) -> Vec<(EditorInstanceId, be_sdk_api::ViewChange)> {
        std::mem::take(&mut self.state.borrow_mut().view_changes)
    }

    /// Notes whether its screen `screen` shows a bar of a joined dock (`Docks::is_bar`), as be-host
    /// tells a bar from a tab's body: its tree is named no pane.
    pub(crate) fn note_bar(&self, screen: ScreenId, bar: bool) {
        let mut state = self.state.borrow_mut();
        match bar {
            true => state.bars.insert(screen),
            false => state.bars.remove(&screen),
        };
    }

    /// The person picked from a frame menu of its editor `editor` (`editor.menu-pick`), which
    /// lets it open the palette for its next few layout commits.
    pub(crate) fn note_menu_pick(&self, editor: EditorInstanceId) {
        self.state
            .borrow_mut()
            .menu_picked
            .insert(editor, MENU_PICK_COMMITS);
    }

    /// The palette one of its editors asked the root to open, once.
    pub(crate) fn take_palette_ask(&self) -> Option<(EditorInstanceId, be_sdk_api::PaletteMode)> {
        self.state.borrow_mut().palette_asked.take()
    }

    /// Tells the app that a press outside them closed its anchored views `views`, which all hang
    /// from its view shown on `screen` (`input-batch.dismissed`), as be-host does: each hears it
    /// before anything else the app is sent.
    pub(crate) fn dismiss(&self, screen: ScreenId, views: Vec<be_sdk_api::ViewId>) {
        let mut state = self.state.borrow_mut();
        if state.failure.is_some() || !state.run.session.running() || views.is_empty() {
            return;
        }
        let mut batch = InputBatch::new(screen, false);
        batch.dismissed = views;
        let send = state
            .run
            .send_for_frame(vec![AppCall::Input(batch).into()], Some);
        state.wire.send(send);
        state.flush();
    }

    /// The input method's area the screen showing `surface` asks for, in its own points, and
    /// the pixels per point the surface is painted at: the field its app edits there, if any.
    pub(crate) fn ime(&self, surface: u32) -> Option<(ImeArea, f32)> {
        let state = self.state.borrow();
        let placement = state
            .painted
            .values()
            .find(|placement| placement.surface == surface)?;
        let area = state.windows.get(&placement.screen)?.ime.clone()?;
        Some((area, raster(placement)))
    }

    /// How many times its layouts changed what a screen asks of its window: what it asks is read
    /// again only once this moves.
    pub(crate) fn window_changes(&self) -> u64 {
        self.state.borrow().window_changes
    }

    /// What the screen `screen` asks of its window, as its last layout applied said, and the
    /// surface it is painted on, once it is.
    pub(crate) fn screen_window(&self, screen: ScreenId) -> Option<(u32, WindowRequests)> {
        let state = self.state.borrow();
        let surface = state.painted.get(&screen)?.surface;
        Some((surface, state.windows.get(&screen)?.clone()))
    }

    /// What the screen showing `surface` asks of its window (its cursor, the pointer lock,
    /// every sample, its input method's area), as its last layout applied said.
    pub(crate) fn window(&self, surface: u32) -> Option<WindowRequests> {
        let state = self.state.borrow();
        let placement = state
            .painted
            .values()
            .find(|placement| placement.surface == surface)?;
        state.windows.get(&placement.screen).cloned()
    }

    /// The paste shortcut (Ctrl+V, or Ctrl+Shift+V for plain text, `plain`) the root routed to
    /// its surface `surface`: a paste read for the screen it shows (`State::ask_paste`), unless
    /// that screen's window takes the clipboard's keys itself (`window-requests.clipboard-keys`, a
    /// terminal's), which hears the key alone.
    pub(crate) fn paste_shortcut(&self, surface: u32, plain: bool) {
        let mut state = self.state.borrow_mut();
        let Some(screen) = state
            .surfaces
            .get(&surface)
            .map(|placement| placement.screen)
        else {
            return;
        };
        let own_keys = state
            .windows
            .get(&screen)
            .is_some_and(|window| window.clipboard_keys);
        if !own_keys && state.keyboard.contains(&screen) {
            state.ask_paste(screen, plain);
        }
    }

    /// Sends the app `input` routed to its surface `surface`, its positions in the surface's
    /// pixels, sampled at the frame clock's `time` in nanoseconds if the platform said: the
    /// screen showing it hears it in its own points, at that time, and the app is asked for a
    /// frame. While the screen is not shown, only what ends a press and where the keyboard is
    /// still reach it, so the app holds nothing pressed, and a screen the router gave the
    /// keyboard as soon as its layer was listed, before the app painted it (a tab clicked
    /// shows another text's screen), has it. `over` is another of its surfaces the pointer is
    /// over while a press made on `surface` holds it, whose pixels `input`'s position is in:
    /// the screen showing it is named as the input's `over`, in whose points it is then.
    pub(crate) fn input(&self, surface: u32, input: Input, time: Option<u64>, over: Option<u32>) {
        let mut state = self.state.borrow_mut();
        // An app that does not run yet hears only where the keyboard is, state it is told once it
        // runs: every key, press and move is dropped, never held for when it runs
        // (projects/be3/decisions/keys_are_never_held.md).
        let running = state.run.session.running();
        if state.failure.is_some() || (!running && !matches!(input, Input::Focus(_))) {
            return;
        }
        let shown = state
            .painted
            .values()
            .any(|placement| placement.surface == surface);
        if !shown && !ends(&input) && !matches!(input, Input::Focus(_)) {
            return;
        }
        let Some(screen) = state
            .surfaces
            .get(&surface)
            .map(|placement| placement.screen)
        else {
            return;
        };
        // A press on a window it opened that the root floats raises it, and a move or resize
        // it asks for next starts from it.
        if matches!(
            input,
            Input::PointerButton { pressed: true, .. }
                | Input::Touch {
                    phase: TouchPhase::Start,
                    ..
                }
                | Input::Pen {
                    phase: PenPhase::Down(_),
                    ..
                }
        ) && let at = state.pointer
            && let Some(pressed) = floating::press(
                &mut state.floating,
                screen,
                at,
                floating::Pointer::of(&input),
            )
        {
            state.pressed = Some(pressed);
        }
        // Which of its screens has the keyboard, which lets its editor open the palette.
        if let Input::Focus(focused) = input {
            match focused {
                true => state.keyboard.insert(screen),
                false => state.keyboard.remove(&screen),
            };
        }
        let Some(placement) = state.surfaces.get(&surface) else {
            return;
        };
        let every_sample = state
            .windows
            .get(&placement.screen)
            .is_some_and(|window| window.every_sample);
        let mut batch = InputBatch::new(placement.screen, every_sample);
        let over = over.and_then(|over| state.surfaces.get(&over));
        batch.push(TimedInput {
            input: input.scaled(1.0 / raster(over.unwrap_or(placement))),
            // The app's clock is the root's frame clock, in microseconds.
            time_micros: time.map(|nanos| nanos / 1000),
            over: over.map(|over| over.screen),
        });
        let send = state
            .run
            .send_for_frame(vec![AppCall::Input(batch).into()], Some);
        state.wire.send(send);
        state.flush();
    }
}

/// Tells the editor `editor` the stack's instance opened in the app whose handle is `instance` what
/// the root saw that the app protocol says as an event (`stack.tell-editor`): the keyboard went
/// into a child it placed, a child asked for its details, a pick from one of its menus, or a
/// block dragged over its view. Its host sends it with its next step.
pub fn tell_editor(instance: u64, editor: EditorInstanceId, event: &EditorEvent) {
    let told = crate::stack::reached(|stack| {
        stack.tell_editor(instance, editor.0, be_wasm_ops::encode(event))
    });
    be_wasm_ops::guest::spawn(async move {
        // A host that stopped answering stops the root too.
        let _ = told.await;
    });
}

/// A view an app's editor anchored (`Embedded::anchored`).
#[derive(Clone, Debug)]
pub struct AnchoredView {
    /// The layer showing it where it hangs.
    pub layer: Layer,
    pub placement: AnchoredPlacement,
    /// The screen the app opened for it.
    pub screen: ScreenId,
    /// The editor that anchored it, and the view it is.
    pub editor: EditorInstanceId,
    pub view: be_sdk_api::ViewId,
    /// The screen as a placer's, for the children placed in it: the size it hangs at, at the
    /// pixels it is painted at, anchoring views of its own where it hangs, within the bounds of
    /// the view of its editor's it hangs from, as be-host's anchored views do.
    pub request: ScreenRequest,
    /// When it opened, among every view any app the root runs anchored: those opened later are
    /// drawn over it.
    pub opened: u64,
    /// Where it takes presses, in the window's points (`frame-report.floating`).
    pub floating: Vec<Rect>,
}

/// How a view an app anchored hangs, as its last layout said.
struct Hanging {
    placement: AnchoredPlacement,
    /// Where its overlays take input, in its points (`frame-report.floating`).
    floating: Vec<Rect>,
    /// When it opened (`next_opened`).
    opened: u64,
}

thread_local! {
    /// How many views the root's apps anchored so far.
    static OPENED: Cell<u64> = const { Cell::new(0) };
}

/// The next view anchored: after every other, in any app.
fn next_opened() -> u64 {
    OPENED.with(|opened| {
        opened.set(opened.get() + 1);
        opened.get()
    })
}

/// Spawns the staged app `app`'s entry point `module` in the root's sandbox, granted sound, which
/// any app may play, the display, and a sandbox of its own, which it holds for as long as it
/// runs, previews included, for its workers and the modules it compiles: what else it holds
/// follows the editors it has open (`Embedded::regrant`).
fn instance(app: String, module: String) -> Rc<Instance> {
    Rc::new(Instance::new(
        Module::Named(module),
        Config {
            memory_limit: APP_MEMORY,
            grants: vec![
                Grant::Audio,
                Grant::Display,
                Grant::Sandbox(SandboxGrant {
                    modules: crate::staged::workers(&app),
                    instances: APP_INSTANCES,
                    memory: APP_INSTANCES_MEMORY,
                }),
            ],
            between_passes: false,
            pure: None,
            name: app,
        },
    ))
}

/// What an app wants of the frames its root draws (`Embedded::wants`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wants {
    /// The frame clock's time it wants its next frame drawn for: while it starts or shuts down,
    /// by its frame's timeout (its hello or its going wakes the root first); once it runs and
    /// draws, at once while a frame it needs has not been asked for or it animates, by the
    /// timeout while one is in flight, or when it said to draw again. None for an app with no
    /// surface or asked for no screens, which is never asked for a frame, or one that closed.
    pub next: Option<Duration>,
    /// Whether it owes the root something now: it is starting or shutting down, or draws and has
    /// a frame due or in flight. A frame it wants only later, or for an animation, is not owed,
    /// so a host waiting for its root to settle does not wait for it.
    pub owed: bool,
}

/// What an app in `session` wants at the frame clock's `now`, `drawing` when it was granted a
/// surface, as its `pacing` says.
/// The views among the `anchored` ones (each by its screen) anchored to an edge of their
/// owners', by the editor and view `view_of` says each screen shows.
pub(crate) fn sheet_views<'a>(
    anchored: impl Iterator<Item = (ScreenId, &'a AnchoredPlacement)>,
    view_of: impl Fn(ScreenId) -> Option<(EditorInstanceId, be_sdk_api::ViewId)>,
) -> Vec<(EditorInstanceId, be_sdk_api::ViewId)> {
    anchored
        .filter(|(_, placement)| matches!(placement.anchor, be_sdk_api::ViewAnchor::Edge(_)))
        .filter_map(|(screen, _)| view_of(screen))
        .collect()
}

/// The screens `all` with those of `editor` in place of its own, in the order of their ids
/// whichever editor asked last, so the app is asked again only once what it shows changed.
fn with_editors_screens(
    mut all: Vec<ScreenRequest>,
    editor: EditorInstanceId,
    screens: Vec<ScreenRequest>,
) -> Vec<ScreenRequest> {
    all.retain(|screen| screen.instance != editor);
    all.extend(screens);
    all.sort_by_key(|screen| screen.screen.0);
    all
}

pub(crate) fn wants(
    session: &SessionState,
    drawing: bool,
    pacing: &Pacing,
    now: Duration,
) -> Wants {
    match session {
        SessionState::Idle | SessionState::Starting | SessionState::ShuttingDown => Wants {
            next: Some(now.saturating_add(FRAME_TIMEOUT)),
            owed: true,
        },
        SessionState::Closed | SessionState::Failed(_) => Wants::default(),
        // Only an app with a surface is ever asked for a frame (`State::ask`).
        SessionState::Running if !drawing => Wants::default(),
        SessionState::Running => {
            let due = pacing.drawing() && !pacing.in_flight();
            let next = match due {
                true => Some(now),
                false => pacing.animation_frame(now).or_else(|| {
                    pacing
                        .wake_after(now, drawing)
                        .map(|after| now.saturating_add(after))
                }),
            };
            Wants {
                next,
                owed: pacing.drawing(),
            }
        }
    }
}

impl State {
    /// Whether `screen` has the keyboard, as the root's router last said: a view it anchored
    /// has it while the view it hangs from does, as under be-host (be-host-runtime's
    /// `view_focused`), since the app's one focus may be in either.
    fn has_keyboard(&self, screen: ScreenId) -> bool {
        let layout = self.run.layout();
        let mut at = screen;
        // Each step climbs to the view a view hangs from; a cycle cannot climb past every screen.
        for _ in 0..=layout.screens.len() {
            if self.keyboard.contains(&at) {
                return true;
            }
            let Some(hanging) = self.anchored.get(&at) else {
                return false;
            };
            let Some(instance) = layout.placement(at).map(|placement| placement.instance) else {
                return false;
            };
            let Some(parent) = layout.screens.iter().find(|placement| {
                placement.instance == instance && placement.view == hanging.placement.parent
            }) else {
                return false;
            };
            at = parent.screen;
        }
        false
    }

    /// The layer showing `screen` of the app `instance` with its top left at `origin`
    /// (`Embedded::layer`): the last frame kept of it while the app draws it anew, else what the
    /// app last painted of it.
    fn layer(&self, instance: u64, screen: ScreenId, origin: Pos2) -> Option<Layer> {
        let placement = shown_from(&self.run, &self.painted, screen)?;
        let pixels = raster(placement);
        let points = 1.0 / pixels;
        let size = (placement.width, placement.height);
        let claims = self
            .claims
            .get(&screen)
            .into_iter()
            .flatten()
            .map(|claim| {
                let rect = claim.rect;
                (
                    claim.modifiers,
                    Rect::from_min_max(
                        pos2(rect.min.x * pixels, rect.min.y * pixels),
                        pos2(rect.max.x * pixels, rect.max.y * pixels),
                    ),
                )
            })
            .collect();
        Some(Layer {
            id: screen_layer(instance, screen),
            surface: Surface::Screen {
                instance,
                surface: placement.surface,
            },
            size,
            transform: Affine::from_axes(vec2(points, 0.0), vec2(0.0, points), origin),
            clip: Rect::from_min_max(pos2(0.0, 0.0), pos2(size.0 as f32, size.1 as f32)),
            corner_radius: 0.0,
            opacity: 1.0,
            fill: None,
            shown: true,
            input: LayerInput {
                claims,
                ..LayerInput::default()
            },
        })
    }

    /// The last frame of each screen that stays once the app's layout leaves it out
    /// (`frames_kept`): none of a view it anchored or a window it opened, which close for good
    /// once it leaves them out.
    fn keeps(&self) -> HashMap<ScreenId, ScreenPlacement> {
        frames_kept(&self.run, &self.painted, |screen| {
            self.anchored.contains_key(&screen)
                || self.floating.iter().any(|window| window.screen == screen)
        })
    }

    /// Lets go of each kept frame whose editor the root no longer asks a screen of or whose
    /// view's new frame it has taken in (`release_frames_kept`).
    fn release_kept(&mut self) {
        release_frames_kept(&mut self.run, &mut self.painted);
    }

    /// Asks the app for the screens the root asks for and the windows it floats, unless it was
    /// asked for those already, each window kept within its opener's work area anew: for a
    /// change to its windows, their openers or the work areas.
    fn ask_screens(&mut self) {
        self.ask_kept(true);
    }

    /// Asks the app for its screens with its windows where they are: as one is moved or resized,
    /// or the camera moves, neither of which changes where the others are kept, as be-host's
    /// desktop keeps them only as its work areas or the window held change.
    fn ask_moved(&mut self) {
        self.ask_kept(false);
    }

    /// Steps a window springing back, let go past where its grip can be reached, on to this
    /// frame: it is asked for where it moved to, and once it comes to rest, kept within its
    /// work area again.
    fn spring_back(&mut self) {
        if !self.spring.moving() {
            return;
        }
        let areas = self.window_areas();
        let moved = self.spring.step(&mut self.floating, &areas, self.now);
        match self.spring.settling() {
            Some(_) if moved => self.ask_moved(),
            Some(_) => {}
            None => self.ask_screens(),
        }
    }

    /// Keeps each window but the one held within its opener's work area
    /// (`floating::keep_in_work_areas`).
    fn keep_windows(&mut self) {
        let areas = self.window_areas();
        // One held, or springing back once let go, shows where the pointer took it.
        let moving = self.held.map(|held| held.view()).or(self.spring.settling());
        floating::keep_in_work_areas(&mut self.floating, moving, &areas);
    }

    /// The work area of the view `opener` its last report said (`frame-report.work-area`), in
    /// the root's window's points, among the screens asked for and the `windows` it floats.
    fn work_area(&self, opener: be_sdk_api::ViewRef, windows: &[ScreenRequest]) -> Option<Rect> {
        let request =
            self.asked.iter().chain(windows).find(|request| {
                (request.instance, request.view) == (opener.instance, opener.view)
            })?;
        let insets = self.work_areas.get(&request.screen)?;
        let origin = request.anchor_space?.to_host.origin;
        let size = request.metrics.logical;
        Some(Rect::from_min_max(
            pos2(origin.x + insets.left, origin.y + insets.top),
            pos2(
                origin.x + size.x - insets.right,
                origin.y + size.y - insets.bottom,
            ),
        ))
    }

    /// Each floated window's displays with their work areas (`floating::areas_of`), in order.
    fn window_areas(&self) -> Vec<Vec<(Rect, Rect)>> {
        let windows: Vec<ScreenRequest> = self.floating.iter().map(Floating::request).collect();
        self.floating
            .iter()
            .map(|window| floating::areas_of(window, self.work_area(window.opener(), &windows)))
            .collect()
    }

    fn ask_kept(&mut self, keep: bool) {
        // Each window at its opener's pixels per point and within its bounds, as asked now.
        floating::follow_openers(&mut self.floating, &self.asked);
        if keep {
            self.keep_windows();
        }
        let mut screens: Vec<ScreenRequest> = self
            .asked
            .iter()
            .cloned()
            .chain(self.floating.iter().map(Floating::request))
            .collect();
        // In the order the app opened them, not as they are stacked: one raised is asked for
        // as it was.
        let asked = self.asked.len();
        screens[asked..].sort_by_key(|screen| screen.screen.0);
        if self.failure.is_some() {
            return;
        }
        // Each editor's screens carry the view its camera shows it.
        for screen in &mut screens {
            screen.view_frame = self.views.get(&screen.instance).cloned();
        }
        if self.run.screens == screens {
            return;
        }
        self.configured += 1;
        let serial = self.configured;
        for screen in &screens {
            self.spaces.entry(screen.screen).or_default().push(
                serial,
                screen
                    .anchor_space
                    .map(|space| (space, screen.metrics.raster)),
            );
        }
        self.spaces
            .retain(|screen, _| screens.iter().any(|asked| asked.screen == *screen));
        self.run.screens.clone_from(&screens);
        // The screens a Running Apps panel lists changed.
        apps_changed();
        let send = self.run.queue([
            AppCall::Screens(screens).into(),
            AppCall::Configure(serial).into(),
        ]);
        self.run.pacing.need();
        self.wire.send(send);
        self.flush();
    }

    /// Takes in the children each view placed, in place of what it placed before.
    fn place(&mut self, children: Vec<ChildPlacements>) {
        for placements in children {
            let view = (placements.instance, placements.view);
            let before = self
                .placed
                .iter()
                .position(|placed| (placed.instance, placed.view) == view);
            let changed = match before {
                Some(at) => self.placed[at] != placements,
                None => !placements.children.is_empty(),
            };
            if !changed {
                continue;
            }
            self.placing = true;
            if let Some(at) = before {
                self.placed.remove(at);
            }
            if !placements.children.is_empty() {
                self.placed.push(placements);
            }
        }
    }

    /// Takes in what its docks said, after what it placed with them.
    fn hear_docks(&mut self, docks: Vec<DockMessage>) {
        self.docks.extend(docks);
    }

    /// Asks the app for a frame if its pacing says one is due.
    /// Whether the app draws for the root: it was granted a surface and is asked for screens.
    /// One asked for none (a child shown as its block's label) presents nothing, so it is never
    /// asked for a frame, which would stay in flight until the root's deadline, and owes the
    /// root none.
    fn draws(&self) -> bool {
        self.run.session.granted_surface().is_some() && !self.run.screens.is_empty()
    }

    fn ask(&mut self) -> Ask {
        let ask = self.run.pacing.ask(Asking {
            drawing: self.draws(),
            seen: true,
            now: self.now,
            pass: self.pass,
            held: false,
            holds_input: self.wire.holds_input(),
        });
        if ask == Ask::Draw {
            let micros = |at: Duration| u64::try_from(at.as_micros()).unwrap_or(u64::MAX);
            self.wire.app_call(AppCall::Draw {
                now_micros: micros(self.now),
                wall_micros: micros(wall_clock_at(self.now)),
                seen: true,
            });
            self.flush();
        }
        ask
    }

    /// Takes the frames the app sent, answers what it asked, and sends what that readied.
    fn receive(&mut self, frames: Vec<Vec<u8>>) {
        // The frame asked of it answered while the clock is stopped, what follows waits for the
        // root's next frame (`deferred`).
        let Some(frames) = self.deferred.came(frames, clock_stopped()) else {
            return;
        };
        let mut heard = Vec::new();
        for frame in frames {
            if let Err(failure) = self.wire.receive(&frame, &mut heard) {
                self.run
                    .session
                    .fail(SessionFailure::Protocol(failure.clone()));
                self.fail(failure);
                return;
            }
        }
        // While held, what it asks its host waits too, so it overtakes nothing held.
        if !self.held() {
            self.forward();
        }
        self.take_in(heard, presents_late());
        self.failed_session();
        self.flush();
        self.wake();
    }

    /// Hears what the app sent after what a late present kept, in the order it came. Taken in
    /// `late` (as it comes while the root's host takes presents in late, not as a frame
    /// starts), everything from the first present on is kept again, for the next frame to
    /// hear. While the root's host holds the app back, nothing it sends is heard (`withheld`):
    /// be-host's runtime takes in its own apps' the same way.
    /// Its hello, its shutting down and an unanswered failure are heard at once even while held,
    /// as be-host hears them (projects/be3/guides/running/drive.md), so an instance spawned during a hold
    /// starts. What is held for an instance that ends is dropped with it.
    fn take_in(&mut self, received: Vec<Heard>, late: bool) {
        if self.held() {
            for heard in received {
                match heard {
                    Heard::Hello(_) | Heard::ShutDown | Heard::Unanswered(_) => self.heard(heard),
                    heard => self.withheld.push(heard),
                }
            }
            return;
        }
        let mut heard = std::mem::take(&mut self.late);
        heard.append(&mut self.withheld);
        heard.extend(received);
        if late
            && let Some(first) = heard
                .iter()
                .position(|heard| matches!(heard, Heard::Presented(_)))
        {
            self.late = heard.split_off(first);
        }
        for heard in heard {
            self.heard(heard);
        }
    }

    /// What the app owes the root now, each in words (`Embedded::owes`).
    fn owes(&self) -> Vec<&'static str> {
        if self.failure.is_some() || self.held() || self.idle {
            return Vec::new();
        }
        let mut owes = match self.run.session.state() {
            SessionState::Idle | SessionState::Starting => vec!["is starting"],
            SessionState::ShuttingDown => vec!["is shutting down"],
            SessionState::Running if self.draws() && self.run.pacing.drawing() => {
                vec!["is drawing a frame"]
            }
            _ => Vec::new(),
        };
        owes.extend(self.read_owed());
        owes
    }

    /// What the app sent that the root owes a frame now to read, each in words: children it
    /// placed, or what its docks or its editors said, which the frame shows; a drag one of its
    /// editors began, which the root lifts at once, and a change of whether one takes the drag
    /// over it, which the cursor shows; and what a late present or a hold kept, which the next
    /// frame hears.
    fn read_owed(&self) -> Vec<&'static str> {
        [
            (self.placing, "placed children the root has yet to show"),
            (
                !self.late.is_empty(),
                "has a present held for the next frame to take in",
            ),
            (
                !self.withheld.is_empty(),
                "has what it sent while held for the next frame to take in",
            ),
            (
                self.deferred.holds(),
                "sent after its frame was answered what the next frame takes in",
            ),
            (!self.docks.is_empty(), "has dock messages for the root"),
            (
                !self.told.is_empty(),
                "told the shell what the root has yet to act on",
            ),
            (self.drag.is_some(), "began a drag the root has yet to lift"),
            (self.restyled, "changed the cursor"),
        ]
        .into_iter()
        .filter_map(|(owes, why)| owes.then_some(why))
        .collect()
    }

    /// Whether the root's host holds the app back this frame (`set_drive`).
    fn held(&self) -> bool {
        DRIVE.with_borrow(|drive| drive.0.as_deref() == Some(self.app.as_str()))
    }

    fn heard(&mut self, heard: Heard) {
        // What the root serves no app yet is refused at once, so nothing the app asks waits on
        // it, but the shell's `tell`, which it takes and does nothing with. What an editor its
        // host opened asks never reaches here: the wire leaves it to the host (`forward`).
        let heard = match heard {
            Heard::Shell(ShellCall::Tell {
                instance,
                messages,
                reply,
            }) => {
                let (op, outcome) = reply.answer(&());
                self.wire.answer(op, outcome);
                self.hear_tell(instance, messages);
                return;
            }
            heard => match self.wire.refuse_unserved(heard) {
                Some(heard) => heard,
                None => return,
            },
        };
        match heard {
            Heard::Hello(hello) => {
                self.started = true;
                apps_changed();
                // A hello before the frame that would start its session (`Embedded::frame`)
                // came within its while.
                if *self.run.session.state() == SessionState::Idle {
                    let now = self.now;
                    self.run.session.start(millis(now));
                }
                let accepted = self.run.session.connect(&hello, self.run.preferences());
                self.wire.accept(&accepted);
                let opening = std::mem::take(&mut self.opening);
                if let Err(failure) = self.wire.relay_forwarded(opening) {
                    self.fail(failure);
                    return;
                }
                let queued = self.run.deliverable();
                self.wire.send(queued);
                self.tell();
            }
            Heard::Layout(layout) => {
                let layout = self.run.place(layout, |_| false);
                // The views it leaves out that the root may show again keep their last frame
                // (`keeps`), read before what it painted of them goes.
                let keeps = self.keeps();
                let laid_out = |screen: &ScreenId| {
                    layout
                        .screens
                        .iter()
                        .any(|placement| placement.screen == *screen)
                };
                self.painted.retain(|screen, _| laid_out(screen));
                self.presents.retain(|screen, _| laid_out(screen));
                self.loading.retain(laid_out);
                self.windows.retain(|screen, _| laid_out(screen));
                self.contents.retain(|screen, _| laid_out(screen));
                self.floats.retain(|screen, _| laid_out(screen));
                self.overlays.retain(|screen, _| laid_out(screen));
                self.claims.retain(|screen, _| laid_out(screen));
                self.laid_views.retain(|screen, _| laid_out(screen));
                self.backdrops.retain(|screen, _| laid_out(screen));
                self.bars.retain(laid_out);
                self.actions.retain(|screen, _| laid_out(screen));
                self.described.retain(|screen, _| laid_out(screen));
                self.used.retain(|screen, _| laid_out(screen));
                self.anchored.retain(|screen, _| laid_out(screen));
                // A window the layout no longer lists closed (its editor did).
                let floated = self.floating.len();
                self.floating.retain(|window| laid_out(&window.screen));
                let unfloated = self.floating.len() != floated;
                // A view the layout no longer has (an anchored view that closed) places nothing.
                let before = self.placed.len();
                self.placed.retain(|placements| {
                    layout.screens.iter().any(|placement| {
                        (placement.instance, placement.view)
                            == (placements.instance, placements.view)
                    })
                });
                if self.placed.len() != before {
                    self.placing = true;
                }
                self.run
                    .lay_out(layout, |placement| keeps.get(&placement.screen).copied());
                self.release_kept();
                if unfloated {
                    self.ask_screens();
                }
            }
            Heard::LaidOut(mut commit) => {
                // The windows it opened, moved, raised or closed, from a screen asked with
                // windows, which it is asked for (or no longer) at once.
                let requests = std::mem::take(&mut commit.window_requests);
                let screens = self.run.screens.clone();
                let (changed, held) = floating::hear(
                    &mut self.floating,
                    &screens,
                    requests,
                    self.pressed,
                    self.pointer,
                );
                // A press starts one move or resize: the next asks from where it then is. A move
                // grabs the window where it is drawn, on the band of one springing back.
                if let Some(mut held) = held {
                    let areas = self.window_areas();
                    self.spring.grab(&mut self.floating, &mut held, &areas);
                    self.held = Some(held);
                    self.pressed = None;
                }
                if changed {
                    self.ask_screens();
                }
                // A pick from a frame menu lets its editor open the palette for a few commits.
                self.menu_picked.retain(|_, left| {
                    *left = left.saturating_sub(1);
                    *left > 0
                });
                // Children that only move are placed at once; any that come or go wait for the
                // present that follows, which draws the holes they fill.
                self.laid_serial = self.laid_serial.max(commit.serial);
                for spaces in self.spaces.values_mut() {
                    spaces.confirm(self.laid_serial);
                }
                let placed = &self.placed;
                self.run
                    .holds
                    .heard_layout(&mut commit, |placements| only_moves(placed, placements));
                let children = std::mem::take(&mut commit.children);
                self.place(children);
                self.hear_sizes(std::mem::take(&mut commit.sizes));
                // Held with its children when they wait for the present, else heard now.
                self.hear_docks(std::mem::take(&mut commit.docks));
                let mut rekept = false;
                for report in &commit.reports {
                    self.contents.insert(report.screen, report.content);
                    self.floats.insert(report.screen, report.floating.clone());
                    self.overlays.insert(
                        report.screen,
                        report
                            .floating_painted
                            .iter()
                            .filter(|painted| !report.marks_painted.contains(painted))
                            .copied()
                            .collect(),
                    );
                    self.claims.insert(
                        report.screen,
                        report
                            .claims
                            .iter()
                            .filter(|claim| claim.modifiers.any())
                            .copied()
                            .collect(),
                    );
                    match report.laid_view {
                        Some(view) => self
                            .laid_views
                            .insert(report.screen, (view.view, view.scale)),
                        None => self.laid_views.remove(&report.screen),
                    };
                    self.backdrops
                        .insert(report.screen, report.backdrop.clone());
                    if report.anchored.is_none() && report.backdrop.is_some() {
                        self.last_backdrop.clone_from(&report.backdrop);
                    }
                    let kept = match report.work_area {
                        Some(area) => self.work_areas.insert(report.screen, area) != Some(area),
                        None => self.work_areas.remove(&report.screen).is_some(),
                    };
                    rekept |= kept;
                    if let Some(actions) = &report.actions {
                        self.actions.insert(report.screen, actions.clone());
                    }
                    if let Some((tree, kept)) =
                        report.description.as_ref().and_then(|description| {
                            let tree = description.tree.clone()?;
                            let kept = description.kept.clone();
                            Some((be_sdk_api::accesskit::TreeUpdate::from(tree), kept))
                        })
                    {
                        // A tree AccessKit would reject stops the app, as be-host-runtime stops
                        // one of its own: the rest of the window's tree is left as it was.
                        let graft = self
                            .described
                            .entry(report.screen)
                            .or_insert_with(|| Graft::new(next_document()));
                        if let Err(invalid) = graft.update(tree, &kept) {
                            self.fail(format!(
                                "it described its screen in an accessibility tree that is not one: {invalid}"
                            ));
                            return;
                        }
                    }
                    match &report.anchored {
                        Some(anchored) => {
                            let opened = self
                                .anchored
                                .get(&report.screen)
                                .map_or_else(next_opened, |held| held.opened);
                            self.anchored.insert(
                                report.screen,
                                Hanging {
                                    placement: anchored.clone(),
                                    floating: report.floating.clone(),
                                    opened,
                                },
                            );
                        }
                        None => {
                            self.anchored.remove(&report.screen);
                        }
                    }
                }
                // A work area that changed keeps the windows opened from it within it anew.
                if rekept && !self.floating.is_empty() {
                    self.ask_screens();
                }
                self.run.pacing.laid_out();
            }
            Heard::Presented(commit) => {
                self.run.holds.heard_presents(1);
                for held in self.run.holds.release_presented() {
                    if let Held::Laid(laid) = held {
                        self.hear_sizes(laid.sizes);
                        for window in laid.windows {
                            if self.windows.get(&window.screen) != Some(&window.window) {
                                self.windows.insert(window.screen, window.window);
                                self.window_changes += 1;
                            }
                        }
                        self.place(laid.children);
                        self.hear_docks(laid.docks);
                    }
                }
                // The root shows a present once it is taken in, so a kept frame whose view's
                // new frame it brings goes now (`Run::new`'s `draws_presents`).
                let release = self.run.shown.presented(
                    commit
                        .presented
                        .as_ref()
                        .map(|presented| presented.sequence),
                    0,
                );
                if let Some(presented) = commit.presented {
                    self.run.holds.heard_painted(presented.sequence);
                    // What a Running Apps panel lists of a painting: whether it was still
                    // loading, and its surface and size, not which present it was.
                    let mut changed = false;
                    for placement in &presented.painted {
                        changed |= match presented.loading.contains(&placement.screen) {
                            true => self.loading.insert(placement.screen),
                            false => self.loading.remove(&placement.screen),
                        };
                    }
                    for placement in presented.painted {
                        let listed = |placement: &ScreenPlacement| {
                            (placement.surface, placement.width, placement.height)
                        };
                        changed |= self.painted.get(&placement.screen).map(listed)
                            != Some(listed(&placement));
                        self.surfaces.insert(placement.surface, placement.clone());
                        self.present_serial += 1;
                        self.presents.insert(placement.screen, self.present_serial);
                        self.painted.insert(placement.screen, placement);
                    }
                    if changed {
                        apps_changed();
                    }
                }
                if release.kept {
                    self.release_kept();
                }
                self.run.pacing.presented(
                    self.now,
                    commit.animating,
                    commit.repaint_after_micros.map(Duration::from_micros),
                    commit.input_waiting,
                );
            }
            Heard::FrameNeeded => self.run.pacing.need(),
            Heard::MissingCharacters(characters) => self.ask_fallbacks(characters),
            Heard::Paintings(painted) => {
                self.painted_answer = Some(painted);
                self.wake();
            }
            Heard::ShutDown => self.run.session.shut_down(),
            Heard::Unanswered(failure) => {
                self.run
                    .session
                    .fail(SessionFailure::Protocol(failure.clone()));
                self.fail(failure);
            }
            // The root offers no published values yet; a watch it never sets waits until the
            // app drops it.
            Heard::Watch(..)
            | Heard::Unwatch(..)
            | Heard::Ended(_)
            | Heard::Withdrawn(_)
            | Heard::Answer(..)
            | Heard::Shell(_)
            | Heard::Blocks(..)
            | Heard::Service(_)
            | Heard::Network(..)
            | Heard::Debug(..)
            | Heard::Published(..) => {}
        }
    }

    /// Whether the editor `instance` may open the root's palette (`shell-message.open-palette`),
    /// as be-host's `may_open_palette` says: it shows a view, and either one of its screens has
    /// the keyboard or the person picked from its frame menu within its last
    /// `MENU_PICK_COMMITS` layout commits (whose "Command palette" asks for it while a menu the
    /// root draws has the keyboard), so an editor in the background cannot. The root opens no
    /// revision previews, which be-host also refuses: the block stack's history is the host's.
    fn may_open_palette(&mut self, instance: EditorInstanceId) -> bool {
        let picked = self.menu_picked.remove(&instance).is_some();
        let shown = self
            .painted
            .values()
            .any(|placement| placement.instance == instance);
        shown && (self.keyboard_screen(instance).is_some() || picked)
    }

    /// The screen of its editor `instance` that has the keyboard, if one has: of two (in two
    /// windows), the first by id, the same every time.
    fn keyboard_screen(&self, instance: EditorInstanceId) -> Option<ScreenId> {
        self.keyboard
            .iter()
            .copied()
            .filter(|screen| {
                self.run
                    .placement(*screen)
                    .is_some_and(|placement| placement.instance == instance)
            })
            .min()
    }

    /// Reads the clipboard for `screen`, which has the keyboard, in the formats its window takes
    /// a paste in (`window-requests.pastes`), or as plain text alone for a plain paste
    /// (`plain`, Ctrl+Shift+V), through the root's own `host.paste`. What it brings reaches
    /// `screen` only if it still has the keyboard once the read lands (`paste_into`): a paste
    /// never reaches a view that did not ask for it, however the keyboard moved meanwhile.
    fn ask_paste(&mut self, screen: ScreenId, plain: bool) {
        let formats = match plain {
            true => vec![be_lib_ui_types::clipboard::formats::TEXT.to_owned()],
            false => self
                .windows
                .get(&screen)
                .map(|window| window.pastes.clone())
                .unwrap_or_default(),
        };
        if formats.is_empty() {
            return;
        }
        let read = host::paste(formats);
        let state = self.this.clone();
        be_wasm_ops::guest::spawn(async move {
            let Some(item) = read
                .await
                .ok()
                .flatten()
                .and_then(|item| be_wasm_ops::decode::<be_lib_ui_types::ClipItem>(&item))
            else {
                return;
            };
            if let Some(state) = state.upgrade() {
                state.borrow_mut().paste_into(screen, item);
            }
        });
    }

    /// Asks the root's host for faces that draw `characters`, which no face the app has draws
    /// (`host.fallbacks`), and tells the app those there are, as be-host tells its own apps. The
    /// app asks for a character once.
    fn ask_fallbacks(&mut self, characters: Vec<char>) {
        let asked = host::fallbacks(characters);
        let state = self.this.clone();
        be_wasm_ops::guest::spawn(async move {
            let Some(fonts) = asked
                .await
                .ok()
                .flatten()
                .and_then(|fonts| be_wasm_ops::decode::<Fonts>(&fonts))
            else {
                return;
            };
            if let Some(state) = state.upgrade() {
                let mut state = state.borrow_mut();
                if state.failure.is_some() {
                    return;
                }
                let send = state
                    .run
                    .send_for_frame(vec![AppCall::Fonts(fonts).into()], Some);
                state.wire.send(send);
                state.flush();
            }
        });
    }

    /// Hands `screen` what a paste read for it brought, while it still has the keyboard.
    fn paste_into(&mut self, screen: ScreenId, item: be_lib_ui_types::ClipItem) {
        if self.failure.is_some() || !self.keyboard.contains(&screen) {
            return;
        }
        let mut batch = InputBatch::new(screen, false);
        for input in be_sdk_api::paste_events(item) {
            batch.push(TimedInput {
                input,
                time_micros: None,
                over: None,
            });
        }
        let send = self
            .run
            .send_for_frame(vec![AppCall::Input(batch).into()], Some);
        self.wire.send(send);
        self.flush();
    }

    /// Keeps what an editor told the shell that its root reads: the size its content wants,
    /// which a change of owes the root a frame (`placing`), whose settle hands it on.
    fn hear_tell(&mut self, instance: EditorInstanceId, messages: Vec<ShellMessage>) {
        // What an editor the root closed says after, before its app handled the close or kept
        // by a hold, is for no editor the root shows.
        if self.presenting.closed(instance) {
            return;
        }
        for message in messages {
            let size = match message {
                ShellMessage::IntrinsicSize(size) => size,
                // What the root acts on across its apps: kept for its next settle, which it is
                // owed (`Embedded::take_told`).
                ShellMessage::Menu(_)
                | ShellMessage::Details
                | ShellMessage::ChildMenuPick(_)
                | ShellMessage::CommitChild(_)
                | ShellMessage::DismissChild(_)
                | ShellMessage::CloseChild(_)
                | ShellMessage::LeaveFrame => {
                    self.told.push((instance, message));
                    self.wake();
                    continue;
                }
                // A paste it asks for, read for its screen that has the keyboard (`ask_paste`).
                ShellMessage::Paste => {
                    if let Some(screen) = self.keyboard_screen(instance) {
                        self.ask_paste(screen, false);
                    }
                    continue;
                }
                // What a dialog's placer's status says (its pick, its answer, whether it takes
                // Escape itself or shows as a card), which its host words that status from, the
                // settings an artifact's settings view edited, which its host applies once its
                // placer commits it. What an artifact's exporter, a headless editor the root runs,
                // says it makes or why making it failed, which its host tells the editors watching
                // the artifact. And what it copied, which its host puts on the clipboard.
                ShellMessage::Copy(_)
                | ShellMessage::Picked(_)
                | ShellMessage::CloseDialog(_)
                | ShellMessage::HandlesDismiss(_)
                | ShellMessage::ShowCard(_)
                | ShellMessage::ArtifactEdited(_)
                | ShellMessage::ArtifactDescribed(_)
                | ShellMessage::ArtifactFailed(_) => {
                    if let ShellMessage::HandlesDismiss(handles) = message {
                        match handles {
                            true => self.dismissing.insert(instance),
                            false => self.dismissing.remove(&instance),
                        };
                    }
                    let told = crate::stack::reached(|stack| {
                        stack.tell_shell(
                            self.instance.op(),
                            instance.0,
                            be_wasm_ops::encode(&vec![message]),
                        )
                    });
                    be_wasm_ops::guest::spawn(async move {
                        // A host that stopped answering stops the root too.
                        let _ = told.await;
                    });
                    continue;
                }
                // A move of its camera, which the root keeps (`camera`), with its next settle.
                ShellMessage::ChangeView(change) => {
                    self.view_changes.push((instance, change));
                    self.placing = true;
                    self.wake();
                    continue;
                }
                // Where its focus is, which the root walks to the block focused with its next
                // settle and tells its host as its shell's (`Children::tell_focus`). It owes the
                // root no frame of its own: a root that settles no children (be-sdk-root-testing)
                // never reads it, and would owe one for ever.
                // Whether it presents, which the root shows over the whole window with its next
                // frame, and which its host tells it back (`editor-event.presenting-changed`).
                ShellMessage::Present(presents) => {
                    if !self.presenting.hear(instance, presents) {
                        continue;
                    }
                    let told = crate::stack::reached(|stack| {
                        stack.tell_shell(
                            self.instance.op(),
                            instance.0,
                            be_wasm_ops::encode(&vec![ShellMessage::Present(presents)]),
                        )
                    });
                    be_wasm_ops::guest::spawn(async move {
                        // A host that stopped answering stops the root too.
                        let _ = told.await;
                    });
                    self.wake();
                    continue;
                }
                ShellMessage::Focused(focus) => {
                    self.focus_reports.insert(instance, focus);
                    continue;
                }
                // The root's palette, asked for from the editor's menu or its own chord: the
                // root opens it with its next frame (`Embedding::take_palette_ask`).
                ShellMessage::OpenPalette(mode) => {
                    if self.may_open_palette(instance) {
                        self.palette_asked = Some((instance, mode));
                        self.wake();
                    }
                    continue;
                }
                // A drag its root carries once it hears it (`Embedding::input`).
                ShellMessage::DragBlock(start) => {
                    self.drag = Some(start);
                    self.wake();
                    continue;
                }
                ShellMessage::DragAccepted(accepted) => {
                    let changed = match accepted {
                        true => self.accepting.insert(instance),
                        false => self.accepting.remove(&instance),
                    };
                    // The cursor over it says so at once.
                    if changed {
                        self.restyled = true;
                        self.wake();
                    }
                    continue;
                }
                _ => continue,
            };
            let before = match size {
                Some(size) => self.intrinsics.insert(instance, size),
                None => self.intrinsics.remove(&instance),
            };
            if before != size {
                self.placing = true;
                self.wake();
            }
        }
    }

    /// Tells the app what it has yet to hear of what every app is told once it runs: the fonts
    /// its root's host bundles, whether to describe its screens (`set_describing`), the
    /// person's preferences (`set_preferences`), and the UTC offset its host last gave it
    /// (`set_clock`).
    fn tell(&mut self) {
        let fonts = Rc::clone(&self.fonts);
        let telling = Telling {
            fonts: || (*fonts).clone(),
            describing: describing(),
            preferences: preferences(),
            utc_offset: CLOCK.get().2,
        };
        self.told_describing = telling.describing;
        let told = self.run.tell(telling);
        let send = self
            .run
            .send_for_frame(told.into_iter().map(Into::into).collect(), Some);
        self.wire.send(send);
        self.tell_types();
    }

    /// Tells the app the stack's instance's catalog (`stack.block-types`) once it runs, if it has yet to hear
    /// the catalog as it is now: the block types, templates and editors it names and draws
    /// blocks by, and the debug templates it offers.
    fn tell_types(&mut self) {
        if !self.started || self.failure.is_some() {
            return;
        }
        let Some(types) = TYPES.with_borrow(Clone::clone) else {
            return;
        };
        if types.generation == self.told_types {
            return;
        }
        self.told_types = types.generation;
        self.wire
            .app_call(AppCall::BlockTypes(types.catalog.clone()));
        self.wire
            .app_call(AppCall::DebugTemplates(types.debug_templates.clone()));
        // What it draws may change with it: the root owes the frame that shows it, which a
        // host waiting for its root to settle waits for.
        self.run.pacing.need();
        self.flush();
        self.wake();
    }

    /// Hands the stack's instance what the app sent it, under the editor the stack's instance opened
    /// (`stack.forward`). The call's `Start` goes out as it is made, before the task awaiting
    /// it is spawned (be-wasm-ops' `guest::call`), so the host hears each app's frames in the
    /// order it sent them.
    fn forward(&mut self) {
        // Held until the root reaches the stack: an app it spawned as it started (`warm_app`)
        // may send before then, and the stack must hear all of it.
        if crate::stack::reach().is_none() {
            return;
        }
        let frames = self.wire.take_forwarded();
        if frames.is_empty() {
            return;
        }
        let forwarded = crate::stack::reached(|stack| stack.forward(self.instance.op(), frames));
        be_wasm_ops::guest::spawn(async move {
            // A host that stopped answering stops the root too.
            let _ = forwarded.await;
        });
    }

    /// Relays the app what the stack's instance sent it (`stack.forwarded`), after the frames that
    /// open its editors: before its hello, held with them. The order holds because the host
    /// answers the open-editor call with those frames before it forwards anything, and the guest
    /// executor runs tasks first in, first out.
    fn relay(&mut self, frames: Vec<Vec<u8>>) {
        if self.failure.is_some() {
            return;
        }
        if !self.started {
            self.opening.extend(frames);
            return;
        }
        if let Err(failure) = self.wire.relay_forwarded(frames) {
            self.fail(failure);
            return;
        }
        // What the host sent may change what the app draws (a screen asked anew, an answer it
        // shows), so the root owes the frame that shows it, as be-host-runtime's
        // `Run::send_for_frame` owes one for what it sends: a host waiting for its root to
        // settle waits for that frame, not only for the app to ask for it on its own.
        self.run.pacing.need();
        self.flush();
        self.wake();
    }

    /// Notes a session that failed, as one that timed out starting does.
    fn failed_session(&mut self) {
        if self.failure.is_none()
            && let SessionState::Failed(failure) = self.run.session.state()
        {
            let failure = format!("the app's session failed: {failure:?}");
            self.fail(failure);
        }
    }

    /// Keeps the room the screens asked to fit their content used, as a layout said.
    fn hear_sizes(&mut self, sizes: Vec<ViewSize>) {
        let mut changed = false;
        for size in sizes {
            let used = vec2(size.logical.x, size.logical.y);
            changed |= self.used.insert(size.screen, used) != Some(used);
        }
        // A Running Apps panel lists the room each screen used.
        if changed {
            apps_changed();
        }
    }

    fn fail(&mut self, failure: String) {
        if self.failure.is_none() {
            apps_changed();
        }
        self.failure.get_or_insert(failure);
        self.opening.clear();
        // What a stopped app sent is acted on no more.
        self.deferred.clear();
        self.presenting.fail();
        self.wake();
    }

    /// Sends the app what the wire has for it. Nothing waits for the send's answer: the instance
    /// takes frames in the order they are sent.
    fn flush(&mut self) {
        let frames = self.wire.take_outbound();
        if !frames.is_empty() {
            self.instance.send(frames).detach();
        }
    }

    fn wake(&mut self) {
        for waker in self.waiting.drain(..) {
            waker.wake();
        }
    }
}

/// The catalog as the root last heard it, which every app it runs is told: the stack's
/// (`be3:stack`'s `block-types`).
struct Types {
    generation: u64,
    catalog: Catalog,
    debug_templates: Vec<DebugTemplate>,
    apps: Vec<be_wasm_stack_api::FoundApp>,
}

thread_local! {
    /// The host's catalog, once heard.
    static TYPES: RefCell<Option<Rc<Types>>> = const { RefCell::new(None) };
    /// Every app the root runs, which is told the host's catalog as it changes.
    static APPS: RefCell<Vec<Weak<RefCell<State>>>> = const { RefCell::new(Vec::new()) };
    /// Whether the root hears the catalog.
    static HEARING_TYPES: Cell<bool> = const { Cell::new(false) };
    /// The stack's catalog as last heard, which makes `TYPES`.
    static HEARD_TYPES: RefCell<Option<be_wasm_stack_api::BlockCatalog>> =
        const { RefCell::new(None) };
    /// How many catalogs the apps were told, which counts the one told next.
    static TOLD_TYPES: Cell<u64> = const { Cell::new(0) };
    /// Which hearing of the stack's catalog is the one that tells the apps: each new one, and
    /// the hearing of the catalog ending, ends those before it (`hear_catalog_through`).
    static CATALOG_EPOCH: Cell<u64> = const { Cell::new(0) };
    /// The apps whose editors the stack's instance opened, by their instances' handles, which hear
    /// what the stack's instance sends them (`stack.forwarded`).
    static RELAYS: RefCell<HashMap<u64, Weak<RefCell<State>>>> = RefCell::default();
    /// Whether a task hears what the root's host sends its apps.
    static HEARING_HOST: Cell<bool> = const { Cell::new(false) };
}

thread_local! {
    /// What `when_apps_change` was handed.
    static APPS_CHANGE: RefCell<Option<Rc<dyn Fn()>>> = RefCell::new(None);
}

/// Calls `heard` whenever what the root's Running Apps panel lists changes: an app the root runs
/// says hello or stops, an `Embedding` embeds or lets go of one, the host's staged apps change
/// (`staged_apps`), or a screen an app shows changes as `Embedded::screens_shown` lists it. It may be called while an app's state is held, so it only notes the
/// change and wakes the root, which reads the apps (`Embedding::apps`) with its next frame.
pub fn when_apps_change(heard: impl Fn() + 'static) {
    APPS_CHANGE.set(Some(Rc::new(heard)));
}

/// Says what the root's Running Apps panel lists changed (`when_apps_change`).
pub(crate) fn apps_changed() {
    if let Some(heard) = APPS_CHANGE.with_borrow(Clone::clone) {
        heard();
    }
}

/// The apps the stack's instance found staged, as it last said (`stack.block-types`): none until the
/// root runs an app, which hears them.
pub fn staged_apps() -> Vec<be_wasm_stack_api::FoundApp> {
    TYPES
        .with_borrow(|types| types.as_ref().map(|types| types.apps.clone()))
        .unwrap_or_default()
}

/// The catalog the apps the root runs were last told, and which telling it was (counted from
/// 1): none until the stack's was heard. A
/// root reads it to list block types and editors itself; `when_apps_change` says it changed.
pub fn told_catalog() -> Option<(u64, Catalog)> {
    TYPES.with_borrow(|types| {
        types
            .as_ref()
            .map(|types| (types.generation, types.catalog.clone()))
    })
}

/// Whether the root runs the staged app `app` as `handle`, an app whose editors its host or
/// the stack's instance serves (`relay_to`).
pub(crate) fn runs(handle: u64, app: &str) -> bool {
    RELAYS
        .with_borrow(|relays| relays.get(&handle).and_then(Weak::upgrade))
        .is_some_and(|state| state.borrow().app == app)
}

/// Relays the app `state` runs as `handle` what the root's host sends it, hearing the host
/// from now on if nothing did yet.
fn relay_to(handle: u64, state: &Rc<RefCell<State>>) {
    RELAYS.with_borrow_mut(|relays| {
        relays.retain(|_, state| state.strong_count() > 0);
        relays.insert(handle, Rc::downgrade(state));
    });
    hear_host_again();
}

/// Hears the host if it relays to any app and nothing hears it: an app spawned before the root
/// reached a stack (`warm_app`) found none to hear, so reaching one hears it again
/// (`stack::reach_through`).
pub(crate) fn hear_host_again() {
    let relaying = RELAYS.with_borrow(|relays| !relays.is_empty());
    if relaying && !HEARING_HOST.replace(true) {
        be_wasm_ops::guest::spawn(hear_host());
    }
}

/// Tells the app `state` runs the host's catalog once it runs and each time it changes, hearing
/// the catalog from now on if nothing did yet.
fn tell_types_to(state: &Rc<RefCell<State>>) {
    APPS.with_borrow_mut(|apps| {
        apps.retain(|state| state.strong_count() > 0);
        apps.push(Rc::downgrade(state));
    });
    if !HEARING_TYPES.replace(true) {
        hear_types();
    }
}

/// Hears the catalog as it changes and tells every app the root runs: the stack's, of the
/// instance the root reaches (`stack::reach`, and each reached after). A catalog the root cannot
/// read is told no app: each keeps the one it heard before.
fn hear_types() {
    if let Some(stack) = crate::stack::reach() {
        hear_catalog_through(stack);
    }
}

/// Hears the catalog of the stack's instance `stack` while the root reaches it and no later
/// hearing replaced this one, once it hears the catalog at all: the stack spawned again is heard
/// afresh (`stack::reach_through`), and the hearing before it ends.
pub(crate) fn hear_catalog_through(stack: crate::stack::Stack) {
    if !HEARING_TYPES.get() {
        return;
    }
    let epoch = CATALOG_EPOCH.get() + 1;
    CATALOG_EPOCH.set(epoch);
    be_wasm_ops::guest::spawn(async move {
        let mut seen = 0;
        while let Ok(heard) = stack.block_types(seen).await {
            if CATALOG_EPOCH.get() != epoch || !crate::stack::reaches(&stack) {
                return;
            }
            seen = heard.generation;
            HEARD_TYPES.set(Some(heard));
            tell_types();
        }
    });
}

/// Tells every app the root runs the catalog as last heard, once it is.
fn tell_types() {
    let types = HEARD_TYPES.with_borrow(|catalog| {
        let catalog = catalog.as_ref()?;
        let told = be_sdk_api::ops::decode::<Catalog>(&catalog.catalog)?;
        let debug_templates =
            be_sdk_api::ops::decode::<Vec<DebugTemplate>>(&catalog.debug_templates)?;
        Some((told, debug_templates, catalog.apps.clone()))
    });
    let Some((catalog, debug_templates, apps)) = types else {
        return;
    };
    let generation = TOLD_TYPES.get() + 1;
    TOLD_TYPES.set(generation);
    TYPES.set(Some(Rc::new(Types {
        generation,
        catalog,
        debug_templates,
        apps,
    })));
    apps_changed();
    let apps: Vec<Rc<RefCell<State>>> = APPS.with_borrow_mut(|apps| {
        apps.retain(|state| state.strong_count() > 0);
        apps.iter().filter_map(Weak::upgrade).collect()
    });
    for state in apps {
        state.borrow_mut().tell_types();
    }
}

/// Stops the app whose state is `state`, for `why`: its hearing lets go of the instance.
fn stop(state: &RefCell<State>, why: String) {
    let mut state = state.borrow_mut();
    state.fail(why);
    state.stop.stopped.set(true);
    if let Some(waker) = state.stop.waker.take() {
        waker.wake();
    }
}

/// Hears what the stack's instance the root reaches sends the apps it spawned
/// (`stack.forwarded`) and relays each its own, until that instance stops answering: then the
/// one reached in its place, if any, is heard instead.
async fn hear_host() {
    let Some(stack) = crate::stack::reach() else {
        HEARING_HOST.set(false);
        return;
    };
    while let Ok(relayed) = stack.forwarded().await {
        for relayed in relayed {
            let state =
                RELAYS.with_borrow(|relays| relays.get(&relayed.instance).and_then(Weak::upgrade));
            // An app the root let go of is stopped: what the host still sent it goes nowhere.
            let Some(state) = state else {
                continue;
            };
            state.borrow_mut().relay(relayed.frames);
            // Its editors broke the app protocol: the stack serves them no more, and the app
            // stops, as be-host stops an app of its own that breaks it.
            if let Some(why) = relayed.broke {
                stop(&state, format!("it broke the app protocol: {why}"));
            }
        }
    }
    HEARING_HOST.set(false);
    if !crate::stack::reaches(&stack) && crate::stack::reach().is_some() {
        hear_host_again();
    }
}

/// Hears the app until it stops or the last `Embedded` of it goes: then it lets go of the
/// instance, which stops it. Once the instance started, the app's session starts with the next
/// frame, and it has the session's while from then to say hello.
async fn hear(state: Weak<RefCell<State>>, instance: Rc<Instance>, stop: Rc<Stop>) {
    match until_stopped(&stop, instance.started()).await {
        None => return,
        Some(started) => {
            let Some(state) = state.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            match started {
                Ok(Ok(())) => {
                    state.loaded = true;
                    state.run.pacing.need();
                    state.wake();
                }
                Ok(Err(failure)) => return state.fail(format!("the app stopped: {failure}")),
                Err(error) => {
                    return state
                        .fail(format!("the host stopped answering for the app: {error:?}"));
                }
            }
        }
    }
    loop {
        let next = until_stopped(&stop, instance.next()).await;
        let (Some(next), Some(state)) = (next, state.upgrade()) else {
            return;
        };
        let mut state = state.borrow_mut();
        match next {
            Ok(Ok(frames)) => state.receive(frames),
            Ok(Err(failure)) => {
                state.fail(format!("the app stopped: {failure}"));
                return;
            }
            Err(error) => {
                state.fail(format!("the host stopped answering for the app: {error:?}"));
                return;
            }
        }
    }
}

/// What `future` answers, or none once the app is stopped (`Embedded::stop`).
async fn until_stopped<F: Future>(stop: &Stop, future: F) -> Option<F::Output> {
    let mut future = pin!(future);
    std::future::poll_fn(|context| {
        if stop.stopped.get() {
            return Poll::Ready(None);
        }
        *stop.waker.borrow_mut() = Some(context.waker().clone());
        future.as_mut().poll(context).map(Some)
    })
    .await
}

/// Whether `placements` only moves the children its view placed before, as be-host-runtime's
/// `Instances::only_moves` says: the same children, in the same order, modes and layers.
fn only_moves(placed: &[ChildPlacements], placements: &ChildPlacements) -> bool {
    let Some(current) = placed
        .iter()
        .find(|placed| (placed.instance, placed.view) == (placements.instance, placements.view))
    else {
        return placements.children.is_empty();
    };
    let kept = |child: &ChildPlacement| {
        (
            child.child,
            child.mode,
            child.own_frame,
            child.top_bar,
            child.layer,
            child.intrinsic,
        )
    };
    current.children.len() == placements.children.len()
        && current
            .children
            .iter()
            .zip(&placements.children)
            .all(|(current, next)| kept(current) == kept(next))
}

/// Whether `input` ends a press or the focus: what a screen that went still hears.
fn ends(input: &Input) -> bool {
    matches!(
        input,
        Input::PointerButton { pressed: false, .. }
            | Input::Touch {
                phase: TouchPhase::End | TouchPhase::Cancel,
                ..
            }
            | Input::Pen {
                phase: PenPhase::Up(_) | PenPhase::Gone,
                ..
            }
            | Input::PointersCancelled
            | Input::PointerLeft
            | Input::Focus(false)
    )
}

/// How long after a frame a window springing back is stepped again: a frame at 60 Hz.
const SPRING_FRAME: Duration = Duration::from_micros(16_667);

/// The pixels per point a screen is painted at.
fn raster(placement: &ScreenPlacement) -> f32 {
    match placement.raster_millis {
        0 => 1.0,
        millis => millis as f32 / 1000.0,
    }
}

/// The layer showing an instance's screen: hashed from both under a tag of its own, as
/// `LayerId::root` is, so it is no other layer's id.
fn screen_layer(instance: u64, screen: ScreenId) -> LayerId {
    LayerId(std::hash::BuildHasher::hash_one(
        &be_lib_stable_hash::State::default(),
        ("screen", instance, screen.0),
    ))
}

/// The layer drawing the `at`th overlay of the screen `screen_layer` shows
/// (`Embedded::overlay_layers`): hashed from both under a tag of its own.
fn overlay_layer(screen_layer: LayerId, at: usize) -> LayerId {
    LayerId(std::hash::BuildHasher::hash_one(
        &be_lib_stable_hash::State::default(),
        ("overlay", screen_layer.0, at),
    ))
}

thread_local! {
    /// The host's wall clock at a time of the frame clock, and its UTC offset in seconds, as
    /// the root's frame last said (`set_clock`).
    static CLOCK: Cell<(Duration, Duration, i32)> =
        const { Cell::new((Duration::ZERO, Duration::ZERO, 0)) };
}

/// Takes the host's wall clock, `wall` since the Unix epoch, at the frame clock's `now`, and
/// its UTC offset in seconds, as the root's frame request says them (`frame-request`'s
/// `wall-clock` and `utc-offset`): the apps it embeds are told the wall clock with each frame
/// they draw, as be-host tells its own, and the offset as they say hello (a change of it later
/// reaches only apps that start after).
pub fn set_clock(now: Duration, wall: Duration, utc_offset: i32) {
    CLOCK.set((now, wall, utc_offset));
    FRAMES.set(FRAMES.get() + 1);
    for waker in FRAME_WAITERS.take() {
        waker.wake();
    }
}

thread_local! {
    /// How many frames the root was handed (`set_clock`).
    static FRAMES: Cell<u64> = const { Cell::new(0) };
    /// The tasks waiting for the next frame (`next_frame`).
    static FRAME_WAITERS: std::cell::RefCell<Vec<std::task::Waker>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// The frame clock's time, as the root's frame last said (`set_clock`): however long ago that
/// frame was, while the root draws none. `next_frame` waits for a fresh one.
pub fn now() -> Duration {
    CLOCK.get().0
}

/// The frame clock's time at the next frame the root is handed, which the root asks its host
/// for (`Embedding::wants`), drawing nothing else: what `now` is while the root drew nothing
/// for a while.
pub async fn next_frame() -> Duration {
    let seen = FRAMES.get();
    std::future::poll_fn(|context| {
        if FRAMES.get() != seen {
            return std::task::Poll::Ready(now());
        }
        FRAME_WAITERS.with_borrow_mut(|waiters| waiters.push(context.waker().clone()));
        std::task::Poll::Pending
    })
    .await
}

/// Whether a task waits for the next frame (`next_frame`), which the root then wants at once.
pub(crate) fn frame_awaited() -> bool {
    FRAME_WAITERS.with_borrow(|waiters| !waiters.is_empty())
}

thread_local! {
    /// The person's preferences as the root's frame last said (`set_preferences`).
    static PREFERENCES: Cell<Preferences> = Cell::new(Preferences::default());
}

/// Takes the person's preferences as the root's host resolves them (`frame-request`'s
/// `preferences`): the apps it embeds are told them as they say hello, and again as they change,
/// as be-host tells its own.
pub fn set_preferences(preferences: Preferences) {
    PREFERENCES.set(preferences);
}

/// The person's preferences as the root's frame last said (`set_preferences`).
fn preferences() -> Preferences {
    PREFERENCES.get()
}

thread_local! {
    /// Whether the root's host asks for the root's accessibility tree (`set_describing`).
    static DESCRIBING: Cell<bool> = const { Cell::new(false) };
    /// Whether the root's shell lays out as on a phone (`set_phone`).
    static PHONE: Cell<bool> = const { Cell::new(false) };
    /// The staged app the root's host holds back, and whether it takes presents in late
    /// (`set_drive`).
    static DRIVE: RefCell<(Option<String>, bool, bool)> =
        const { RefCell::new((None, false, false)) };
    /// The next document a grafted tree's nodes are numbered in (`next_document`).
    static NEXT_DOCUMENT: Cell<u32> = const { Cell::new(1) };
}

/// Whether the root's host asks for the root's accessibility tree this frame, as its frame
/// request says (`frame-request.describe`): while it does, the apps the root embeds are asked
/// to describe their screens, which the root grafts into its own tree (`Embedding::describe`).
pub fn set_describing(describing: bool) {
    DESCRIBING.set(describing);
}

/// Whether the root's host asks for its accessibility tree (`set_describing`).
pub fn describing() -> bool {
    DESCRIBING.get()
}

/// Takes whether the root's shell said it lays out as on a phone, as the stack the root reaches
/// says (`EditorAsks::phone_layout`, which `relay_editor_asks` hears): every frame the root asks of the
/// apps it embeds says it (`FrameSpec::phone`), as be-host's frames say it to its own.
pub(crate) fn set_phone(phone: bool) {
    PHONE.set(phone);
}

/// Whether the root's shell lays out as on a phone (`set_phone`).
pub fn phone() -> bool {
    PHONE.get()
}

/// Takes what `drive` asks of the apps the root runs, as its frame request says
/// (`frame-request.held`, `frame-request.presents-late`, `frame-request.clock-stopped`): the
/// staged app whose instances the root hears nothing from, counting them settled, until the
/// hold ends (`drive hold`); whether a present is taken in only as the root's next frame
/// starts, so a frame is drawn between an app's layout and its present (`drive present late`),
/// as be-host takes in its own apps'; and whether the host's clock is stopped (`drive clock
/// stop`): while it is, what an app sends after the frame asked of it was answered is taken in
/// as the next frame starts (`Deferred`).
pub fn set_drive(held: Option<String>, presents_late: bool, clock_stopped: bool) {
    DRIVE.set((held, presents_late, clock_stopped));
}

/// Each app the root runs that holds what it sent for the root's next frame
/// (`take_in_deferred`), as `owes` names it.
pub(crate) fn deferred_owes() -> Vec<String> {
    APPS.with_borrow(|apps| {
        apps.iter()
            .filter_map(Weak::upgrade)
            .filter_map(|state| {
                let state = state.borrow();
                (state.failure.is_none() && state.deferred.holds()).then(|| {
                    format!(
                        "{} sent after its frame was answered what the next frame takes in",
                        state.app
                    )
                })
            })
            .collect()
    })
}

/// The root's frame starts: every app it runs takes in what it sent after the frame asked of it
/// was answered while the clock was stopped (`Deferred`), in the order it came. An app's own
/// frame does too, but an app the root frames no more (its editor closed, it shutting down)
/// has none, and what it sent would wait for one for ever.
pub fn take_in_deferred() {
    let apps: Vec<Rc<RefCell<State>>> =
        APPS.with_borrow(|apps| apps.iter().filter_map(Weak::upgrade).collect());
    for state in apps {
        let mut state = state.borrow_mut();
        let deferred = state.deferred.next_frame();
        if !deferred.is_empty() && state.failure.is_none() {
            state.receive(deferred);
        }
    }
}

fn presents_late() -> bool {
    DRIVE.with_borrow(|drive| drive.1)
}

fn clock_stopped() -> bool {
    DRIVE.with_borrow(|drive| drive.2)
}

/// What an app sends after the frame the root asked of it was answered, while the root's host
/// has its clock stopped (`frame-request.clock-stopped`): kept as it came until the root's next
/// frame starts, which takes it in first. What it sends unasked (an answer relayed through the
/// host, work it went on with) then lands in that frame however soon it came, so each run of a
/// driven host, which settles every app between frames under `step on`, draws the same frames.
/// Everything is held, an answer the root waits for itself too (the app's paintings, which
/// drive's `paint` waits a frame for): letting one through would let through what was held
/// before it, by how soon it came.
#[derive(Debug, Default)]
pub(crate) struct Deferred {
    /// Whether the frame asked of the app in the root's frame now was answered while the clock
    /// is stopped, until the next frame starts.
    answered: bool,
    held: Vec<Vec<u8>>,
}

impl Deferred {
    /// The frame asked of the app was answered; while `clock_stopped`, what it sends from now on
    /// waits for the next frame.
    pub(crate) fn answered(&mut self, clock_stopped: bool) {
        self.answered = clock_stopped;
    }

    /// The root's next frame starts: what was held, in the order it came, to take in first.
    pub(crate) fn next_frame(&mut self) -> Vec<Vec<u8>> {
        self.answered = false;
        std::mem::take(&mut self.held)
    }

    /// `frames` the app sent now: to take in at once, or none while they are held.
    pub(crate) fn came(
        &mut self,
        frames: Vec<Vec<u8>>,
        clock_stopped: bool,
    ) -> Option<Vec<Vec<u8>>> {
        if self.answered && clock_stopped {
            self.held.extend(frames);
            return None;
        }
        Some(frames)
    }

    /// Whether it holds anything for the next frame.
    pub(crate) fn holds(&self) -> bool {
        !self.held.is_empty()
    }

    /// Lets go of what it holds: the app stopped.
    pub(crate) fn clear(&mut self) {
        self.held.clear();
    }
}

/// A document of its own for a tree the root grafts into its own: no two share one, and none is
/// 0, which the root's own window node is in.
pub fn next_document() -> u32 {
    let document = NEXT_DOCUMENT.get();
    NEXT_DOCUMENT.set(document + 1);
    document
}

/// The wall clock at the frame clock's `now`, from the last the root was told.
fn wall_clock_at(now: Duration) -> Duration {
    let (at, wall, _) = CLOCK.get();
    match now.checked_sub(at) {
        Some(since) => wall + since,
        None => wall.saturating_sub(at - now),
    }
}

fn millis(now: Duration) -> u64 {
    u64::try_from(now.as_millis()).unwrap_or(u64::MAX)
}

/// What `screen` is drawn from: the last frame kept of it while the app draws it anew, else
/// what the app last painted of it (`painted`).
fn shown_from<'a>(
    run: &'a Run<()>,
    painted: &'a HashMap<ScreenId, ScreenPlacement>,
    screen: ScreenId,
) -> Option<&'a ScreenPlacement> {
    match run.shown.keeps(screen) {
        true => run.placement(screen),
        false => painted.get(&screen),
    }
}

/// The last frame of each screen of `run`'s layout that stays once the app's layout leaves it
/// out, as be-host keeps them (be-sdk-app-host's `Shown::keep_left_out`): what the app last
/// painted of it (`painted`), which may be on an earlier surface than its layout's where it was
/// laid out anew and not painted since, of an editor the root still asks a screen of (a dock tab
/// or bar hidden with its tab, whose editor its dock keeps open), but none of a screen that
/// `closes` once it is left out.
fn frames_kept(
    run: &Run<()>,
    painted: &HashMap<ScreenId, ScreenPlacement>,
    closes: impl Fn(ScreenId) -> bool,
) -> HashMap<ScreenId, ScreenPlacement> {
    run.layout()
        .screens
        .iter()
        .filter(|placement| {
            !closes(placement.screen)
                && run
                    .screens
                    .iter()
                    .any(|request| request.instance == placement.instance)
        })
        .filter_map(|placement| Some((placement.screen, *painted.get(&placement.screen)?)))
        .collect()
}

/// The screens whose layers an app's root names not shown (`Embedded::kept_layers`): those
/// whose last frames `run` keeps, then those its layout places, but those `anchored`, which are
/// named as anchored views wherever they show.
fn kept_screens(run: &Run<()>, anchored: impl Fn(ScreenId) -> bool) -> Vec<ScreenId> {
    let mut screens: Vec<ScreenId> = run
        .shown
        .kept_placements()
        .iter()
        .map(|placement| placement.screen)
        .collect();
    for placement in &run.layout().screens {
        if !anchored(placement.screen) && !screens.contains(&placement.screen) {
            screens.push(placement.screen);
        }
    }
    screens
}

/// Lets go of each kept frame whose editor the root no longer asks a screen of or whose view's
/// new frame it has taken in (`Shown::release_kept`). One let go of for a view laid out again but
/// not painted since is still what the app last painted of it, which shows until it paints the
/// view (an app need not repaint a view that did not change), so the view never leaves the
/// root's list in between, and is kept again if it is hidden first.
fn release_frames_kept(run: &mut Run<()>, painted: &mut HashMap<ScreenId, ScreenPlacement>) {
    let editors: HashSet<EditorInstanceId> =
        run.screens.iter().map(|request| request.instance).collect();
    let kept = run.shown.kept_placements();
    run.shown.release_kept(0, |screen| {
        kept.iter()
            .any(|placement| placement.screen == screen && editors.contains(&placement.instance))
    });
    for placement in kept {
        if !run.shown.keeps(placement.screen)
            && editors.contains(&placement.instance)
            && run.layout().placement(placement.screen).is_some()
        {
            painted.entry(placement.screen).or_insert(placement);
        }
    }
}

mod presenting;

#[cfg(test)]
mod tests;
