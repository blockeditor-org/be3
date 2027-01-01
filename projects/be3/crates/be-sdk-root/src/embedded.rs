//! One app a root guest spawned, run as its host: the app protocol's host half over the
//! instance's channel.

use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    future::Future,
    pin::pin,
    rc::{Rc, Weak},
    task::{Poll, Waker},
    time::Duration,
};

use crate::changes::{self, Marked, changed};
use be_lib_geometry::{Pos2, Rect, Vec2, pos2, vec2};
use be_lib_layers::{Affine, Area, Layer, LayerId, LayerInput, PressAreas, Surface};
use be_lib_stable_hash::{HashMap, HashSet};
use be_lib_ui_types::effect::EffectSlab;
use be_lib_ui_types::input::{Input, Keystroke, Modifiers, PenPhase, TouchPhase};
use be_lib_ui_types::{KeyChord, PressClaim};
use be_sdk_api::AnchorSpace;
use be_sdk_api::AnchoredPlacement;
use be_sdk_api::AppInput;
use be_sdk_api::Catalog;
use be_sdk_api::ChildPlacement;
use be_sdk_api::ChildPlacements;
use be_sdk_api::DebugTemplate;
use be_sdk_api::DockMessage;
use be_sdk_api::DockUpdate;
use be_sdk_api::EditorInstanceId;
use be_sdk_api::EditorReport;
use be_sdk_api::EditorShown;
use be_sdk_api::EditorState;
use be_sdk_api::Fonts;
use be_sdk_api::HostTransform;
use be_sdk_api::ImeArea;
use be_sdk_api::InputBatch;
use be_sdk_api::InputOver;
use be_sdk_api::Insets;
use be_sdk_api::Pos2 as ViewPos2;
use be_sdk_api::Preferences;
use be_sdk_api::ScreenId;
use be_sdk_api::ScreenPlacement;
use be_sdk_api::ScreenRequest;
use be_sdk_api::Scrim;
use be_sdk_api::SurfaceSpec;
use be_sdk_api::Surroundings;
use be_sdk_api::TimedInput;
use be_sdk_api::Vec2 as ViewVec2;
use be_sdk_api::ViewId;
use be_sdk_api::ViewPlacement;
use be_sdk_api::ViewRef;
use be_sdk_api::ViewReport;
use be_sdk_api::ViewSize;
use be_sdk_api::ViewState;
use be_sdk_api::ViewportMetrics;
use be_sdk_api::WindowRequests;
use be_sdk_api::accessibility::Color;
use be_sdk_api::shell_types::DragStart;
use be_sdk_api::shell_types::{ChildCreation, ShellMessage};
use be_sdk_api::shell_types::{EditorNotice, SurfaceEvent};
use be_sdk_app_host::{
    accessibility::{Graft, Placing},
    anchored,
    calls::{AppCall, Heard},
    holds::Held,
    pacing::{Ask, Asking, FRAME_TIMEOUT, Pacing, just_after},
    run::Run,
    sent::Sent,
    session::{LOAD_TIMEOUT, Session, SessionFailure, SessionState},
    wire::Wire,
};
use be_wasm_root_api::host::guest as host;
use be_wasm_stack_api::{OpenedEditor, Shown, ShownBlock};

use crate::floating::{self, Floating};
use crate::held::{Places, SIZE_SLACK};
use be_wasm_sandbox_api::sandbox::{
    Config, ExtensionGrant, Grant, GrantName, Module, SandboxGrant, SiblingGrant, guest::Instance,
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

/// How many of its layout commits a pick from an editor's frame menu, or a chord pressed on the
/// root's dock for it, lets it open the palette for.
const ACTED_ON_COMMITS: u32 = 2;

/// What `Embedded::spawn_block` starts: the editor of a block, which the stack's instance opens and
/// serves (`be3:stack`'s `open-editor`), in the app it names (`stack.editor-of`).
pub struct BlockSpawn {
    /// The block, and the editor and view block its placement names, if any.
    pub shown: ShownBlock,
    /// The screens asked of the editor, given the instance the host opened it as.
    pub screens: Box<dyn FnOnce(EditorInstanceId) -> Vec<ScreenRequest>>,
    /// The surface the app draws to, granted if its hello asks for one.
    pub surface: SurfaceSpec,
    /// The fonts the app is told once it runs, which it draws its text in: those its root's
    /// host bundles (`be3:root`'s `host.fonts`), shared by every app the root spawns.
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
    pub shows: uuid::Uuid,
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
    /// and calls (`ExtensionGrant::shell`).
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

/// An app the root spawned and runs as its host. Clones are the same app. It stops when the
/// last clone goes (`Embedding::remove` lets go of the embedding's), or with the root.
#[derive(Clone)]
pub struct Embedded {
    state: Rc<Marked<State>>,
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
    /// The grant the stack serves each of its editors by, from the opening of the editor until
    /// the app closed it (`Embedded::open`).
    served: BTreeMap<EditorInstanceId, String>,
    /// The editors the root closed that the app has yet to answer for, by when on the frame clock
    /// the root gives up on each.
    closing: HashMap<EditorInstanceId, Duration>,
    /// Those of them the app is yet to be told to close, as it has yet to take what the person did
    /// in them (`State::leave`), and whether what it is asked to show waits with them.
    leaving: Vec<EditorInstanceId>,
    screens_wait: bool,
    /// How many closes the root gave up on (`Embedded::give_up_closes`).
    given_up: usize,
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
    /// How the root shows each of its editors, which its screens are asked for with
    /// (`screen-request.shown`): the view its camera shows (`Embedded::set_view`), the size its
    /// place lays it out at, and whether it shows within an editor that presents
    /// (`Embedded::set_placed`).
    shown: HashMap<EditorInstanceId, EditorShown>,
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
    /// That time as of the frame before, which two passes of one frame are not.
    earlier: Duration,
    /// The root's frames so far, the pass the app's pacing counts.
    pass: u64,
    /// What each screen showed when the app last painted it.
    painted: HashMap<ScreenId, ScreenPlacement>,
    /// Whether a frame went out without the first whole picture the app has yet to present
    /// (`shows`).
    missed: bool,
    /// A pen's tip is down on it.
    pen_down: bool,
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
    /// What each screen's last painting is of.
    painted_of: HashMap<ScreenId, PaintedOf>,
    /// Whether the app draws the frame it was asked for last in a light theme: what it was told
    /// before.
    asked_light: bool,
    /// The screens whose last frame was painted while their view still waited for something it
    /// shows (`presented-frame.loading`).
    loading: HashSet<ScreenId>,
    /// Those whose last frame lacks something for good (`presented-frame.failed`).
    failed: HashSet<ScreenId>,
    /// Those whose last frame has nothing to picture (`presented-frame.empty`).
    empty: HashSet<ScreenId>,
    /// The screen each surface showed when last painted, kept once the screen goes, so the
    /// release of a press on it still reaches the app.
    surfaces: HashMap<u32, ScreenPlacement>,
    /// The slabs of effects each surface shown lies on, as it was last painted
    /// (`presented-frame.effects`): kept, replaced and gone with its picture.
    slabs: HashMap<u32, Vec<EffectSlab>>,
    /// What each screen asks of its window (its input method's area, its cursor), as its
    /// last layout applied said.
    windows: HashMap<ScreenId, WindowRequests>,
    /// Counts the windows' requests the app's layouts changed, which say when to read them
    /// again (`Embedded::window_changes`).
    window_changes: u64,
    /// The children each of its editors' views placed, as its last layout applied said
    /// (`Embedded::placed`).
    placed: Vec<ChildPlacements>,
    /// The children placed in each view its layout left out whose last frame is kept: they come
    /// back with that frame (`show_left_out`), which without them has nothing where they were.
    left_out: Vec<ChildPlacements>,
    /// Whether what its views placed changed since the root last read it (`Embedded::placed`):
    /// the root owes its host the frame that shows that.
    placing: bool,
    /// What its docks said since the root last read it (`Embedded::take_docks`), in order,
    /// each applied once the children of the commit it came in are.
    docks: Vec<DockMessage>,
    /// What its editors have yet to be told of their docks.
    dock_updates: DockUpdates,
    /// What its editors told the shell around them that the root acts on (asks for their details,
    /// commands of what they placed, and asks to leave the frame), in order, until taken
    /// (`Embedded::take_told`).
    told: Vec<(EditorInstanceId, ShellMessage)>,
    /// What its editors last said of their views (`layout-commit.views`): the actions the
    /// root's palette lists, and the menus their placers show.
    view_states: HashMap<ViewRef, ViewState>,
    /// Of each, its menu with the actions that names (`ViewState::of_menu`), encoded as its
    /// placer's status carries it: made as the view says it, since every settle reads it.
    view_menus: HashMap<ViewRef, Vec<u8>>,
    /// The palette an editor of it asked the root to open (`shell-message.open-palette`),
    /// until the root takes it.
    palette_asked: Option<EditorInstanceId>,
    /// What its editors have the root say to the person, until it does.
    notices: Vec<(EditorInstanceId, EditorNotice)>,
    /// The screens whose layer has the keyboard, as the root's router last said.
    keyboard: HashSet<ScreenId>,
    /// Itself, for what the root's host answers after (a paste read for one of its screens,
    /// `ask_paste`) to reach it while it runs.
    this: Weak<Marked<State>>,
    /// Each screen's accessibility tree, as its reports described it, grafted into the root's
    /// in a document of its own.
    described: HashMap<ScreenId, Graft>,
    /// The editors the person picked from a frame menu of, or pressed a chord for that the focus
    /// did not get, each with how many of its layout commits that still lets it open the palette
    /// (`ACTED_ON_COMMITS`).
    acted_on: HashMap<EditorInstanceId, u32>,
    /// What its editors began to drag out of themselves, or took back (none), until its root
    /// hears it.
    drags: Vec<(EditorInstanceId, Option<DragStart>)>,
    /// Where its editors put what was dropped on them, or that one did not take it (none), until
    /// its root hears it.
    dropped: Vec<(EditorInstanceId, Option<be_lib_geometry::Rect>)>,
    /// What each of its open editors last said of itself (`layout-commit.editors`).
    editors: HashMap<EditorInstanceId, EditorState>,
    /// The views its editors said something of since its root last took it (`take_views_said`).
    views_said: Vec<ViewRef>,
    /// Whether which of its editors take the block dragged over them changed since the root last
    /// asked it for a frame: the cursor over them changes, which the root owes a frame for.
    restyled: bool,
    /// What its editors asked of their cameras (`shell-message.change-view`), in order, until
    /// its root's cameras take it (`Embedded::take_view_changes`).
    view_changes: Vec<(EditorInstanceId, be_sdk_api::ViewChange)>,
    /// Its editors that present (`editor-state.presents`), which the root shows over the whole
    /// window (`Escaping::presented`), and those it closed, whose word no longer counts.
    presenting: Presenting,
    /// The screens showing a bar of a joined dock (`Embedded::note_bar`), which hold no content
    /// and are named no pane.
    bars: HashSet<ScreenId>,
    /// Where each screen holds its editor's content, as its last layout's frame report said:
    /// none for a view that holds none (a dock bar of its tools).
    contents: HashMap<ScreenId, Option<Insets>>,
    /// Where each screen's overlays take input (its floating chrome, dock bars), in its points,
    /// as its last layout's frame report said (`frame-report.floating`).
    floats: HashMap<ScreenId, Vec<Rect>>,
    /// Where each screen has surfaces that a finger draws on only while canvas touch is on, in its
    /// points, as its last layout's frame report said (`frame-report.drawing`).
    drawn_on: HashMap<ScreenId, Vec<Rect>>,
    /// What each screen's overlays paint, less its marks, in its points, as its last layout's
    /// frame report said (`frame-report.floating-painted`): drawn over the windows it opens.
    overlays: HashMap<ScreenId, Vec<Rect>>,
    /// Where each screen takes a press its own way, in its points, as its last layout's frame
    /// report said (`frame-report.claims`, `frame-report.keeps-focus`).
    press_areas: HashMap<ScreenId, PressAreas>,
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
    used: HashMap<ScreenId, ViewSize>,
    /// How each view the app anchored hangs (`frame-report.anchored`), by the screen it opened
    /// for it, as its last layout's report said: it closes once a layout no longer lists it.
    anchored: HashMap<ScreenId, Hanging>,
    /// What each of those dims beneath itself (`frame-report.scrim`).
    scrims: HashMap<ScreenId, Scrim>,
    /// The screens the root asks for (`Embedded::show`), without the windows it floats.
    asked: Vec<ScreenRequest>,
    /// When its screens last moved, as of the frame clock, while they are elsewhere than it was
    /// told: it hears of that with what it is told next (`send_for_frame`, `ask`), or once they rest
    /// while a view it anchored hangs from one (`moving`).
    moved: Option<Duration>,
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
    /// How many pastes asked for one of its screens have yet to land (`ask_paste`).
    pasting: usize,
    /// The band a window moved past where its grip can be reached is pulled on, and springs
    /// back on once let go.
    spring: floating::Sprung,
    /// Where the pointer last was, in the root's points
    /// (`Embedded::note_pointer`): where one of them opened at the pointer opens.
    pointer: Pos2,
    /// Its screen the mouse is over.
    under_mouse: Option<ScreenId>,
    /// Why the app stopped, once it did: it is asked for nothing again.
    failure: Option<String>,
    /// Whether a person ended it (`Embedded::end`).
    ended: bool,
    /// The editors that may be what it stopped on (`Embedded::may_have_stopped`).
    suspects: Vec<EditorInstanceId>,
    /// The frames waiting for the app to say hello or present.
    waiting: Vec<Waker>,
    /// How often it was asked to send what its editors hold back (`Embedded::put_away`), and how
    /// often it answered.
    put_away: (u64, u64),
    /// Whether it was told what it shows changed (its screens, a `SurfaceEvent`) since its last
    /// frame was asked for, or another app asked something of it (`Heard::FrameNeeded`).
    retold: bool,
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
    /// Runs the app that edits `spawn`'s block, as the stack's instance names it (`stack.editor-of`),
    /// and has the stack's instance open the block's editor in it (`stack.open-editor`), which it serves from
    /// then on. The app is the children's pool's (`children::reserve_app`): the children the
    /// editor places that the same staged app edits run in it too, and it stops once neither
    /// holds it (`release_pooled`). Call it on the root's executor at the frame clock's `now`; it
    /// answers once the host did, or with why the host would not.
    pub async fn spawn_block(spawn: BlockSpawn, now: Duration) -> Result<Hosted, SpawnFailure> {
        let editor =
            crate::stack::reached(|stack| stack.editor_of(Shown::Block(spawn.shown.clone()), None))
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
            None,
            &crate::children::SpawnWith {
                surface: spawn.surface,
                fonts: spawn.fonts,
                now,
            },
        );
        let editor = match app
            .open_editor(Shown::Block(spawn.shown), session_kind(shows))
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
    /// on the root's executor, from a frame or an input: the app is heard by a task of its own
    /// there.
    pub fn spawn_app(
        app: String,
        module: String,
        extensions: Vec<String>,
        surface: SurfaceSpec,
        fonts: Rc<Fonts>,
        now: Duration,
    ) -> Self {
        let instance = instance(app.clone(), module);
        // Its session starts once the instance did (`hear`): how long the host takes to load and
        // link its module is not the app's to answer for.
        let mut run = Run::new(Session::new(HOST_NAME, Some(surface)));
        // Held until the hello: the session does not run yet.
        let _ = run.queue([AppCall::Screens(Vec::new())]);
        run.pacing.need();
        let handle = instance.op();
        let stop = Rc::new(Stop::default());
        let state = Rc::new(Marked::new(State {
            instance: Rc::clone(&instance),
            app,
            extensions,
            kinds: HashMap::default(),
            served: BTreeMap::new(),
            closing: HashMap::default(),
            leaving: Vec::new(),
            screens_wait: false,
            given_up: 0,
            grants: GrantsHeld {
                audio: true,
                extensions: None,
            },
            name: None,
            wire: Wire::default(),
            late: Vec::new(),
            deferred: Deferred::default(),
            shown: HashMap::default(),
            withheld: Vec::new(),
            run,
            fonts,
            told_types: 0,
            started: false,
            loaded: false,
            spawned: now,
            painted_answer: None,
            let_go: false,
            now,
            earlier: now,
            pass: 0,
            painted: HashMap::default(),
            missed: false,
            pen_down: false,
            spaces: HashMap::default(),
            configured: 0,
            laid_serial: 0,
            presents: HashMap::default(),
            present_serial: 0,
            painted_of: HashMap::default(),
            asked_light: false,
            loading: HashSet::default(),
            failed: HashSet::default(),
            empty: HashSet::default(),
            surfaces: HashMap::default(),
            slabs: HashMap::default(),
            windows: HashMap::default(),
            window_changes: 0,
            placed: Vec::new(),
            left_out: Vec::new(),
            placing: false,
            docks: Vec::new(),
            dock_updates: DockUpdates::default(),
            told: Vec::new(),
            view_states: HashMap::default(),
            view_menus: HashMap::default(),
            palette_asked: None,
            notices: Vec::new(),
            keyboard: HashSet::default(),
            this: Weak::new(),
            described: HashMap::default(),
            acted_on: HashMap::default(),
            drags: Vec::new(),
            dropped: Vec::new(),
            editors: HashMap::default(),
            views_said: Vec::new(),
            restyled: false,
            view_changes: Vec::new(),
            presenting: Presenting::default(),
            bars: HashSet::default(),
            contents: HashMap::default(),
            floats: HashMap::default(),
            drawn_on: HashMap::default(),
            overlays: HashMap::default(),
            press_areas: HashMap::default(),
            laid_views: HashMap::default(),
            backdrops: HashMap::default(),
            last_backdrop: None,
            used: HashMap::default(),
            anchored: HashMap::default(),
            scrims: HashMap::default(),
            asked: Vec::new(),
            moved: None,
            floating: Vec::new(),
            pressed: None,
            held: None,
            spring: floating::Sprung::default(),
            idle: false,
            pointer: Pos2::ZERO,
            under_mouse: None,
            failure: None,
            ended: false,
            suspects: Vec::new(),
            pasting: 0,
            waiting: Vec::new(),
            put_away: (0, 0),
            retold: false,
            stop: Rc::clone(&stop),
        }));
        state.borrow_mut().this = Rc::downgrade(&state);
        tell_types_to(&state);
        be_wasm_ops::guest::spawn(hear(Rc::downgrade(&state), instance, stop));
        Self {
            state,
            instance: handle,
        }
    }

    /// Has the stack's instance open `shown`'s editor in this app (`stack.open-editor`), which must
    /// run the app that edits it, and serve it from then on: the editor's instance, once the app
    /// is told of it, or why the host would not.
    pub async fn open_editor(&self, shown: Shown, kind: Kind) -> Result<EditorInstanceId, String> {
        let preview = kind == Kind::Preview;
        self.open(kind, |stack, instance, grant| {
            stack.open_editor(instance, shown, preview, grant)
        })
        .await
        .map_err(|why| format!("the stack did not open the block's editor: {why}"))
    }

    /// Has the stack open the headless editor `key` (`be3:stack`'s `open-headless`) in this
    /// app, which it serves from then on with no view: its instance, once the app is told of it,
    /// or why the stack would not.
    pub async fn open_headless(&self, key: u64) -> Result<EditorInstanceId, String> {
        self.open(Kind::Headless, |stack, instance, grant| {
            stack.open_headless(instance, key, grant)
        })
        .await
        .map_err(|why| format!("the stack did not open the headless editor: {why}"))
    }

    /// Opens the editor of `kind` that `ask` has the stack serve over a grant it names, in the
    /// app, which holds that grant: what the two say of the editor's content never reaches the
    /// root. The stack serves the editor until the grant is taken back (`Heard::Closed`) or the
    /// app stops.
    async fn open(
        &self,
        kind: Kind,
        ask: impl FnOnce(
            &crate::stack::Stack,
            u64,
            String,
        ) -> crate::stack::Answer<Result<OpenedEditor, String>>,
    ) -> Result<EditorInstanceId, String> {
        let stack = crate::stack::reach().ok_or(crate::stack::NO_STACK)?;
        let instance = Rc::clone(&self.state.borrow().instance);
        let name = NEXT_GRANT.with(|next| {
            next.set(next.get() + 1);
            format!("editor-{}", next.get())
        });
        let grant = Grant::Sibling(SiblingGrant {
            name: name.clone(),
            server: stack.instance(),
        });
        // Both asked at once: calls go out in the order they are made and the sandbox grants as it
        // hears it, so the stack holds its end before it hears it is to serve it.
        let granted = instance.grant(grant);
        let opened = ask(&stack, self.instance, name.clone());
        let granted = granted.await.map_err(|error| error.to_string());
        let opened = match granted.and_then(|granted| granted) {
            Ok(()) => opened.await.and_then(|opened| opened),
            Err(why) => Err(why),
        };
        let opened = match opened {
            Ok(opened) => opened,
            Err(why) => {
                self.state.borrow().take_back(name);
                return Err(why);
            }
        };
        let editor = EditorInstanceId(opened.editor);
        // Granted what it needs before the app is told of it.
        {
            let mut state = self.state.borrow_mut();
            state.kinds.insert(editor, kind);
            state.served.insert(editor, name);
        }
        self.regrant();
        let mut state = self.state.borrow_mut();
        if let Some(failure) = &state.failure {
            return Err(failure.clone());
        }
        state.name = Some(opened.name);
        // Until the app says hello it is told of none: then of each it is served.
        if state.started {
            state.open(editor);
            // What it opens as changes what the app draws, so the root owes the frame that
            // shows it: a host waiting for its root to settle waits for that frame.
            state.run.pacing.need();
            state.flush();
            state.wake();
        }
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
            let mut state = self.state.quietly();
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
                    false => instance.revoke(grant.name()).await,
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

    /// Closes its editor `editor`: the app is asked for none of its screens, and closes it, which
    /// the stack hears once the app sent the last of what the editor had to say
    /// (`Heard::Closed`). The app keeps running its other editors. What the person did in it
    /// before, which may wait for the app, goes first.
    pub fn close_editor(&self, editor: EditorInstanceId) {
        {
            let mut state = self.state.quietly();
            if state.wire.holds_input() {
                state.leaving.push(editor);
            }
        }
        self.show_editor(editor, Vec::new());
        {
            // One that presented presents no more, which no host is told: it is gone, and what
            // it says from now on is not heard (`hear_said`, `hear_tell`), so what it said before is
            // forgotten with it.
            let mut state = self.state.borrow_mut();
            state.presenting.close(editor);
            state.shown.remove(&editor);
            state.editors.remove(&editor);
            state.view_states.retain(|view, _| view.instance != editor);
            state.view_menus.retain(|view, _| view.instance != editor);
            state.acted_on.remove(&editor);
            state.kinds.remove(&editor);
            state.dock_updates.forget(editor);
            // What it drags goes back, and what was dropped on it was not taken.
            state.drags.push((editor, None));
            state.dropped.push((editor, None));
        }
        if self.state.borrow().failure.is_some() {
            return;
        }
        self.regrant();
        let mut state = self.state.borrow_mut();
        match state.started {
            // The app was yet to be told of it, and never is.
            false => state.closed(editor),
            true => {
                let due = crate::now() + crate::children::IDLE_TIMEOUT;
                state.closing.insert(editor, due);
                if !state.leaving.contains(&editor) {
                    state.wire.close(editor);
                    state.flush();
                }
            }
        }
    }

    /// Asks the app for `screens` in place of those it was asked for, as when the window it
    /// shows in is resized: at once once it runs, else with the rest it is sent once it says
    /// hello.
    /// The windows the app opened that the root floats are asked for besides them.
    pub fn show(&self, screens: Vec<ScreenRequest>) {
        let mut state = self.state.quietly();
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
    /// asked for with it (`editor-shown.view-frame`): next time they are, or at once if
    /// `now`, as be-host's runtime asks for them, so the app lays the view out against the
    /// content its frame shows.
    pub(crate) fn set_view(
        &self,
        editor: EditorInstanceId,
        view: be_sdk_api::ViewFrame,
        now: bool,
    ) {
        let mut state = self.state.quietly();
        let held = &mut state.shown.entry(editor).or_default().view_frame;
        if held.replace(view) != Some(view) {
            changed();
        }
        if now {
            state.ask_moved();
        }
    }

    /// The part of its world its editor `editor` was last told to show (`set_view`).
    pub(crate) fn told_view(&self, editor: EditorInstanceId) -> Option<be_sdk_api::ViewFrame> {
        self.state.borrow().shown.get(&editor)?.view_frame
    }

    /// Sets how its editor `editor` is `placed`: presented where it is within an editor that is, and
    /// laid out at its last size where it has none of its own now. Its screens are asked for with
    /// it next time they are.
    pub(crate) fn set_placed(&self, editor: EditorInstanceId, placed: EditorShown) {
        let mut state = self.state.quietly();
        let shown = state.shown.entry(editor).or_default();
        let before = *shown;
        *shown = EditorShown {
            view_frame: before.view_frame,
            size: placed.size.or(before.size),
            ..placed
        };
        if *shown != before {
            changed();
        }
    }

    /// How its editor `editor` is shown, as what it places is shown within it.
    pub(crate) fn shows(&self, editor: EditorInstanceId) -> EditorShown {
        self.state.borrow().shown(editor)
    }

    /// Keeps the windows it opened where the root now has them (`Embedding::set_window_room`).
    pub(crate) fn keep_windows(&self) {
        let mut state = self.state.borrow_mut();
        if !state.floating.is_empty() {
            state.ask_screens();
        }
    }

    /// Notes where the pointer is, in the root's points.
    pub(crate) fn note_pointer(&self, at: Pos2) {
        self.state.quietly().pointer = at;
    }

    /// Whether one of the windows it opened that the root floats is being moved or resized.
    pub(crate) fn holds(&self) -> bool {
        self.state.borrow().held.is_some()
    }

    /// Follows the move or resize of one of its windows under way with the desktop's `input`, as
    /// be-host's desktop does: the window follows the pointer, which nothing else hears meanwhile,
    /// until it is released, which the app hears. Answers whether the root takes `input` itself.
    pub(crate) fn follow_held(&self, input: &Input) -> bool {
        let Some(held) = self.state.borrow().held else {
            return false;
        };
        // Only the pointer that pressed it, a mouse, a finger or a pen, as be-host's desktop
        // follows a gesture's own pointer: another's input goes where it would have.
        if !held.follows(input) {
            return false;
        }
        let mut state = self.state.borrow_mut();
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
                state.carry(held, *at);
                true
            }
            // Released, a window moved springs back from where it was let go, and is then kept
            // within its work area again; a move or resize asked for later starts from a press
            // of its own.
            input if ends(input) => {
                state.let_go();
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
            let mut state = self.state.quietly();
            if state.failure.is_some() || state.let_go || !state.run.session.running() {
                return None;
            }
            state.painted_answer = None;
            state.wire.send([AppCall::Paintings]);
            state.flush();
        }
        std::future::poll_fn(|context| {
            let mut state = self.state.quietly();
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

    /// Marks it idle, kept running with no editor open in it until the root stops it
    /// (`children::stop_idle_apps`): asked for no screens, it wants no frame and owes the root
    /// nothing but its answers to the closes asked of it, whatever it lays out or places meanwhile.
    pub(crate) fn set_idle(&self, idle: bool) {
        let mut state = self.state.borrow_mut();
        state.idle = idle;
        state.wake();
    }

    /// Whether an editor of it has yet to answer its close, or to open: the grant it is served by
    /// is still held.
    pub(crate) fn serves_any(&self) -> bool {
        !self.state.borrow().served.is_empty()
    }

    /// Whether an editor of it that the root closed has yet to answer that, so what it had left to
    /// say may not have reached the stack: never to, once the app stopped.
    pub(crate) fn closes_any(&self) -> bool {
        !self.state.borrow().closing.is_empty()
    }

    /// Answers once it has no close left to answer (`closes_any`), whether it answered them all:
    /// one that stopped, or that the root gave up on since this was called (`give_up_closes`), did
    /// not.
    pub(crate) fn closes_answered(&self) -> impl Future<Output = bool> + use<> {
        let state = Rc::clone(&self.state);
        let given_up = state.borrow().given_up;
        std::future::poll_fn(move |context| {
            let mut state = state.quietly();
            if state.failure.is_some() || state.closing.is_empty() {
                return Poll::Ready(state.closing.is_empty() && state.given_up == given_up);
            }
            state.waiting.push(context.waker().clone());
            Poll::Pending
        })
    }

    /// Whether `took_in` would wait: it has yet to take in something it was sent, or a paste for
    /// it has yet to land.
    pub(crate) fn takes_in(&self) -> bool {
        let state = self.state.borrow();
        state.takes_in()
            || state.puts_away()
            || (state.failure.is_none() && !state.idle && state.pasting > 0)
    }

    /// Has it take in what it was sent, a key pressed among it, and send now what its editors hold
    /// back to send later of where they stand, with no frame of the root's: answers once it did,
    /// at once where it runs no editor yet or no more. A paste asked for one of its screens lands
    /// only in a frame, so it waits for none, unlike `took_in`.
    pub(crate) fn put_away(&self) -> impl Future<Output = ()> + use<> {
        let state = Rc::clone(&self.state);
        // Which of the times it was asked this is, once it took the input that waits behind what
        // it was sent before.
        let mut asked = None;
        std::future::poll_fn(move |context| {
            let mut state = state.quietly();
            if state.failure.is_some() || state.idle || !state.run.session.running() {
                return Poll::Ready(());
            }
            if asked.is_none() && !state.wire.holds_input() {
                let send = state.run.queue([AppCall::PutAway]);
                state.wire.send(send);
                state.flush();
                state.put_away.0 += 1;
                asked = Some(state.put_away.0);
            }
            if asked.is_some_and(|asked| state.put_away.1 >= asked) {
                return Poll::Ready(());
            }
            state.waiting.push(context.waker().clone());
            Poll::Pending
        })
    }

    /// Answers once it took in what it was sent until now (`Run::took_in`), a key pressed and a
    /// paste asked for among it: at once where it shows nothing, as nothing is sent it then, or
    /// stopped.
    pub(crate) fn took_in(&self) -> impl Future<Output = ()> + use<> {
        let state = Rc::clone(&self.state);
        // What it was sent, once the pastes landed.
        let mut sent = None;
        std::future::poll_fn(move |context| {
            let mut state = state.quietly();
            if sent.is_none() && state.pasting == 0 {
                sent = Some(state.run.last_sent());
            }
            let took_in = sent.is_some_and(|sent| state.run.took_in(sent));
            if took_in || state.idle || state.failure.is_some() {
                return Poll::Ready(());
            }
            state.waiting.push(context.waker().clone());
            Poll::Pending
        })
    }

    /// Lets go of each editor it has yet to answer the close of `IDLE_TIMEOUT` after that was
    /// asked, by the frame clock's `now`, as if it had: whether there was any, and when the next
    /// is due.
    pub(crate) fn give_up_closes(&self, now: Duration) -> (bool, Option<Duration>) {
        let mut state = self.state.quietly();
        if state.failure.is_some() {
            return (false, None);
        }
        let closing = state.closing.iter();
        let late: Vec<EditorInstanceId> = closing
            .filter(|(_, due)| **due <= now)
            .map(|(editor, _)| *editor)
            .collect();
        state.given_up += late.len();
        if !late.is_empty() {
            changed();
            state.leave();
        }
        for editor in &late {
            state.closed(*editor);
        }
        let next = state.closing.values().copied().min();
        (!late.is_empty(), next)
    }

    /// The root let go of the app: it is framed no more, and stops once nothing holds it. What
    /// still waits for its paintings hears none: they would come only with its next frame
    /// while the clock is stopped (`Deferred`).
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

    /// The id of the layer that shows its screen `screen` (`layer`), painted or not.
    pub fn layer_id(&self, screen: ScreenId) -> LayerId {
        screen_layer(self.instance, screen)
    }

    /// Whether `layer` shows a view of its editor `editor`'s, one that anchored (a menu) or opened
    /// in a window included.
    pub(crate) fn draws_in(&self, editor: EditorInstanceId, layer: LayerId) -> bool {
        let state = self.state.borrow();
        let mut painted = state.painted.iter();
        painted.any(|(screen, view)| view.instance == editor && self.layer_id(*screen) == layer)
    }

    /// The children its editors' views placed, each view's as its last layout applied said:
    /// what a root shows of them is its own (`Children`).
    pub fn placed(&self) -> Vec<ChildPlacements> {
        let mut state = self.state.quietly();
        state.placing = false;
        state.placed.clone()
    }

    /// What its editors' docks said since the last call, in order (be-sdk-api's `DockMessage`):
    /// what a root's docks hear of the app (`Children`), once it took in what it placed with
    /// them.
    pub fn take_docks(&self) -> Vec<DockMessage> {
        taken(&mut self.state.quietly().docks)
    }

    /// Tells its editors what changed of their docks, `updates`: at once, or while it has yet to
    /// take in what it was told of them before, once it did, the latest of each alone.
    pub(crate) fn tell_docks(&self, updates: Vec<(EditorInstanceId, DockUpdate)>) {
        let mut state = self.state.quietly();
        if state.failure.is_some() || !state.run.session.running() {
            return;
        }
        for (editor, update) in updates {
            state.dock_updates.queue(editor, update);
        }
        state.send_docks();
    }

    /// Those of `take_docks` that `editors` said.
    pub fn take_docks_of(&self, editors: &[EditorInstanceId]) -> Vec<DockMessage> {
        let mut state = self.state.quietly();
        let docks = taken(&mut state.docks);
        let (said, others) = docks.into_iter().partition(|message| {
            let editor = match message {
                DockMessage::Declare(declare) => declare.instance,
                DockMessage::Request(request) => request.instance,
                DockMessage::Edit(edited) => edited.instance,
                DockMessage::ChildEdit(edited) => edited.child.instance,
                DockMessage::Host(host) => host.child.instance,
                DockMessage::Event(told) => told.child.instance,
            };
            editors.contains(&editor)
        });
        state.docks = others;
        said
    }

    /// What its editors began to drag out of themselves since the last call, or took back.
    pub(crate) fn take_drags(&self) -> Vec<(EditorInstanceId, Option<DragStart>)> {
        std::mem::take(&mut self.state.quietly().drags)
    }

    /// What its editor `editor` last said of itself, nothing of one that has yet to.
    pub(crate) fn said<T>(&self, editor: EditorInstanceId, of: impl Fn(&EditorState) -> T) -> T {
        match self.state.borrow().editors.get(&editor) {
            Some(said) => of(said),
            None => of(&EditorState::default()),
        }
    }

    /// Where its editors put what was dropped on them, in the points of the view it was dropped
    /// on, or that one did not take it (none), as they said since the last call.
    pub(crate) fn take_dropped(&self) -> Vec<(EditorInstanceId, Option<be_lib_geometry::Rect>)> {
        std::mem::take(&mut self.state.quietly().dropped)
    }

    /// The views its editors said something of since the last call, with what they say now.
    pub(crate) fn take_views_said(&self) -> Vec<(ViewRef, ViewState)> {
        let mut state = self.state.quietly();
        let said = taken(&mut state.views_said);
        said.into_iter()
            .map(|view| {
                (
                    view,
                    state.view_states.get(&view).cloned().unwrap_or_default(),
                )
            })
            .collect()
    }

    /// The menu its editor last said of its view `view`, encoded as its placer's status carries
    /// it; empty if it said none.
    pub(crate) fn view_menu(&self, view: ViewRef) -> Vec<u8> {
        let state = self.state.borrow();
        state.view_menus.get(&view).cloned().unwrap_or_default()
    }

    /// The surface showing the view `view` of `editor`, and its pixels to a point of the view.
    pub(crate) fn view_surface(
        &self,
        editor: EditorInstanceId,
        view: be_sdk_api::ViewId,
    ) -> Option<(Surface, f32)> {
        let state = self.state.borrow();
        let request = state
            .run
            .screens
            .iter()
            .find(|screen| screen.instance == editor && screen.view == view)?;
        let placement = state.painted.get(&request.screen)?;
        let surface = Surface::Screen {
            instance: self.instance(),
            surface: placement.surface,
        };
        Some((surface, raster(placement)))
    }

    /// The view what is dragged over the point `local` of its surface `surface` (in the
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
    /// order: each editor's asks for its details, picks from its children's menus, closes
    /// of their children, and asks to leave the frame it takes.
    pub fn take_told(&self) -> Vec<(EditorInstanceId, ShellMessage)> {
        taken(&mut self.state.quietly().told)
    }

    /// The creations its editors committed (`commit-child`) since the last call, in order, taken
    /// from what they told (`take_told`) ahead of the rest.
    pub fn take_commits(&self) -> Vec<(EditorInstanceId, ChildCreation)> {
        let mut state = self.state.quietly();
        let mut commits = Vec::new();
        state.told.retain(|(editor, message)| match message {
            ShellMessage::CommitChild(creation) => {
                commits.push((*editor, creation.clone()));
                false
            }
            _ => true,
        });
        if !commits.is_empty() {
            changed();
        }
        commits
    }

    /// The room its screen `screen`, asked for to fit its content (`screen-request.fit`), used,
    /// in its points, as its last layout said.
    pub fn used(&self, screen: ScreenId) -> Option<Vec2> {
        (self.state.borrow().used.get(&screen)).map(|size| vec2(size.logical.x, size.logical.y))
    }

    /// Whether a picker's card is that large (`view-size.card`).
    pub(crate) fn card(&self, screen: ScreenId) -> bool {
        (self.state.borrow().used.get(&screen)).is_some_and(|size| size.card)
    }

    /// The size its editor `editor`'s content wants, as it last said.
    pub fn intrinsic(&self, editor: EditorInstanceId) -> Option<be_lib_geometry::Vec2> {
        self.said(editor, |said| said.intrinsic)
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

    /// Where its screen `screen` has surfaces that a finger draws on only while canvas touch is
    /// on, in the screen's points, as its last layout said.
    pub fn drawn_on(&self, screen: ScreenId) -> Vec<Rect> {
        self.state
            .borrow()
            .drawn_on
            .get(&screen)
            .cloned()
            .unwrap_or_default()
    }

    /// Whether its screen `screen` has overlays, under which its surface is erased, so that they show
    /// over the windows and children it opens too (`overlay_layers`).
    pub fn has_overlays(&self, screen: ScreenId) -> bool {
        let state = self.state.borrow();
        state
            .overlays
            .get(&screen)
            .is_some_and(|all| !all.is_empty())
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
                    // The view is backed under what lies between, not over it.
                    fill: None,
                    // Its holes, where the children placed under it show, stay the children's.
                    input: LayerInput {
                        focuses: false,
                        placer: None,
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

    /// Has the app end its editors and stop, answering once it did, or once it failed, as one that
    /// does not stop in time does (`Session::tick`). One that does not run yet is not waited for.
    /// What its editors said last the stack has once it settled (`Stack::settled`).
    pub async fn shut_down(&self) {
        {
            let mut state = self.state.quietly();
            if state.failure.is_some() || !state.run.session.running() {
                return;
            }
            let now = millis(state.now);
            state.run.session.shutdown(now);
            state.wire.shutdown();
            state.flush();
        }
        std::future::poll_fn(|context| {
            let mut state = self.state.quietly();
            if state.failure.is_some() || *state.run.session.state() != SessionState::ShuttingDown {
                return Poll::Ready(());
            }
            state.waiting.push(context.waker().clone());
            Poll::Pending
        })
        .await;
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

    /// Its name in words, else its id.
    pub(crate) fn in_words(&self) -> String {
        self.name().unwrap_or_else(|| self.app())
    }

    /// Whether the app may have stopped on its editor `editor` (`suspects`).
    pub(crate) fn may_have_stopped(&self, editor: EditorInstanceId) -> bool {
        self.state.borrow().suspects.contains(&editor)
    }

    /// Whether a person ended the app: what it showed stays closed until they open it again.
    pub fn ended(&self) -> bool {
        self.state.borrow().ended
    }

    /// Ends the app, as a person asked in Running Apps.
    pub fn end(&self) {
        self.state.borrow_mut().ended = true;
        self.stop("It was ended from Running Apps.".to_owned());
    }

    /// Stops the app, for `why`, as Running Apps crashes one: it is let go of at once, and stopped
    /// for `why` from then on (`failure`).
    pub fn stop(&self, why: String) {
        stop(&self.state, why);
    }

    /// Asks the app for a frame for the frame clock's `now`, if its pacing says one is due, and
    /// answers once it presented, or at once when none is due. One asked for earlier and not yet
    /// presented is waited for first, and of an app whose pictures come too late for the frames that
    /// ask for them, only that one is (`Pacing::shows_earlier`). Before the app says hello it waits
    /// for that first, unless a frame did in vain (`awaited`): its hello then brings a frame of its
    /// own.
    /// The root races it against its deadline: dropped, the frame asked for is still taken in
    /// when the app presents it.
    pub async fn frame(&self, now: Duration) {
        let earlier = {
            let mut state = self.state.quietly();
            if now != state.now {
                state.earlier = std::mem::replace(&mut state.now, now);
            }
            state.pass += 1;
            state.retold = false;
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
            // What a late present or a hold kept is heard as the frame starts.
            state.take_in(Vec::new(), false);
            state.spring_back();
            state.failed_session();
            state.flush();
            if let Some(told) = state.run.surround(surroundings()) {
                state.send_for_frame(vec![told]);
            }
            // A driven host's frames wait for every answer or take each in a frame late already, and
            // what a pen draws follows its tip as closely as the app can.
            let its_own = clock_stopped() || presents_late() || state.pen_down;
            state.run.pacing.shows_earlier(now, its_own)
        };
        // Asked once the session runs, and again while the app has yet to take in its input.
        let mut asked = None;
        std::future::poll_fn(|context| {
            let mut state = self.state.quietly();
            if state.failure.is_some() {
                return Poll::Ready(());
            }
            let running = state.run.session.running();
            if running && matches!(asked, None | Some(Ask::AfterInput)) {
                let ask = state.ask();
                // While one asked for earlier is under way, the next is asked for once it came.
                if ask != Ask::Nothing || !state.run.pacing.in_flight() {
                    asked = Some(ask);
                }
            }
            let settled = asked.is_some_and(|ask| ask != Ask::AfterInput);
            if earlier && (settled || state.run.pacing.went_on(now)) {
                state.run.pacing.let_go(now);
                return Poll::Ready(());
            }
            // Held back, or its present kept for the next frame, it is not waited for either. The
            // pacing says whether a frame is in flight, this one's or an earlier one's (asked again
            // past `FRAME_TIMEOUT`).
            let answered = running && settled && !state.run.pacing.in_flight();
            if state.held() || !state.late.is_empty() || !state.awaited() || answered {
                state.deferred.answered(clock_stopped());
                return Poll::Ready(());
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

    /// A frame of the root went out at its deadline, without what it waited for.
    pub(crate) fn missed(&self) {
        let mut state = self.state.quietly();
        let shows = state.shows();
        state.missed = !shows;
        if shows {
            let now = state.now;
            state.run.pacing.went_without(now);
        }
    }

    /// The root's frame ends, or a pass of it. Whether the app shows something, had a picture due and
    /// brought none since the frame before (`Pacing::frame_ended`).
    pub fn frame_ended(&self) -> bool {
        let mut state = self.state.quietly();
        let now = state.now;
        state.run.pacing.frame_ended(now) && state.shows() && !state.held()
    }

    /// Whether the root's frames show each of its pictures one frame late (`Pacing::shows_earlier`).
    #[cfg(test)]
    pub(crate) fn behind(&self) -> bool {
        self.state.borrow().run.pacing.behind()
    }

    /// Whether it was told something its last frame was laid out without: another frame asked
    /// of it now shows that a frame of the root's earlier. Never while the root's host takes
    /// presents in late, as each frame asked for then takes in what the one before kept.
    pub fn retold(&self) -> bool {
        self.state.borrow().retold && !presents_late()
    }

    /// The frame clock's time the app wants its next frame drawn for, and whether it owes the
    /// root something now (`Wants`), as of the last frame: at once and owed while what it
    /// placed changed and the root has yet to read it (`placed`). None and nothing once it
    /// stopped.
    pub fn wants(&self) -> Wants {
        let state = self.state.borrow();
        // Held back, it counts as settled until the hold ends.
        if state.failure.is_some() || state.held() {
            return Wants::default();
        }
        // Idle, it shows nothing, and owes only its answers to the closes asked of it.
        if state.idle {
            let owed = !state.owes().is_empty();
            return Wants {
                next: owed.then(|| crate::now().saturating_add(FRAME_TIMEOUT)),
                owed,
            };
        }
        let mut wants = wants(
            state.run.session.state(),
            state.draws(),
            &state.run.pacing,
            state.now,
        );
        // A window springing back is stepped in each frame, as an animation is. Screens that moved
        // rest once a frame goes by in which they did not; a frame under way brings the next look.
        let resting = state.moving().is_some() && !state.run.pacing.in_flight();
        if state.spring.moving() || resting {
            let springing = just_after(state.now);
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

    /// Drops what it said for those that would show it, as nothing shows a headless app: nobody
    /// takes that from it, which it would owe its root a frame for ever (`State::read_owed`).
    pub(crate) fn unshown(&self) {
        let mut state = self.state.quietly();
        state.placing = false;
        state.docks.clear();
        state.told.clear();
        state.drags.clear();
        state.dropped.clear();
    }

    /// Whether its module loaded and its next frame starts its session (`frame`).
    pub(crate) fn starts(&self) -> bool {
        let state = self.state.borrow();
        state.loaded
            && state.failure.is_none()
            && !state.held()
            && *state.run.session.state() == SessionState::Idle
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

    /// Whether its screen `screen` was last painted in a light theme, once it was.
    pub(crate) fn painted_light(&self, screen: ScreenId) -> Option<bool> {
        Some(self.state.borrow().painted_of.get(&screen)?.light)
    }

    /// Whether its screen `screen` was last painted with its editor's own content in, or known not
    /// to come, though a part of it may still load (`loading`).
    pub(crate) fn has_content(&self, screen: ScreenId) -> bool {
        (self.state.borrow().painted_of.get(&screen)).is_some_and(|shown| shown.content)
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

    /// Whether its screen `screen` was last painted lacking something for good.
    pub fn failed(&self, screen: ScreenId) -> bool {
        self.state.borrow().failed.contains(&screen)
    }

    /// Whether its screen `screen` was last painted with nothing to picture.
    pub fn empty(&self, screen: ScreenId) -> bool {
        self.state.borrow().empty.contains(&screen)
    }

    /// Its screen `screen` was painted with nothing to picture.
    #[cfg(test)]
    pub(crate) fn empties(&self, screen: ScreenId) {
        self.state.quietly().empty.insert(screen);
    }

    /// Its screen `screen` was painted lacking something for good.
    #[cfg(test)]
    pub(crate) fn fails(&self, screen: ScreenId) {
        self.state.quietly().failed.insert(screen);
    }

    /// The layer showing `screen` with its top left at `origin` in its window's points, once
    /// the app painted it: the surface it painted, by handle, scaled from its pixels to the
    /// screen's points. Its id is the same every frame for the same instance and screen.
    pub fn layer(&self, screen: ScreenId, origin: Pos2) -> Option<Layer> {
        self.state.borrow().layer(self.instance, screen, origin)
    }

    /// `layer`, which shows a picture of its, with the slabs of effects that lies on, bottom first,
    /// in its pixels (`Children::layers`).
    pub fn lying(&self, layer: Layer) -> (Layer, Vec<EffectSlab>) {
        let surface = match layer.surface {
            Surface::Screen { surface, .. } | Surface::Anchored { surface, .. } => surface,
            _ => return (layer, Vec::new()),
        };
        let state = self.state.borrow();
        let slabs = state.slabs.get(&surface).cloned().unwrap_or_default();
        (layer, slabs)
    }

    /// How dark what its anchored views dim is now, each by the layer filling it
    /// (`AnchoredView::scrim`).
    pub(crate) fn scrim_colors(&self) -> Vec<(LayerId, [u8; 4])> {
        let state = self.state.borrow();
        let scrims = state.scrims.iter();
        let colors = scrims.map(|(screen, scrim)| {
            let layer = screen_layer(self.instance, *screen);
            (LayerId::scrim_of(layer), rgba(scrim.color))
        });
        colors.collect()
    }

    /// Where its screens take a press their own way, each by the layer showing it (`layer`).
    pub(crate) fn press_areas(&self) -> Vec<(LayerId, PressAreas)> {
        let state = self.state.borrow();
        let areas = state.press_areas.iter().filter_map(|(screen, areas)| {
            let pixels = raster(shown_from(&state.run, &state.painted, *screen)?);
            let claims = areas.claims.iter();
            let areas = PressAreas {
                claims: claims
                    .map(|claim| PressClaim {
                        rect: claim.rect.scaled(pixels),
                        ..*claim
                    })
                    .collect(),
                keeps_focus: areas
                    .keeps_focus
                    .iter()
                    .map(|rect| rect.scaled(pixels))
                    .collect(),
            };
            Some((screen_layer(self.instance, *screen), areas))
        });
        areas.collect()
    }

    /// The opaque color the view on `screen` is cleared to, which the root fills the view's laid
    /// box with under it (be-host's `Backdrop`), so the room it grew into shows that color, not
    /// what is behind it, until the app draws there: as its last report said, or before it
    /// reported, as the app's last report of a view it does not anchor said. None for a view
    /// that shows what is behind it.
    pub fn backdrop(&self, screen: ScreenId) -> Option<[u8; 4]> {
        let state = self.state.borrow();
        let backdrop = match state.backdrops.get(&screen) {
            Some(backdrop) => backdrop.as_ref(),
            None => state.last_backdrop.as_ref(),
        };
        backdrop.map(|color| [color.red, color.green, color.blue, color.alpha])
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
                .filter_map(|(screen, hanging)| Some((*screen, hanging.latest()?))),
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
        anchored
            .into_iter()
            .filter_map(|(screen, hanging)| {
                let painted = state.painted.get(screen)?;
                let raster = raster(painted);
                let points = 1.0 / raster;
                let drawn = vec2(painted.width as f32, painted.height as f32) * points;
                let Hung {
                    placement: hung,
                    floating,
                    dims,
                    laid,
                } = hanging.places.shown(drawn, raster, now())?;
                // Within the bounds of the view it hangs from, as that view's space says, and
                // moved as far as that space moved since the layout that placed it.
                let asked = state.hangs_in(*screen);
                let shift = asked
                    .and_then(|request| {
                        let now = request.anchor_space?;
                        Some(anchored::anchor_shift(now, *laid, request.metrics.raster).0)
                    })
                    .map_or(Vec2::ZERO, |shift| anchored::shifted(hung, shift));
                let mut placement = hung.clone();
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
                    anchor_space: asked.and_then(|request| request.anchor_space).map(|space| {
                        AnchorSpace {
                            to_host: HostTransform {
                                origin: ViewPos2 {
                                    x: placement.rect.min.x,
                                    y: placement.rect.min.y,
                                },
                                scale: ViewVec2 { x: 1.0, y: 1.0 },
                            },
                            ..space
                        }
                    }),
                    fit: false,
                    origin: None,
                    shown: be_sdk_api::EditorShown::default(),
                    insets: Default::default(),
                    effects: Default::default(),
                };
                let size = (painted.width, painted.height);
                // It takes presses where its overlays do (`frame-report.floating`), as under
                // be-host: in its pixels for its layer, in the window's points for dismissal.
                let covers: Vec<Rect> = floating
                    .iter()
                    .map(|rect| rect.translate(placement.rect.min.to_vec2()))
                    .collect();
                let hit = match floating.is_empty() {
                    true => Area::Whole,
                    false => Area::Region(
                        floating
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
                    corner_radii: [0.0; 4],
                    opacity: 1.0,
                    fill: None,
                    effect: None,
                    shown: true,
                    // A press on it leaves the keyboard where it is: with the screen of the view
                    // it hangs from, which hands its keys on, or a child placed in it
                    // (`Embedding::key_anchored`).
                    keeps_finger: state.keeps_finger(*screen),
                    input: LayerInput {
                        hit,
                        focuses: false,
                        ..LayerInput::default()
                    },
                };
                let scrim = dims.zip(state.scrims.get(screen)).map(|(rect, scrim)| {
                    let id = LayerId::scrim_of(layer.id);
                    Layer::filled(id, rect.translate(shift), rgba(scrim.color))
                });
                Some(AnchoredView {
                    layer,
                    scrim,
                    placement: placement.clone(),
                    screen: *screen,
                    editor: painted.instance,
                    view: painted.view,
                    request,
                    hangs_from: asked.map(|request| screen_layer(self.instance, request.screen)),
                    opened: hanging.opened,
                    floating: covers,
                })
            })
            .collect()
    }

    /// How large, in points, what it last painted of `screen` is, once that is as large as it was
    /// last asked for.
    pub(crate) fn drawn_as_asked(&self, screen: ScreenId) -> Option<Vec2> {
        let state = self.state.borrow();
        let asked = state
            .run
            .screens
            .iter()
            .find(|asked| asked.screen == screen)?;
        let (metrics, painted) = (&asked.metrics, state.painted.get(&screen)?);
        let off = |asked: u32, painted: u32| asked.abs_diff(painted) as f32 <= SIZE_SLACK;
        let drawn =
            off(metrics.pixel_width, painted.width) && off(metrics.pixel_height, painted.height);
        drawn.then_some(metrics.logical)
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

    /// The view its screen `screen` shows, as it painted it last.
    pub fn view_of(&self, screen: ScreenId) -> Option<be_sdk_api::ViewId> {
        let state = self.state.borrow();
        let mut painted = state.painted.values();
        painted
            .find(|placement| placement.screen == screen)
            .map(|placement| placement.view)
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

    /// The live actions its editor `editor` offers in its views, those of `first` first, each with
    /// the view that runs it: an id listed once, though another view names it in its menu alone. A view given no screen counts too: an editor
    /// whose content a joined dock's tab shows may never paint its main view, which offers its
    /// frame's actions (File details).
    pub fn actions_of(
        &self,
        editor: EditorInstanceId,
        first: Option<be_sdk_api::ViewId>,
    ) -> Vec<(ViewRef, be_sdk_api::Action)> {
        let state = self.state.borrow();
        // A failed app runs nothing its views offered.
        if state.failure.is_some() {
            return Vec::new();
        }
        let mut views: Vec<(&ViewRef, &ViewState)> = state
            .view_states
            .iter()
            .filter(|(view, _)| view.instance == editor)
            .collect();
        views.sort_by_key(|(view, _)| (Some(view.view) != first, view.view));
        let mut listed = HashSet::default();
        views
            .into_iter()
            .flat_map(|(view, said)| said.actions.iter().map(|action| (*view, action.clone())))
            .filter(|(_, action)| action.live && listed.insert(action.id.clone()))
            .collect()
    }

    /// Runs the action `id` of its view `view` (`app-input.run-action`), picked from a menu at
    /// `anchor` if from one: only while the view still offers it, so a row chosen after its view
    /// went or dropped it runs nothing.
    pub fn run_action(&self, view: ViewRef, id: String, anchor: Option<Rect>) {
        let mut state = self.state.borrow_mut();
        if state.failure.is_some() || !state.run.session.running() {
            return;
        }
        let offers = state
            .view_states
            .get(&view)
            .is_some_and(|said| said.actions.iter().any(|action| action.id == id));
        if !offers {
            return;
        }
        state.send_for_frame(vec![AppCall::Input(AppInput::RunAction {
            view,
            id,
            anchor,
        })]);
        state.retold = true;
        state.flush();
    }

    /// Runs one the person picked from its view's menu, which lets the editor open the palette
    /// for its next few layout commits.
    pub fn pick_menu(&self, view: ViewRef, id: String, anchor: Option<Rect>) {
        self.state
            .borrow_mut()
            .acted_on
            .insert(view.instance, ACTED_ON_COMMITS);
        self.run_action(view, id, anchor);
    }

    /// Presses `chord` in the screen of its editor's main view showing on `surface`, while the
    /// root's dock has the keyboard.
    pub(crate) fn press_chord(&self, surface: u32, editor: EditorInstanceId, chord: KeyChord) {
        self.state
            .borrow_mut()
            .acted_on
            .insert(editor, ACTED_ON_COMMITS);
        let key = |pressed| {
            Input::Key(Keystroke {
                key: Some(chord.key),
                pressed,
                repeat: false,
                evdev: None,
                text: None,
            })
        };
        for input in [
            Input::Modifiers(chord.modifiers),
            key(true),
            key(false),
            Input::Modifiers(Modifiers::NONE),
        ] {
            self.input(surface, input, None, None);
        }
        self.send_input();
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
    /// ids (`described_request`): the app hears it there (`app-input.node-action`), as be-host's apps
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
        let action = AppInput::NodeAction {
            screen,
            request: request.into(),
        };
        state.send_for_frame(vec![AppCall::Input(action)]);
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
        let mut state = self.state.quietly();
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

    /// Whether any of its editors presents (`editor-state.presents`).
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
    /// presentation, at once: the editor hears it (`surface-event.stop-presenting`), and asks
    /// for it no longer.
    pub fn stop_presenting(&self, editor: EditorInstanceId) {
        let mut state = self.state.borrow_mut();
        if !state.presenting.stop(editor) {
            return;
        }
        state.keep_said(editor, false, |said| said.presents = false);
        drop(state);
        tell_editor(self.instance, editor, SurfaceEvent::StopPresenting);
    }

    /// What its editors asked of their cameras since last taken (`shell-message.change-view`).
    pub(crate) fn take_view_changes(&self) -> Vec<(EditorInstanceId, be_sdk_api::ViewChange)> {
        std::mem::take(&mut self.state.quietly().view_changes)
    }

    /// Lets go of the last frames it keeps (`State::keeps`) of the screens `closed` says showed
    /// views that closed: nothing shows them again.
    pub(crate) fn let_go_closed(&self, closed: impl Fn(ScreenId) -> bool) {
        let mut state = self.state.quietly();
        let kept = state.run.shown.kept_placements();
        for kept in kept.iter().filter(|kept| closed(kept.screen)) {
            if state.run.shown.let_go(kept.screen) {
                state.forget_left_out();
                changed();
            }
        }
    }

    /// Notes whether its screen `screen` shows a bar of a joined dock (`Docks::is_bar`), as be-host
    /// tells a bar from a tab's body: its tree is named no pane.
    pub(crate) fn note_bar(&self, screen: ScreenId, bar: bool) {
        let mut state = self.state.quietly();
        let noted = match bar {
            true => state.bars.insert(screen),
            false => state.bars.remove(&screen),
        };
        if noted {
            changed();
        }
    }

    /// The palette one of its editors asked the root to open, once.
    pub(crate) fn take_palette_ask(&self) -> Option<EditorInstanceId> {
        self.state.quietly().palette_asked.take()
    }

    /// What its editors had the root say since it was last asked.
    pub(crate) fn take_notices(&self) -> Vec<(EditorInstanceId, EditorNotice)> {
        std::mem::take(&mut self.state.quietly().notices)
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
        state.send_for_frame(vec![AppCall::Input(AppInput::Batch(batch))]);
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

    /// The chords its editor `editor` takes ahead of the focus: each of its views says the same.
    pub(crate) fn intercepted_keys(&self, editor: EditorInstanceId) -> Vec<KeyChord> {
        let state = self.state.borrow();
        let mut views = state.painted.values();
        let asked = views.find_map(|view| {
            (view.instance == editor)
                .then(|| state.windows.get(&view.screen))
                .flatten()
        });
        asked.map_or_else(Vec::new, |asked| asked.intercepted_keys.clone())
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
    /// over while a press made on `surface` holds it, and where in its pixels: the screen
    /// showing it is named as the input's `over`.
    ///
    /// It leaves with whatever is sent to the app next, or with `send_input`.
    pub(crate) fn input(
        &self,
        surface: u32,
        input: Input,
        time: Option<u64>,
        over: Option<(u32, Pos2)>,
    ) {
        let mut state = self.state.quietly();
        match &input {
            Input::Pen { phase, .. } => match phase {
                PenPhase::Down(_) => state.pen_down = true,
                PenPhase::Up(_) | PenPhase::Gone => state.pen_down = false,
                PenPhase::Move => {}
            },
            Input::PointersCancelled => state.pen_down = false,
            _ => {}
        }
        // An app that does not run yet hears only where the keyboard is, state it is told once it
        // runs: every key, press and move is dropped, never held for when it runs
        // (projects/be3/decisions/keys_are_never_held.md).
        let running = state.run.session.running();
        let keyboard = matches!(input, Input::Focus(_) | Input::FocusVisible(_));
        if state.failure.is_some() || (!running && !keyboard) {
            return;
        }
        let shown = state
            .painted
            .values()
            .any(|placement| placement.surface == surface);
        if !shown && !ends(&input) && !keyboard {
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
            changed();
        }
        let at = state.pointer;
        if let Some(pressed) = &mut state.pressed {
            pressed.release(&input, at);
        }
        if let Input::InterceptedKey { pressed: true, .. } = input
            && let Some(editor) = (state.painted.get(&screen)).map(|placement| placement.instance)
        {
            state.acted_on.insert(editor, ACTED_ON_COMMITS);
        }
        // Which of its screens has the keyboard, which lets its editor open the palette.
        state.retold |= retells(&mut state.under_mouse, screen, &input) && running;
        if let Input::Focus(focused) = input {
            // The tree it is described in names the focus of the screen that has it.
            changed();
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
        let over = over.and_then(|(over, pos)| {
            let over = state.surfaces.get(&over)?;
            Some(InputOver {
                screen: over.screen,
                pos: ViewPos2 {
                    x: pos.x / raster(over),
                    y: pos.y / raster(over),
                },
            })
        });
        batch.push(TimedInput {
            input: input.scaled(1.0 / raster(placement)),
            // The app's clock is the root's frame clock, in microseconds.
            time_micros: time.map(|nanos| nanos / 1000),
            over,
        });
        state.send_for_frame(vec![AppCall::Input(AppInput::Batch(batch))]);
    }

    /// Sends the app the input it was given (`input`), all of it at once: each send it takes in by
    /// itself is a step of its own.
    pub(crate) fn send_input(&self) {
        self.state.quietly().flush();
    }
}

/// Whether what an app shows by `input` to its `screen` belongs in the frame that sent it
/// (`Embedded::retold`), the mouse being over its screen `under_mouse`: the keyboard's coming and
/// going, and a mouse at rest that another screen is under now, or none. Not that the screen under it
/// moved, as each frame of a scroll or a pan has it: each would be drawn twice.
fn retells(under_mouse: &mut Option<ScreenId>, screen: ScreenId, input: &Input) -> bool {
    match input {
        Input::Focus(_) | Input::FocusVisible(_) => true,
        Input::PointerMoved(_) | Input::PointerRested(_) => {
            under_mouse.replace(screen) != Some(screen)
        }
        Input::PointerLeft => under_mouse.take_if(|under| *under == screen).is_some(),
        _ => false,
    }
}

/// Keeps in `held` that `screen` last said `said`, marking that it did not say so before.
fn keep<T: PartialEq>(held: &mut HashMap<ScreenId, T>, screen: ScreenId, said: T) {
    if held.get(&screen) != Some(&said) {
        held.insert(screen, said);
        changed();
    }
}

/// What `said` holds, now taken: what hears it may go by it from now on (`changes`).
fn taken<T>(said: &mut Vec<T>) -> Vec<T> {
    if !said.is_empty() {
        changed();
    }
    std::mem::take(said)
}

/// Tells the editor `editor` of the app whose handle is `instance` what happened to it where
/// the root shows it (`app-input.surface`), if that app still runs.
pub fn tell_editor(instance: u64, editor: EditorInstanceId, event: SurfaceEvent) {
    let Some(state) = running(instance) else {
        return;
    };
    let mut state = state.quietly();
    if state.failure.is_some() || !state.run.session.running() {
        return;
    }
    state.send_for_frame(vec![surface(editor, event)]);
    state.retold = true;
    state.flush();
}

/// What tells the app of the editor `instance` what happened to it.
fn surface(instance: EditorInstanceId, event: SurfaceEvent) -> AppCall {
    AppCall::Input(AppInput::Surface { instance, event })
}

/// What an app's editors have yet to be told of their docks (`Embedded::tell_docks`), so one that
/// draws slowly, such as while a splitter is dragged, hears where they are now and not each step.
#[derive(Default)]
struct DockUpdates {
    waiting: Vec<(EditorInstanceId, Vec<DockUpdate>)>,
    /// What the app had been sent as it was last told of them (`Run::last_sent`).
    sent: Option<u64>,
}

impl DockUpdates {
    fn queue(&mut self, editor: EditorInstanceId, update: DockUpdate) {
        let at = self.waiting.iter().position(|(held, _)| *held == editor);
        let at = at.unwrap_or_else(|| {
            self.waiting.push((editor, Vec::new()));
            self.waiting.len() - 1
        });
        DockUpdate::queue(&mut self.waiting[at].1, update);
    }

    /// What to tell the app now, whose run is `run`: nothing while it `answers` with frames and has
    /// yet to draw one that took in what it was last told.
    fn take<A>(&mut self, run: &Run<A>, answers: bool) -> Vec<AppCall> {
        if answers && !run.took_in(self.sent) {
            return Vec::new();
        }
        std::mem::take(&mut self.waiting)
            .into_iter()
            .map(|(editor, updates)| surface(editor, SurfaceEvent::Docks(updates)))
            .collect()
    }

    fn forget(&mut self, editor: EditorInstanceId) {
        self.waiting.retain(|(held, _)| *held != editor);
    }
}

/// A view an app's editor anchored (`Embedded::anchored`).
#[derive(Clone, Debug)]
pub struct AnchoredView {
    /// The layer showing it where it hangs.
    pub layer: Layer,
    /// The layer filling what it says it dims, to go right under its own.
    pub scrim: Option<Layer>,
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
    /// The layer of that view.
    pub hangs_from: Option<LayerId>,
    /// When it opened, among every view any app the root runs anchored: those opened later are
    /// drawn over it.
    pub opened: u64,
    /// Where it takes presses, in the window's points (`frame-report.floating`).
    pub floating: Vec<Rect>,
}

fn rgba(color: Color) -> [u8; 4] {
    [color.red, color.green, color.blue, color.alpha]
}

/// How a view an app anchored hangs.
struct Hanging {
    places: Places<Hung>,
    /// The view it hangs from.
    parent: ViewId,
    /// When it opened (`next_opened`).
    opened: u64,
}

/// Where a view an app anchored hangs, as one layout has it.
#[derive(PartialEq)]
struct Hung {
    placement: AnchoredPlacement,
    /// Where its overlays take input, in its points (`frame-report.floating`).
    floating: Vec<Rect>,
    /// What it dims, whose colour is `State::scrims`'.
    dims: Option<Rect>,
    /// The space of the view it hangs in, with its raster, as that layout had it
    /// (`State::laid_in_spaces`).
    laid: Option<(AnchorSpace, f32)>,
}

impl Hanging {
    /// Where its app's last layout has it.
    fn latest(&self) -> Option<&AnchoredPlacement> {
        self.places.latest().map(|hung| &hung.placement)
    }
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
    /// surface, which is never asked for a frame, or one that closed.
    pub next: Option<Duration>,
    /// Whether it owes the root something now: it is starting or shutting down, or draws and has
    /// a frame due or in flight. A frame it wants only later, or for an animation, is not owed,
    /// so a host waiting for its root to settle does not wait for it.
    pub owed: bool,
}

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

/// What an editor that says other than it did of itself has its root do again (`resaid`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Resaid {
    /// Settle where its children are, as the size it wants changed.
    placing: bool,
    /// Draw the cursor over it again, which says whether it takes what is dragged.
    restyled: bool,
}

/// Has `said`, what an editor says of itself, be what `change` makes of it. None where the
/// stack's instance has nothing to hear: it hears each change, and what an editor that `opened`
/// anew says though its root held the same, as the stack may hold something else, said by the
/// opening before.
pub(crate) fn resaid(
    said: &mut EditorState,
    opened: bool,
    change: impl FnOnce(&mut EditorState),
) -> Option<Resaid> {
    let before = said.clone();
    change(said);
    (opened || *said != before).then(|| Resaid {
        placing: said.intrinsic != before.intrinsic,
        restyled: said.accepts_drag != before.accepts_drag,
    })
}

/// What an app in `session` wants at the frame clock's `now`, `drawing` when it was granted a
/// surface, as its `pacing` says.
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

/// Whether a frame of the root waits for an app: one that has yet to show a whole picture (`shows`),
/// starting still or not, only until one frame went out without it (`missed`). So what opens in time
/// is drawn once, and what takes longer holds up no frame after.
fn awaited(shows: bool, missed: bool) -> bool {
    shows || !missed
}

impl State {
    fn awaited(&self) -> bool {
        awaited(self.shows(), self.missed)
    }

    /// Whether any of its screens has a picture that waits for nothing it shows.
    fn shows(&self) -> bool {
        (self.painted.keys()).any(|screen| !self.loading.contains(screen))
    }

    /// Whether `screen` has the keyboard, as the root's router last said: a view it anchored
    /// has it while the view it hangs from does, since the app's one focus may be in either.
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
                placement.instance == instance && placement.view == hanging.parent
            }) else {
                return false;
            };
            at = parent.screen;
        }
        false
    }

    /// The screen the root asks for that the view it anchored on `screen` hangs in, over however
    /// many views it anchored between them.
    fn hangs_in(&self, screen: ScreenId) -> Option<&ScreenRequest> {
        let layout = self.run.layout();
        let instance = layout.placement(screen)?.instance;
        let mut hanging = self.anchored.get(&screen)?;
        // Each step climbs to the view a view hangs from; a cycle cannot climb past every one.
        for _ in 0..self.anchored.len() {
            let above = layout.screens.iter().find(|placement| {
                (placement.instance, placement.view) == (instance, hanging.parent)
            });
            match above.and_then(|above| self.anchored.get(&above.screen)) {
                Some(above) => hanging = above,
                None => break,
            }
        }
        let mut asked = self.run.screens.iter();
        asked.find(|request| (request.instance, request.view) == (instance, hanging.parent))
    }

    /// Has the latest place of each view the app anchored be of the spaces its last layout had, one
    /// that layout says nothing of included: it is where it was.
    fn laid_in_spaces(&mut self) {
        let laid: Vec<_> = self
            .anchored
            .keys()
            .map(|screen| {
                let spaces = self
                    .hangs_in(*screen)
                    .and_then(|asked| self.spaces.get(&asked.screen));
                let laid = spaces.and_then(|spaces| spaces.at(self.laid_serial));
                (*screen, laid.copied().flatten())
            })
            .collect();
        for (screen, laid) in laid {
            let hanging = self.anchored.get_mut(&screen);
            if let Some(hung) = hanging.and_then(|hanging| hanging.places.latest_mut()) {
                hung.laid = laid;
            }
        }
    }

    /// Whether a drag under way in its screen `screen` keeps its finger, as it last said.
    fn keeps_finger(&self, screen: ScreenId) -> bool {
        self.windows
            .get(&screen)
            .is_some_and(|asked| asked.keeps_finger)
    }

    /// The layer showing `screen` of the app `instance` with its top left at `origin`
    /// (`Embedded::layer`): the last frame kept of it while the app draws it anew, else what the
    /// app last painted of it.
    fn layer(&self, instance: u64, screen: ScreenId, origin: Pos2) -> Option<Layer> {
        let placement = shown_from(&self.run, &self.painted, screen)?;
        let pixels = raster(placement);
        let points = 1.0 / pixels;
        let size = (placement.width, placement.height);
        Some(Layer {
            id: screen_layer(instance, screen),
            surface: Surface::Screen {
                instance,
                surface: placement.surface,
            },
            size,
            transform: Affine::from_axes(vec2(points, 0.0), vec2(0.0, points), origin),
            clip: Rect::from_min_max(pos2(0.0, 0.0), pos2(size.0 as f32, size.1 as f32)),
            corner_radii: [0.0; 4],
            opacity: 1.0,
            fill: None,
            effect: None,
            shown: true,
            keeps_finger: self.keeps_finger(screen),
            input: LayerInput::default(),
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
        if release_frames_kept(&mut self.run, &mut self.painted) {
            changed();
        }
    }

    /// Forgets what each picture it no longer shows lay on.
    fn forget_slabs(&mut self) {
        let kept = self.run.shown.kept_placements();
        let mut shown: HashSet<u32> = kept.iter().map(|kept| kept.surface).collect();
        shown.extend(self.painted.values().map(|painted| painted.surface));
        self.slabs.retain(|surface, _| shown.contains(surface));
    }

    /// Forgets what the views its layout left out placed, once their last frames are kept no more.
    fn forget_left_out(&mut self) {
        let kept = self.run.shown.kept_placements();
        self.left_out.retain(|left| {
            let mut kept = kept.iter();
            kept.any(|at| (at.instance, at.view) == (left.instance, left.view))
        });
    }

    /// Asks the app for the screens the root asks for and the windows it floats, unless it was
    /// asked for those already, each window kept within the work areas anew: for a change to its
    /// windows, their openers or the work areas.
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
        changed();
        match self.spring.settling() {
            Some(_) if moved => self.ask_moved(),
            Some(_) => {}
            None => self.ask_screens(),
        }
    }

    /// Keeps each window but the one held within the work areas
    /// (`floating::keep_in_work_areas`).
    fn keep_windows(&mut self) {
        let areas = self.window_areas();
        // One held, or springing back once let go, shows where the pointer took it.
        let moving = self.held.map(|held| held.view()).or(self.spring.settling());
        floating::keep_in_work_areas(&mut self.floating, moving, &areas);
    }

    /// Each floated window's displays with their work areas (`floating::areas_of`), in order.
    fn window_areas(&self) -> Vec<Vec<(Rect, Rect)>> {
        self.floating.iter().map(floating::areas_of).collect()
    }

    /// How its editor `editor` is shown (`screen-request.shown`).
    fn shown(&self, editor: EditorInstanceId) -> EditorShown {
        let shown = self.shown.get(&editor).copied().unwrap_or_default();
        EditorShown {
            presenting: shown.presenting || self.presenting.presents(editor),
            ..shown
        }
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
        for screen in &mut screens {
            screen.shown = self.shown(screen.instance);
            // Whatever hangs over everything placed is a layer of its own.
            screen.effects.anchored = match screen.anchor_space {
                Some(_) => offered(crate::settings::effect()),
                None => Vec::new(),
            };
        }
        for screen in &mut screens {
            let mut asked = self.run.screens.iter();
            if let Some(before) = asked.find(|before| before.screen == screen.screen) {
                keep_size(before, screen);
            }
        }
        if self.run.screens == screens {
            return;
        }
        changed();
        self.moved = Some(self.now);
        let only_moved = only_moved(&self.run.screens, &screens);
        self.run.screens = screens;
        self.show_left_out();
        if !only_moved {
            // The screens a Running Apps panel lists changed.
            apps_changed();
            self.send_screens();
        }
    }

    /// Closes the editors that waited for the input before to go out (`close_editor`).
    fn leave(&mut self) {
        let leaving = std::mem::take(&mut self.leaving);
        if std::mem::take(&mut self.screens_wait) {
            self.send_screens();
        }
        for editor in leaving {
            self.wire.close(editor);
        }
        self.flush();
    }

    /// Tells the app of the screens it is asked for, once no editor waits to close (`leave`): it
    /// ignores what the person did on a screen it no longer shows.
    fn send_screens(&mut self) {
        if !self.leaving.is_empty() {
            self.screens_wait = true;
            return;
        }
        self.retold = true;
        let told = self.tell_screens();
        let send = self.run.queue(told);
        self.run.pacing.need();
        self.wire.send(send);
        self.flush();
    }

    /// Sends the app `calls`, which it answers with a frame (`Run::send_for_frame`), after where its
    /// screens went.
    fn send_for_frame(&mut self, calls: Vec<AppCall>) {
        let mut told = Vec::new();
        if self.screens_went() && !calls.is_empty() {
            told.extend(self.tell_screens());
        }
        told.extend(calls);
        let send = self.run.send_for_frame(told);
        self.wire.send(send);
    }

    /// Whether it is told where its screens went: not while an editor waits to close (`leave`).
    fn screens_went(&self) -> bool {
        self.moved.is_some() && self.leaving.is_empty()
    }

    /// What tells the app of the screens it is asked for.
    fn tell_screens(&mut self) -> [AppCall; 2] {
        let screens = self.run.screens.clone();
        self.moved = None;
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
        [AppCall::Screens(screens), AppCall::Configure(serial)]
    }

    /// Places the children of each view asked for again that its layout has yet to bring back,
    /// where they were in its last frame, which shows meanwhile.
    fn show_left_out(&mut self) {
        let screens = &self.run.screens;
        let back = |left: &mut ChildPlacements| {
            let mut asked = screens.iter();
            asked.any(|screen| (screen.instance, screen.view) == (left.instance, left.view))
        };
        let back: Vec<ChildPlacements> = self.left_out.extract_if(.., back).collect();
        self.place(back);
    }

    /// Takes in the children each view placed, in place of what it placed before.
    fn place(&mut self, children: Vec<ChildPlacements>) {
        for placements in children {
            let view = (placements.instance, placements.view);
            let before = self
                .placed
                .iter()
                .position(|placed| (placed.instance, placed.view) == view);
            let moved = match before {
                Some(at) => self.placed[at] != placements,
                None => !placements.children.is_empty(),
            };
            if !moved {
                continue;
            }
            changed();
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
        if !docks.is_empty() {
            changed();
        }
        self.docks.extend(docks);
    }

    /// Whether the app answers a frame the root asks of it: it was granted a surface. One given no
    /// screen (an artifact's exporter, a child shown as its block's label) presents nothing, but
    /// what its editors say of themselves comes with its frames all the same.
    fn draws(&self) -> bool {
        self.run.session.granted_surface().is_some()
    }

    /// When its screens last moved, while a view it anchored hangs from where it was told they are:
    /// the view goes along with its screen (`Embedded::anchored`), and once they rest the app keeps
    /// it within its bounds from where they are.
    fn moving(&self) -> Option<Duration> {
        self.moved
            .filter(|_| self.draws() && !self.anchored.is_empty())
    }

    /// Asks the app for a frame if its pacing says one is due.
    fn ask(&mut self) -> Ask {
        // A frame went by in which they did not move.
        if self.moving().is_some_and(|moved| moved < self.earlier) {
            self.run.pacing.need();
        }
        let ask = self.run.pacing.ask(Asking {
            drawing: self.draws(),
            now: self.now,
            pass: self.pass,
            held: false,
            holds_input: self.wire.holds_input(),
        });
        if ask == Ask::Draw {
            let micros = |at: Duration| u64::try_from(at.as_micros()).unwrap_or(u64::MAX);
            let mut told = Vec::new();
            if self.screens_went() {
                told.extend(self.tell_screens());
            }
            told.push(AppCall::Draw {
                now_micros: micros(self.now),
                wall_micros: micros(wall_clock_at(self.now)),
            });
            self.asked_light = crate::settings::is_light(preferences().theme);
            self.wire.send(told);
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
        self.take_in(heard, presents_late());
        self.failed_session();
        self.flush();
        if !self.leaving.is_empty() && !self.wire.holds_input() {
            self.leave();
        }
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
        self.send_docks();
    }

    /// Tells its editors what waits to be told of their docks, unless it has yet to take in what
    /// it was told of them before. One that draws nothing answers with no frame, so it is told at
    /// once.
    fn send_docks(&mut self) {
        let answers = self.draws() && !self.idle;
        let told = match self.failure {
            Some(_) => return,
            None => self.dock_updates.take(&self.run, answers),
        };
        if told.is_empty() {
            return;
        }
        self.send_for_frame(told);
        self.dock_updates.sent = self.run.last_sent();
        self.retold = true;
        self.flush();
    }

    /// Whether it has yet to take in something it was sent (`Embedded::took_in`).
    fn takes_in(&self) -> bool {
        self.failure.is_none() && !self.idle && !self.run.took_in(self.run.last_sent())
    }

    /// Whether it has yet to answer that it sent what its editors held back
    /// (`Embedded::put_away`).
    fn puts_away(&self) -> bool {
        self.put_away.1 < self.put_away.0
            && self.failure.is_none()
            && !self.idle
            && self.run.session.running()
    }

    /// What the app owes the root now, each in words (`Embedded::owes`).
    fn owes(&self) -> Vec<&'static str> {
        if self.failure.is_some() || self.held() {
            return Vec::new();
        }
        let closing = (!self.closing.is_empty()).then_some("is closing an editor");
        if self.idle {
            return closing.into_iter().collect();
        }
        let mut owes = match self.run.session.state() {
            SessionState::Idle | SessionState::Starting => vec!["is starting"],
            SessionState::ShuttingDown => vec!["is shutting down"],
            SessionState::Running if self.draws() && self.run.pacing.drawing() => {
                vec!["is drawing a frame"]
            }
            _ => Vec::new(),
        };
        if self.takes_in() {
            owes.push("has yet to take in its input");
        }
        if self.puts_away() {
            owes.push("has yet to send what its editors hold back");
        }
        owes.extend(closing);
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
            (
                !self.drags.is_empty(),
                "began a drag the root has yet to lift",
            ),
            (
                !self.dropped.is_empty(),
                "said where a drop went, which the root has yet to hear",
            ),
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
        // What an app sends as it draws marks what of it changed itself: a new picture alone, or
        // what describes it, is nothing a settle goes by.
        if !matches!(
            heard,
            Heard::LaidOut(_)
                | Heard::Presented(_)
                | Heard::FrameNeeded { .. }
                | Heard::MissingCharacters(_)
                | Heard::Paintings(_)
                | Heard::PutAway
        ) {
            changed();
        }
        match heard {
            Heard::Told(instance, messages) => self.hear_tell(instance, messages),
            Heard::Closed(instance) => self.closed(instance),
            Heard::Hello(hello) => {
                self.started = true;
                apps_changed();
                // A hello before the frame that would start its session (`Embedded::frame`)
                // came within its while.
                if *self.run.session.state() == SessionState::Idle {
                    let now = self.now;
                    self.run.session.start(millis(now));
                }
                let accepted = self.run.connect(&hello, surroundings());
                self.wire.accept(&accepted);
                let served: Vec<_> = self.served.keys().copied().collect();
                for editor in served {
                    self.open(editor);
                }
                let queued = self.run.deliverable();
                self.wire.send(queued);
                // The fonts its root's host bundles.
                let fonts = AppCall::Fonts((*self.fonts).clone());
                self.send_for_frame(vec![fonts]);
                self.tell_types();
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
                self.painted_of.retain(|screen, _| laid_out(screen));
                self.loading.retain(laid_out);
                self.failed.retain(laid_out);
                self.empty.retain(laid_out);
                self.windows.retain(|screen, _| laid_out(screen));
                self.contents.retain(|screen, _| laid_out(screen));
                self.floats.retain(|screen, _| laid_out(screen));
                self.drawn_on.retain(|screen, _| laid_out(screen));
                self.overlays.retain(|screen, _| laid_out(screen));
                self.press_areas.retain(|screen, _| laid_out(screen));
                self.laid_views.retain(|screen, _| laid_out(screen));
                self.backdrops.retain(|screen, _| laid_out(screen));
                self.bars.retain(laid_out);
                self.described.retain(|screen, _| laid_out(screen));
                self.used.retain(|screen, _| laid_out(screen));
                self.anchored.retain(|screen, _| laid_out(screen));
                self.scrims.retain(|screen, _| laid_out(screen));
                // A window the layout no longer lists closed (its editor did).
                let floated = self.floating.len();
                self.floating.retain(|window| laid_out(&window.screen));
                let unfloated = self.floating.len() != floated;
                // A view the layout no longer has (an anchored view that closed) places nothing.
                let placed = std::mem::take(&mut self.placed);
                let (placed, gone): (Vec<_>, Vec<_>) = placed.into_iter().partition(|placements| {
                    let mut screens = layout.screens.iter();
                    screens
                        .any(|at| (at.instance, at.view) == (placements.instance, placements.view))
                });
                self.placed = placed;
                self.placing |= !gone.is_empty();
                self.run
                    .lay_out(layout, |placement| keeps.get(&placement.screen).copied());
                self.release_kept();
                self.forget_slabs();
                self.left_out.extend(gone);
                self.forget_left_out();
                self.show_left_out();
                if unfloated {
                    self.ask_screens();
                }
            }
            Heard::LaidOut(mut commit) => {
                // The windows it opened, moved, raised or closed, from a screen asked with
                // windows, which it is asked for (or no longer) at once.
                let requests = std::mem::take(&mut commit.window_requests);
                let screens = self.run.screens.clone();
                let (moved, held) = floating::hear(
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
                    // Asked for only once the pointer let go: it moved as far as the pointer did.
                    let pressed = self.pressed.take();
                    if let Some(released) = pressed.and_then(|pressed| pressed.released()) {
                        self.carry(held, released);
                        self.let_go();
                    }
                }
                if moved {
                    self.ask_screens();
                }
                // Acted on from a surface of the root's, an editor may open the palette for a few
                // commits.
                self.acted_on.retain(|_, left| {
                    *left = left.saturating_sub(1);
                    *left > 0
                });
                // Children that only move are placed at once; any that come or go wait for the
                // present that follows, which draws the holes they fill.
                // What the app anchored moves by how far its view did since the layout answered.
                if commit.serial > self.laid_serial && !self.anchored.is_empty() {
                    changed();
                }
                self.laid_serial = self.laid_serial.max(commit.serial);
                self.hear_said(
                    std::mem::take(&mut commit.editors),
                    std::mem::take(&mut commit.views),
                );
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
                for report in &commit.reports {
                    keep(&mut self.contents, report.screen, report.content);
                    keep(&mut self.floats, report.screen, report.floating.clone());
                    keep(&mut self.drawn_on, report.screen, report.drawing.clone());
                    keep(
                        &mut self.overlays,
                        report.screen,
                        report
                            .floating_painted
                            .iter()
                            .filter(|painted| !report.marks_painted.contains(painted))
                            .copied()
                            .collect(),
                    );
                    // Only a press goes by these, so they mark no change.
                    let claims = report.claims.iter().copied();
                    let claims =
                        claims.filter(|claim| claim.modifiers.any() || claim.button.is_some());
                    let areas = PressAreas {
                        claims: claims.collect(),
                        keeps_focus: report.keeps_focus.clone(),
                    };
                    self.press_areas.insert(report.screen, areas);
                    match report.laid_view {
                        Some(view) => {
                            keep(&mut self.laid_views, report.screen, (view.view, view.scale))
                        }
                        None if self.laid_views.remove(&report.screen).is_some() => changed(),
                        None => {}
                    }
                    keep(&mut self.backdrops, report.screen, report.backdrop.clone());
                    if report.anchored.is_none()
                        && report.backdrop.is_some()
                        && report.backdrop != self.last_backdrop
                    {
                        changed();
                        self.last_backdrop.clone_from(&report.backdrop);
                    }
                    if let Some(description) = &report.description {
                        if let Some(painted) = self.painted.get(&report.screen) {
                            changes::described(Some(self.instance.op()), painted.surface);
                        }
                        let tree =
                            be_sdk_api::accesskit::TreeUpdate::from(description.tree.clone());
                        // A tree AccessKit would reject stops the app: the rest of the window's tree is left as it was.
                        let graft = self
                            .described
                            .entry(report.screen)
                            .or_insert_with(|| Graft::new(next_document()));
                        if let Err(invalid) = graft.update(tree, &description.kept) {
                            self.fail(format!(
                                "it described its screen in an accessibility tree that is not one: {invalid}"
                            ));
                            return;
                        }
                    }
                    // How dark it is marks no change: the layers drawn are given it as they are
                    // drawn (`scrim_colors`), and a sheet on its way changes only that.
                    match report.scrim {
                        Some(scrim) => self.scrims.insert(report.screen, scrim),
                        None => self.scrims.remove(&report.screen),
                    };
                    match &report.anchored {
                        Some(anchored) => {
                            let hanging = self.anchored.entry(report.screen);
                            let hanging = hanging.or_insert_with(|| Hanging {
                                places: Places::default(),
                                parent: anchored.parent,
                                opened: next_opened(),
                            });
                            let place = Hung {
                                placement: anchored.clone(),
                                floating: report.floating.clone(),
                                dims: report.scrim.map(|scrim| scrim.rect),
                                laid: hanging.places.latest().and_then(|hung| hung.laid),
                            };
                            if hanging.places.latest() != Some(&place) {
                                let size = anchored.rect.size();
                                hanging.parent = anchored.parent;
                                let raster = self.painted.get(&report.screen).map_or(1.0, raster);
                                hanging.places.place(place, size, raster, self.now);
                                changed();
                            }
                        }
                        None if self.anchored.remove(&report.screen).is_some() => changed(),
                        None => {}
                    }
                }
                self.laid_in_spaces();
                self.run.pacing.laid_out();
            }
            Heard::Presented(commit) => {
                self.run.holds.heard_presents(1);
                for held in self.run.holds.release_presented() {
                    if let Held::Laid(laid) = held {
                        self.hear_sizes(laid.sizes);
                        for window in laid.windows {
                            let asked = self.windows.get(&window.screen);
                            if asked != Some(&window.window) {
                                // Its layer says so (`layer`).
                                let kept = asked.is_some_and(|asked| asked.keeps_finger);
                                if kept != window.window.keeps_finger {
                                    changed();
                                }
                                self.windows.insert(window.screen, window.window);
                                self.window_changes += 1;
                            }
                        }
                        self.place(laid.children);
                        self.hear_docks(laid.docks);
                    }
                }
                // The root shows a present once it is taken in, so a kept frame whose view's
                // new frame it brings goes now.
                let release = self.run.shown.presented();
                if let Some(presented) = commit.presented {
                    self.run.holds.heard_painted(presented.sequence);
                    // What a Running Apps panel lists of a painting: whether it was still
                    // loading, and its surface and size, not which present it was.
                    let mut told = false;
                    for placement in &presented.painted {
                        told |= match presented.loading.contains(&placement.screen) {
                            true => self.loading.insert(placement.screen),
                            false => self.loading.remove(&placement.screen),
                        };
                        match presented.failed.contains(&placement.screen) {
                            true => self.failed.insert(placement.screen),
                            false => self.failed.remove(&placement.screen),
                        };
                        match presented.empty.contains(&placement.screen) {
                            true => self.empty.insert(placement.screen),
                            false => self.empty.remove(&placement.screen),
                        };
                    }
                    let mut slabs: HashMap<ScreenId, Vec<EffectSlab>> = (presented.effects)
                        .into_iter()
                        .map(|effects| (effects.screen, effects.slabs))
                        .collect();
                    for placement in presented.painted {
                        let now = slabs.remove(&placement.screen).unwrap_or_default();
                        let lay = self.slabs.insert(placement.surface, now.clone());
                        if lay.unwrap_or_default() != now {
                            changed();
                        }
                        let listed = |placement: &ScreenPlacement| {
                            (placement.surface, placement.width, placement.height)
                        };
                        let before = self.painted.get(&placement.screen);
                        told |= before.map(listed) != Some(listed(&placement));
                        // Its layer goes by all of where it was painted, its raster too (`layer`).
                        // Each picture of a preview is named by its present (`presented`).
                        if before != Some(&placement) || placement.view == ViewId::PREVIEW {
                            changed();
                        }
                        self.surfaces.insert(placement.surface, placement.clone());
                        self.present_serial += 1;
                        self.presents.insert(placement.screen, self.present_serial);
                        let of = PaintedOf {
                            light: self.asked_light,
                            content: self.editors.contains_key(&placement.instance),
                        };
                        self.painted_of.insert(placement.screen, of);
                        self.painted.insert(placement.screen, placement);
                    }
                    self.missed &= !self.shows();
                    if told {
                        changed();
                        apps_changed();
                    }
                }
                if release.kept {
                    self.release_kept();
                }
                self.forget_slabs();
                self.run.pacing.presented(
                    self.now,
                    commit.animating,
                    commit.repaint_after_micros.map(Duration::from_micros),
                    commit.input_waiting,
                );
            }
            Heard::FrameNeeded { for_another_app } => {
                self.run.pacing.app_needs();
                self.retold |= for_another_app && self.run.pacing.needs();
            }
            Heard::MissingCharacters(characters) => self.ask_fallbacks(characters),
            Heard::Paintings(painted) => {
                self.painted_answer = Some(painted);
                self.wake();
            }
            Heard::PutAway => {
                self.put_away.1 += 1;
                // It owed that, which the root's host is told with its next frame.
                apps_changed();
                self.wake();
            }
            Heard::ShutDown => {
                self.run.session.shut_down();
                self.wake();
            }
            Heard::Unanswered(failure) => {
                self.run
                    .session
                    .fail(SessionFailure::Protocol(failure.clone()));
                self.fail(failure);
            }
        }
    }

    /// Tells the app of its editor `editor`, which the stack serves it by the grant it names.
    fn open(&mut self, editor: EditorInstanceId) {
        if let Some(grant) = self.served.get(&editor) {
            let shown = self.kinds.get(&editor) != Some(&Kind::Headless);
            self.wire.open(editor, grant.clone(), shown);
        }
    }

    /// The editor `editor` said the last it had to: the stack closes it as its grant ends, once
    /// it took all of that.
    fn closed(&mut self, editor: EditorInstanceId) {
        if let Some(grant) = self.served.remove(&editor) {
            self.take_back(grant);
        }
        if self.closing.remove(&editor).is_some() {
            // It owed that, which the root's host is told with its next frame.
            apps_changed();
            self.wake();
        }
    }

    /// Takes back the grant `name` an editor of the app was served by.
    fn take_back(&self, name: String) {
        let instance = Rc::clone(&self.instance);
        be_wasm_ops::guest::spawn(async move {
            // One that cannot be is of an app that stopped, which ended it.
            let _ = instance.revoke(GrantName::Sibling(name)).await;
        });
    }

    /// Whether the editor `instance` may open the root's palette (`shell-message.open-palette`),
    /// as be-host's `may_open_palette` says: it shows a view, and either one of its screens has
    /// the keyboard or the person picked from its frame menu, or pressed a chord that went to it
    /// ahead of the focus or from the root's dock (`press_chord`), within its last
    /// `ACTED_ON_COMMITS` layout commits, so an editor in the background
    /// cannot. The root opens no revision previews, which be-host also refuses: the block stack's
    /// history is the host's.
    fn may_open_palette(&mut self, instance: EditorInstanceId) -> bool {
        let picked = self.acted_on.remove(&instance).is_some();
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
        self.pasting += 1;
        let state = self.this.clone();
        be_wasm_ops::guest::spawn(async move {
            let item = read
                .await
                .ok()
                .flatten()
                .and_then(|item| be_wasm_ops::decode::<be_lib_ui_types::ClipItem>(&item));
            if let Some(state) = state.upgrade() {
                let mut state = state.borrow_mut();
                state.pasting -= 1;
                // An empty one says that nothing came.
                let nothing = || be_lib_ui_types::ClipItem::text("");
                state.paste_into(screen, item.unwrap_or_else(nothing));
                state.wake();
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
                state.send_for_frame(vec![AppCall::Fonts(fonts)]);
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
        self.send_for_frame(vec![AppCall::Input(AppInput::Batch(batch))]);
        self.flush();
    }

    /// Keeps what its editors say of themselves and of their views, for its root to act on with
    /// its next frame, and relays what differs of the first to the stack's instance.
    fn hear_said(&mut self, editors: Vec<EditorReport>, views: Vec<ViewReport>) {
        if !editors.is_empty() || !views.is_empty() {
            changed();
        }
        for EditorReport {
            instance,
            opened,
            state,
        } in editors
        {
            // One closed says it before its app handled the close: it is no editor's the root
            // shows.
            if self.presenting.closed(instance) {
                continue;
            }
            // The stack opened it again as another kind, which forgot what it said there too.
            if opened {
                self.presenting.forget(instance);
                let views = self.view_states.keys().copied();
                let earlier: Vec<_> = views.filter(|view| view.instance == instance).collect();
                for view in earlier {
                    self.view_states.remove(&view);
                    self.view_menus.remove(&view);
                    self.views_said.push(view);
                }
            }
            let presents = self.presenting.hear(instance, state.presents);
            self.keep_said(instance, opened, |said| {
                *said = EditorState { presents, ..state };
            });
        }
        for ViewReport {
            instance,
            view,
            state,
        } in views
        {
            if self.presenting.closed(instance) {
                continue;
            }
            let view = ViewRef { instance, view };
            match state == ViewState::default() {
                true => {
                    self.view_states.remove(&view);
                    self.view_menus.remove(&view);
                }
                false => {
                    let menu = be_wasm_ops::encode(&state.of_menu());
                    self.view_menus.insert(view, menu);
                    self.view_states.insert(view, state);
                }
            }
            self.views_said.push(view);
            self.wake();
        }
    }

    /// Has the editor `editor` say of itself what `change` makes of what it last said, `opened`
    /// anew or not: its root owes a frame for what it reads of that, and the stack's instance
    /// hears the rest (`stack.report-editor`).
    fn keep_said(
        &mut self,
        editor: EditorInstanceId,
        opened: bool,
        change: impl FnOnce(&mut EditorState),
    ) {
        let said = self.editors.entry(editor).or_default();
        let Some(changed) = resaid(said, opened, change) else {
            return;
        };
        self.placing |= changed.placing;
        self.restyled |= changed.restyled;
        let said = be_wasm_ops::encode(said);
        let told =
            crate::stack::reached(|stack| stack.report_editor(self.instance.op(), editor.0, said));
        be_wasm_ops::guest::spawn(async move {
            // A host that stopped answering stops the root too.
            let _ = told.await;
        });
        self.wake();
    }

    /// Acts on what an editor told the shell, or keeps it for its root's next settle.
    fn hear_tell(&mut self, instance: EditorInstanceId, messages: Vec<ShellMessage>) {
        // What an editor the root closed says after, before its app handled the close or kept
        // by a hold, is for no editor the root shows.
        if self.presenting.closed(instance) {
            return;
        }
        for message in messages {
            match message {
                // What the root acts on across its apps: kept for its next settle, which it is
                // owed (`Embedded::take_told`).
                ShellMessage::Details
                | ShellMessage::RunAction(_)
                | ShellMessage::CommitChild(_)
                | ShellMessage::DismissChild(_)
                | ShellMessage::ReopenChild(_)
                | ShellMessage::CloseChild(_)
                | ShellMessage::LeaveFrame => {
                    self.told.push((instance, message));
                    self.wake();
                }
                // A paste it asks for, read for its screen that has the keyboard (`ask_paste`).
                ShellMessage::Paste => {
                    if let Some(screen) = self.keyboard_screen(instance) {
                        self.ask_paste(screen, false);
                    }
                }
                // What a dialog's placer's status says (its pick, its answer), which its host words
                // that status from, what it copied, which its host puts on the clipboard, and that it
                // tries again what its host could not list.
                ShellMessage::Copying(_)
                | ShellMessage::Copy(_)
                | ShellMessage::TryAgain
                | ShellMessage::Picked(_)
                | ShellMessage::ApplySettings(_)
                | ShellMessage::CloseDialog(_) => {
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
                }
                // A move of its camera, which the root keeps (`camera`), with its next settle.
                ShellMessage::ChangeView(change) => {
                    self.view_changes.push((instance, change));
                    self.placing = true;
                    self.wake();
                }
                // The root's palette, asked for from the editor's menu or its own chord: the
                // root opens it with its next frame (`Embedding::take_palette_ask`).
                ShellMessage::OpenPalette => {
                    if self.may_open_palette(instance) {
                        self.palette_asked = Some(instance);
                        self.wake();
                    }
                }
                // What its root says to the person (`Embedding::take_notices`).
                ShellMessage::Notify(notice) => {
                    self.notices.push((instance, notice));
                    self.wake();
                }
                // What its root says (`settings::touch_ignored`).
                ShellMessage::TouchIgnored => {
                    crate::settings::ignore_touch();
                    self.wake();
                }
                // A drag its root carries once it hears it (`Embedding::input`).
                ShellMessage::Drag(start) => {
                    self.drags.push((instance, start));
                    self.wake();
                }
                ShellMessage::Dropped(put) => {
                    self.dropped.push((instance, put));
                    self.wake();
                }
                // The root does nothing for a view its editor stopped drawing.
                ShellMessage::ViewStopped(_) => {}
            }
        }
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
        self.wire.send([
            AppCall::BlockTypes(types.catalog.clone()),
            AppCall::DebugTemplates(types.debug_templates.clone()),
        ]);
        // What it draws may change with it: the root owes the frame that shows it, which a
        // host waiting for its root to settle waits for.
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

    /// Moves or resizes the window `held` as far as its pointer, now at `at`, went.
    fn carry(&mut self, held: floating::Held, at: Pos2) {
        let areas = self.window_areas();
        let (floating, spring) = (&mut self.floating, &mut self.spring);
        if floating::drag(floating, held, at, spring, &areas, self.now) {
            self.ask_moved();
            self.wake();
        }
    }

    /// Ends the move or resize under way.
    fn let_go(&mut self) {
        self.held = None;
        self.pressed = None;
        self.spring.release(self.now);
        self.ask_screens();
        self.wake();
    }

    /// Keeps the room the screens asked to fit their content used, as a layout said.
    fn hear_sizes(&mut self, sizes: Vec<ViewSize>) {
        let mut used = false;
        for size in sizes {
            let before = self.used.insert(size.screen, size);
            used |= before != Some(size);
        }
        // A Running Apps panel lists the room each screen used.
        if used {
            changed();
            apps_changed();
        }
    }

    fn fail(&mut self, failure: String) {
        changed();
        if self.failure.is_none() {
            apps_changed();
            if !self.ended {
                eprintln!("be-root: {} stopped: {failure}", self.app);
                let why = failure.lines().next().unwrap_or_default();
                crate::stack::note_stop(format!("{} stopped: {why}", self.app));
            }
            let opening = |editor: EditorInstanceId| {
                let mut screens = self.asked.iter().filter(|asked| asked.instance == editor);
                let yet = !self.editors.contains_key(&editor);
                screens.any(|asked| yet || self.loading.contains(&asked.screen))
            };
            self.suspects = suspects(self.kinds.keys().copied(), opening);
        }
        self.failure.get_or_insert(failure);
        // What a stopped app sent is acted on no more.
        self.deferred.clear();
        self.presenting.fail();
        self.run.pacing.stopped();
        self.wake();
    }

    /// Sends the app what the wire has for it. Nothing waits for the send's answer: the instance
    /// takes frames in the order they are sent.
    fn flush(&mut self) {
        let frames = self.wire.take_outbound();
        if !frames.is_empty() {
            self.instance.send(be_wasm_ops::Frames(frames));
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
    static APPS: RefCell<Vec<Weak<Marked<State>>>> = const { RefCell::new(Vec::new()) };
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
    /// How many grants it named, which numbers the next (`Embedded::open`): the stack and an app
    /// are told of each by its name.
    static NEXT_GRANT: Cell<u64> = const { Cell::new(0) };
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

/// Whether the root runs the staged app `app` as `handle`.
pub(crate) fn runs(handle: u64, app: &str) -> bool {
    running(handle).is_some_and(|state| state.borrow().app == app)
}

/// Stops the app the root runs as `handle`, whose editors broke the app protocol for `why`.
pub(crate) fn broke(handle: u64, why: &str) {
    if let Some(state) = running(handle) {
        stop(&state, format!("it broke the app protocol: {why}"));
    }
}

fn running(handle: u64) -> Option<Rc<Marked<State>>> {
    APPS.with_borrow(|apps| {
        apps.iter()
            .filter_map(Weak::upgrade)
            .find(|state| state.borrow().instance.op() == handle)
    })
}

/// Tells the app `state` runs the host's catalog once it runs and each time it changes, hearing
/// the catalog from now on if nothing did yet.
fn tell_types_to(state: &Rc<Marked<State>>) {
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
    let apps: Vec<Rc<Marked<State>>> = APPS.with_borrow_mut(|apps| {
        apps.retain(|state| state.strong_count() > 0);
        apps.iter().filter_map(Weak::upgrade).collect()
    });
    for state in apps {
        state.borrow_mut().tell_types();
    }
}

/// Which of the `open` editors of an app that stopped it may have stopped on: those `opening`,
/// asked for a view and yet to show what they hold, else any, as the app draws all it shows in one
/// frame and what trapped there names no editor.
fn suspects(
    open: impl Iterator<Item = EditorInstanceId>,
    opening: impl Fn(EditorInstanceId) -> bool,
) -> Vec<EditorInstanceId> {
    let (yet, shown): (Vec<_>, Vec<_>) = open.partition(|editor| opening(*editor));
    match yet.is_empty() {
        true => shown,
        false => yet,
    }
}

/// Stops the app whose state is `state`, for `why`: its hearing lets go of the instance.
fn stop(state: &Marked<State>, why: String) {
    let mut state = state.borrow_mut();
    state.fail(why);
    state.stop.stopped.set(true);
    if let Some(waker) = state.stop.waker.take() {
        waker.wake();
    }
}

/// Hears the app until it stops or the last `Embedded` of it goes: then it lets go of the
/// instance, which stops it. Once the instance started, the app's session starts with the next
/// frame, and it has the session's while from then to say hello.
async fn hear(state: Weak<Marked<State>>, instance: Rc<Instance>, stop: Rc<Stop>) {
    match until_stopped(&stop, instance.started()).await {
        None => return,
        Some(started) => {
            let Some(state) = state.upgrade() else {
                return;
            };
            let mut state = state.quietly();
            match started {
                Ok(Ok(())) => {
                    state.loaded = true;
                    state.run.pacing.need();
                    state.wake();
                }
                Ok(Err(failure)) => return state.fail(failure),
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
        let mut state = state.quietly();
        match next {
            Ok(Ok(frames)) => state.receive(frames.0),
            Ok(Err(failure)) => {
                state.fail(failure);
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

/// Whether `placements` only moves the children its view placed before: the same children, in the same order, modes and layers.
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

/// The pixels per point a screen is painted at.
fn raster(placement: &ScreenPlacement) -> f32 {
    match placement.raster.is_finite() && placement.raster > 0.0 {
        true => placement.raster,
        false => 1.0,
    }
}

/// The layer showing an instance's screen: hashed from both under a tag of its own, so it
/// is no other layer's id.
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
/// they draw, as be-host tells its own, and the offset in their surroundings.
pub fn set_clock(now: Duration, wall: Duration, utc_offset: i32) {
    CLOCK.set((now, wall, utc_offset));
    FRAMES.set(FRAMES.get() + 1);
    crate::children::give_up(now);
    let waiters = FRAME_WAITERS.take().into_iter();
    let (due, later): (Vec<_>, _) = waiters.partition(|(at, _)| *at <= now);
    FRAME_WAITERS.set(later);
    for (_, waker) in due {
        waker.wake();
    }
}

thread_local! {
    /// How many frames the root was handed (`set_clock`).
    static FRAMES: Cell<u64> = const { Cell::new(0) };
    /// The tasks waiting for a frame (`next_frame`, `frame_after`), each with the time from which
    /// one will do.
    static FRAME_WAITERS: std::cell::RefCell<Vec<(Duration, std::task::Waker)>> =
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
        let waiter = (Duration::ZERO, context.waker().clone());
        FRAME_WAITERS.with_borrow_mut(|waiters| waiters.push(waiter));
        std::task::Poll::Pending
    })
    .await
}

/// Answers at the first frame `wait` or more past the next one, which the root asks its host for
/// then.
pub async fn frame_after(wait: Duration) {
    let at = next_frame().await + wait;
    std::future::poll_fn(|context| {
        if now() >= at {
            return std::task::Poll::Ready(());
        }
        let waiter = (at, context.waker().clone());
        FRAME_WAITERS.with_borrow_mut(|waiters| waiters.push(waiter));
        std::task::Poll::Pending
    })
    .await
}

/// When a task waits for a frame, if one does: the root then wants one.
pub(crate) fn frame_awaited() -> Option<Duration> {
    FRAME_WAITERS.with_borrow(|waiters| waiters.iter().map(|(at, _)| (*at).max(now())).min())
}

thread_local! {
    /// The person's preferences as the root's frame last said (`set_preferences`).
    static PREFERENCES: Cell<Preferences> = Cell::new(Preferences::default());
}

/// Takes the person's preferences as the root's host resolves them (`frame-request`'s
/// `device`, `settings::preferences`), which the apps it embeds are told in their surroundings.
pub fn set_preferences(preferences: Preferences) {
    PREFERENCES.set(preferences);
}

/// The person's preferences as the root's frame last said (`set_preferences`).
pub(crate) fn preferences() -> Preferences {
    PREFERENCES.get()
}

/// What the apps are told they draw by: as they say hello, and again as it changes.
fn surroundings() -> Surroundings {
    Surroundings {
        preferences: preferences(),
        utc_offset: CLOCK.get().2,
    }
}

/// What a screen's painting is of.
struct PaintedOf {
    /// Whether it is in a light theme.
    light: bool,
    /// Whether its editor had its content, or knew that it does not come: its first word waits for
    /// that (`Embedded::said`).
    content: bool,
}

thread_local! {
    /// Whether the root's shell lays out as on a phone (`set_phone`).
    static PHONE: Cell<bool> = const { Cell::new(false) };
    /// The staged app the root's host holds back, and whether it takes presents in late
    /// (`set_drive`).
    static DRIVE: RefCell<(Option<String>, bool, bool)> =
        const { RefCell::new((None, false, false)) };
    /// The next document a grafted tree's nodes are numbered in (`next_document`).
    static NEXT_DOCUMENT: Cell<u32> = const { Cell::new(1) };
}

/// Takes whether the root's shell said it lays out as on a phone, as the stack the root reaches
/// says (`EditorAsks::phone_layout`, which `relay_editor_asks` hears): the root tells every editor
/// it shows (`EditorShown::on_phone`).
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
    let apps: Vec<Rc<Marked<State>>> =
        APPS.with_borrow(|apps| apps.iter().filter_map(Weak::upgrade).collect());
    for state in apps {
        let mut state = state.quietly();
        let deferred = state.deferred.next_frame();
        if !deferred.is_empty() && state.failure.is_none() {
            state.receive(deferred);
        }
        // What a hold kept (`set_drive`) of one with no frame of its own to take it in with.
        if state.idle {
            state.take_in(Vec::new(), false);
        }
    }
}

/// The root's host draws no more frames for now, as nobody sees the app: what waits for the next
/// one is taken in now, and what comes from here on as it comes, until a frame says otherwise
/// (`set_drive`).
pub(crate) fn unseen() {
    DRIVE.with_borrow_mut(|(_, presents_late, clock_stopped)| {
        *presents_late = false;
        *clock_stopped = false;
    });
    take_in_deferred();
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

/// The effects a host drawing `effect` offers.
pub(crate) fn offered(effect: Option<&str>) -> Vec<String> {
    effect.map(str::to_owned).into_iter().collect()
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

/// Has `now` ask for the size `before` did where it is only rounded otherwise: a place that a
/// scroll moved is as large as before but for the last bits of its edges, and its app would lay
/// itself out anew for that.
fn keep_size(before: &ScreenRequest, now: &mut ScreenRequest) {
    const HAIR: f32 = 1.0 / 256.0;
    let near = |before: f32, now: f32| (before - now).abs() <= HAIR;
    let (told, asked) = (before.metrics, &mut now.metrics);
    if near(told.logical.x, asked.logical.x)
        && near(told.logical.y, asked.logical.y)
        && (told.scale_factor, told.raster) == (asked.scale_factor, asked.raster)
    {
        asked.logical = told.logical;
        (asked.pixel_width, asked.pixel_height) = (told.pixel_width, told.pixel_height);
    }
    if let (Some(told), Some(asked)) = (before.shown.view_frame, &mut now.shown.view_frame)
        && told.placed
        && asked.placed
        && near(told.view.min.x * told.scale, asked.view.min.x * told.scale)
        && near(told.view.min.y * told.scale, asked.view.min.y * told.scale)
        && near(told.view.max.x * told.scale, asked.view.max.x * told.scale)
        && near(told.view.max.y * told.scale, asked.view.max.y * told.scale)
        && near(
            told.view.width() * told.scale,
            told.view.width() * asked.scale,
        )
    {
        *asked = told;
    }
}

/// Whether `now` asks for the screens `before` did, but for where they are and where what each
/// hangs its frame menu from is, in a window of the same size.
fn only_moved(before: &[ScreenRequest], now: &[ScreenRequest]) -> bool {
    let window = |screen: &ScreenRequest| {
        let space = screen.anchor_space?;
        Some((space.bounds, space.insets))
    };
    let mut both = before.iter().zip(now);
    before.len() == now.len()
        && both.all(|(before, now)| {
            let same_window = window(before) == window(now);
            let mut now = now.clone();
            now.anchor_space = before.anchor_space;
            if let (Some(before), Some(now)) = (&before.frame, &mut now.frame) {
                now.anchor = before.anchor;
            }
            same_window && *before == now
        })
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
/// root's list in between, and is kept again if it is hidden first. Answers whether any went.
fn release_frames_kept(
    run: &mut Run<()>,
    painted: &mut HashMap<ScreenId, ScreenPlacement>,
) -> bool {
    let editors: HashSet<EditorInstanceId> =
        run.screens.iter().map(|request| request.instance).collect();
    let kept = run.shown.kept_placements();
    let went = run.shown.release_kept(|screen| {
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
    went
}

mod presenting;

#[cfg(test)]
pub(crate) mod tests;
