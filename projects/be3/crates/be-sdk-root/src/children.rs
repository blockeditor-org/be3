//! The children the editors of an app a root embeds place (projects/be3/guides/apps/children.md), as the root
//! shows them: each block child placed to run its
//! editor is that block's editor, which the root's host opens and serves
//! (`Embedded::open_editor`), asked for a screen the size of its place and composited there:
//! under its placer's layer, which leaves the hole it cut for it, or over it for a child placed
//! `ChildLayer::Above`. A child that takes input where it is placed
//! (active, live or in place) takes the presses there; a passive one leaves them to its placer.
//! The children those editors place are shown the same way, any number of levels deep.
//!
//! Each staged app runs once for every child (`Pool`), holding every editor of it the root
//! shows, each asked for screens of its own (`main_screen`, `preview_screen_of`), and closed in
//! it once its place lets go of it (`Embedded::close_editor`). Each place has a live editor of its
//! own: a block placed in several places gets one in each, as two editor views of one open block
//! each get their own.
//!
//! The host tells each placer how its children are as its own children's statuses
//! (`be3:stack`'s `show-children`): available once an editor shows the child, with what its
//! app's manifest says of that editor, or why the root shows nothing of it.
//!
//! An editor asks that a child take the keyboard in the child's placement (`keyboard-ask`), and
//! the root moves it at the settle that first carries the ask (`keyboard`), as be-host does,
//! never waiting on the child's app: keys are never held (projects/be3/decisions/keys_are_never_held.md).
//! Each placer above a child the keyboard goes into hears so (`focused_into`, `child-focused`).
//! A press anywhere but in an active child takes it back (`revoke`); an Escape it leaves to its
//! placer does not.
//!
//! An active or live child placed without a frame of its own in a view that has one takes that
//! frame over, as under be-host (projects/be3/guides/apps/children.md, A child that takes the frame): it is
//! asked for a screen the size of its placer's, with its placer's frame and its placed rect as the
//! frame's `content`, and shown over it, while its placer is asked for its view with no chrome. A
//! press on the rest of the frame, or on its content outside its placed rect, reaches the placer
//! and takes the frame back, as Escape in the placer does.
//!
//! Docks join across apps (projects/be3/guides/apps/children.md, Docks across apps) through one
//! be-sdk-app-host `Docks` for every editor shown: a child placed in a dock tab's body is asked
//! for its frame `docked`, what each app's docks say is heard once its placements are, and what
//! the docks have for each editor it is told (`Embedded::tell_docks`), the latest alone where
//! its app is behind. A docked child stays open while the dock that hosts it keeps it, placed or
//! not. The bodies of a joined dock's tabs and bars, which the outermost dock places as `ChildContent::DockTab`, are shown as the views of the editor that owns them,
//! each another screen of its app (`ViewPlacement::Dock`), with a frame where it holds the
//! editor's content.
//!
//! A child placed as a preview runs its editor too, asked for its preview view
//! (`PREVIEW_SCREEN`, `preview_screen`), but has no layer: its placer draws it as a picture
//! (`Child::picture`, `shown-child.picture`), a copy of what that view's surface shows that the
//! host offers the placer's app, named anew each time the view is presented. One whose editor
//! draws no preview runs no app: its placer draws its block's label.
//! Promoted (a canvas focusing its card), it keeps its editor, asked for its main view.
//!
//! Each child's layer is placed through its placer's (`placed_transform`): faded by its
//! opacity, and drawn at the zoom of its place over its intrinsic size
//! when it has one (`placed_zoom`). A child placed to fit its content is asked for at most that
//! room, and a view's occluders give their presses to the placer.
//!
//! The press that promotes a child is replayed in it (`handoff`).
//!
//! A picker, a rename form or an Export dialog is a dialog (`Shown::Dialog`), opened like a
//! block's editor in the editor that runs it, its placer's own: what it tells the shell that
//! its placer's status says, the root relays to the stack's instance (`stack.tell-shell`).

use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    future::Future,
    num::NonZeroU64,
    pin::Pin,
    rc::{Rc, Weak},
    task::{Context, Poll, Waker},
    time::Duration,
};

use crate::camera::{CameraSpec, PlacedPanner, TakingScreen};
use crate::changes::{Marked, Standing, changed};
use crate::held::{self, Places};
#[cfg(test)]
use crate::visits;
use be_lib_geometry::{Pos2, Rect, pos2};
use be_lib_layers::{Affine, Area, Hole, Layer, LayerId, LayerInput, Surface};
use be_lib_stable_hash::{HashMap, HashSet};
use be_lib_ui_types::effect::EffectSlab;
use be_sdk_api::{
    AnchorSpace, ChildContent, ChildId, ChildLayer, ChildMode, ChildPlacement, ChildPlacements,
    DockChild, DockUpdate, EditorInstanceId, EditorShown, Fonts, FrameChrome, FrameSpec,
    HostTransform, Insets, ParentView, Pos2 as ViewPos2, ScreenId, ScreenRequest, SurfaceSpec,
    TopBar, Vec2 as ViewVec2, ViewAnchor, ViewEffects, ViewFrame, ViewId, ViewPlacement, ViewRef,
    ViewportMetrics,
    shell_types::SurfaceEvent,
    shell_types::{ActionOf, ActionRun, ShellMessage},
};
use be_sdk_app_host::docks::{DockedChild, Docks};
use be_wasm_host_types::ViewSize;
use be_wasm_stack_api::{
    OpenedIn, PlacedAfter, PreviewPicture, Shown, ShownBlock, ShownChild, ShownDialog,
    ShownPreview, ShownWindow,
};
use uuid::Uuid;

use crate::{Embedded, Embedding, Hosted, Pressed, tell_editor};

/// The screens a child's app is asked for of each of its editors are numbered from the editor's
/// instance (`screen_of`), at most this many: an app runs every editor of it the root shows.
const SCREENS_PER_EDITOR: u64 = 256;

/// An editor's main view, the size of its place, or of its placer's frame while it takes that
/// over (`main_screen`).
const MAIN_SCREEN: u64 = 1;

/// An editor's preview view, the size of its place (`preview_screen_of`).
const PREVIEW_SCREEN: u64 = 2;

/// The first of the screens of an editor's dock's tabs and bars that a joined dock places, each
/// keeping its screen while placed.
const FIRST_TAB_SCREEN: u64 = 3;

/// The screen of an editor's view of the desktop's first display, which it is never asked for:
/// its main view is that one's (`display_screen`). Its tabs' screens end before it.
const DISPLAY_SCREENS: u64 = 224;

/// The `n`th screen of `editor` its app is asked for.
fn screen_of(editor: EditorInstanceId, n: u64) -> ScreenId {
    ScreenId(editor.0.wrapping_mul(SCREENS_PER_EDITOR).wrapping_add(n))
}

/// The screen a child's app is asked for its editor `editor`'s main view.
pub fn main_screen(editor: EditorInstanceId) -> ScreenId {
    screen_of(editor, MAIN_SCREEN)
}

/// The screen the session's app is asked for its editor `editor`'s view of the desktop's display
/// `display`, counted from 0, the one its main view shows.
pub fn display_screen(editor: EditorInstanceId, display: u32) -> ScreenId {
    match display {
        0 => main_screen(editor),
        _ => screen_of(editor, DISPLAY_SCREENS + u64::from(display)),
    }
}

/// The screen a child's app is asked for its editor `editor`'s preview view.
pub fn preview_screen_of(editor: EditorInstanceId) -> ScreenId {
    screen_of(editor, PREVIEW_SCREEN)
}

/// The image a picture of `instance`'s `screen` is offered as, for its app's present number
/// `presents`: new for each frame, never 0, and within the 48 bits a painting names a
/// picture by (beui-paint-format's `preview_key`).
fn picture_id(instance: u64, screen: ScreenId, presents: u64) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::hash::DefaultHasher::new();
    (instance, screen.0, presents).hash(&mut hasher);
    (hasher.finish() & PICTURE_IDS).max(1)
}

/// The bits a picture's image id may use.
const PICTURE_IDS: u64 = (1 << 48) - 1;

/// The most pixels along its longer side a preview is painted at, as be-host's
/// `preview_scale` caps it.
const PREVIEW_PIXELS: f32 = 2048.0;

/// The least a preview is laid out at along its longer side, in points: a page in small in a tile of
/// the files, and not its first word.
const PREVIEW_POINTS: f32 = 320.0;

/// Said of a child whose block is open in an editor that places it, which would show itself
/// without end: the words be-host says it in.
pub const ALREADY_OPEN_ABOVE: &str = "the block is already open above this editor";

/// Said of a child of a kind the root shows nothing of yet.
pub const NOT_SHOWN_YET: &str = "the root does not show this kind of child yet";

/// What a root spawns its children's apps with, and how it hears that one started.
#[derive(Clone)]
pub struct Spawning {
    /// The surface each app draws to.
    pub surface: SurfaceSpec,
    /// The fonts each app is told once it runs.
    pub fonts: Rc<Fonts>,
    /// Asks the root for a frame: a child's editor opened, or could not be.
    wake: Rc<dyn Fn()>,
}

impl Spawning {
    /// To draw to `surface` with `fonts`, `wake` asking the root for a frame.
    pub fn new(surface: SurfaceSpec, fonts: Rc<Fonts>, wake: impl Fn() + 'static) -> Self {
        Self {
            surface,
            fonts,
            wake: Rc::new(move || {
                changed();
                wake();
            }),
        }
    }
}

/// The children one embedded app's editors placed, as the root shows them.
#[derive(Default)]
pub struct Children {
    /// The editor these were last settled for (`settle`), by its app and itself.
    settled: Standing<(u64, EditorInstanceId)>,
    /// The creations a placer committed (`commit-child`) whose editors have yet to open, with
    /// the placer (`relay_commits`).
    commits: Vec<(EditorInstanceId, be_sdk_api::shell_types::ChildCreation)>,
    /// The editors of the children let go of in the settle under way, by their placer and id: a
    /// placer commits a child (an accepted dialog's) in the layout that removes it, so what it
    /// commits reaches the editor still, which its host closes only after it heard it.
    released: Vec<(EditorInstanceId, ChildId, Embedded, EditorInstanceId)>,
    /// The handle of the app whose editors place these, as of the last `settle`.
    instance: u64,
    /// The layers showing that app's screens, with the editor and view each shows.
    placers: Vec<(LayerId, EditorInstanceId, ViewId)>,
    /// The screens that app was asked for, which a child taking one's frame takes the size and
    /// frame of.
    requests: Vec<ScreenRequest>,
    shown: Vec<Child>,
    /// The bodies of joined docks' tabs and bars its editors place (`ChildContent::DockTab`),
    /// each by the path to the editor that owns it.
    bodies: Vec<TabAsk>,
    /// How each child placed stacks among the others of its view, whatever it shows.
    stacking: HashMap<(EditorInstanceId, ViewId, ChildId), Stacked>,
    /// The children placed that the root shows nothing of, by the view placing each, as the
    /// host is told them.
    unshown: Vec<((EditorInstanceId, ViewId), ShownChild)>,
    /// The program windows placed (`ChildContent::Window`), which the host composites itself
    /// where they show (`Surface::Host`), each with its placement in its placer's view.
    windows: Vec<(WindowPlace, ChildPlacement)>,
    /// The host panels placed (`ChildContent::Host`), which the root draws itself
    /// (`Children::panels`), each with the layer of the root's own surface showing it, its top
    /// left at its surface's origin, once the root handed it (`Children::show_panels`).
    panels: Vec<(PanelPlace, ChildPlacement, Option<Layer>)>,
    /// What the root drew of each host panel placed said last (`show_panels`), by its place:
    /// what its placer is told of it, with the settle that follows.
    panel_reports: HashMap<(EditorInstanceId, ViewId, ChildId), PanelReport>,
    /// What the stack's instance was told last of each view's children (`stack.show-children`).
    told: HashMap<(EditorInstanceId, ViewId), Vec<ShownChild>>,
    /// The children placed active that were taken back (`revoke`): they are passive.
    revoked: TakenBack,
    /// The children that took their placer's frame and were taken back from it (`revoke`): they
    /// show in their place.
    frame_revoked: TakenBack,
    /// The highest `keyboard-ask` serial of each editor's placements the root acted on.
    asked: HashMap<EditorInstanceId, u64>,
    /// Each editor's latest ask, by the child it names, until the child takes the keyboard or
    /// the ask ends (`keyboard`).
    asks: Vec<Ask>,
    /// The last ask acted on at this level, and the layer it moved the keyboard into: it stands
    /// again if that layer goes before the next frame with the keyboard in it, which goes
    /// nowhere (`keyboard_at`).
    given: Option<(Ask, LayerId)>,
    /// That ask while it stands again, which ends once the keyboard is anywhere: what took it
    /// meanwhile (a press, another ask) keeps it.
    restood: Option<Ask>,
    /// The bodies of joined docks' tabs its editors place that the docks neither show nor are
    /// about to (`TabAsk::stands`), by placer, view and id: an ask naming one waits until they do, and so does a view handing
    /// the keyboard on.
    unresolved_bodies: Vec<(EditorInstanceId, ViewId, ChildId)>,
    /// The layer an ask moved the keyboard into, while it holds it and the view it shows has no
    /// child filling it yet to hand it on to (`keyboard`): the outermost `Children`' alone.
    handing: Option<LayerId>,
    /// The views whose placements the last settle read, by editor: a view in it has settled
    /// what it places, whether it places anything or not.
    placing: HashSet<(EditorInstanceId, ViewId)>,
    /// The docks of every editor shown, the outermost `Children`' alone: the others hand theirs
    /// what their editors place.
    docks: Docks,
    /// The root's own dock, the outermost `Children`' alone.
    root_dock: RootDock,
}

/// What handing the keyboard on from a view did (`Children::hand_on`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HandOn {
    /// The view is not one of these children's editors'.
    Elsewhere,
    /// Its editor asked its child filling it to take the keyboard, or has an ask of its own
    /// waiting, or settled what it places with nothing filling it: handing on is over.
    Ends,
    /// Its placements have yet to come: it may yet place a child filling it.
    Waits,
}

/// How a child stacks among the others its view places.
#[derive(Clone, Debug, Default)]
struct Stacked {
    /// Its place in their order: those placed later show over it.
    at: usize,
    /// The occluders of the view that hide it (`occluders_of`), in the view's points.
    occluders: Vec<Rect>,
    /// `RootBody::inert`.
    inert: bool,
}

/// A body of a joined dock's tab or bar an editor placed (`ChildContent::DockTab`): the view
/// `tab` of the editor its path leads to.
#[derive(Clone, Debug)]
struct TabAsk {
    /// The editor whose child `via` starts at, and the view it is placed in.
    editor: EditorInstanceId,
    view: ViewId,
    /// The id of the body's placement.
    body: ChildId,
    /// The children leading from `editor` to the one that owns the tab, through each one's.
    via: Vec<ChildId>,
    tab: u64,
    placement: ChildPlacement,
    raster: f32,
    /// Where its placer's view may anchor views of its own, which the body's is placed in.
    space: Option<AnchorSpace>,
    /// Whether its app is not asked for it yet, as its dock has yet to hear that it shows
    /// (`Docks::shows_soon`): what it last showed, if anything, stands there meanwhile. Asked at
    /// once, it would draw it without the focus that comes with that.
    stands: bool,
}

/// The view of a joined dock's tab or bar a child's app is asked for.
struct TabScreen {
    tab: u64,
    screen: ScreenId,
    /// Asked by the settle just made.
    asked: bool,
    /// The places a joined dock's was asked for, if it can lie elsewhere than its placer's picture
    /// has it: it lies over that, or is a bar, of which its placer draws nothing.
    places: Places<ChildPlacement>,
}

/// Which of its screens each view of a dock was given, the longest ago first, kept once no dock
/// places it: a screen shows its last frame until its app draws it anew, which is the view's own
/// as it comes back, and would be another's in a view given the screen.
type GivenScreens = VecDeque<(u64, u64)>;

/// The screen the app of `editor` is asked for the view `tab` of its dock, kept in `tabs` while
/// placed.
fn tab_screen_of(
    tabs: &mut Vec<TabScreen>,
    given: &mut GivenScreens,
    editor: EditorInstanceId,
    tab: u64,
) -> ScreenId {
    if let Some(held) = tabs.iter_mut().find(|held| held.tab == tab) {
        held.asked = true;
        return held.screen;
    }
    let known = given.iter().position(|(held, _)| *held == tab);
    let next = FIRST_TAB_SCREEN + given.len() as u64;
    // Past its editor's numbers, the one given the longest ago to a view no longer placed.
    let free = |n: u64| tabs.iter().all(|held| held.screen != screen_of(editor, n));
    let again = known.or_else(|| match next < DISPLAY_SCREENS {
        true => None,
        false => given.iter().position(|(_, n)| free(*n)).or(Some(0)),
    });
    let n = again
        .and_then(|at| given.remove(at))
        .map_or(next, |(_, n)| n);
    given.push_back((tab, n));
    let screen = screen_of(editor, n);
    tabs.push(TabScreen {
        tab,
        screen,
        asked: true,
        places: Places::default(),
    });
    screen
}

/// Whether `screen` of `editor` was `given` to a view of its dock that closed, rather than hid: the
/// dock neither places it (`tabs`) nor `declares` it any more.
fn closed(
    screen: ScreenId,
    tabs: &[TabScreen],
    given: &GivenScreens,
    editor: EditorInstanceId,
    declares: impl Fn(u64) -> bool,
) -> bool {
    let view = given.iter().find(|(_, n)| screen_of(editor, *n) == screen);
    view.is_some_and(|(view, _)| tabs.iter().all(|held| held.tab != *view) && !declares(*view))
}

/// What a `settle` hands the children of every level.
struct Settling<'a> {
    embedding: &'a mut Embedding,
    spawning: &'a Spawning,
    now: Duration,
    docks: &'a mut Docks,
    /// The blocks an editor shows live anywhere in the root, as the last settle left them: a
    /// preview of one is drawn live too, never from a picture that edits outdate
    /// (`thumbnails::step`).
    live: HashSet<Uuid>,
    /// How many renders draw the editors followed now, each inside the one before
    /// (`thumbnails::step`).
    lane: usize,
}

/// An editor's ask that its child take the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Ask {
    editor: EditorInstanceId,
    child: ChildId,
    /// Not acted on yet: carried by the settle just made.
    new: bool,
}

/// Where an ask moves the keyboard (`Children::keyboard`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyboardMove {
    /// Into the layer showing the child asked for.
    Into(LayerId),
    /// Out of its placer's own screen, for the child to take once it shows: keys typed until
    /// then reach nothing.
    Out,
}

/// One editor `Children::editors_around` lists outward.
#[derive(Clone, Debug, PartialEq)]
pub struct Around {
    /// The handle of the app running it.
    pub app: u64,
    pub editor: EditorInstanceId,
    /// Its app's name.
    pub name: String,
    /// The block it edits, which the palette names its rows after once the host names it.
    pub block: Option<Uuid>,
    /// The view of it placing the editor listed before it; none for the first.
    pub placing: Option<ViewId>,
}

/// A child placed to run an editor: one place, showing an editor of its own (`Editor`).
struct Child {
    /// The editor that places it, its view and its id there.
    placer: EditorInstanceId,
    view: ViewId,
    child: ChildId,
    /// What it shows: its block, with the editor and view block its placement names, or a
    /// dialog (a picker, a rename form, an Export dialog), which its placement is.
    shown: Shown,
    /// The last call its placer made as it was first placed (`ChildPlacements::after`), which may
    /// make its block.
    after: Option<u64>,
    /// Its block, for a block child: what no child of its editor's may show again.
    block: Option<Uuid>,
    /// Its placement, as its placer's latest layout said.
    placement: ChildPlacement,
    /// The pixels per point its placer's screen is laid out at, which its own is.
    raster: f32,
    /// The editor it shows.
    editor: Rc<Editor>,
    /// The layer showing it, once its editor opened, as the last settle found it
    /// (`Child::shown_layer`).
    layer: Option<LayerId>,
    /// Whether its editor's app runs, embedded: up to take the keyboard.
    up: bool,
    /// Whether its placer places it now: one placed no longer stays while its dock is joined to
    /// the dock that hosts it, which shows it, and nothing shows its main view.
    placed: bool,
    /// Whether it takes its placer's frame over.
    framing: bool,
    /// Whether it took input as the last settle placed it: a placer that makes it take input
    /// promotes it, which hands it the press under way.
    took: bool,
}

/// The editor a place shows, its own: a block placed in several places gets one in each.
struct Editor {
    /// What it shows, as the place that opened it named it.
    shown: Shown,
    /// Whether that is an artifact's settings (`ChildContent::ArtifactSettings`), shown at its
    /// editor's settings view: decoded once, as it is made.
    settings: bool,
    showing: Marked<Showing>,
    /// Why what it shows is opened no more until the person asks for it (`stops`), if it is not.
    closed: Marked<Option<Rc<str>>>,
    /// The children its own views place.
    nested: RefCell<Children>,
    /// The views of its dock a joined dock places, each a screen of its app.
    tabs: RefCell<Vec<TabScreen>>,
    /// The screens the views of its dock were given.
    given: RefCell<GivenScreens>,
    /// The editor that places it, once followed, with the app running that.
    placer: RefCell<Option<(Embedded, EditorInstanceId)>>,
    /// What its place asked of it in the settle under way, while placed.
    asks: RefCell<Option<PlaceAsk>>,
    /// The views of its dock the joined docks place, asked in the settle under way.
    tab_asks: RefCell<Vec<TabAsk>>,
    /// Its main view and its preview view as asked last: a docked editor no place shows is asked
    /// for its main view still.
    main: RefCell<Option<ScreenRequest>>,
    preview: RefCell<Option<ScreenRequest>>,
    /// The places its main view was asked for.
    places: RefCell<Places<Place>>,
    /// Where its preview's picture comes from: its editor, or its block's kept thumbnail
    /// (`thumbnails`).
    thumbnail: Marked<thumbnails::Thumb>,
    /// The size its preview is drawn at.
    drawn_at: RefCell<drawn_at::DrawnAt>,
    /// What its thumbnail was asked for at.
    heads: RefCell<thumbnails::Heads>,
    /// The last picture of the editor its place showed before it, when that was shown as a
    /// preview and this is not, or the other way round: shown until it draws its own.
    last: Marked<Option<thumbnails::Picture>>,
    /// The size its block wants to be shown at, or that it says none, as its editor said it last for
    /// a preview, unless a current thumbnail has said it since.
    wanted: Cell<Option<Option<be_lib_geometry::Vec2>>>,
    /// How it stands among the large previews, few of which are open.
    rank: most_open::Rank,
    /// How many renders draw what it lies in, each inside the one before.
    lane: Cell<usize>,
}

/// Where a child shows its main view.
#[derive(Clone, Debug, PartialEq)]
struct Place {
    placement: ChildPlacement,
    /// The zoom it is drawn at there (`placed_zoom`).
    zoom: f32,
    /// The size of its placer's view, while it takes that frame over.
    frame: Option<be_lib_geometry::Vec2>,
}

impl Place {
    /// Whether it lies over its placer, which draws nothing for it there: only then can it be
    /// elsewhere than its placer's picture has it.
    fn over(&self) -> bool {
        self.frame.is_some() || self.placement.layer == ChildLayer::Above
    }

    /// From its view's points to its placer's, and what of its placer's it may show: the whole of
    /// its placer's view while it takes the frame, else its place, laid out at its zoom, within
    /// its clip.
    fn shows(&self) -> (Affine, Rect) {
        if let Some(frame) = self.frame {
            return (Affine::IDENTITY, Rect::from_min_size(Pos2::ZERO, frame));
        }
        let scale = be_lib_geometry::vec2(self.zoom, self.zoom);
        let to_placer = placed_transform(&self.placement, scale);
        let size = self.placement.rect.size() / self.zoom.max(f32::EPSILON);
        let swept = to_placer.bounds(Rect::from_min_size(Pos2::ZERO, size));
        (to_placer, self.placement.clip.intersect(swept))
    }

    fn opacity(&self) -> f32 {
        match self.frame {
            Some(_) => 1.0,
            None => self.placement.opacity.clamp(0.0, 1.0),
        }
    }
}

/// What one place asked of the editor it shows in a settle.
#[derive(Clone)]
struct PlaceAsk {
    placement: ChildPlacement,
    /// Its placer's screen's, while that shows.
    raster: Option<f32>,
    /// Its placer's screen, while it takes that frame over.
    framing: Option<ScreenRequest>,
    /// Where its placer's view may anchor views of its own, which its own is placed in.
    space: Option<AnchorSpace>,
    /// While it takes its placer's frame following its placer's view
    /// (`child-placement.follows-view`): the camera that view is of (the placer's app's
    /// instance and the placer), and the view its placer laid its place out against.
    follows: Option<((u64, EditorInstanceId), (Rect, f32))>,
}

impl PlaceAsk {
    fn previewed(&self) -> bool {
        self.placement.mode == ChildMode::Preview
    }

    /// Its placement where it shows now: one following its placer's view is moved from the
    /// view its placer laid it out against to where that camera looks now (`camera::looking`),
    /// as be-host maps it (`view_rect`), its view and the frame's content alike, so it moves in
    /// the frame the camera does rather than once its placer laid it out again.
    fn shown_placement(&self) -> ChildPlacement {
        let Some((camera, laid)) = self.follows else {
            return self.placement.clone();
        };
        let Some(looking) = crate::camera::looking(camera) else {
            return self.placement.clone();
        };
        ChildPlacement {
            rect: crate::camera::through(self.placement.rect, laid, looking),
            clip: crate::camera::through(self.placement.clip, laid, looking),
            ..self.placement.clone()
        }
    }
}

/// How far a child's editor got.
enum Showing {
    /// The host has yet to name and open its editor.
    Opening,
    Shown {
        hosted: Hosted,
        /// Whether its app is embedded, so input routed to its screen reaches it.
        embedded: bool,
    },
    /// Placed only as a preview, its editor draws none: its placer draws its block's label, and
    /// no editor is opened for it.
    Label,
    /// Why it shows nothing: its app could not start or stopped, or its block is open above it.
    Failed(String),
}

impl Editor {
    fn new(shown: Shown, showing: Showing) -> Rc<Self> {
        Rc::new(Self {
            settings: settings_dialog(&shown),
            shown,
            showing: Marked::new(showing),
            closed: Marked::default(),
            nested: RefCell::new(Children::default()),
            tabs: RefCell::new(Vec::new()),
            given: RefCell::default(),
            placer: RefCell::new(None),
            asks: RefCell::new(None),
            tab_asks: RefCell::new(Vec::new()),
            main: RefCell::new(None),
            preview: RefCell::new(None),
            places: RefCell::default(),
            thumbnail: Marked::new(thumbnails::Thumb::Live),
            last: Marked::new(None),
            drawn_at: RefCell::default(),
            heads: RefCell::default(),
            wanted: Cell::new(None),
            rank: most_open::Rank::default(),
            lane: Cell::new(0),
        })
    }

    /// The editor its app shows, once the host opened it.
    fn hosted(&self) -> Option<(Embedded, EditorInstanceId)> {
        match &*self.showing.borrow() {
            Showing::Shown { hosted, .. } => Some((hosted.app.clone(), hosted.editor)),
            Showing::Opening | Showing::Label | Showing::Failed(_) => None,
        }
    }

    /// Shows that it is opened no more, for `why`: as a `preview` it shows its block's label.
    fn show_closed(&self, why: Rc<str>, preview: bool) {
        *self.thumbnail.borrow_mut() = thumbnails::Thumb::Live;
        *self.showing.borrow_mut() = match preview {
            true => Showing::Label,
            false => Showing::Failed(why.to_string()),
        };
        *self.closed.borrow_mut() = Some(why);
    }

    /// Which gestures over its content move its camera, once opened.
    fn pan_mode(&self) -> be_wasm_stack_api::PanMode {
        match &*self.showing.borrow() {
            Showing::Shown { hosted, .. } => hosted.pan,
            Showing::Opening | Showing::Label | Showing::Failed(_) => {
                be_wasm_stack_api::PanMode::TwoFinger
            }
        }
    }

    /// Whether it pans and zooms its own world, once opened.
    fn pans(&self) -> bool {
        match &*self.showing.borrow() {
            Showing::Shown { hosted, .. } => hosted.pan_and_zoom,
            Showing::Opening | Showing::Label | Showing::Failed(_) => false,
        }
    }

    /// Whether it draws a preview: not known to draw none.
    fn draws_preview(&self) -> bool {
        match &*self.showing.borrow() {
            Showing::Shown { hosted, .. } => hosted.preview,
            Showing::Label => false,
            Showing::Opening | Showing::Failed(_) => true,
        }
    }

    /// The layers showing the views of its dock a joined dock places.
    fn tab_layers(&self) -> Vec<LayerId> {
        let Some((app, _)) = self.hosted() else {
            return Vec::new();
        };
        self.tabs
            .borrow()
            .iter()
            .map(|tab| app.layer_id(tab.screen))
            .collect()
    }

    /// The screen its app is asked for the view `tab` of its dock, kept while placed.
    fn tab_screen(&self, editor: EditorInstanceId, tab: u64) -> ScreenId {
        let (mut tabs, mut given) = (self.tabs.borrow_mut(), self.given.borrow_mut());
        tab_screen_of(&mut tabs, &mut given, editor, tab)
    }

    /// Which child of its placer this is the editor of, while its place is in a dock tab's body
    /// (not as a preview, which has no dock of its own): what the docks must know before it is
    /// first asked for its screens (`register_in_tab`).
    fn in_tab(&self) -> Option<ChildId> {
        let asks = self.asks.borrow();
        let ask = asks.as_ref()?;
        let in_tab = matches!(self.shown, Shown::Block(_))
            && ask.placement.docks.is_some()
            && !ask.previewed();
        in_tab.then_some(ask.placement.child)
    }

    /// Makes the docks know its editor, once open, while its place is in a dock tab's body
    /// (`in_tab`), as be-host's know an editor once it opens: it is then asked for its frame
    /// docked from its first screens, rather than laid out undocked and built again.
    fn register_in_tab(&self, docks: &mut Docks) {
        let placer = self.placer.borrow().as_ref().map(|(_, placer)| *placer);
        if let (Some((app, opened)), Some(instance), Some(child)) =
            (self.hosted(), placer, self.in_tab())
        {
            let of = DockChild { instance, child };
            docks.register(opened, &app_key(app.instance()), Some(of));
        }
    }

    /// The size of what the views its dock shows take up together, bars aside: those in one window
    /// or on one display with the largest of them.
    fn docked_size(&self, docks: &Docks, editor: EditorInstanceId) -> Option<ViewportMetrics> {
        let asks = self.tab_asks.borrow();
        let shown = asks.iter().filter(|ask| !ask.stands);
        let shown = shown.filter(|ask| !docks.is_bar(editor, ask.tab));
        let area = |ask: &&TabAsk| ask.placement.rect.width() * ask.placement.rect.height();
        let largest = shown
            .clone()
            .max_by(|one, other| area(one).total_cmp(&area(other)))?;
        let mut whole = largest.placement.clone();
        if let Some(space) = largest.space {
            let on_host = |ask: &TabAsk| {
                let space = ask.space.filter(|own| own.bounds == space.bounds)?;
                Some(space.to_host.rect(ask.placement.rect))
            };
            let together = shown
                .filter_map(on_host)
                .reduce(|one, other| one.union(other));
            whole.rect = space.to_host.inverse_rect(together?);
        }
        Some(child_screen(&whole, editor, largest.raster, 1.0).metrics)
    }

    /// Asks its app for the screens its place asked for in the settle just made, once it is
    /// open (`Embedded::show_editor`): its main view, or its preview view while placed as a
    /// preview, and the views of its dock the joined docks place, with how it is shown.
    fn show(&self, docks: &Docks) {
        let asks = self.asks.borrow();
        let main_place = asks.as_ref().filter(|ask| !ask.previewed());
        let preview_place = asks.as_ref().filter(|ask| ask.previewed());
        let Some((app, editor)) = self.hosted() else {
            self.tabs.borrow_mut().clear();
            return;
        };
        let within = (self.placer.borrow().as_ref())
            .map(|(placer, placing)| placer.shows(*placing))
            .unwrap_or_default();
        let size = main_place
            .filter(|ask| ask.framing.is_none())
            .and_then(|ask| placed_zoom(&ask.placement, self.pans()))
            .map(|(size, _)| size);
        // One the docks keep open while no place shows it, as in a hidden tab: not one whose pane
        // opens, and has no room for it yet.
        let tabs = self.tab_asks.borrow();
        let hidden = asks.is_none()
            && docks.docked(editor)
            && match tabs.is_empty() {
                true => !docks.shown(editor),
                false => tabs.iter().all(|ask| ask.stands),
            }
            && !app.presents(editor);
        drop(tabs);
        let placement = asks.as_ref().map(|ask| &ask.placement);
        let shown = shown_within(within, placement);
        app.set_placed(
            editor,
            EditorShown {
                size,
                hidden: hidden || shown.hidden,
                ..shown
            },
        );
        // One that presents is asked for its main view over the whole window, its frame drawn
        // with no top bar, and for nothing else.
        if app.presents(editor)
            && let Some(mut presented) = presented_screen(editor)
        {
            // Docked as it was: a view asked for anew otherwise, which its app builds again,
            // losing what it showed (a deck's slide).
            presented.docked = docks.docked(editor);
            app.show_editor(editor, vec![presented.clone()]);
            *self.main.borrow_mut() = Some(presented);
            *self.preview.borrow_mut() = None;
            return;
        }
        let docked = docks.docked(editor);
        let main = match main_place {
            Some(ask) => {
                let zoom = placed_zoom(&ask.placement, self.pans()).map_or(1.0, |(_, zoom)| zoom);
                let mut main = match &ask.framing {
                    Some(placer) => framing_screen(placer, &ask.shown_placement(), editor),
                    None => {
                        // The view placing it may show nowhere, its own dock standing in for it:
                        // its app draws at the pixels of the views that dock shows then.
                        let tabs = || self.tab_asks.borrow().first().map(|tab| tab.raster);
                        let last = || Some(self.main.borrow().as_ref()?.metrics.raster);
                        let raster = ask.raster.or_else(tabs).or_else(last).unwrap_or(1.0);
                        let mut main = child_screen(&ask.placement, editor, raster, zoom);
                        main.anchor_space = placed_space(ask.space, &ask.placement, zoom);
                        main
                    }
                };
                main.docked = docked;
                // An artifact's settings show its editor's settings view, as be-host shows them,
                // anchoring its popups (a select's list) where its place may, past the dialog.
                if self.settings {
                    main.view = ViewId::ARTIFACT_SETTINGS;
                    main.placement = ViewPlacement::Parent(ParentView::ArtifactSettings);
                }
                Some(main)
            }
            // A docked child no place shows stays open, its main view with it: what it says of
            // its dock is in there. Its size is that of what its dock shows of it, which is what a
            // person sees: an app chooses its tool bars by it.
            None if docked => {
                let mut main = self.main.borrow().clone();
                if let Some((main, size)) = main.as_mut().zip(self.docked_size(docks, editor)) {
                    main.metrics = size;
                }
                main
            }
            None => None,
        };
        let preview = preview_place.filter(|_| self.draws_preview()).map(|ask| {
            let place = ask.placement.rect.size();
            let size = (self.drawn_at.borrow().size()).unwrap_or(drawn_at::Size {
                points: place,
                raster: ask.raster.unwrap_or(1.0),
            });
            let mut placement = ask.placement.clone();
            placement.rect = Rect::from_min_size(placement.rect.min, size.points);
            match thumbnails::drawn_small(self) {
                // Drawn as a thumbnail, at its size.
                true => thumbnails::screen(&placement, editor),
                false => preview_screen(&placement, editor, size.raster),
            }
        });
        let mut screens: Vec<ScreenRequest> = main.iter().chain(&preview).cloned().collect();
        for tab in self.tabs.borrow_mut().iter_mut() {
            tab.asked = false;
        }
        for ask in self.tab_asks.borrow().iter() {
            let screen = self.tab_screen(editor, ask.tab);
            if ask.stands {
                continue;
            }
            let bar = docks.is_bar(editor, ask.tab);
            app.note_bar(screen, bar);
            if let Some(tab) = (self.tabs.borrow_mut().iter_mut()).find(|tab| tab.tab == ask.tab) {
                match bar || ask.placement.layer == ChildLayer::Above {
                    true => {
                        let size = ask.placement.rect.size();
                        let place = ask.placement.clone();
                        tab.places.place(place, size, ask.raster, crate::now());
                    }
                    false => tab.places.clear(),
                }
            }
            let content = app.content(screen).is_some();
            screens.push(ScreenRequest {
                effects: bar_effects(bar),
                ..tab_screen(screen, editor, ask, content)
            });
        }
        self.tabs.borrow_mut().retain(|tab| tab.asked);
        self.nested.borrow().withdraw_chrome(&app, &mut screens);
        // A pan-and-zoom editor with a frame of its own keeps a camera of the root's, over the
        // view that holds its content: a joined dock's tab, else its main view.
        // One taking its placer's frame is placed there, docked or not: its content stays
        // where its placer's camera puts it, as under be-host.
        let owns_camera = self.pans()
            && match main_place {
                Some(ask) => ask.placement.own_frame || docked,
                None => docked,
            };
        if owns_camera {
            let tabs = self.tabs.borrow();
            let holding = screens
                .iter()
                .filter(|screen| {
                    tabs.iter().any(|tab| tab.screen == screen.screen)
                        && app.content(screen.screen).is_some()
                })
                .chain(main.iter())
                .next();
            if let Some(request) = holding {
                let size = request.metrics.logical;
                let whole = be_lib_geometry::Rect::from_min_size(
                    be_lib_geometry::Pos2::ZERO,
                    be_lib_geometry::vec2(size.x, size.y),
                );
                let area = app
                    .content(request.screen)
                    .map_or(whole, |insets| insets.inside(whole));
                let reach = beneath_covers(area, whole, request.insets);
                let block = match &self.shown {
                    Shown::Block(shown) => Some(shown.block),
                    Shown::Dialog(_) => None,
                };
                // The children it places, any number of levels deep: a gesture over one moves
                // this camera, the outermost, as under be-host.
                let covers = self.nested.borrow().covered_layers();
                let placed = self.nested.borrow().placed_editors();
                let taking = self.nested.borrow().taking_screens(true);
                let floating = app.floating(request.screen);
                let drawn_on = app.drawn_on(request.screen);
                let pan = self.pan_mode();
                CAMERAS.with_borrow_mut(|cameras| {
                    cameras.push(CameraSpec {
                        instance: app.instance(),
                        editor,
                        block,
                        covers,
                        placed,
                        taking,
                        layer: app.layer_id(request.screen),
                        area,
                        reach,
                        floating,
                        drawn_on,
                        pan,
                        raster: request.metrics.raster,
                        intrinsic: app
                            .intrinsic(editor)
                            .map(|size| be_lib_geometry::vec2(size.x, size.y)),
                    });
                });
            }
        }
        // Placed by its parent, as a card or taking its frame: an editor with a frame of its
        // own, or whose dock joined its placer's while not taking its frame, keeps its own
        // camera, as under be-host. Its view goes with the screens asked for below.
        if let Some(ask) = main_place.filter(|ask| !ask.placement.own_frame && !docked)
            && self.pans()
            && main
                .as_ref()
                .is_some_and(|main| app.holds_content(main.screen))
        {
            let view = placed_view(
                &ask.shown_placement(),
                ask.framing.is_some(),
                app.intrinsic(editor),
            );
            app.set_view(editor, view, false);
        }
        app.show_editor(editor, screens);
        match main_place.zip(main.as_ref()) {
            Some((ask, main)) => {
                let points = |size: ViewVec2| be_lib_geometry::vec2(size.x, size.y);
                let frame = (ask.framing.as_ref()).map(|placer| points(placer.metrics.logical));
                let zoom = placed_zoom(&ask.placement, self.pans()).filter(|_| frame.is_none());
                let place = Place {
                    placement: ask.placement.clone(),
                    zoom: zoom.map_or(1.0, |(_, zoom)| zoom),
                    frame,
                };
                let metrics = &main.metrics;
                let (size, raster) = (points(metrics.logical), metrics.raster);
                let mut places = self.places.borrow_mut();
                places.place(place, size, raster, crate::now());
            }
            None => self.places.borrow_mut().clear(),
        }
        *self.main.borrow_mut() = main;
        *self.preview.borrow_mut() = preview;
    }

    /// Has its app let go of the last frames of the views of its dock that closed.
    fn let_go_closed(&self, docks: &Docks) {
        let (tabs, given) = (self.tabs.borrow(), self.given.borrow());
        if let Some((app, editor)) = self.hosted().filter(|_| !given.is_empty()) {
            app.let_go_closed(|screen| {
                closed(screen, &tabs, &given, editor, |view| {
                    docks.declares(editor, view)
                })
            });
        }
    }

    /// What shows of its place while it takes its placer's frame, as it was last asked for it:
    /// its frame's content.
    fn shown_content(&self) -> Option<Rect> {
        self.main.borrow().as_ref()?.frame.as_ref()?.content
    }
}

/// The apps the children a root shows share, at every level: each staged app runs once, as one
/// instance holding every editor of it the root shows, one for each place, but for what an app
/// stopped on lately, which runs in an instance of its own (`stops`).
#[derive(Default)]
struct Pool {
    /// The apps the root runs for its children, by their instances.
    apps: HashMap<u64, PooledApp>,
    /// The editors the settle under way followed, in order: each is asked for its screens
    /// once every level was.
    settled: Vec<Rc<Editor>>,
    /// How many editors are being opened that frames wait for (`Opening`), since the frame that
    /// last ended without them, counted by `left`, and who waits.
    openings: usize,
    left: u64,
    waiting: Option<Waker>,
}

impl Pool {
    /// The instance that runs `runs`, unless it stopped.
    fn running(&self, runs: &Runs) -> Option<u64> {
        let pooled = self
            .apps
            .values()
            .find(|pooled| pooled.runs == *runs && pooled.app.failure().is_none())?;
        Some(pooled.app.instance())
    }

    fn add(&mut self, pooled: PooledApp) -> u64 {
        let instance = pooled.app.instance();
        self.apps.insert(instance, pooled);
        instance
    }
}

/// An editor being opened that the root's frames wait for as they wait for its apps' (`frames`),
/// until it is dropped: what opening it asks of the stack and the sandbox is answered at once, so
/// it is asked for its first frame in the frame that placed it. One whose app has yet to start is
/// not waited for, nor one that a frame waited for until its deadline (`left`): the frames after go
/// on without it, and the root is woken once it opened.
struct Opening(u64);

impl Opening {
    fn new() -> Self {
        POOL.with_borrow_mut(|pool| {
            pool.openings += 1;
            Self(pool.left)
        })
    }

    /// Has no frame wait any more for those being opened now: one did until its deadline.
    fn leave() {
        POOL.with_borrow_mut(|pool| {
            pool.left += 1;
            pool.openings = 0;
            pool.waiting = None;
        });
    }

    /// Whether any is waited for.
    fn any() -> bool {
        POOL.with_borrow(|pool| pool.openings > 0)
    }

    /// Answers once none is left.
    async fn none_left() {
        std::future::poll_fn(|context| {
            POOL.with_borrow_mut(|pool| {
                if pool.openings == 0 {
                    return Poll::Ready(());
                }
                // The root draws one frame at a time.
                pool.waiting = Some(context.waker().clone());
                Poll::Pending
            })
        })
        .await;
    }
}

impl Drop for Opening {
    fn drop(&mut self) {
        let waiting = POOL.with_borrow_mut(|pool| {
            if self.0 != pool.left {
                return None;
            }
            pool.openings -= 1;
            pool.waiting.take_if(|_| pool.openings == 0)
        });
        if let Some(waker) = waiting {
            waker.wake();
        }
    }
}

/// How long an app the root runs keeps running once no editor is open in it, so an editor
/// opened again soon finds it running, as be-host's runtime kept one, and how long the root waits
/// for one to finish closing an editor.
pub(crate) const IDLE_TIMEOUT: Duration = Duration::from_secs(30);

type Runs = (String, Option<stops::Thing>);

/// An app the root runs for its children's editors.
struct PooledApp {
    app: Embedded,
    /// The staged app it is, by its id, and the one thing it shows if it runs that alone.
    runs: Runs,
    /// The editors opened in it, or being opened: it stops once none has been for a while.
    editors: usize,
    /// Whether it is embedded, so input routed to its screens reaches it.
    embedded: bool,
    /// When on the frame clock it last held no editor, while it holds none.
    idle_since: Option<Duration>,
}

thread_local! {
    /// The root's pool: one root runs per guest.
    static POOL: RefCell<Pool> = RefCell::default();
    /// Whether its host's system is short of memory (`set_memory_pressure`).
    static PRESSED: Cell<bool> = const { Cell::new(false) };
}

/// Tells the pool whether its host's system is short of memory (`host.memory-pressure`): while
/// it is, `stop_idle_apps` stops an app with no editor open at once, not once idle for
/// `IDLE_TIMEOUT`. Its host judges it, so the root keeps no threshold of its own.
pub fn set_memory_pressure(pressed: bool) {
    PRESSED.set(pressed);
}

/// The app running the staged app `app`, for what is shown `apart` alone if that is given, spawned
/// with `module` if none does, holding one more editor. One that stopped opens no more, and stays
/// until the editors it held let go of it.
pub(crate) fn reserve_app(
    app: String,
    module: String,
    extensions: Vec<String>,
    apart: Option<stops::Thing>,
    spawning: &SpawnWith,
) -> Embedded {
    POOL.with_borrow_mut(|pool| {
        let runs = (app, apart);
        let instance = pool.running(&runs).unwrap_or_else(|| {
            let app = Embedded::spawn_app(
                runs.0.clone(),
                module,
                extensions,
                spawning.surface.clone(),
                Rc::clone(&spawning.fonts),
                spawning.now,
            );
            pool.add(PooledApp {
                app,
                runs,
                editors: 0,
                embedded: false,
                idle_since: None,
            })
        });
        let pooled = pool.apps.get_mut(&instance).expect("one it runs");
        pooled.editors += 1;
        if pooled.idle_since.take().is_some() {
            pooled.app.set_idle(false);
        }
        pooled.app.clone()
    })
}

/// The app `app` holds one editor fewer: once it holds none it stops at the next settle.
pub(crate) fn release_app(app: &Embedded) {
    POOL.with_borrow_mut(|pool| {
        if let Some(pooled) = pool.apps.get_mut(&app.instance()) {
            pooled.editors = pooled.editors.saturating_sub(1);
        }
    });
}

/// Embeds the app `app` once, so input routed to its screens reaches it.
fn embed_app(app: &Embedded, embedding: &mut Embedding) {
    POOL.with_borrow_mut(|pool| {
        if let Some(pooled) = pool.apps.get_mut(&app.instance())
            && !pooled.embedded
        {
            embedding.embed(pooled.app.clone());
            pooled.embedded = true;
        }
    });
}

/// When an app that held no editor since `idle_since` goes: one that `serves` an editor yet, closed
/// but still to say its last, is given as long as ever to, however short of memory the host is.
fn goes_at(now: Duration, idle_since: Duration, serves: bool) -> Duration {
    match PRESSED.get() && !serves {
        true => now,
        false => idle_since + IDLE_TIMEOUT,
    }
}

/// Lets go of the apps that held no editor for `IDLE_TIMEOUT`, or once they answered the closes of
/// those they held while the host's system is short of memory (`set_memory_pressure`), or that
/// stopped holding none, which stop once nothing else holds them. Answers when on the frame clock
/// the next idle one is due to go, or the next close an app has yet to answer is given up on.
fn sweep_apps(embedding: &mut Embedding) -> Option<Duration> {
    let now = crate::now();
    let mut due: Option<Duration> = None;
    POOL.with_borrow_mut(|pool| {
        pool.apps.retain(|_, pooled| {
            let (gave_up, closes) = pooled.app.give_up_closes(now);
            if gave_up {
                embedding.gave_up_on(&pooled.app);
            }
            due = due.into_iter().chain(closes).min();
            if pooled.editors > 0 {
                if pooled.idle_since.take().is_some() {
                    pooled.app.set_idle(false);
                }
                return true;
            }
            // Idle, it is asked for no screens and owes the root nothing (`Embedded::set_idle`):
            // no editor of it shows what it lays out or places any longer.
            if pooled.idle_since.is_none() {
                pooled.app.set_idle(true);
            }
            let idle_since = *pooled.idle_since.get_or_insert(now);
            let goes = goes_at(now, idle_since, pooled.app.serves_any());
            let keep = goes > now && pooled.app.failure().is_none();
            if keep {
                due = Some(due.map_or(goes, |due| due.min(goes)));
                return true;
            }
            if pooled.embedded {
                embedding.remove(pooled.app.instance());
            }
            false
        });
    });
    due
}

/// The apps the root runs that have yet to answer a close, by their instances.
fn closing_apps() -> Vec<Embedded> {
    let mut closing: Vec<Embedded> = POOL.with_borrow(|pool| {
        let apps = pool.apps.values().map(|pooled| &pooled.app);
        apps.filter(|app| app.failure().is_none() && app.closes_any())
            .cloned()
            .collect()
    });
    closing.sort_by_key(Embedded::instance);
    closing
}

/// Answers once every app the root runs answered the closes asked of it, whether they all did: one
/// that stops first, or is given up on after `IDLE_TIMEOUT` (`sweep_apps`), did not.
pub async fn closes_answered() -> bool {
    // Each counts from now what the root gives up on, however long the ones before it take.
    let apps = closing_apps();
    let answers: Vec<_> = apps.iter().map(Embedded::closes_answered).collect();
    let mut answered = true;
    for answer in answers {
        answered &= answer.await;
    }
    answered
}

/// Answers once every app the root runs took in the input the root was handed until now, that of
/// the frame it is handed next among it, as a host may be asked to close before it hands over the
/// keys pressed just before, and sent what its editors held back (`leaving`).
pub async fn input_taken() {
    crate::next_frame().await;
    apps_took_in().await;
    let mut apps = leaving();
    while apps.more().await {}
}

async fn apps_took_in() {
    let apps: Vec<_> = POOL.with_borrow(|pool| {
        let apps = pool.apps.values().map(|pooled| pooled.app.took_in());
        apps.collect()
    });
    for app in apps {
        app.await;
    }
}

/// The apps the root waits for as it is left, which answer in any order.
pub(crate) struct Leaving(Vec<Pin<Box<dyn Future<Output = ()>>>>);

impl Leaving {
    /// Answers once more of it came, one app holding up no other; `false` once all of it did.
    pub(crate) async fn more(&mut self) -> bool {
        let waits = &mut self.0;
        let before = waits.len();
        std::future::poll_fn(|context| {
            waits.retain_mut(|wait| wait.as_mut().poll(context).is_pending());
            match before > waits.len() || before == 0 {
                true => Poll::Ready(before > 0),
                false => Poll::Pending,
            }
        })
        .await
    }
}

/// Has every app the root runs do what `leaving` asks, though the root draws no more frames.
pub(crate) fn leave() -> Leaving {
    crate::embedded::unseen();
    leaving()
}

/// Has every app the root runs take in what it was sent and send now what its editors hold back to
/// send later (`Embedded::put_away`).
pub(crate) fn leaving() -> Leaving {
    Leaving(POOL.with_borrow(|pool| {
        let apps = pool.apps.values().map(|pooled| pooled.app.put_away());
        apps.map(|app| Box::pin(app) as _).collect()
    }))
}

/// Whether `input_taken` or `closes_answered` would wait for an app, which owes that itself.
pub fn waits_for_apps() -> bool {
    POOL.with_borrow(|pool| pool.apps.values().any(|pooled| pooled.app.takes_in()))
        || closing_app().is_some()
}

/// The name in words of the first app `closes_answered` waits for, if any.
pub fn closing_app() -> Option<String> {
    Some(closing_apps().first()?.in_words())
}

/// Starts the staged app `app` from its entry point ahead of its first use, as be-host
/// warmed the apps a restored workspace would need: it links on its own thread meanwhile, and
/// runs idle in the pool, which an editor of it opened soon finds running, until it idled for
/// `IDLE_TIMEOUT` (`stop_idle_apps`). It is embedded at once, so it is listed among the apps
/// running. One the pool runs already is left as it is, and one
/// not staged is left out.
pub fn warm_app(app: String, spawning: &Spawning, embedding: &mut Embedding) {
    let Some((module, extensions)) = crate::staged::entry(&app) else {
        return;
    };
    let now = crate::now();
    POOL.with_borrow_mut(|pool| {
        let runs = (app.clone(), None);
        if pool.running(&runs).is_some() {
            return;
        }
        let started = Embedded::spawn_app(
            app,
            module,
            extensions,
            spawning.surface.clone(),
            Rc::clone(&spawning.fonts),
            now,
        );
        started.set_idle(true);
        embedding.embed(started.clone());
        pool.add(PooledApp {
            app: started,
            runs,
            editors: 0,
            embedded: true,
            idle_since: Some(now),
        });
    });
}

/// The staged apps the root runs, by their ids, in order: the apps in use, which its host keeps
/// to warm next time (`warm_app`), as be-host kept those it ran. One idling counts until it
/// stops (`stop_idle_apps`), so a tab closed just before the host stops is warmed still.
pub fn apps_in_use() -> Vec<String> {
    POOL.with_borrow(|pool| {
        let mut apps: Vec<String> = (pool.apps.values())
            .map(|pooled| pooled.runs.0.clone())
            .collect();
        apps.sort();
        apps.dedup();
        apps
    })
}

/// Lets go of every app the pool runs, which stops each once nothing else holds it: the block
/// stack's instance that served their editors stopped, so none can go on.
pub fn let_go_of_apps(embedding: &mut Embedding) {
    let apps = POOL.with_borrow_mut(|pool| std::mem::take(&mut pool.apps));
    for pooled in apps.into_values() {
        if pooled.embedded {
            embedding.remove(pooled.app.instance());
        }
    }
}

/// When the root next gives up on something it waits for an app to draw, on the frame clock
/// (`give_up`): a preview, which has had its turn, or a picture for a new place (`held`). Or when it
/// next draws a preview anew, whose place's size has stood (`drawn_at`), or chooses which large ones
/// are open (`most_open`).
pub fn gives_up_next() -> Option<Duration> {
    let waits = [
        thumbnails::next(),
        held::next(),
        drawn_at::next(),
        most_open::next(),
    ];
    waits.into_iter().flatten().min()
}

/// Has the settle that follows give up on what has had its time by the frame clock's `now`. Every
/// frame of the root's does (`set_clock`), one with no session to settle too: it would be woken for
/// that again and again.
pub(crate) fn give_up(now: Duration) {
    thumbnails::due(now);
    held::due(now);
    drawn_at::due(now);
    most_open::due(now);
}

/// Stops the apps the root runs that held no editor for a while, as be-host's runtime stopped
/// its own: answers when on the frame clock the next is due to, which the root wakes for.
pub fn stop_idle_apps(embedding: &mut Embedding) -> Option<Duration> {
    sweep_apps(embedding)
}

/// What an editor's app is spawned with.
pub(crate) struct SpawnWith {
    pub(crate) surface: SurfaceSpec,
    pub(crate) fonts: Rc<Fonts>,
    pub(crate) now: Duration,
}

/// Embeds the session's app, which `Embedded::spawn_block` took from the pool, once: input
/// routed to its screens, and to those of the children it runs, reaches it.
pub fn embed_pooled(app: &Embedded, embedding: &mut Embedding) {
    embed_app(app, embedding);
}

/// The session's editor `editor`, opened in `app` by `Embedded::spawn_block`, goes: it closes,
/// and the app holds one editor fewer, idling once the children it runs went too
/// (`Children::release` first).
pub fn release_pooled(app: &Embedded, editor: EditorInstanceId, embedding: &mut Embedding) {
    app.close_editor(editor);
    release_app(app);
    let _ = sweep_apps(embedding);
}

impl Child {
    /// The child `placement` places in `editor`'s view `view`, laid out at `raster` pixels per
    /// point, when it is a block child placed to run its editor: its editor not looked up yet
    /// (`reconcile`). A dialog opens as a sheet (`shown-dialog.sheet`) when `sheet`, its view
    /// being anchored to an edge of its owner's.
    fn placed(
        editor: EditorInstanceId,
        view: ViewId,
        raster: f32,
        placement: ChildPlacement,
        sheet: bool,
        after: Option<u64>,
    ) -> Option<Self> {
        if !runs_editor(placement.mode) {
            return None;
        }
        let (shown, block) = match &placement.content {
            ChildContent::Block {
                block_id,
                view_block,
                editor: named,
                ..
            } => (
                Shown::Block(ShownBlock {
                    block: *block_id,
                    editor: *named,
                    view_block: *view_block,
                }),
                Some(*block_id),
            ),
            // A dialog an app runs for its placer, as be-host runs it in place of the child.
            ChildContent::Picker { .. }
            | ChildContent::Rename(_)
            | ChildContent::Export { .. }
            | ChildContent::Creation { .. }
            | ChildContent::ArtifactSettings { .. } => {
                let dialog = ShownDialog {
                    content: be_wasm_ops::encode(&placement.content),
                    sheet: sheet.then_some(placement.stands),
                    done: false,
                };
                (Shown::Dialog(dialog), None)
            }
            _ => return None,
        };
        Some(Self {
            placer: editor,
            view,
            child: placement.child,
            editor: Editor::new(shown.clone(), Showing::Opening),
            shown,
            after,
            block,
            placement,
            raster,
            layer: None,
            up: false,
            placed: true,
            framing: false,
            took: false,
        })
    }

    /// The call that may make its block, its placer's in the app `placer`.
    fn made_after(&self, placer: u64) -> Option<PlacedAfter> {
        self.after.map(|op| PlacedAfter {
            instance: placer,
            editor: self.placer.0,
            op,
        })
    }

    /// What names the editor it keeps while placed: its place, what it shows, and whether as a
    /// preview. A child placed showing another block, or with another editor or view block named, is
    /// another editor; and an editor opened for a preview never is one to work in.
    fn key(&self) -> ChildKey {
        let shows = thing(&self.shown);
        (self.placer, self.view, self.child, shows, self.previewed())
    }

    /// The layer showing it, once its editor opened: its editor's screen's.
    fn shown_layer(&self) -> Option<LayerId> {
        let (app, editor) = self.hosted()?;
        Some(app.layer_id(self.screen(editor)))
    }

    /// Whether `layer` shows it, what it opened over it or one of its own children, any number of
    /// levels deep.
    fn holds(&self, layer: LayerId) -> bool {
        self.shows(layer)
            || (self.hosted()).is_some_and(|(app, editor)| app.draws_in(editor, layer))
            || self.editor.nested.borrow().holds(layer)
    }

    /// Whether `layer` shows one of its views: its place, or a view of its editor's dock.
    fn shows(&self, layer: LayerId) -> bool {
        self.layer.filter(|_| self.placed) == Some(layer)
            || self.editor.tab_layers().contains(&layer)
    }

    /// Whether it shows its screen: its editor opened and its app painted it, so the frame it
    /// takes over is drawn.
    fn shows_frame(&self) -> bool {
        self.placed
            && self.hosted().is_some_and(|(app, editor)| {
                app.started() && app.layer(main_screen(editor), pos2(0.0, 0.0)).is_some()
            })
    }

    /// The editor its app shows, once the host opened it.
    fn hosted(&self) -> Option<(Embedded, EditorInstanceId)> {
        self.editor.hosted()
    }

    /// Whether it is placed as a preview, which shows its editor's preview view.
    fn previewed(&self) -> bool {
        self.placement.mode == ChildMode::Preview
    }

    /// The screen of its editor `editor` it shows: the preview view while placed as a preview,
    /// else the main view.
    fn screen(&self, editor: EditorInstanceId) -> ScreenId {
        match self.previewed() {
            true => preview_screen_of(editor),
            false => main_screen(editor),
        }
    }

    /// The screen request its place shows: its editor's preview view or main view, as asked.
    fn request(&self) -> Option<ScreenRequest> {
        match self.previewed() {
            true => self.editor.preview.borrow().clone(),
            false => self.editor.main.borrow().clone(),
        }
    }

    /// Where `drawn`, the picture its app last drew of it, shows: over its placer, at the place
    /// that was drawn for (`Places::shown`), else where its placer has it.
    fn place(&self, drawn: Option<&Layer>) -> Option<Place> {
        let places = self.editor.places.borrow();
        let latest = places.latest()?;
        let shown = drawn.and_then(|drawn| places.shown_as(drawn));
        let shown = shown.filter(|shown| shown.over() || latest.over());
        Some(shown.unwrap_or(latest).clone())
    }

    /// The size it is laid out at and the zoom it is drawn at (`placed_zoom`), when it shows its
    /// editor's main view itself.
    fn zoom(&self) -> Option<(be_lib_geometry::Vec2, f32)> {
        if !self.placed || self.framing || self.previewed() {
            return None;
        }
        placed_zoom(&self.placement, self.editor.pans())
    }

    /// How it shows as a preview, which the host words its status from: not placed as one, its
    /// editor's preview view, or its block's label, when its editor draws none
    /// or its block has nothing to picture.
    fn shown_preview(&self) -> ShownPreview {
        if !self.previewed() {
            return match thumbnails::last(self) {
                Some(_) => ShownPreview::View,
                None => ShownPreview::None,
            };
        }
        match self.editor.draws_preview() {
            true if thumbnails::empty(self) => ShownPreview::Empty,
            true => ShownPreview::View,
            false => ShownPreview::Label,
        }
    }

    /// The picture of its editor's preview view its placer draws, while placed as a preview and
    /// once its editor painted that view: a new image each time the editor presents it.
    fn picture(&self) -> Option<PreviewPicture> {
        if self.shown_preview() != ShownPreview::View {
            return None;
        }
        // What a render draws is kept with this in it: not before it is as it stays.
        let drawn_in = self.editor.lane.get() > 0;
        if drawn_in && thumbnails::waits(&self.editor) {
            return None;
        }
        if let Some(picture) = thumbnails::picture(self) {
            return Some(picture);
        }
        if !self.previewed() {
            return None;
        }
        let (app, editor) = self.hosted()?;
        let screen = preview_screen_of(editor);
        if drawn_in && app.loading(screen) {
            return None;
        }
        let (surface, presents) = app.presented(screen)?;
        Some(PreviewPicture {
            surface: Some(surface),
            image: picture_id(app.instance(), screen, presents),
            offered: None,
        })
    }

    /// The room it took, which its placer hears as the size it wants: placed to fit its content
    /// (`fitted`), or shown as a dialog whose view says how tall it is. As a preview, the size its block
    /// wants, whether or not an editor is open.
    fn room(&self) -> Option<ViewSize> {
        if self.placement.fit.is_some() {
            return self.fitted();
        }
        if self.previewed() && !self.editor.settings && !sized_by_use(&self.shown) {
            return self.wanted().map(|size| ViewSize {
                width: size.x,
                height: size.y,
            });
        }
        let (app, editor) = self.hosted()?;
        // An artifact's settings and an Export dialog want the height their view used, as be-host's
        // status says (`settings_height`, an Export's `intrinsic`).
        if self.editor.settings || sized_by_use(&self.shown) {
            return app.used(self.screen(editor)).map(|used| ViewSize {
                width: 0.0,
                height: used.y.max(1.0),
            });
        }
        None
    }

    /// The size the block of a preview wants to be shown at. It stands as its editor closes and while
    /// the next one opens: its placer sizes its place by it, and a place that changed shape is drawn
    /// anew, by an editor opened for it.
    fn wanted(&self) -> Option<be_lib_geometry::Vec2> {
        if let Some((app, editor)) = self.hosted() {
            let said = app.intrinsic(editor);
            let screen = self.screen(editor);
            if said.is_some() || (app.presented(screen).is_some() && !app.loading(screen)) {
                self.editor.wanted.set(Some(said));
            }
        }
        let kept = || {
            let size = thumbnails::intrinsic(self)?;
            Some(be_lib_geometry::vec2(size.width as f32, size.height as f32))
        };
        self.editor.wanted.get().unwrap_or_else(kept)
    }

    /// The room it took, placed to fit its content (`child-placement.fit`), in its placer's
    /// view's points, once it laid out: the room its layout said it used at its zoom, else its
    /// painted screen's size.
    fn fitted(&self) -> Option<ViewSize> {
        self.placement.fit?;
        let (app, editor) = self.hosted()?;
        let screen = self.screen(editor);
        let zoom = self.zoom().map_or(1.0, |(_, zoom)| zoom);
        // The room its layout said it used, as be-host hears it; else what it painted.
        if let Some(used) = app.used(screen) {
            return Some(ViewSize {
                width: used.x * zoom,
                height: used.y * zoom,
            });
        }
        let layer = app.layer(screen, pos2(0.0, 0.0))?;
        let points = layer.transform.across().length() * zoom;
        Some(ViewSize {
            width: layer.size.0 as f32 * points,
            height: layer.size.1 as f32 * points,
        })
    }

    /// The layer showing the view that holds its editor's content: its main view, or the view
    /// of its dock's tab its content moved to once its dock joined its placer's.
    fn content_layer(&self) -> Option<LayerId> {
        let tab = self.hosted().and_then(|(app, _)| {
            self.editor
                .tabs
                .borrow()
                .iter()
                .find(|tab| app.content(tab.screen).is_some())
                .map(|tab| app.layer_id(tab.screen))
        });
        tab.or(self.layer.filter(|_| self.placed))
    }

    /// The state of the view drawing the frame it takes over (`chrome_owner`), encoded as its
    /// status carries it, while it would take its placer's frame (placed active or live, not
    /// taken back from it, its editor open); empty otherwise, as for one in a frame of its own
    /// whose dock joined its placer's, whose menu its tabs show. One in a dock's tab that is still
    /// loading may yet join it: its placer hears of its menu once that is known.
    fn frame_state(&self, frame_revoked: &TakenBack, docks: &Docks) -> Vec<u8> {
        let owns_frame = matches!(self.placement.mode, ChildMode::Active(_) | ChildMode::Live)
            && !frame_revoked.contains_key(&(self.placer, self.view, self.child))
            && self.hosted().is_some_and(|(app, editor)| {
                let loads = || docks.docked(editor) && app.loading(main_screen(editor));
                !self.placement.own_frame || !(docks.joined(editor) || loads())
            });
        if !owns_frame {
            return Vec::new();
        }
        let owner = chrome_owner(&self.editor);
        let Some((app, instance)) = owner.hosted() else {
            return Vec::new();
        };
        let view = menu_view(&owner);
        app.view_menu(ViewRef { instance, view })
    }

    /// Whether its placer hears it is active, as be-host's status says: it takes the input
    /// (`takes_input`), and placed active, it still has the frame it took over, so the placer of
    /// one that gave the frame back (Escape, or the framework's exit) hears it let go.
    fn active(&self, revoked: &TakenBack, frame_revoked: &TakenBack) -> bool {
        self.takes_input(revoked)
            && !(matches!(self.placement.mode, ChildMode::Active(_))
                && frame_revoked.contains_key(&(self.placer, self.view, self.child)))
    }

    /// The serial it is placed active with, once that was taken back, as its placer hears it.
    fn taken_back(&self, revoked: &TakenBack, frame_revoked: &TakenBack) -> Option<NonZeroU64> {
        match self.placement.mode {
            ChildMode::Active(entered) if !self.active(revoked, frame_revoked) => Some(entered),
            _ => None,
        }
    }

    /// Whether it takes the input where it is placed: placed to, and not taken back (`revoked`).
    fn takes_input(&self, revoked: &TakenBack) -> bool {
        takes_input(self.placement.mode)
            && !revoked.contains_key(&(self.placer, self.view, self.child))
    }
}

/// Children that were taken back, by their placer, its view and themselves, and how each was placed
/// then: it stays so until placed otherwise, as where it is entered anew.
type TakenBack = HashMap<(EditorInstanceId, ViewId, ChildId), ChildMode>;

/// What names the editor a place keeps (`Child::key`): its place, what it shows, and how.
type ChildKey = (EditorInstanceId, ViewId, ChildId, Vec<u8>, bool);

/// How the editor of a child placed is (`Children::child_of`).
enum PlacedEditor {
    /// Open in its app.
    Open(Embedded, EditorInstanceId),
    /// Being opened.
    Opening,
    /// It failed, so it shows nothing.
    Failed,
    /// Its placer places it no longer, or not yet.
    Unplaced,
}

/// What a `settle` makes of the children shown and those placed now (`reconcile`).
struct Reconciled {
    /// The children placed now, in their order, each keeping the editor it had if it showed
    /// the same before, else with an editor of its own to open.
    kept: Vec<Child>,
    /// The editors to open, of the children of `kept` (by index).
    opened: Vec<usize>,
    /// Those shown before and placed no longer, to let go of.
    gone: Vec<Child>,
}

/// Matches the children `wanted` now with those `shown` before by what names their editor
/// (`Child::key`): one that matches keeps its editor and its own children at its new place. One
/// that does not gets an editor of its own, opened, unless its block is open `above` it, which it
/// shows instead. The rest go.
fn reconcile(shown: Vec<Child>, wanted: Vec<Child>, above: &[Uuid]) -> Reconciled {
    let mut before: HashMap<ChildKey, Child> = shown
        .into_iter()
        .map(|child| (child.key(), child))
        .collect();
    let mut kept = Vec::with_capacity(wanted.len());
    let mut opened = Vec::new();
    for mut child in wanted {
        match before.remove(&child.key()) {
            Some(shown) => {
                child.editor = shown.editor;
                child.took = shown.took;
                // Its editor's app runs still, shown in the same layer: until the next
                // `tell_all` finds them again, it keeps the keyboard it may take and the layer
                // presses and asks find it in.
                child.up = shown.up;
                child.layer = shown.layer;
            }
            None if child.block.is_some_and(|block| above.contains(&block)) => {
                child.editor = Editor::new(
                    child.shown.clone(),
                    Showing::Failed(ALREADY_OPEN_ABOVE.to_owned()),
                );
            }
            None => opened.push(kept.len()),
        }
        kept.push(child);
    }
    Reconciled {
        kept,
        opened,
        gone: before.into_values().collect(),
    }
}

/// A host panel an editor placed (`ChildContent::Host`): be-host draws its own, and a root draws
/// it itself, as one of its own surfaces the size of its place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelPlace {
    /// The editor that placed it, its view and the child's id there.
    pub editor: EditorInstanceId,
    pub view: ViewId,
    pub child: ChildId,
    pub panel: be_sdk_api::HostPanel,
    /// The size of its place, in its placer's view's points.
    pub size: be_lib_geometry::Vec2,
    /// The pixels per point its placer is laid out at.
    pub raster: f32,
    /// Whether it opens as a sheet, laid out for touch: it is placed in a view anchored to an
    /// edge of its owner's (a phone's sheet), as be-host opens its own panel there. It goes on
    /// from this height (`child-placement.stands`).
    pub sheet: Option<u32>,
}

/// What the root drew of a host panel says of it to its placer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PanelReport {
    /// The size it wants, in its placer's view's points (`shown-child.room`): a menu's
    /// rows, which its popover grows to.
    pub size: Option<be_lib_geometry::Vec2>,
    /// Whether it is done with (`child-status.answer`): a pick from the host's menu,
    /// or Escape in it, which closes its popover.
    pub done: bool,
}

impl PanelPlace {
    /// What names it among every app's places: its placer, its view and its id there.
    pub fn key(&self) -> (EditorInstanceId, ViewId, ChildId) {
        (self.editor, self.view, self.child)
    }
}

/// The layer showing the program window `window`, `Surface::Host` of it: a window shows once.
fn window_layer(window: u64) -> LayerId {
    LayerId(std::hash::BuildHasher::hash_one(
        &be_lib_stable_hash::State::default(),
        ("window", window),
    ))
}

/// A program window an editor placed (`ChildContent::Window`): the host composites it where it
/// is placed, and configures it to its place's size.
#[derive(Clone, Copy, Debug, PartialEq)]
struct WindowPlace {
    /// The editor that placed it and its view.
    editor: EditorInstanceId,
    view: ViewId,
    window: be_sdk_api::HostWindowId,
    /// The size of its place, in its placer's view's points: the size the window is given, in
    /// its own logical pixels.
    size: be_lib_geometry::Vec2,
}

impl WindowPlace {
    fn layer(&self) -> LayerId {
        window_layer(self.window.0)
    }

    /// The layer showing its `at`th popup, over every window.
    fn popup_layer(&self, at: usize) -> LayerId {
        LayerId(std::hash::BuildHasher::hash_one(
            &be_lib_stable_hash::State::default(),
            ("window popup", self.window.0, at),
        ))
    }

    /// Whether `layer` shows it or one of its popups.
    fn shows(&self, layer: LayerId) -> bool {
        let popups = HOST_POPUPS.with_borrow(|held| {
            let of_window = held.iter().filter(|(window, _)| *window == self.window.0);
            of_window.count()
        });
        layer == self.layer() || (0..popups).any(|at| layer == self.popup_layer(at))
    }
}

/// Whether `shown` is an artifact's settings (`ChildContent::ArtifactSettings`), a dialog its
/// editor runs in its settings view.
fn settings_dialog(shown: &Shown) -> bool {
    match shown {
        Shown::Dialog(dialog) => matches!(
            be_wasm_ops::decode::<ChildContent>(&dialog.content),
            Some(ChildContent::ArtifactSettings { .. })
        ),
        Shown::Block(_) => false,
    }
}

/// Whether `shown` is a dialog as tall as it lays itself out: an Export dialog
/// (`ChildContent::Export`), which an app runs for its placer.
fn sized_by_use(shown: &Shown) -> bool {
    match shown {
        Shown::Dialog(dialog) => matches!(
            be_wasm_ops::decode::<ChildContent>(&dialog.content),
            Some(ChildContent::Export { .. })
        ),
        Shown::Block(_) => false,
    }
}

/// The editor drawing the chrome of the frame `editor` is shown in, as be-host's `chrome_owner`
/// says: the child taking `editor`'s frame over, the child taking that one's in turn, and so
/// on, else `editor` itself.
fn chrome_owner(editor: &Rc<Editor>) -> Rc<Editor> {
    let mut owner = Rc::clone(editor);
    // Each level is another editor's: no deeper than the children shown.
    for _ in 0..64 {
        let next = owner
            .nested
            .borrow()
            .shown
            .iter()
            .find(|child| child.framing && child.hosted().is_some())
            .map(|child| Rc::clone(&child.editor));
        match next {
            Some(next) if !Rc::ptr_eq(&next, &owner) => owner = next,
            _ => break,
        }
    }
    owner
}

/// The view of `editor` whose menu its frame shows and a pick from it names: its main view while that holds its content, else the view of its dock's
/// tab its content moved to, else its main view.
fn menu_view(editor: &Editor) -> ViewId {
    let Some((app, opened)) = editor.hosted() else {
        return ViewId::MAIN;
    };
    if app.content(main_screen(opened)).is_some() {
        return ViewId::MAIN;
    }
    editor
        .tabs
        .borrow()
        .iter()
        .find(|tab| app.content(tab.screen).is_some())
        .map_or(ViewId::MAIN, |tab| ViewId(tab.tab))
}

impl Children {
    /// Follows what `editor`, the editor of `parent` these children are placed by, placed now,
    /// at the frame clock's `now`: `parent` runs the children's editors of its staged app too
    /// (`Embedded::spawn_block`), which are followed a level down. It opens an editor
    /// for each child newly placed to run one, lets go of those no longer placed, asks each
    /// editor for its screens at its place, and tells the host how each view's children are once that changed. `above` are
    /// the blocks open in `parent` and the editors that place it, which none of its children may
    /// show again; its last is `parent`'s own. The children of the children shown are followed
    /// the same way. Then the docks of every editor shown hear what each app's said, and the
    /// root's host is handed what they have for each editor.
    /// All of that stands as it was while nothing it goes by changed since (`changes`); what it
    /// changes of that itself has the next one follow it.
    pub fn settle(
        &mut self,
        parent: &Embedded,
        editor: EditorInstanceId,
        above: &[Uuid],
        embedding: &mut Embedding,
        spawning: &Spawning,
        now: Duration,
    ) {
        windows::watch(&spawning.wake);
        if self.settled.stands(&(parent.instance(), editor)) {
            return;
        }
        let mut docks = std::mem::take(&mut self.docks);
        POOL.with_borrow_mut(|pool| pool.settled.clear());
        most_open::choose(now);
        let mut live = HashSet::default();
        self.live_blocks(&mut live);
        let mut settling = Settling {
            embedding,
            spawning,
            now,
            docks: &mut docks,
            live,
            lane: 0,
        };
        // A creation a placer committed reaches its child's editor before this settle closes
        // that editor, as the placer let go of the child it committed: its host makes the
        // block only while the editor is open.
        self.take_commits(parent);
        self.settle_in(
            parent,
            Some(editor),
            above,
            None,
            &mut settling,
            Vec::new(),
            true,
        );
        // Each editor is asked for its screens once every level was followed. Its own children
        // were followed against the screens it was asked for before: one that changed them lays
        // out anew for them, and the placements of that layout bring the settle that follows its
        // children against them, so they lag no layout behind.
        let settled = POOL.with_borrow_mut(|pool| std::mem::take(&mut pool.settled));
        // Every registration first, so no editor is asked for its screens against docks that
        // change later in the same settle.
        for editor in &settled {
            editor.register_in_tab(settling.docks);
        }
        for editor in &settled {
            editor.show(settling.docks);
        }
        let cameras = CAMERAS.with_borrow_mut(std::mem::take);
        settling.embedding.keep_cameras(cameras);
        // The press that promoted a child goes on in it, once it was asked for its new size.
        for (within, layer, editor, framing) in PROMOTED.with_borrow_mut(std::mem::take) {
            if let Some(request) = editor.main.borrow().as_ref() {
                let raster = request.metrics.raster;
                let size = request.metrics.logical;
                settling.embedding.hand_down(
                    within,
                    layer,
                    (size.x * raster, size.y * raster),
                    // Only one taking the frame is handed a new view of its world: one promoted
                    // in place keeps its place, and so the view it laid out with.
                    framing && editor.pans(),
                );
            }
        }
        self.hand_asks(settling.embedding);
        self.hear_told(parent, &mut docks);
        let said = std::mem::take(&mut self.root_dock.said);
        if !said.is_empty() {
            changed();
        }
        docks.hear_outermost(said);
        // A child whose dock just joined tells its placer of no menu, which its tabs show from the
        // same frame on.
        self.hear_docks(parent, &mut docks);
        self.tell_all(&docks);
        pictures::told();
        self.tell_docks(parent, &mut docks);
        self.root_dock.updates.extend(docks.take_outermost());
        self.root_dock.let_go_closed(&docks);
        for editor in &settled {
            editor.let_go_closed(&docks);
        }
        self.docks = docks;
        self.note_bars();
        self.note_page_tops();
        let _ = sweep_apps(embedding);
    }

    /// Hands what each program window in a body of the root's dock asked of its window to the dock.
    fn hand_asks(&mut self, embedding: &Embedding) {
        let placed = |window| self.surface_of(window_layer(window)).is_some();
        for (window, ask) in windows::take_asks(placed) {
            let layer = window_layer(window);
            let Some(body) = self.docked_window(layer) else {
                continue;
            };
            let ask = match (ask, embedding.windows.layer(None, layer)) {
                (WindowAsk::Menu(at), Some(shown)) => {
                    let corner = shown.transform.apply(Pos2::ZERO);
                    WindowAsk::Menu(corner + at.to_vec2())
                }
                (WindowAsk::Menu(_), None) => continue,
                (ask, _) => ask,
            };
            self.root_dock.asks.push(DockAsk { layer, body, ask });
        }
    }

    /// `settle` for one level, the children `parent`'s editor `only` places (every editor's of
    /// it with none): `asks` are the bodies of joined docks an editor above placed whose paths
    /// lead through these children, `block` the block `parent`'s editor edits (none for a
    /// dialog's, which has no dock, as be-host registers none for it), and `on_screen` whether
    /// `parent` shows any view.
    #[allow(clippy::too_many_arguments)]
    fn settle_in(
        &mut self,
        parent: &Embedded,
        only: Option<EditorInstanceId>,
        above: &[Uuid],
        of: Option<DockChild>,
        settling: &mut Settling<'_>,
        asks: Vec<TabAsk>,
        on_screen: bool,
    ) {
        let ours = |editor: EditorInstanceId| only.is_none_or(|only| only == editor);
        let mut screens = parent.screens();
        screens.retain(|screen| ours(screen.instance));
        self.instance = parent.instance();
        self.placers = screens
            .iter()
            .map(|screen| (parent.layer_id(screen.screen), screen.instance, screen.view))
            .collect();
        let app = app_key(self.instance);
        let mut editors: Vec<EditorInstanceId> = Vec::new();
        // An editor shown only as a preview has no dock, as under be-host, which keeps previews
        // out of its docks: another editor of its block may be docked.
        for screen in screens
            .iter()
            .filter(|screen| screen.view != ViewId::PREVIEW)
        {
            if !editors.contains(&screen.instance) {
                editors.push(screen.instance);
                settling.docks.register(screen.instance, &app, of);
            }
        }
        // The asks of editors no longer shown are forgotten: one opened again counts afresh.
        self.asked
            .retain(|editor, _| screens.iter().any(|screen| screen.instance == *editor));
        self.asks
            .retain(|ask| screens.iter().any(|screen| screen.instance == ask.editor));
        // The views its editors anchored are placers too: children are placed in them.
        self.requests = screens
            .into_iter()
            .chain(
                parent
                    .anchored()
                    .into_iter()
                    .filter(|view| ours(view.editor))
                    .map(|view| view.request),
            )
            .collect();
        // A dialog placed in a view anchored to an edge of its owner's opens as a sheet, as
        // under be-host: known from the layout that places it, before that view paints.
        let sheets = parent.sheet_views();
        let mut placed = parent.placed();
        placed.retain(|placements| ours(placements.instance));
        self.root_dock.anchor(&mut placed);
        self.placing = placed
            .iter()
            .map(|placements| (placements.instance, placements.view))
            .collect();
        let mut wanted = Vec::new();
        let mut asking: HashMap<EditorInstanceId, (u64, ChildId)> = HashMap::default();
        self.bodies.clear();
        self.stacking.clear();
        self.unresolved_bodies.clear();
        self.unshown.clear();
        // One placed again goes on showing what the root handed for it (`show_panels`).
        let panels = std::mem::take(&mut self.panels);
        self.windows.clear();
        let mut docked = docked_children(&placed);
        let taking = self.framing_in(parent, &placed, &self.requests);
        for editor in &editors {
            match on_screen {
                true => {
                    let children = docked.remove(editor).unwrap_or_default();
                    let framed = taking.iter().find(|framed| framed.0 == *editor).map(
                        |(_, view, child, block)| DockedChild {
                            child: *child,
                            tab: view.0,
                            block: *block,
                        },
                    );
                    settling.docks.placed(*editor, &children, framed);
                }
                false => settling.docks.offscreen(*editor),
            }
        }
        // Heard with the placements it came with, so a body its dock shows is asked for at once.
        settling.docks.heard(&app, parent.take_docks_of(&editors));
        for placements in &placed {
            let placer = self.requests.iter().find(|screen| {
                (screen.instance, screen.view) == (placements.instance, placements.view)
            });
            // A dock tab's body has no screen yet as it is first placed, and what it places is
            // asked for at the raster its editor is shown at.
            let shown = placer.or_else(|| {
                (self.requests.iter()).find(|screen| screen.instance == placements.instance)
            });
            let raster = shown.map_or(1.0, |screen| screen.metrics.raster);
            let space = placer.and_then(|screen| screen.anchor_space);
            for (index, placement) in placements.children.iter().enumerate() {
                let child = placement.child;
                self.stacking.insert(
                    (placements.instance, placements.view, child),
                    Stacked {
                        at: index,
                        occluders: occluders_of(placements, index),
                        inert: false,
                    },
                );
                let ask = asking.entry(placements.instance).or_insert((0, child));
                if placement.keyboard_ask > ask.0 {
                    *ask = (placement.keyboard_ask, child);
                }
                if let ChildContent::DockTab(path) = &placement.content {
                    // A body the docks do not show is not one of the placer's children yet, as
                    // under be-host: it hears nothing of it.
                    let (editor, view) = (placements.instance, placements.view);
                    let shows = settling.docks.resolve(editor, path).is_some();
                    if !shows && !settling.docks.shows_soon(editor, view) {
                        self.unresolved_bodies.push((editor, view, child));
                    } else {
                        self.bodies.push(TabAsk {
                            editor,
                            view,
                            body: child,
                            via: path.via.clone(),
                            tab: path.tab,
                            placement: placement.clone(),
                            raster,
                            space,
                            stands: !shows,
                        });
                    }
                    continue;
                }
                // A host panel the root draws itself, its own surface where it is placed, as
                // be-host draws its own: available at once.
                if let ChildContent::Host(panel) = &placement.content
                    && placement.mode != ChildMode::Hidden
                {
                    let sheet = sheets
                        .contains(&(placements.instance, placements.view))
                        .then_some(placement.stands);
                    let place = PanelPlace {
                        editor: placements.instance,
                        view: placements.view,
                        child,
                        panel: *panel,
                        size: be_lib_geometry::vec2(
                            placement.rect.width(),
                            placement.rect.height(),
                        ),
                        raster,
                        sheet,
                    };
                    let report = self
                        .panel_reports
                        .get(&place.key())
                        .copied()
                        .unwrap_or_default();
                    let mut before = panels.iter();
                    let shown = before.find(|(before, ..)| before.key() == place.key());
                    let shown = shown.and_then(|(.., shown)| shown.clone());
                    self.panels
                        .push((place, in_view(placement, placements.view), shown));
                    self.unshown.push((
                        (placements.instance, placements.view),
                        ShownChild {
                            child: child.0,
                            shows: Some(Shown::Dialog(ShownDialog {
                                content: be_wasm_ops::encode(&placement.content),
                                sheet,
                                done: report.done,
                            })),
                            window: None,
                            shown_in: None,
                            active: takes_input(placement.mode),
                            taken_back: None,
                            error: None,
                            reopens: false,
                            preview: ShownPreview::None,
                            picture: None,
                            given: None,
                            room: report.size.map(|size| ViewSize {
                                width: size.x,
                                height: size.y,
                            }),
                            card: false,
                            frame: Vec::new(),
                        },
                    ));
                    continue;
                }
                // A program window the host composites where it is placed (`layers`), unless
                // placed hidden; its placer hears its status from the host, which words it
                // from the window, placed hidden or not.
                if let ChildContent::Window(window) = &placement.content {
                    if placement.mode != ChildMode::Hidden {
                        let place = WindowPlace {
                            editor: placements.instance,
                            view: placements.view,
                            window: *window,
                            size: be_lib_geometry::vec2(
                                placement.rect.width(),
                                placement.rect.height(),
                            ),
                        };
                        self.windows
                            .push((place, in_view(placement, placements.view)));
                    }
                    self.unshown.push((
                        (placements.instance, placements.view),
                        ShownChild {
                            child: child.0,
                            shows: None,
                            window: Some(ShownWindow {
                                id: window.0,
                                state: windows::state(window.0),
                            }),
                            shown_in: None,
                            active: takes_input(placement.mode),
                            taken_back: None,
                            error: None,
                            reopens: false,
                            preview: ShownPreview::None,
                            picture: None,
                            given: None,
                            room: None,
                            card: false,
                            frame: Vec::new(),
                        },
                    ));
                    continue;
                }
                match Child::placed(
                    placements.instance,
                    placements.view,
                    raster,
                    in_view(placement, placements.view),
                    sheets.contains(&(placements.instance, placements.view)),
                    placements.after,
                ) {
                    Some(child) => wanted.push(child),
                    None => self.unshown.push((
                        (placements.instance, placements.view),
                        ShownChild {
                            child: child.0,
                            shows: None,
                            window: None,
                            shown_in: None,
                            active: false,
                            taken_back: None,
                            error: Some(NOT_SHOWN_YET.to_owned()),
                            reopens: false,
                            preview: ShownPreview::None,
                            picture: None,
                            given: None,
                            room: None,
                            card: false,
                            frame: Vec::new(),
                        },
                    )),
                }
            }
        }
        self.hear_asks(asking);
        let Reconciled {
            mut kept,
            opened,
            gone,
        } = reconcile(std::mem::take(&mut self.shown), wanted, above);
        if !opened.is_empty() {
            changed();
        }
        self.released.clear();
        for child in &opened {
            let child = &kept[*child];
            let before = gone.iter().find(|gone| {
                let (placer, view, id, shows, previewed) = gone.key();
                (placer, view, id, shows, !previewed) == child.key()
            });
            if let Some(before) = before {
                *child.editor.last.borrow_mut() = thumbnails::left(before, self.instance);
            }
        }
        for child in &opened {
            spawn(
                &kept[*child],
                self.instance,
                settling.spawning,
                settling.now,
            );
        }
        thumbnails::pump(settling.spawning, settling.now);
        for mut gone in gone {
            // A docked child the dock that hosts it keeps stays, shown where that dock places
            // its views, unless another editor took its place.
            let docked = gone.hosted();
            let stays = docked.is_some_and(|(_, editor)| settling.docks.docked(editor)) && {
                let mut now = kept.iter().filter(|child| child.placed);
                !now.any(|now| (now.placer, now.child) == (gone.placer, gone.child))
            };
            if stays {
                if gone.placed || gone.framing {
                    changed();
                }
                gone.placed = false;
                gone.framing = false;
                kept.push(gone);
                continue;
            }
            changed();
            if let Some((app, editor)) = gone.hosted() {
                self.released.push((gone.placer, gone.child, app, editor));
            }
            release(&gone, settling.embedding, Some(&mut *settling.docks));
        }
        self.shown = kept;
        self.forget_revoked();
        let mut asks: Vec<TabAsk> = asks.into_iter().chain(self.bodies.clone()).collect();
        let mut nested = above.to_vec();
        let placer_app = self.instance;
        for child in &mut self.shown {
            #[cfg(test)]
            visits::note(|visits| visits.settled += 1);
            let framing = child.placed
                && taking.iter().any(|(editor, view, id, _)| {
                    (*editor, *view, *id) == (child.placer, child.view, child.child)
                });
            let takes = child.placed && (framing || child.takes_input(&self.revoked));
            if (framing, takes) != (child.framing, child.took) {
                changed();
            }
            child.framing = framing;
            if takes
                && !child.took
                && let Some(layer) = child.shown_layer()
                && let Some(within) = settling.embedding.layer_bounds(layer)
            {
                PROMOTED.with_borrow_mut(|promoted| {
                    promoted.push((within, layer, Rc::clone(&child.editor), child.framing));
                });
            }
            child.took = takes;
            drawn_at::settled(child, settling.now);
            thumbnails::step(
                child,
                placer_app,
                settling.lane,
                settling.spawning,
                settling.now,
                settling.embedding,
                &settling.live,
            );
            let editor = Rc::clone(&child.editor);
            *editor.placer.borrow_mut() = Some((parent.clone(), child.placer));
            editor.tab_asks.borrow_mut().clear();
            POOL.with_borrow_mut(|pool| pool.settled.push(Rc::clone(&editor)));
            let failed = match &*editor.showing.borrow() {
                Showing::Shown { hosted, .. } => {
                    let app = &hosted.app;
                    let failure = app.failure();
                    failure.map(|why| (app.clone(), hosted.editor, hosted.name.clone(), why))
                }
                Showing::Opening | Showing::Label | Showing::Failed(_) => None,
            };
            if let Some((app, opened, name, why)) = failed {
                changed();
                close(&editor, settling.embedding, Some(&mut *settling.docks));
                let previewed = child.previewed();
                let closed = match app.ended() || app.may_have_stopped(opened) {
                    true => closed_by(&app, &name, &why, &child.shown, previewed, settling.now),
                    false => None,
                };
                match closed {
                    Some(why) => editor.show_closed(why, previewed),
                    None if child.placed => {
                        spawn(child, placer_app, settling.spawning, settling.now);
                    }
                    None => *editor.showing.borrow_mut() = Showing::Failed(why),
                }
            }
            if let Showing::Shown { hosted, embedded } = &mut *editor.showing.quietly()
                && !*embedded
            {
                embed_app(&hosted.app, settling.embedding);
                *embedded = true;
                changed();
            }
            *editor.asks.borrow_mut() = child.placed.then(|| {
                let placer = self
                    .requests
                    .iter()
                    .find(|screen| (screen.instance, screen.view) == (child.placer, child.view));
                let follows = placer
                    .filter(|_| child.framing && child.placement.follows_view)
                    .and_then(|screen| parent.laid_view(screen.screen))
                    .map(|laid| ((parent.instance(), child.placer), laid));
                PlaceAsk {
                    placement: child.placement.clone(),
                    raster: placer.map(|screen| screen.metrics.raster),
                    framing: placer.filter(|_| child.framing).cloned(),
                    space: placer.and_then(|screen| screen.anchor_space),
                    follows,
                }
            });
            // The bodies of its dock's views a joined dock places, and those of its own
            // children's, whose paths lead on through it.
            let (mine, rest): (Vec<TabAsk>, Vec<TabAsk>) =
                std::mem::take(&mut asks).into_iter().partition(|ask| {
                    ask.editor == child.placer && ask.via.first() == Some(&child.child)
                });
            asks = rest;
            let hosted = child.hosted();
            let mut deeper = Vec::new();
            if let Some((_, inner)) = &hosted {
                for ask in mine {
                    match ask.via.len() {
                        1 => editor.tab_asks.borrow_mut().push(ask),
                        _ => deeper.push(TabAsk {
                            editor: *inner,
                            via: ask.via[1..].to_vec(),
                            ..ask
                        }),
                    }
                }
            }
            if let Some((app, inner)) = hosted {
                nested.extend(child.block);
                let shows = child.placed
                    || !editor.tabs.borrow().is_empty()
                    || editor.main.borrow().is_some();
                let renders = usize::from(thumbnails::rendering(&editor));
                settling.lane += renders;
                editor.nested.borrow_mut().settle_in(
                    &app,
                    Some(inner),
                    &nested,
                    child.block.map(|_| DockChild {
                        instance: child.placer,
                        child: child.child,
                    }),
                    settling,
                    deeper,
                    shows,
                );
                settling.lane -= renders;
                if child.block.is_some() {
                    nested.pop();
                }
            }
        }
        // One only its dock's tabs placed, whose app stopped, is placed itself again, its dock gone:
        // that opens it anew.
        self.shown
            .retain(|child| child.placed || child.hosted().is_some());
    }

    /// Tells the host how each view's children are, once every editor shown was asked for its
    /// screens (`Editor::show`), which says which place shows each, and the same of the children
    /// of each editor shown.
    fn tell_all(&mut self, docks: &Docks) {
        for child in &mut self.shown {
            child.layer = child.shown_layer();
            child.up = child.hosted().is_some_and(|(app, _)| app.started());
        }
        let mut views: HashMap<(EditorInstanceId, ViewId), Vec<ShownChild>> = HashMap::default();
        for (view, shown) in &self.unshown {
            views.entry(*view).or_default().push(shown.clone());
        }
        for child in &self.shown {
            if !child.placed {
                continue;
            }
            let hosted = child.hosted();
            views
                .entry((child.placer, child.view))
                .or_default()
                .push(ShownChild {
                    child: child.child.0,
                    shows: Some(child.shown.clone()),
                    window: None,
                    shown_in: hosted.as_ref().map(|(app, editor)| OpenedIn {
                        instance: app.instance(),
                        editor: editor.0,
                    }),
                    active: child.active(&self.revoked, &self.frame_revoked),
                    taken_back: child.taken_back(&self.revoked, &self.frame_revoked),
                    error: match &*child.editor.showing.borrow() {
                        Showing::Failed(why) => Some(why.clone()),
                        Showing::Opening | Showing::Label | Showing::Shown { .. } => None,
                    },
                    reopens: child.editor.closed.borrow().is_some(),
                    preview: child.shown_preview(),
                    // Its size once offered to the placer, which the host is asked for here.
                    picture: child.picture().map(|picture| {
                        let instance = hosted.as_ref().map(|(app, _)| app.instance());
                        pictures::named(self.instance, child.child.0, instance, picture)
                    }),
                    given: thumbnails::given(child),
                    room: child.room(),
                    card: hosted
                        .as_ref()
                        .is_some_and(|(app, editor)| app.card(child.screen(*editor))),
                    frame: child.frame_state(&self.frame_revoked, docks),
                });
        }
        // The bodies of joined docks its own editors place: available once the editor owning
        // each shows it.
        for ask in self.bodies.iter().filter(|ask| !ask.stands) {
            let owner = self.owner(ask.editor, &ask.via);
            let shown_in = owner.and_then(|owner| {
                let (app, editor) = owner.hosted()?;
                owner
                    .tabs
                    .borrow()
                    .iter()
                    .any(|tab| tab.tab == ask.tab)
                    .then(|| OpenedIn {
                        instance: app.instance(),
                        editor: editor.0,
                    })
            });
            views
                .entry((ask.editor, ask.view))
                .or_default()
                .push(ShownChild {
                    child: ask.body.0,
                    shows: None,
                    window: None,
                    shown_in,
                    active: true,
                    taken_back: None,
                    error: None,
                    reopens: false,
                    preview: ShownPreview::None,
                    picture: None,
                    given: None,
                    room: None,
                    card: false,
                    frame: Vec::new(),
                });
        }
        self.tell(views);
        for child in &self.shown {
            if child.hosted().is_some() {
                child.editor.nested.borrow_mut().tell_all(docks);
            }
        }
    }

    /// Hears what every app shown said of its docks, once what each placed is in (`settle`).
    fn hear_docks(&self, parent: &Embedded, docks: &mut Docks) {
        for app in self.every_app(parent) {
            docks.heard(&app_key(app.instance()), app.take_docks());
        }
    }

    /// Tells the editors what the docks have for each, and the asks for their docked children's
    /// details.
    fn tell_docks(&self, parent: &Embedded, docks: &mut Docks) {
        for app in &self.every_app(parent) {
            let key = app_key(app.instance());
            app.tell_docks(docks.take(&key));
            // An ask for a docked child's details goes to its placer.
            for (placer, child) in docks.take_details(&key) {
                tell_editor(app.instance(), placer, SurfaceEvent::ChildDetails(child));
            }
        }
        // Every app was just told its updates, and what it lays out then reaches the root as any
        // layout does (`Embedded::wants`): there is nothing left to mark.
        let _ = docks.take_changed();
    }

    /// `parent` and the apps of every child shown, any number of levels deep, each once.
    fn every_app(&self, parent: &Embedded) -> Vec<Embedded> {
        let mut apps: Vec<Embedded> = vec![parent.clone()];
        for app in self.apps() {
            if !apps.iter().any(|held| held.instance() == app.instance()) {
                apps.push(app);
            }
        }
        apps
    }

    /// Acts on what the editors of `parent` and of every app shown said of their views and told
    /// the shell around them (`Embedded::take_views_said`, `take_told`): a view's menu goes to
    /// the docks, which show it on a joined dock's tab, and its state to the statuses of the
    /// children whose frame its editor draws; an ask for its details goes to the docks hosting its dock, else to its placer as its child's
    /// (`child-details`); a command it runs of what it placed goes to the editor
    /// whose menu names it (`app-input.run-action`); and an ask to leave the frame it takes gives the frame back to its
    /// placer, as Escape there does. The root draws no details of its own: an editor that asks
    /// with no placer hears nothing.
    fn hear_told(&mut self, parent: &Embedded, docks: &mut Docks) {
        let apps = self.every_app(parent);
        for app in self.telling_apps(parent) {
            for (view, state) in app.take_views_said() {
                docks.set_view(view.instance, view.view, &state);
            }
            for (editor, message) in app.take_told() {
                match message {
                    ShellMessage::Details => {
                        if !docks.details(editor)
                            && let Some((instance, placer, child)) = self.placer_of(editor)
                        {
                            tell_editor(instance, placer, SurfaceEvent::ChildDetails(child));
                        }
                    }
                    ShellMessage::RunAction(run) => self.run_action_of(&apps, editor, run, docks),
                    ShellMessage::LeaveFrame => self.leave_frame(editor),
                    // One heard since this settle began goes at its end.
                    ShellMessage::CommitChild(creation) => self.commits.push((editor, creation)),
                    ShellMessage::DismissChild(child) => self.dismiss_child(editor, child),
                    ShellMessage::ReopenChild(child) => self.reopen_child(editor, child),
                    // A close of a program window the session's editor placed (the editor of
                    // `parent` that nothing places), which the root asks the host for
                    // (`host.close-window`), as be-host closes one for its shell alone; a close
                    // of any other child is nothing yet.
                    ShellMessage::CloseChild(child) => {
                        let by_shell =
                            app.instance() == parent.instance() && self.placer_of(editor).is_none();
                        if by_shell && let Some(window) = app.placed_window(editor, child) {
                            be_wasm_ops::guest::spawn(async move {
                                // A host that stopped answering stops the root too.
                                let _ = be_wasm_root_api::host::guest::close_window(window).await;
                            });
                        }
                    }
                    _ => {}
                }
            }
        }
        self.relay_commits();
    }

    /// Every app whose editors may have told the shell something: `parent`, those shown, and
    /// those no place visited (one being opened, or whose child went), so none owes the root a
    /// frame for what it told.
    fn telling_apps(&self, parent: &Embedded) -> Vec<Embedded> {
        let mut apps = self.every_app(parent);
        let pooled: Vec<Embedded> = POOL.with_borrow(|pool| {
            pool.apps
                .values()
                .map(|pooled| pooled.app.clone())
                .collect()
        });
        for app in pooled {
            if !apps.iter().any(|held| held.instance() == app.instance()) {
                apps.push(app);
            }
        }
        apps
    }

    /// Takes the creations placers committed (`commit-child`) and hands each to its child's
    /// editor (`relay_commits`).
    fn take_commits(&mut self, parent: &Embedded) {
        for app in self.telling_apps(parent) {
            self.commits.extend(app.take_commits());
        }
        self.relay_commits();
    }

    /// Passes a dismissal `placer` asked of its child `child` (Escape in a picker over the
    /// creation it shows), as be-host does: to the dialog's editor when it answers one itself
    /// (`editor-state.handles-dismiss`), which says how it closed; else answered at once for it, as though it
    /// asked to close dismissed.
    fn dismiss_child(&self, placer: EditorInstanceId, child: ChildId) {
        let PlacedEditor::Open(app, editor) = self.child_of(placer, child) else {
            return;
        };
        match app.said(editor, |said| said.handles_dismiss) {
            true => tell_editor(app.instance(), editor, SurfaceEvent::Dismiss),
            false => app.tell_shell(
                editor,
                vec![ShellMessage::CloseDialog(
                    be_sdk_api::DialogAnswer::Dismissed,
                )],
            ),
        }
    }

    /// Opens what the child `child` of `placer` shows again, wherever it is placed: apps stopped
    /// on it too often (`stops`). Let go of here, each is placed anew in the next settle.
    fn reopen_child(&mut self, placer: EditorInstanceId, child: ChildId) {
        let Some(asked) = self.thing_of(placer, child) else {
            return;
        };
        let now = crate::now();
        if stops::given_up(&asked, now).is_some() {
            stops::try_again(&asked, now);
            self.place_anew(&asked);
        }
    }

    /// What the child `child` of `placer` shows, any number of levels deep.
    fn thing_of(&self, placer: EditorInstanceId, child: ChildId) -> Option<stops::Thing> {
        self.shown.iter().find_map(
            |shown| match (shown.placer, shown.child) == (placer, child) {
                true => Some(thing(&shown.shown)),
                false => shown.editor.nested.borrow().thing_of(placer, child),
            },
        )
    }

    fn place_anew(&mut self, asked: &stops::Thing) {
        changed();
        self.shown
            .retain(|shown| thing(&shown.shown) != *asked || shown.hosted().is_some());
        for shown in &self.shown {
            shown.editor.nested.borrow_mut().place_anew(asked);
        }
    }

    /// Hands each creation a placer committed (`commit-child`) to the editor its child runs,
    /// through the stack's instance (`stack.tell-shell`), which makes the block as be-host does, once that
    /// editor opened: one asked for before keeps until then, and goes with its child or its placer.
    fn relay_commits(&mut self) {
        let commits = std::mem::take(&mut self.commits);
        for (placer, creation) in commits {
            match self.child_of(placer, creation.child) {
                PlacedEditor::Open(app, editor) => {
                    app.tell_shell(editor, vec![ShellMessage::CommitChild(creation)]);
                }
                PlacedEditor::Opening => self.commits.push((placer, creation)),
                // The layout that places it may come after what its placer said of it.
                PlacedEditor::Unplaced if self.places(placer) => {
                    self.commits.push((placer, creation));
                }
                PlacedEditor::Failed | PlacedEditor::Unplaced => {}
            }
        }
    }

    /// How the editor of the child `child` that `placer` places is, any number of levels deep.
    fn child_of(&self, placer: EditorInstanceId, child: ChildId) -> PlacedEditor {
        if let Some(found) = self
            .shown
            .iter()
            .find(|shown| shown.placed && (shown.placer, shown.child) == (placer, child))
        {
            return match (found.hosted(), &*found.editor.showing.borrow()) {
                (Some((app, editor)), _) => PlacedEditor::Open(app, editor),
                (None, Showing::Opening) => PlacedEditor::Opening,
                (None, _) => PlacedEditor::Failed,
            };
        }
        if let Some((.., app, editor)) = self
            .released
            .iter()
            .find(|(held, id, ..)| (*held, *id) == (placer, child))
        {
            return PlacedEditor::Open(app.clone(), *editor);
        }
        self.shown
            .iter()
            .map(|shown| shown.editor.nested.borrow().child_of(placer, child))
            .find(|found| !matches!(found, PlacedEditor::Unplaced))
            .unwrap_or(PlacedEditor::Unplaced)
    }

    /// The editors the root's command palette lists outward from `editor`: it, then the editor
    /// placing it, and so on to the one these children are placed in, each with the handle of
    /// the app running it, its name, as its place says it (`ChildContent::Block`'s app) or as
    /// `outermost` names the last, and for each placer the view of it that places the editor
    /// before, whose actions its palette lists first, as be-host's lists the placing view's.
    pub fn editors_around(
        &self,
        instance: u64,
        editor: EditorInstanceId,
        outermost: &str,
        outermost_block: Option<Uuid>,
    ) -> Vec<Around> {
        let mut around = vec![(instance, editor, None)];
        let placers = self.placers_of(editor).into_iter();
        around.extend(placers.map(|(app, placer, view)| (app, placer, Some(view))));
        let last = around.len() - 1;
        around
            .into_iter()
            .enumerate()
            .map(|(at, (app, editor, placing))| Around {
                app,
                editor,
                name: match at == last {
                    true => outermost.to_owned(),
                    false => self.name_of(editor).unwrap_or_default(),
                },
                block: match at == last {
                    true => outermost_block,
                    false => self.block_of(editor),
                },
                placing,
            })
            .collect()
    }

    /// The editors that take their chords ahead of the focus (`Embedding::intercept_for`), the
    /// session `hosted` last: those placing `focused`, the editor that has the keyboard; or, while
    /// the root's dock or nothing has it, the editor whose view the dock's tab `front` is and those
    /// placing it.
    pub fn interceptors(
        &self,
        hosted: &Hosted,
        focused: Option<EditorInstanceId>,
        front: Option<be_sdk_api::DockTabPath>,
    ) -> Vec<(u64, EditorInstanceId)> {
        let mut editors = Vec::new();
        let from = focused.or_else(|| {
            let (app, view) = self.docks.outermost_view(front?)?;
            editors.push((app.parse().ok()?, view.instance));
            Some(view.instance)
        });
        let placers = from.map(|from| self.placers_of(from)).unwrap_or_default();
        editors.extend(placers.into_iter().map(|(app, placer, _)| (app, placer)));
        let session = (hosted.app.instance(), hosted.editor);
        editors.retain(|editor| *editor != session);
        editors.push(session);
        editors
    }

    /// The editors placing `editor`, outward, each with the handle of its app and the view of it
    /// the one before is placed in.
    fn placers_of(&self, editor: EditorInstanceId) -> Vec<(u64, EditorInstanceId, ViewId)> {
        let mut placers: Vec<(u64, EditorInstanceId, ViewId)> = Vec::new();
        let mut from = editor;
        while let Some(placer) = self.opener_of(from) {
            if placer.1 == editor || placers.iter().any(|(_, held, _)| *held == placer.1) {
                break;
            }
            from = placer.1;
            placers.push(placer);
        }
        placers
    }

    /// The editor that placed the child showing `editor`, any number of levels deep, with the
    /// handle of its app: placed now or kept by the dock that hosts it, whose tab shows it (a
    /// canvas joined to the workspace's dock is the workspace's still).
    fn opener_of(&self, editor: EditorInstanceId) -> Option<(u64, EditorInstanceId, ViewId)> {
        let opened = self
            .shown
            .iter()
            .find(|child| child.hosted().is_some_and(|(_, shown)| shown == editor));
        if let Some(child) = opened {
            return Some((self.instance, child.placer, child.view));
        }
        self.shown
            .iter()
            .find_map(|child| child.editor.nested.borrow().opener_of(editor))
    }

    /// The name of the app running the editor `editor` a place shows, any number of levels
    /// deep.
    fn name_of(&self, editor: EditorInstanceId) -> Option<String> {
        self.shown.iter().find_map(|child| {
            match &*child.editor.showing.borrow() {
                Showing::Shown { hosted, .. } if hosted.editor == editor => {
                    return Some(hosted.name.clone());
                }
                _ => {}
            }
            child.editor.nested.borrow().name_of(editor)
        })
    }

    /// The block the editor `editor` a place shows edits, any number of levels deep.
    pub fn block_of(&self, editor: EditorInstanceId) -> Option<Uuid> {
        self.shown.iter().find_map(|child| {
            if child.hosted().is_some_and(|(_, shown)| shown == editor) {
                return child.block;
            }
            child.editor.nested.borrow().block_of(editor)
        })
    }

    /// Whether `editor` shows, and so may place children.
    fn places(&self, editor: EditorInstanceId) -> bool {
        self.placers.iter().any(|(_, held, _)| *held == editor) || self.placer_of(editor).is_some()
    }

    /// The place that shows the editor `editor`, any number of levels deep, as the handle of
    /// its placer's app, its placer and its id there.
    fn placer_of(&self, editor: EditorInstanceId) -> Option<(u64, EditorInstanceId, ChildId)> {
        let shows = |child: &&Child| {
            child.placed && child.hosted().is_some_and(|(_, shown)| shown == editor)
        };
        let place = self.shown.iter().find(shows);
        if let Some(child) = place {
            return Some((self.instance, child.placer, child.child));
        }
        self.shown
            .iter()
            .find_map(|child| child.editor.nested.borrow().placer_of(editor))
    }

    /// Runs a command of what the editor `placer` placed, which it shows the menu of: of the
    /// editor drawing its child's frame (`chrome_owner`), or of the editor whose view a tab of its
    /// dock is.
    fn run_action_of(
        &self,
        apps: &[Embedded],
        placer: EditorInstanceId,
        ActionRun { of, id, anchor }: ActionRun,
        docks: &Docks,
    ) {
        match of {
            ActionOf::Child(child) => {
                let Some(placed) = self.editor_of(placer, child) else {
                    return;
                };
                let owner = chrome_owner(&placed);
                if let Some((app, instance)) = owner.hosted() {
                    let view = menu_view(&owner);
                    app.pick_menu(ViewRef { instance, view }, id, anchor);
                }
            }
            ActionOf::DockTab(tab) => {
                let Some((key, view)) = docks.tab_view(placer, tab) else {
                    return;
                };
                if let Some(app) = apps.iter().find(|app| app_key(app.instance()) == key) {
                    app.pick_menu(view, id, anchor);
                }
            }
        }
    }

    /// Runs the command `id` the person picked from the menu of the tab `tab` of the root's dock,
    /// by the control at `anchor` if one, `parent` running the session's editor.
    pub fn pick_docked(
        &self,
        parent: &Embedded,
        tab: be_sdk_api::DockTabPath,
        id: String,
        anchor: Option<Rect>,
    ) {
        let Some((key, view)) = self.docks.outermost_view(tab) else {
            return;
        };
        let apps = self.every_app(parent);
        if let Some(app) = apps.iter().find(|app| app_key(app.instance()) == key) {
            app.pick_menu(view, id, anchor);
        }
    }

    /// The editor `placer` placed as `child`, any number of levels deep.
    fn editor_of(&self, placer: EditorInstanceId, child: ChildId) -> Option<Rc<Editor>> {
        self.shown.iter().find_map(
            |shown| match (shown.placer, shown.child) == (placer, child) {
                true => Some(Rc::clone(&shown.editor)),
                false => shown.editor.nested.borrow().editor_of(placer, child),
            },
        )
    }

    /// Gives back the frame the editor `editor` takes over wherever it does, as Escape in its
    /// placer does (`revoke`): from every child of that view that could take it, so it goes to
    /// none of its siblings.
    fn leave_frame(&mut self, editor: EditorInstanceId) {
        changed();
        let left: Vec<(EditorInstanceId, ViewId)> = self
            .shown
            .iter()
            .filter(|child| {
                child.framing && child.hosted().is_some_and(|(_, shown)| shown == editor)
            })
            .map(|child| (child.placer, child.view))
            .collect();
        for (placer, view) in left {
            for child in &self.shown {
                if (child.placer, child.view) == (placer, view) && could_frame(&child.placement) {
                    self.frame_revoked.insert(
                        (child.placer, child.view, child.child),
                        child.placement.mode,
                    );
                }
            }
        }
        for child in &self.shown {
            child.editor.nested.borrow_mut().leave_frame(editor);
        }
    }

    /// The editor of the child the path `via` leads to from `editor`'s children, through each
    /// one's own: the editor owning a body of a joined dock.
    fn owner(&self, editor: EditorInstanceId, via: &[ChildId]) -> Option<Rc<Editor>> {
        let (first, rest) = via.split_first()?;
        let child = self
            .shown
            .iter()
            .find(|child| child.placer == editor && child.child == *first)?;
        if rest.is_empty() {
            return Some(Rc::clone(&child.editor));
        }
        let (_, inner) = child.hosted()?;
        child.editor.nested.borrow().owner(inner, rest)
    }

    /// Forgets that a child, or its placer's frame, was taken back once it is no longer placed as
    /// it was then: other than active or live, or entered anew (`ChildMode::Active`'s serial).
    fn forget_revoked(&mut self) {
        let shown = &self.shown;
        let placed = |editor: &EditorInstanceId, view: &ViewId, id: &ChildId, mode: ChildMode| {
            shown.iter().any(|child| {
                (child.placer, child.view, child.child) == (*editor, *view, *id)
                    && child.placed
                    && child.placement.mode == mode
            })
        };
        for revoked in [&mut self.revoked, &mut self.frame_revoked] {
            revoked.retain(|(editor, view, id), mode| placed(editor, view, id, *mode));
        }
    }

    /// Takes the asks the placements just settled carry, `asking`: for each editor, its highest
    /// serial and the child that carries it. One above every serial acted on for that editor is
    /// a new ask, in place of the one it made before.
    fn hear_asks(&mut self, asking: HashMap<EditorInstanceId, (u64, ChildId)>) {
        for (editor, (serial, child)) in asking {
            let acted = self.asked.entry(editor).or_default();
            if serial <= *acted {
                continue;
            }
            *acted = serial;
            // A new ask is the editor's own, which the one standing again for it (`restood`)
            // must not end with it.
            if self.restood.is_some_and(|restood| restood.editor == editor) {
                self.restood = None;
            }
            self.asks.retain(|ask| ask.editor != editor);
            self.asks.push(Ask {
                editor,
                child,
                new: true,
            });
        }
    }

    /// Tells the host how each view's children are where that changed since it was told last,
    /// and that a view it was told of placed none once it places none.
    fn tell(&mut self, mut views: HashMap<(EditorInstanceId, ViewId), Vec<ShownChild>>) {
        for view in self.told.keys() {
            views.entry(*view).or_default();
        }
        for ((editor, view), children) in views {
            if self.told.get(&(editor, view)) == Some(&children) {
                continue;
            }
            let told = crate::stack::reached(|stack| {
                stack.show_children(self.instance, editor.0, view.0, children.clone())
            });
            be_wasm_ops::guest::spawn(async move {
                // A host that stopped answering stops the root too.
                let _ = told.await;
            });
            match children.is_empty() {
                true => self.told.remove(&(editor, view)),
                false => self.told.insert((editor, view), children),
            };
        }
    }

    /// Takes back active children: a pointer's press anywhere but in the child (in its placer's
    /// view or outside it, on the root's own surfaces too). An Escape the child leaves to its
    /// placer takes nothing back: the keyboard stays where it is. Each leaves the input to its
    /// placer, which hears it is no longer active with the next `settle`. A child taking its
    /// placer's frame over gives it back on such a press, or Escape in its placer's view, and
    /// so does every child of that view that could take it, as be-host's
    /// `revoke_frame_child` does, so the frame goes to none of its siblings. Their own
    /// children's likewise. A press also ends an ask still waiting for a body the docks do not
    /// show yet, and the handing on of the keyboard by a view nothing fills yet.
    pub fn revoke(&mut self, pressed: &[Pressed]) {
        if pressed.is_empty() {
            return;
        }
        let mut frames_back = Vec::new();
        for child in &self.shown {
            let active = matches!(child.placement.mode, ChildMode::Active(_))
                && child.takes_input(&self.revoked);
            if !active && !child.framing {
                continue;
            }
            let placer = self
                .placers
                .iter()
                .find(|(_, editor, view)| (*editor, *view) == (child.placer, child.view))
                .map(|(layer, ..)| *layer);
            let outside = pressed
                .iter()
                .any(|press| !press.escape && !child.holds(press.layer));
            let escaped = pressed
                .iter()
                .any(|press| press.escape && Some(press.layer) == placer);
            if outside
                && active
                && (self.revoked)
                    .insert(
                        (child.placer, child.view, child.child),
                        child.placement.mode,
                    )
                    .is_none()
            {
                changed();
            }
            if (outside || escaped) && child.framing {
                frames_back.push((child.placer, child.view));
            }
        }
        for (editor, view) in frames_back {
            for child in &self.shown {
                if (child.placer, child.view) == (editor, view)
                    && could_frame(&child.placement)
                    && (self.frame_revoked)
                        .insert(
                            (child.placer, child.view, child.child),
                            child.placement.mode,
                        )
                        .is_none()
                {
                    changed();
                }
            }
        }
        // A press decides where the keyboard goes: an ask still waiting for its child (a tab's
        // body the docks do not show yet) gives way to it.
        if pressed.iter().any(|press| !press.escape) {
            let mut asks = std::mem::take(&mut self.asks);
            asks.retain(|ask| !self.unresolved(ask.editor, ask.child));
            self.asks = asks;
            self.handing = None;
        }
        for child in &self.shown {
            child.editor.nested.borrow_mut().revoke(pressed);
        }
    }

    /// Withdraws the chrome of each of `screens`, the screens `app` (the app these are the
    /// children of) is asked for, that a child of these takes the frame of: the child holds it.
    pub fn withdraw_chrome(&self, app: &Embedded, screens: &mut [ScreenRequest]) {
        let taking = self.framing_in(app, &app.placed(), screens);
        for screen in screens {
            let taken = taking
                .iter()
                .any(|(editor, view, ..)| (*editor, *view) == (screen.instance, screen.view));
            if let Some(frame) = screen.frame.as_mut().filter(|_| taken) {
                frame.chrome = FrameChrome::Held;
            }
        }
    }

    /// Whether the child `id` that `editor` placed in its view `view` shows its screen, which
    /// draws the frame it takes over: not one still opening, one that failed or one refused.
    fn shows_frame(&self, editor: EditorInstanceId, view: ViewId, id: ChildId) -> bool {
        self.shown.iter().any(|child| {
            (child.placer, child.view, child.child) == (editor, view, id) && child.shows_frame()
        })
    }

    /// `framing` for these children of `app`, placed as `placed` in the views `requests` asks
    /// for: in each editor's content view, as `app` reports it, a child that shows.
    fn framing_in(
        &self,
        app: &Embedded,
        placed: &[ChildPlacements],
        requests: &[ScreenRequest],
    ) -> Vec<(EditorInstanceId, ViewId, ChildId, Uuid)> {
        let content = |editor: EditorInstanceId| {
            content_view(editor, requests, &|screen| app.content(screen).is_some())
        };
        let shows = |editor, view, id| self.shows_frame(editor, view, id);
        framing(
            placed,
            requests,
            &Framing {
                frame_revoked: &self.frame_revoked,
                revoked: &self.revoked,
                content: &content,
                shows: &shows,
            },
        )
    }

    /// Moves the keyboard where an ask says, with the keyboard now in the layer `focused` and
    /// the layers just drawn told by `drawn`, and whether a popover or other keyboard-taking
    /// layer of an editor's is open told by `traps`. An ask is acted on only while the keyboard is
    /// within its editor's views and the children they show (or nowhere, as one the ask took
    /// out leaves it), so it never takes the keyboard from elsewhere, and ends while one of its
    /// editor's layers traps it, as under be-host. A child that shows (its
    /// app runs and its layer is drawn) takes the keyboard at once. One that does not yet takes
    /// it once it does, while nothing else took it meanwhile; the keyboard leaves its placer's
    /// own screen at the settle that carries the ask (`KeyboardMove::Out`), and one in another of
    /// the editor's children stays there until then. An ask ends once acted on, or when its
    /// child goes, could not be shown, or is of a kind the root shows nothing of. The first move
    /// asked wins, its own children's after its own.
    ///
    /// A view an ask moves the keyboard into hands it on to the child that fills it, as be-host
    /// does (`filling_child` in its `app_view.rs`): its editor asks that child take it, as if
    /// it had (`Children::hand_on`): one drawn takes it at once, so that what the keyboard's move
    /// then opens (a picker, picked in the tab's menu) finds it there (a workspace's Files tab whose
    /// view is Files alone gives Files the keyboard). A view with no such child yet hands it on
    /// once one is placed, while it still holds the keyboard.
    pub fn keyboard(
        &mut self,
        traps: &dyn Fn(EditorInstanceId) -> bool,
        focused: Option<LayerId>,
        drawn: &dyn Fn(LayerId) -> bool,
    ) -> Option<KeyboardMove> {
        let mut moved = self
            .docked_keyboard(focused, drawn)
            .or_else(|| self.keyboard_at(traps, focused, drawn));
        match moved {
            Some(KeyboardMove::Into(layer)) => self.handing = Some(layer),
            Some(KeyboardMove::Out) => self.handing = None,
            None if self.handing != focused => self.handing = None,
            None => {}
        }
        while let Some(layer) = self.handing {
            match self.hand_on(layer, traps) {
                HandOn::Waits => break,
                _ => self.handing = None,
            }
            if let Some(KeyboardMove::Into(within)) = self.keyboard_at(traps, Some(layer), drawn)
                && within != layer
            {
                moved = Some(KeyboardMove::Into(within));
                self.handing = Some(within);
            }
        }
        moved
    }

    /// The keyboard went somewhere: the ask standing again as it had gone (`restood`) ends.
    fn end_restood(&mut self) {
        if let Some(restood) = self.restood.take() {
            self.asks
                .retain(|held| (held.editor, held.child) != (restood.editor, restood.child));
        }
    }

    /// At the level of these children and those below it, the move an ask makes (`keyboard`).
    fn keyboard_at(
        &mut self,
        traps: &dyn Fn(EditorInstanceId) -> bool,
        focused: Option<LayerId>,
        drawn: &dyn Fn(LayerId) -> bool,
    ) -> Option<KeyboardMove> {
        let mut moved = None;
        if focused.is_some() {
            self.end_restood();
        }
        // A child shows its content in another layer once it lays out anew (a text whose dock
        // joined its placer's moves it from its main view to its tab's body): the keyboard it
        // was given went with the layer that went, so the ask stands again, for the layer that
        // shows the child now, unless the editor asked anew meanwhile.
        if let Some((ask, layer)) = self.given
            && focused != Some(layer)
        {
            self.given = None;
            if focused.is_none()
                && !drawn(layer)
                && !self.asks.iter().any(|held| held.editor == ask.editor)
            {
                self.asks.push(ask);
                self.restood = Some(ask);
            }
        }
        for mut ask in std::mem::take(&mut self.asks) {
            let new = std::mem::replace(&mut ask.new, false);
            if focused.is_some_and(|focused| !self.within(ask.editor, focused)) {
                continue;
            }
            // A popover or other keyboard-taking layer of the editor's (a menu a press on its
            // chrome opened, which also gave the press's tab its child the keyboard) holds the
            // keyboard, as under be-host, where it opens after: its child's ask ends rather than
            // take the keyboard from under it.
            if traps(ask.editor) {
                continue;
            }
            // A host panel the root draws, or a program window, takes it in the layer of its own
            // surface, once drawn. Until then the ask waits, and the keyboard stays where it is
            // rather than leaving the placer's screen (`KeyboardMove::Out`): it shows at the next
            // frame, where a child's app may take long to start.
            if let Some(surface) = self.surface_layer(ask.editor, ask.child) {
                match surface.filter(|layer| drawn(*layer)) {
                    Some(layer) => moved = moved.or(Some(KeyboardMove::Into(layer))),
                    None => self.asks.push(ask),
                }
                continue;
            }
            // The body of a joined dock's tab (a text's own tab in the workspace's dock) takes it
            // in the layer of the view of the owning editor's that shows there, once drawn.
            if let Some(body) = self
                .bodies
                .iter()
                .find(|body| !body.stands && body.editor == ask.editor && body.body == ask.child)
                .cloned()
            {
                if focused.is_some_and(|focused| self.owner_holds(&body, focused)) {
                    continue;
                }
                match self.body_layer(&body).filter(|layer| drawn(*layer)) {
                    Some(layer) => moved = moved.or(Some(KeyboardMove::Into(layer))),
                    None => self.asks.push(ask),
                }
                continue;
            }
            if self.unresolved(ask.editor, ask.child) {
                self.asks.push(ask);
                continue;
            }
            let Some(child) = self
                .shown
                .iter()
                .find(|child| child.placer == ask.editor && child.child == ask.child)
            else {
                continue;
            };
            if matches!(&*child.editor.showing.borrow(), Showing::Failed(_)) {
                continue;
            }
            match child
                .content_layer()
                .filter(|layer| child.up && drawn(*layer))
            {
                Some(layer) => {
                    if moved.is_none() {
                        moved = Some(KeyboardMove::Into(layer));
                        self.given = Some((ask, layer));
                        self.restood = None;
                    }
                    continue;
                }
                None => self.asks.push(ask),
            }
            let in_placer = focused.is_some_and(|focused| {
                self.placers
                    .iter()
                    .any(|(layer, editor, _)| *editor == ask.editor && *layer == focused)
            });
            if new && in_placer {
                moved = moved.or(Some(KeyboardMove::Out));
            }
        }
        for child in &self.shown {
            let app = child.hosted().map(|(app, _)| app);
            let inner = child.editor.nested.borrow_mut().keyboard_at(
                &|editor| app.as_ref().is_some_and(|app| app.traps_keyboard(editor)),
                focused,
                drawn,
            );
            moved = moved.or(inner);
        }
        moved
    }

    /// Makes the editor whose view `layer` shows, at whichever level that is, ask that the child
    /// filling that view take the keyboard (`filling`), as its own ask would: not while an ask
    /// of the editor's own waits, which wins, and not yet while a popover of its is there, as a
    /// picker's sheet still on its way out once what was picked opened.
    fn hand_on(&mut self, layer: LayerId, traps: &dyn Fn(EditorInstanceId) -> bool) -> HandOn {
        let Some(&(_, editor, view)) = self.placers.iter().find(|(placer, ..)| *placer == layer)
        else {
            return self
                .shown
                .iter()
                .map(|child| {
                    let app = child.hosted().map(|(app, _)| app);
                    let traps = |editor| app.as_ref().is_some_and(|app| app.traps_keyboard(editor));
                    child.editor.nested.borrow_mut().hand_on(layer, &traps)
                })
                .find(|handed| *handed != HandOn::Elsewhere)
                .unwrap_or(HandOn::Elsewhere);
        };
        if self.asks.iter().any(|ask| ask.editor == editor) {
            return HandOn::Ends;
        }
        match self.filling(layer) {
            Some(_) if traps(editor) => HandOn::Waits,
            Some((editor, child)) => {
                self.asks.push(Ask {
                    editor,
                    child,
                    new: true,
                });
                HandOn::Ends
            }
            // Settled with nothing filling it: there is nothing to hand it on to. A body of the
            // root's dock waits on, as a block opened in it does not show at once, and its app
            // hears of no keyboard given to the tab.
            None if !self.is_docked(layer)
                && self.placing.contains(&(editor, view))
                && !self
                    .waiting_bodies()
                    .any(|(placer, shows, _)| (placer, shows) == (editor, view)) =>
            {
                HandOn::Ends
            }
            None => HandOn::Waits,
        }
    }

    /// The layer of the view of the owning editor's that shows in `body`.
    fn body_layer(&self, body: &TabAsk) -> Option<LayerId> {
        let owner = self.owner(body.editor, &body.via)?;
        let (app, _) = owner.hosted()?;
        let tabs = owner.tabs.borrow();
        let tab = tabs.iter().find(|tab| tab.tab == body.tab)?;
        Some(app.layer_id(tab.screen))
    }

    /// Whether `body`, which `editor` places, is one the docks do not show yet.
    fn unresolved(&self, editor: EditorInstanceId, body: ChildId) -> bool {
        self.waiting_bodies()
            .any(|(placer, _, child)| (placer, child) == (editor, body))
    }

    /// The bodies the docks do not show yet: those of `unresolved_bodies`, and those about to.
    fn waiting_bodies(&self) -> impl Iterator<Item = (EditorInstanceId, ViewId, ChildId)> {
        let soon = self.bodies.iter().filter(|body| body.stands);
        let soon = soon.map(|body| (body.editor, body.view, body.body));
        self.unresolved_bodies.iter().copied().chain(soon)
    }

    /// Whether what `layer`, one of these children's editors' views, shows is a child that fills
    /// it.
    pub fn is_filled(&self, layer: LayerId) -> bool {
        self.filling(layer).is_some()
    }

    /// Of the view `layer` shows, if one of these children's editors': the child that fills it,
    /// as be-host finds it (`filling_child`): the one child placed live with a frame of its own, or
    /// the one body of its joined dock's (a text's tab in the workspace's dock), host panel or
    /// program's window, showing over at least four fifths of the view.
    fn filling(&self, layer: LayerId) -> Option<(EditorInstanceId, ChildId)> {
        let (_, editor, view) = *self.placers.iter().find(|(placer, ..)| *placer == layer)?;
        let size = self
            .requests
            .iter()
            .find(|screen| (screen.instance, screen.view) == (editor, view))?
            .metrics
            .logical;
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(size.x, size.y));
        let children = self
            .shown
            .iter()
            .filter(|child| {
                (child.placer, child.view) == (editor, view)
                    && child.placed
                    && child.placement.own_frame
            })
            .map(|child| (child.child, &child.placement));
        let bodies = self
            .bodies
            .iter()
            .filter(|body| !body.stands && (body.editor, body.view) == (editor, view))
            .map(|body| (body.body, &body.placement));
        let placed_here = |place: &PanelPlace| (place.editor, place.view) == (editor, view);
        let panels = self
            .panels
            .iter()
            .filter(|(place, ..)| placed_here(place))
            .map(|(place, placement, _)| (place.child, placement));
        let windows = self
            .windows
            .iter()
            .filter(|(place, _)| (place.editor, place.view) == (editor, view))
            .map(|(_, placement)| (placement.child, placement));
        let live: Vec<_> = children
            .chain(bodies)
            .chain(panels)
            .chain(windows)
            .filter(|(_, placement)| placement.mode == ChildMode::Live)
            .collect();
        let [(child, placement)] = live[..] else {
            return None;
        };
        let area = |rect: Rect| rect.width() * rect.height();
        let shown = placement.clip.intersect(whole);
        (area(shown) >= area(whole) * 0.8).then_some((editor, child))
    }

    /// Whether the layer `layer` shows one of `editor`'s views or a child it placed, any number
    /// of levels deep.
    fn within(&self, editor: EditorInstanceId, layer: LayerId) -> bool {
        self.placers
            .iter()
            .any(|(placer, shows, _)| *shows == editor && *placer == layer)
            || self
                .surface_of(layer)
                .is_some_and(|(placer, ..)| placer == editor)
            || self
                .shown
                .iter()
                .any(|child| child.placer == editor && child.holds(layer))
    }

    /// Whether `layer` is within the editor that owns the joined dock `body` is of: one of its
    /// views, or a child it places, which a press on it gave the keyboard. The keyboard stays
    /// there while the tab is asked to take it: that editor moves it on itself.
    fn owner_holds(&self, body: &TabAsk, layer: LayerId) -> bool {
        self.owner(body.editor, &body.via).is_some_and(|owner| {
            owner.tab_layers().contains(&layer) || owner.nested.borrow().holds(layer)
        })
    }

    /// Whether `layer` shows a view of the app these are the children of, or of a child of it.
    fn holds(&self, layer: LayerId) -> bool {
        self.placers.iter().any(|(placer, ..)| *placer == layer)
            || self.surface_of(layer).is_some()
            || self.shown.iter().any(|child| child.holds(layer))
    }

    /// The layer of the host panel or the program window `editor` placed as `child`, at this
    /// level: of a panel, that of the root's surface showing it, once handed one
    /// (`show_panels`). None for a child that is neither.
    fn surface_layer(&self, editor: EditorInstanceId, child: ChildId) -> Option<Option<LayerId>> {
        let panel = self.panels.iter().map(|(place, _, shown)| {
            (
                (place.editor, place.child),
                shown.as_ref().map(|shown| shown.id),
            )
        });
        let window = self
            .windows
            .iter()
            .map(|(place, placement)| ((place.editor, placement.child), Some(place.layer())));
        panel
            .chain(window)
            .find_map(|(at, layer)| (at == (editor, child)).then_some(layer))
    }

    /// The host panel or program's window at this level that `layer` shows: its placer, its view
    /// and its id there.
    fn surface_of(&self, layer: LayerId) -> Option<(EditorInstanceId, ViewId, ChildId)> {
        let mut panels = self.panels.iter();
        let panel = panels
            .find(|(.., shown)| shown.as_ref().is_some_and(|shown| shown.id == layer))
            .map(|(place, ..)| place.key());
        let mut windows = self.windows.iter();
        let window = windows
            .find(|(place, _)| place.shows(layer))
            .map(|(place, placement)| (place.editor, place.view, placement.child));
        panel.or(window)
    }

    /// The children the keyboard went into when it went to the layer `layer`: for each placer
    /// from the innermost out, the handle of its app, the editor and the child of it that holds
    /// the layer. Empty for a layer that shows none of these children.
    pub fn focused_into(&self, layer: LayerId) -> Vec<(u64, EditorInstanceId, ChildId)> {
        if let Some((editor, _, child)) = self.surface_of(layer) {
            return vec![(self.instance, editor, child)];
        }
        for child in &self.shown {
            let mut into = match child.shows(layer) {
                true => Vec::new(),
                false => child.editor.nested.borrow().focused_into(layer),
            };
            if child.shows(layer) || !into.is_empty() {
                into.push((self.instance, child.placer, child.child));
                return into;
            }
        }
        Vec::new()
    }

    /// The blocks whose editor runs where they are placed, not as a preview, any number of
    /// levels deep.
    fn live_blocks(&self, live: &mut HashSet<Uuid>) {
        for child in &self.shown {
            if !child.previewed()
                && child.hosted().is_some()
                && let Some(block) = child.block
            {
                live.insert(block);
            }
            child.editor.nested.borrow().live_blocks(live);
        }
    }

    /// Whether a child's editor is still being opened, any number of levels deep: its host has
    /// yet to open it, or the root to embed its app, so the root owes its host the frame that
    /// shows it (a host waiting for its root to settle waits for it). Once its app runs, the
    /// app's own pacing says what it owes.
    pub fn opening(&self) -> bool {
        self.shown.iter().any(|child| {
            let opening = matches!(
                &*child.editor.showing.borrow(),
                Showing::Opening
                    | Showing::Shown {
                        embedded: false,
                        ..
                    }
            );
            (opening && !thumbnails::kept(&child.editor)) || child.editor.nested.borrow().opening()
        })
    }

    /// Lets go of every child, as when their placer goes: each one's editor closes, and each app
    /// once it runs no editor.
    pub fn release(&mut self, embedding: &mut Embedding) {
        changed();
        self.release_in(embedding, None);
        pictures::told();
        self.docks = Docks::default();
        let _ = sweep_apps(embedding);
    }

    /// Lets go of the place showing the editor `editor` in the app the root runs as `instance`,
    /// any number of levels deep, as the stack asked (`stack::relay_editor_asks`: the shell or its
    /// placer closed it): its editor closes, and its app once it runs no editor. Answers whether
    /// one did.
    pub fn let_go_of(
        &mut self,
        instance: u64,
        editor: EditorInstanceId,
        embedding: &mut Embedding,
    ) -> bool {
        let mut docks = std::mem::take(&mut self.docks);
        let found = self.let_go_in(instance, editor, embedding, Some(&mut docks));
        self.docks = docks;
        if found {
            let _ = sweep_apps(embedding);
        }
        found
    }

    fn let_go_in(
        &mut self,
        instance: u64,
        editor: EditorInstanceId,
        embedding: &mut Embedding,
        mut docks: Option<&mut Docks>,
    ) -> bool {
        let shows = |child: &Child| {
            child
                .editor
                .hosted()
                .is_some_and(|(app, opened)| app.instance() == instance && opened == editor)
        };
        if let Some(at) = self.shown.iter().position(shows) {
            let child = self.shown.remove(at);
            // As a child gone from its placer's layout: what the placer commits of it still
            // reaches its editor (`released`).
            if let Some((app, opened)) = child.editor.hosted() {
                self.released.push((child.placer, child.child, app, opened));
            }
            release(&child, embedding, docks);
            changed();
            return true;
        }
        self.shown.iter().any(|child| {
            child.editor.nested.borrow_mut().let_go_in(
                instance,
                editor,
                embedding,
                docks.as_deref_mut(),
            )
        })
    }

    /// `release`, forgetting the docks of every editor let go of, when `docks` holds them.
    fn release_in(&mut self, embedding: &mut Embedding, mut docks: Option<&mut Docks>) {
        for child in std::mem::take(&mut self.shown) {
            release(&child, embedding, docks.as_deref_mut());
        }
        self.told.clear();
        self.asks.clear();
        self.asked.clear();
        self.bodies.clear();
        self.unresolved_bodies.clear();
    }

    /// The pan-and-zoom editors of every child shown in its place, any number of levels deep:
    /// what they ask of a camera goes to the camera of the editor placing them, as be-host's
    /// `CameraOwner` sends it.
    pub(crate) fn placed_editors(&self) -> Vec<PlacedPanner> {
        let mut placed = Vec::new();
        for child in &self.shown {
            // Its layer as this settle shows it: `layer` is caught up only once it is told.
            let (Some((app, editor)), Some(layer)) = (child.hosted(), child.shown_layer()) else {
                continue;
            };
            if !child.previewed()
                && child.editor.pans()
                && let Some(request) = child.request()
            {
                placed.push(PlacedPanner {
                    instance: app.instance(),
                    editor,
                    layer,
                    raster: request.metrics.raster,
                    pan: child.editor.pan_mode(),
                });
            }
            placed.extend(child.editor.nested.borrow().placed_editors());
        }
        placed
    }

    /// The screens of the children that take input where they are placed, any number of levels deep,
    /// each before those of its own children. Those children's placer is `framed`: the editor the
    /// camera is of, or one that holds its frame.
    pub(crate) fn taking_screens(&self, framed: bool) -> Vec<TakingScreen> {
        let mut screens = Vec::new();
        for child in self.shown.iter().filter(|child| child.took) {
            let Some((app, editor)) = child.hosted() else {
                continue;
            };
            let framed = framed && child.framing;
            let tabs = child.editor.tabs.borrow();
            let views = || tabs.iter().map(|tab| (tab.screen, child.raster));
            // As its own camera takes the view that holds its content: a joined dock's tab, else
            // its main view.
            let content = views().find(|(screen, _)| app.content(*screen).is_some());
            let main = child.screen(editor);
            let raster = child.request().map(|request| request.metrics.raster);
            let content = content.map_or(main, |(screen, _)| screen);
            let all = views().chain([(main, raster.unwrap_or(child.raster))]);
            screens.extend(all.map(|(screen, raster)| TakingScreen {
                layer: app.layer_id(screen),
                raster,
                tapped: framed && screen == content,
                drawn_on: app.drawn_on(screen),
            }));
            screens.extend(child.editor.nested.borrow().taking_screens(framed));
        }
        screens
    }

    /// The layers every child shown shows on, any number of levels deep, as the settle under
    /// way shows them (`Child::shown_layer`, since `Child::layer` is caught up only once told):
    /// the gestures over them move the camera of the editor placing them.
    pub(crate) fn covered_layers(&self) -> Vec<LayerId> {
        let mut layers = Vec::new();
        for child in &self.shown {
            let Some((app, editor)) = child.hosted() else {
                continue;
            };
            if let (Some(_), Some(layer)) = (
                app.layer(child.screen(editor), pos2(0.0, 0.0)),
                child.shown_layer(),
            ) {
                layers.push(layer);
            }
            for tab in child.editor.tabs.borrow().iter() {
                if app.layer(tab.screen, pos2(0.0, 0.0)).is_some() {
                    layers.push(app.layer_id(tab.screen));
                }
            }
            layers.extend(child.editor.nested.borrow().covered_layers());
        }
        layers
    }

    /// The apps of every child shown, any number of levels deep, each with every screen it
    /// painted and the id of the layer showing it: what the root's paintings carry.
    pub fn screens(&self) -> Vec<(Embedded, ScreenId, LayerId)> {
        let mut screens = Vec::new();
        for child in &self.shown {
            let Some((app, editor)) = child.hosted() else {
                continue;
            };
            // A preview has no layer: its placer's painting holds its picture (`pictures`).
            if child.previewed() {
                continue;
            }
            let screen = child.screen(editor);
            if let (Some(_), Some(layer)) = (app.layer(screen, pos2(0.0, 0.0)), child.layer) {
                screens.push((app.clone(), screen, layer));
            }
            for tab in child.editor.tabs.borrow().iter() {
                if let Some(layer) = app.layer(tab.screen, pos2(0.0, 0.0)) {
                    screens.push((app.clone(), tab.screen, layer.id));
                }
            }
            // The windows it opened, which the root floats (`window_layers`).
            for (request, layer) in app.window_layers() {
                if request.instance == editor {
                    screens.push((app.clone(), request.screen, layer.id));
                }
            }
            screens.extend(child.editor.nested.borrow().screens());
        }
        screens
    }

    /// The picture of every child shown as a preview, any number of levels deep, each with the
    /// app and screen that paint it: what the root's paintings put where a placer drew the image
    /// (beui-paint-format's `Painting::with_previews`).
    pub fn pictures(&self) -> Vec<(Embedded, ScreenId, u64)> {
        let mut pictures = Vec::new();
        for child in &self.shown {
            if let (Some((app, editor)), Some(picture)) = (child.hosted(), child.picture()) {
                pictures.push((app, preview_screen_of(editor), picture.image));
            }
            pictures.extend(child.editor.nested.borrow().pictures());
        }
        pictures
    }

    /// The apps of every child shown, any number of levels deep, each once.
    pub fn apps(&self) -> Vec<Embedded> {
        let mut apps: Vec<Embedded> = Vec::new();
        for child in self.shown.iter() {
            let held = child
                .hosted()
                .map(|(app, _)| app)
                .into_iter()
                .chain(child.editor.nested.borrow().apps());
            for app in held {
                if !apps.iter().any(|known| known.instance() == app.instance()) {
                    apps.push(app);
                }
            }
        }
        apps
    }

    /// The host panels placed, any number of levels deep, which the root draws itself and shows
    /// through `show_panels`.
    pub fn panels(&self) -> Vec<PanelPlace> {
        let mut panels: Vec<PanelPlace> = self.panels.iter().map(|(place, ..)| *place).collect();
        for child in &self.shown {
            panels.extend(child.editor.nested.borrow().panels());
        }
        panels
    }

    /// Hands each host panel placed (`panels`), any number of levels deep, the layer of the
    /// root's own surface showing it, by its place (`PanelPlace::key`), its top left at its
    /// surface's origin, and what it says to its placer: what `layers` places where it is
    /// placed, and reports with the next `settle`. One handed none shows nothing.
    pub fn show_panels(
        &mut self,
        layers: &[((EditorInstanceId, ViewId, ChildId), Layer, PanelReport)],
    ) {
        let mut reports = HashMap::default();
        for (place, _, shown) in &mut self.panels {
            let handed = layers.iter().find(|(key, ..)| *key == place.key());
            let showing = handed.map(|(_, layer, _)| layer);
            if shown.as_ref() != showing {
                *shown = showing.cloned();
                changed();
            }
            if let Some((key, _, report)) = handed {
                reports.insert(*key, *report);
            }
        }
        if self.panel_reports != reports {
            self.panel_reports = reports;
            changed();
        }
        for child in &self.shown {
            child.editor.nested.borrow_mut().show_panels(layers);
        }
    }

    /// The layers showing the windows the editors of these children opened, which the root
    /// floats as the session's (`child_screen` asks them with windows), each with the children
    /// it places, then those the children of their views opened, any number of levels deep,
    /// bottom first within each app.
    pub fn window_layers(&self, layers: &mut Vec<Layer>, escaping: &mut Escaping) {
        for child in &self.shown {
            let Some((app, editor)) = child.hosted() else {
                continue;
            };
            let nested = child.editor.nested.borrow();
            for (request, layer) in app.window_layers() {
                if request.instance == editor {
                    let backdrop = app.backdrop(request.screen);
                    nested.layers(&request, app.lying(layer), backdrop, layers, escaping);
                }
            }
            nested.window_layers(layers, escaping);
        }
    }

    /// The layers showing the views `parent`'s editor `only` (every editor's of it with none)
    /// anchored outside their groups (menus, popovers, sheets), each with the children placed in
    /// it, and those the editors of its children anchored, any number of levels deep: over
    /// everything placed, in the order they opened across every app, as be-host stacks them.
    pub fn anchored_layers(
        &self,
        parent: &Embedded,
        only: Option<EditorInstanceId>,
        layers: &mut Vec<Layer>,
        escaping: &mut Escaping,
    ) {
        let mut hung = Vec::new();
        self.hung_layers(parent, only, &mut hung, escaping);
        hung.sort_by_key(|hung| hung.opened);
        for Hung { dims, shown, .. } in hung {
            layers.extend(dims.and_then(|dims| dims.layer(layers, &escaping.displays)));
            layers.extend(shown);
        }
    }

    /// `anchored_layers`, each view's apart.
    fn hung_layers(
        &self,
        parent: &Embedded,
        only: Option<EditorInstanceId>,
        hung: &mut Vec<Hung>,
        escaping: &mut Escaping,
    ) {
        for view in parent.anchored() {
            if only.is_none_or(|only| only == view.editor) {
                let mut layers = Vec::new();
                let inert = view
                    .hangs_from
                    .is_some_and(|from| escaping.inert.contains(&from));
                let backdrop = parent.backdrop(view.request.screen);
                self.layers(
                    &view.request,
                    parent.lying(view.layer),
                    backdrop,
                    &mut layers,
                    escaping,
                );
                for layer in layers.iter_mut().filter(|_| inert) {
                    layer.input.inert = true;
                    escaping.inert.insert(layer.id);
                }
                let from = match view.placement.anchor {
                    ViewAnchor::Edge(_) => None,
                    ViewAnchor::Rect(_) => view.hangs_from,
                };
                hung.push(Hung {
                    opened: view.opened,
                    dims: view.scrim.map(|scrim| Dims { scrim, from }),
                    shown: layers,
                });
            }
        }
        // What one placed out of sight opens is out of sight with it.
        let seen = |child: &&Child| child.framing || child.placement.opacity > 0.0;
        for child in self.shown.iter().filter(seen) {
            if let Some((app, editor)) = child.hosted() {
                child
                    .editor
                    .nested
                    .borrow()
                    .hung_layers(&app, Some(editor), hung, escaping);
            }
        }
    }

    /// The layers showing `screen` of the app these are the children of, with its children:
    /// those placed below it, then `layer`, the placer's own, hit where it was but where a child
    /// that takes input shows, then those placed above it and the child taking its frame over,
    /// all on the `slabs` it lies on (`Embedded::lying`), each of them in the order it placed them, whatever they show.
    /// Each child is clipped to what its placement shows of it within what shows of its placer,
    /// and shows its own children the same way. The bodies of joined docks the placer places
    /// show the views of the editors owning them there. Under a child below it that shows what is
    /// behind it, or is yet to draw, is `backdrop`, the color the placer's view is cleared to
    /// (`Embedded::backdrop`), not what is behind the placer.
    pub fn layers(
        &self,
        screen: &ScreenRequest,
        lying: (Layer, Vec<EffectSlab>),
        backdrop: Option<[u8; 4]>,
        layers: &mut Vec<Layer>,
        escaping: &mut Escaping,
    ) {
        self.stack(screen, Stack::lying(lying, backdrop), layers, escaping);
    }

    /// `layers`, of the placer that `stack` is of.
    fn stack(
        &self,
        screen: &ScreenRequest,
        mut stack: Stack,
        layers: &mut Vec<Layer>,
        escaping: &mut Escaping,
    ) {
        #[cfg(test)]
        visits::note(|visits| visits.layered += 1);
        let to_window = stack.to_window;
        let per_point = to_window.across().length();
        let shown = stack.shown;
        let placed_in = |editor: EditorInstanceId, view: ViewId| {
            (editor, view) == (screen.instance, screen.view)
        };
        let unstacked = Stacked::default();
        let stacked = |child: ChildId| {
            self.stacking
                .get(&(screen.instance, screen.view, child))
                .unwrap_or(&unstacked)
        };
        for child in &self.shown {
            // A preview is a picture its placer draws (`Child::picture`), not a layer.
            if !child.placed || !placed_in(child.placer, child.view) || child.previewed() {
                continue;
            }
            let Some((app, editor)) = child.hosted() else {
                continue;
            };
            let Some(request) = child.request() else {
                continue;
            };
            // One that presents shows over the whole window, over everything, not in its place
            // (`Escaping::presented`).
            if app.presents(editor) {
                let at = WINDOW.get().map_or(Pos2::ZERO, |(_, at)| at);
                if let Some(mut presented) = app.layer(main_screen(editor), at) {
                    presented.input = LayerInput {
                        hit: Area::Whole,
                        captures: true,
                        ..LayerInput::default()
                    };
                    let mut held = Vec::new();
                    child.editor.nested.borrow().layers(
                        &request,
                        app.lying(presented),
                        None,
                        &mut held,
                        escaping,
                    );
                    // A press in a presentation leaves the keyboard with the editor presenting,
                    // as be-host's presented views take no focus on a press: a clicked slide
                    // leaves its keys to the deck.
                    for layer in &mut held {
                        layer.input.focuses = false;
                    }
                    // Over it, the views it and its children anchored outside their groups (a
                    // tooltip, a menu), which a presentation shows too.
                    child.editor.nested.borrow().anchored_layers(
                        &app,
                        Some(editor),
                        &mut held,
                        escaping,
                    );
                    escaping.presented.extend(held);
                }
                continue;
            }
            let stacked = stacked(child.child);
            // Its place shows the backdrop its app clears its view to, not what lies under it,
            // until its app draws there: under its surface in the room it grew into, or alone
            // before its app first draws it (be-host's `Backdrop`). Where its app says none, its
            // placer's shows there.
            let backdrop = app.backdrop(child.screen(editor));
            if backdrop.is_none() && !child.framing && child.placement.layer == ChildLayer::Below {
                stack.bare = true;
            }
            let drawn = app.layer(child.screen(editor), pos2(0.0, 0.0));
            let waiting = drawn.is_none();
            let Some(place) = child.place(drawn.as_ref()) else {
                continue;
            };
            let placement = &place.placement;
            let framing = place.frame.is_some();
            // A dialog comes over what is there, which shows until its app draws it.
            if waiting && matches!(child.shown, Shown::Dialog(_)) {
                continue;
            }
            let Some(mut shown_child) = drawn.or_else(|| {
                Some(Layer {
                    // An id of its own: the child's layer, which the keyboard may be handed to
                    // before it shows, is the app's surface once it does.
                    id: LayerId::fill_of(app.layer_id(child.screen(editor))),
                    surface: Surface::Fill,
                    size: (0, 0),
                    // Its view's points, as it would draw them.
                    transform: Affine::IDENTITY,
                    clip: Rect::EVERYTHING,
                    corner_radii: [0.0; 4],
                    opacity: 1.0,
                    fill: Some(backdrop?),
                    effect: None,
                    shown: true,
                    keeps_finger: false,
                    input: LayerInput {
                        hit: Area::Nowhere,
                        focuses: false,
                        ..LayerInput::default()
                    },
                })
            }) else {
                continue;
            };
            let (to_placer, clip) = place.shows();
            shown_child.transform = shown_child.transform.then(&to_placer).then(&to_window);
            let Some(from_window) = shown_child.transform.inverse() else {
                continue;
            };
            let clip = to_window.bounds(clip).intersect(shown);
            let area = from_window.bounds(clip);
            // Its surface is cleared to its backdrop where its app drew, but under its overlays: the
            // fill is needed only there, and where its place reaches past that, the room it grew
            // into.
            let drew = Rect::from_min_max(
                pos2(0.0, 0.0),
                pos2(shown_child.size.0 as f32, shown_child.size.1 as f32),
            );
            let grown = !waiting && !drew.expand(0.5).contains_rect(area);
            if grown || !waiting && app.has_overlays(child.screen(editor)) {
                shown_child.fill = backdrop;
            }
            shown_child.clip = match shown_child.fill.is_some() {
                // Its fill shows over all its place, its surface within what it drew.
                true => area,
                false => shown_child.clip.intersect(area),
            };
            if !framing {
                shown_child.corner_radii = placement.corner_radii.map(|radius| radius * per_point);
            }
            shown_child.round_within(&stack.layer);
            shown_child.opacity = stack.layer.opacity * place.opacity();
            // One its app has not drawn yet shows its fill alone, taking no input: presses there
            // reach its placer, as before it was placed.
            if !waiting {
                shown_child.input.placer = Some(stack.layer.id);
            }
            if waiting {
                match (framing, placement.layer) {
                    (false, ChildLayer::Below) => stack.below.push((stacked.at, vec![shown_child])),
                    (true, _) | (false, ChildLayer::Above) => {
                        stack.over.push((stacked.at, vec![shown_child]))
                    }
                }
                continue;
            }
            let active = child.takes_input(&self.revoked);
            shown_child.input.hit = match (framing, active) {
                // It gave the frame back, so its placer takes the presses but at its place.
                (true, _) if !child.framing => Area::Nowhere,
                (true, _) => framing_hit(
                    shown_child.size,
                    stack.pixels,
                    app.content(main_screen(editor)),
                    child
                        .editor
                        .shown_content()
                        .unwrap_or_else(|| placement.rect.intersect(placement.clip)),
                ),
                (false, true) => Area::Whole,
                (false, false) => Area::Nowhere,
            };
            // Where its placer leaves the presses to it: its place, and that too as it gives the
            // frame back, whose picture still shows, for a press there is none of its placer's.
            let own = match (framing, child.framing) {
                (true, true) => None,
                (true, false) => Some(&child.placement),
                (false, _) => Some(placement),
            };
            if let Some(placement) = own
                && active
                && placement.layer == ChildLayer::Below
            {
                // A child placed to fit takes the presses only where it took room.
                let room = child.fitted().map_or(placement.rect.size(), |room| {
                    be_lib_geometry::vec2(room.width, room.height)
                });
                stack.holes.push(stack.hole(placement, room, stacked));
            }
            let mut shown = Vec::new();
            let nested = child.editor.nested.borrow();
            nested.layers(
                &request,
                app.lying(shown_child),
                backdrop,
                &mut shown,
                escaping,
            );
            if !framing {
                stack.cover(&mut shown, stacked);
            }
            let into = match (framing, placement.layer) {
                (false, ChildLayer::Below) => &mut stack.below,
                (true, _) | (false, ChildLayer::Above) => &mut stack.over,
            };
            into.push((stacked.at, shown));
        }
        // The host panels placed here, each the root's own surface (`show_panels`), placed
        // as a child is: at its place, within its clip, taking the presses where it is.
        for (place, placement, handed) in &self.panels {
            if !placed_in(place.editor, place.view) {
                continue;
            }
            let Some(mut shown_panel) = handed.clone() else {
                continue;
            };
            let to_placer = placed_transform(placement, be_lib_geometry::vec2(1.0, 1.0));
            shown_panel.transform = shown_panel.transform.then(&to_placer).then(&to_window);
            let Some(from_window) = shown_panel.transform.inverse() else {
                continue;
            };
            let swept = to_placer.bounds(Rect::from_min_size(pos2(0.0, 0.0), place.size));
            let clip = to_window
                .bounds(placement.clip.intersect(swept))
                .intersect(shown);
            shown_panel.clip = shown_panel.clip.intersect(from_window.bounds(clip));
            shown_panel.corner_radii = placement.corner_radii.map(|radius| radius * per_point);
            shown_panel.round_within(&stack.layer);
            shown_panel.opacity = stack.layer.opacity * placement.opacity.clamp(0.0, 1.0);
            shown_panel.input.placer = Some(stack.layer.id);
            let stacked = stacked(place.child);
            let active = takes_input(placement.mode);
            shown_panel.input.hit = match active {
                true => Area::Whole,
                false => Area::Nowhere,
            };
            let mut shown_panel = [shown_panel];
            stack.cover(&mut shown_panel, stacked);
            if active && placement.layer == ChildLayer::Below {
                stack
                    .holes
                    .push(stack.hole(placement, placement.rect.size(), stacked));
            }
            match placement.layer {
                ChildLayer::Below => stack.below.push((stacked.at, shown_panel.into())),
                ChildLayer::Above => stack.over.push((stacked.at, shown_panel.into())),
            }
        }
        // The program windows placed here, each a surface the host owns (`Surface::Host`),
        // whose pixels are the window's logical pixels, as many as its place has points:
        // placed as a panel is, at its place, within its clip.
        for (place, placement) in &self.windows {
            if !placed_in(place.editor, place.view) {
                continue;
            }
            let size = (
                place.size.x.round().max(1.0) as u32,
                place.size.y.round().max(1.0) as u32,
            );
            let whole = Rect::from_min_size(
                pos2(0.0, 0.0),
                be_lib_geometry::vec2(size.0 as f32, size.1 as f32),
            );
            let to_placer = placed_transform(placement, be_lib_geometry::vec2(1.0, 1.0));
            let transform = to_placer.then(&to_window);
            let Some(from_window) = transform.inverse() else {
                continue;
            };
            let clip = to_window
                .bounds(placement.clip.intersect(to_placer.bounds(whole)))
                .intersect(shown);
            let stacked = stacked(placement.child);
            let active = takes_input(placement.mode);
            if active && placement.layer == ChildLayer::Below {
                stack
                    .holes
                    .push(stack.hole(placement, placement.rect.size(), stacked));
            }
            let mut shown_window = Layer {
                id: place.layer(),
                surface: Surface::Host(place.window.0),
                size,
                transform,
                clip: whole.intersect(from_window.bounds(clip)),
                corner_radii: placement.corner_radii.map(|radius| radius * per_point),
                opacity: stack.layer.opacity * placement.opacity.clamp(0.0, 1.0),
                fill: None,
                effect: None,
                shown: true,
                keeps_finger: false,
                input: LayerInput {
                    hit: match active {
                        true => Area::Whole,
                        false => Area::Nowhere,
                    },
                    placer: Some(stack.layer.id),
                    ..LayerInput::default()
                },
            };
            shown_window.round_within(&stack.layer);
            // Its popups over every window, as a view anchored outside its window escapes it and
            // be-host's own UI drew a window's popups over everything (`Escaping::popups`):
            // each a layer of its own of the window's surface, clipped to the popup.
            let popups: Vec<Layer> = HOST_POPUPS.with(|held| {
                held.borrow()
                    .iter()
                    .filter(|(surface, _)| *surface == place.window.0)
                    .enumerate()
                    .map(|(at, (_, popup))| Layer {
                        id: place.popup_layer(at),
                        clip: *popup,
                        input: LayerInput {
                            hit: match active {
                                true => Area::Whole,
                                false => Area::Nowhere,
                            },
                            // Its window keeps the keyboard, and has the popup's keys too.
                            focuses: false,
                            placer: Some(stack.layer.id),
                            ..LayerInput::default()
                        },
                        ..shown_window.clone()
                    })
                    .collect()
            });
            let mut shown_window = [shown_window];
            stack.cover(&mut shown_window, stacked);
            match placement.layer {
                ChildLayer::Below => stack.below.push((stacked.at, shown_window.into())),
                ChildLayer::Above => stack.over.push((stacked.at, shown_window.into())),
            }
            escaping.popups.extend(popups);
        }
        for ask in &self.bodies {
            if !placed_in(ask.editor, ask.view) {
                continue;
            }
            let Some(owner) = self.owner(ask.editor, &ask.via) else {
                continue;
            };
            let Some((app, editor)) = owner.hosted() else {
                continue;
            };
            let tabs = owner.tabs.borrow();
            let Some(tab) = tabs.iter().find(|tab| tab.tab == ask.tab) else {
                continue;
            };
            let Some(drawn) = app.layer(tab.screen, Pos2::ZERO) else {
                continue;
            };
            let held =
                (tab.places.shown_as(&drawn)).filter(|held| Some(*held) != tab.places.latest());
            let nested = owner.nested.borrow();
            stack.place_body(
                ask,
                held,
                (app, editor, tab.screen),
                &nested,
                stacked(ask.body),
                escaping,
            );
        }
        stack.finish(layers);
    }
}

/// The layers of one placer's view as `Children::layers` stacks what is placed in it.
struct Stack {
    /// The placer's own.
    layer: Layer,
    /// Its surface's pixels a point of its view.
    pixels: f32,
    /// From its view's points to the window's: through its surface's pixels.
    to_window: Affine,
    /// What of the window it shows in.
    shown: Rect,
    /// What of the window its place is, which its picture may not fill yet.
    room: Rect,
    /// The color its view is cleared to, unless that shows what is behind it, and whether a child
    /// placed below it is to show that color.
    backdrop: Option<[u8; 4]>,
    bare: bool,
    /// Each child's layers by its place in the view's order, below the placer's and over it.
    below: Vec<(usize, Vec<Layer>)>,
    over: Vec<(usize, Vec<Layer>)>,
    /// Where children that take input are, in the placer's pixels, each with the occluders
    /// that hide it, where the placer is hit still.
    holes: Vec<Hole>,
}

impl Stack {
    fn new(layer: Layer, backdrop: Option<[u8; 4]>) -> Self {
        let pixels = 1.0 / layer.transform.across().length().max(f32::EPSILON);
        let shown = layer.transform.bounds(layer.clip);
        Self {
            pixels,
            to_window: Affine::scaling(pixels).then(&layer.transform),
            shown,
            room: shown,
            backdrop,
            bare: false,
            layer,
            below: Vec::new(),
            over: Vec::new(),
            holes: Vec::new(),
        }
    }

    /// One whose placer lies on `slabs`, beneath all it places (`Embedded::lying`).
    fn lying((layer, slabs): (Layer, Vec<EffectSlab>), backdrop: Option<[u8; 4]>) -> Self {
        let mut stack = Self::new(layer, backdrop);
        let slabs: Vec<_> = slabs.into_iter().map(|slab| (0, slab)).collect();
        stack.lie_on(&slabs);
        stack
    }

    /// Lays the placer on the `slabs` of effects, bottom first, each over as many of its children as
    /// it says. Goes before any child is placed: of what is as far up, the first is lowest.
    fn lie_on(&mut self, slabs: &[(usize, EffectSlab)]) {
        for (slab, (under, effect)) in slabs.iter().enumerate() {
            let slab = Layer::effect(&self.layer, slab, effect.clone());
            self.below.push((*under, vec![slab]));
        }
    }

    /// Has `shown`, the layers of something placed here with all placed in it, leave the presses
    /// on the occluders placed after it to the placer.
    fn cover(&self, shown: &mut [Layer], stacked: &Stacked) {
        if stacked.occluders.is_empty() {
            return;
        }
        for layer in shown {
            let Some(from_window) = layer.transform.inverse() else {
                continue;
            };
            let covered = |rect: &Rect| from_window.bounds(self.to_window.bounds(*rect));
            let covered: Vec<Rect> = stacked.occluders.iter().map(covered).collect();
            let hit = std::mem::take(&mut layer.input.hit);
            layer.input.hit = without(hit, layer.size, &covered);
        }
    }

    /// The hole what is placed as `placement` makes in its placer, which takes the presses on
    /// the occluders placed after it.
    fn hole(
        &self,
        placement: &ChildPlacement,
        room: be_lib_geometry::Vec2,
        stacked: &Stacked,
    ) -> Hole {
        let scaled = |rect: &Rect| scaled(*rect, self.pixels);
        Hole {
            occluders: stacked.occluders.iter().map(scaled).collect(),
            ..hole(placement, room, self.pixels, self.layer.clip)
        }
    }

    /// Places the body `ask` of a joined dock, which `screen` shows, with the children placed in
    /// it, which are `nested`'s: at `held` while its picture is still the one of that place.
    fn place_body(
        &mut self,
        ask: &TabAsk,
        held: Option<&ChildPlacement>,
        (app, editor, screen): (Embedded, EditorInstanceId, ScreenId),
        nested: &Children,
        stacked: &Stacked,
        escaping: &mut Escaping,
    ) {
        let placement = held.unwrap_or(&ask.placement);
        // The placer may have drawn anew already, of another size than its place still has.
        let within = match held {
            Some(_) => self.room,
            None => self.shown,
        };
        let at = self.to_window.bounds(placement.rect);
        let clip = self
            .to_window
            .bounds(placement.clip.intersect(placement.rect))
            .intersect(within);
        let Some(mut body) = app.layer(screen, at.min) else {
            return;
        };
        let Some(from_window) = body.transform.inverse() else {
            return;
        };
        body.clip = body.clip.intersect(from_window.bounds(clip));
        let per_point = self.to_window.across().length();
        body.corner_radii = placement.corner_radii.map(|radius| radius * per_point);
        body.round_within(&self.layer);
        body.input.hit = Area::Whole;
        body.input.placer = Some(self.layer.id);
        let request = tab_screen(screen, editor, ask, false);
        let mut shown = Vec::new();
        let (popups, presented) = (escaping.popups.len(), escaping.presented.len());
        let placer = Stack {
            room: clip,
            ..Stack::lying(app.lying(body), app.backdrop(screen))
        };
        nested.stack(&request, placer, &mut shown, escaping);
        self.cover(&mut shown, stacked);
        if stacked.inert {
            let escaped = escaping.popups[popups..].iter_mut();
            let escaped = escaped.chain(&mut escaping.presented[presented..]);
            for layer in shown.iter_mut().chain(escaped) {
                layer.input.inert = true;
                escaping.inert.insert(layer.id);
            }
        }
        match placement.layer {
            ChildLayer::Below => {
                self.holes
                    .push(self.hole(placement, placement.rect.size(), stacked));
                self.below.push((stacked.at, shown));
            }
            ChildLayer::Above => self.over.push((stacked.at, shown)),
        }
    }

    fn finish(self, layers: &mut Vec<Layer>) {
        let Self {
            mut layer,
            mut below,
            mut over,
            holes,
            backdrop,
            bare,
            ..
        } = self;
        if let Some(color) = backdrop.filter(|_| bare) {
            layers.push(Layer {
                id: LayerId::fill_of(layer.id),
                surface: Surface::Fill,
                size: (0, 0),
                fill: Some(color),
                effect: None,
                keeps_finger: false,
                input: LayerInput {
                    hit: Area::Nowhere,
                    focuses: false,
                    ..LayerInput::default()
                },
                ..layer.clone()
            });
        }
        layer.input.holes.extend(holes);
        below.sort_by_key(|(at, _)| *at);
        over.sort_by_key(|(at, _)| *at);
        layers.extend(below.into_iter().flat_map(|(_, layers)| layers));
        layers.push(layer);
        layers.extend(over.into_iter().flat_map(|(_, layers)| layers));
    }
}

/// Where a child taking its placer's frame over, its layer `size` pixels big at `pixels` a
/// point, is hit: its whole frame but where its content shows outside its placed rect `placed`
/// (in its points), which is where the placer's world shows and which a press takes the frame
/// back from. The whole frame until its view says where its content is.
fn framing_hit(
    size: (u32, u32),
    pixels: f32,
    content: Option<be_sdk_api::Insets>,
    placed: Rect,
) -> Area {
    let Some(content) = content else {
        return Area::Whole;
    };
    let to_pixels = |rect: Rect| {
        Rect::from_min_max(
            pos2(rect.min.x * pixels, rect.min.y * pixels),
            pos2(rect.max.x * pixels, rect.max.y * pixels),
        )
    };
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(size.0 as f32, size.1 as f32));
    let points = Rect::from_min_max(
        pos2(0.0, 0.0),
        pos2(size.0 as f32 / pixels, size.1 as f32 / pixels),
    );
    let content = to_pixels(content.inside(points));
    let mut hit = whole.subtract(&[content]);
    let placed = to_pixels(placed).intersect(content);
    if placed.is_positive() {
        hit.push(placed);
    }
    Area::Region(hit)
}

/// The part of its placer's layer, in its pixels (`pixels` a point), that a child placed as
/// `placement` takes the presses of: its place, `room` big from its top left as it
/// is drawn (`placed_transform`), within its clip and the placer's `clip`. Presses on the rest,
/// where the child is clipped away, stay its placer's, and so do those on the occluders placed
/// after it, which hide it: the caller adds those.
fn hole(placement: &ChildPlacement, room: be_lib_geometry::Vec2, pixels: f32, clip: Rect) -> Hole {
    let to_pixels =
        placed_transform(placement, be_lib_geometry::vec2(1.0, 1.0)).then(&Affine::scaling(pixels));
    Hole {
        corners: to_pixels.corners(Rect::from_min_size(pos2(0.0, 0.0), room)),
        clip: scaled(placement.clip, pixels).intersect(clip),
        occluders: Vec::new(),
    }
}

/// The occluders of `placements` that hide its child `index`: those placed after it,
/// in the view's points. None hides a child placed
/// `ChildLayer::Above`, which nothing its placer draws covers: it keeps the presses where it
/// shows, over them.
fn occluders_of(placements: &ChildPlacements, index: usize) -> Vec<Rect> {
    if placements
        .children
        .get(index)
        .is_some_and(|child| child.layer == ChildLayer::Above)
    {
        return Vec::new();
    }
    placements
        .occluders
        .iter()
        .filter(|occluder| occluder.after as usize > index)
        .map(|occluder| occluder.rect)
        .collect()
}

/// Where a layer `size` pixels big that is hit in `hit` is hit with `occluded` (in its pixels)
/// hidden by a placer's occluders: everywhere else.
fn without(hit: Area, size: (u32, u32), occluded: &[Rect]) -> Area {
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(size.0 as f32, size.1 as f32));
    let rects = match hit {
        Area::Whole => vec![whole],
        Area::Region(rects) => rects,
        Area::Nowhere => return Area::Nowhere,
    };
    let left = rects.into_iter().flat_map(|rect| rect.subtract(occluded));
    Area::Region(left.collect())
}

/// From the points of a child's view to its placer's: at its place as `placement` says, scaled
/// by `scale` (its zoom).
fn placed_transform(placement: &ChildPlacement, scale: be_lib_geometry::Vec2) -> Affine {
    Affine::from_axes(
        be_lib_geometry::vec2(scale.x, 0.0),
        be_lib_geometry::vec2(0.0, scale.y),
        placement.rect.min,
    )
}

/// Whether a child placed in `mode` runs its block's editor: to show it where it is placed, or
/// its preview view for a preview, but not one kept placed hidden.
fn runs_editor(mode: ChildMode) -> bool {
    matches!(
        mode,
        ChildMode::Passive
            | ChildMode::Active(_)
            | ChildMode::Live
            | ChildMode::InPlace
            | ChildMode::Preview
    )
}

/// `placement` as its placer's view `view` shows it: a child placed in a preview is a preview
/// too, unless it is kept placed hidden.
fn in_view(placement: &ChildPlacement, view: ViewId) -> ChildPlacement {
    let mut placement = placement.clone();
    if view == ViewId::PREVIEW && placement.mode != ChildMode::Hidden {
        placement.mode = ChildMode::Preview;
    }
    placement
}

/// `area` of the screen `whole`, on out to its edges where only what its placer draws over them
/// (`covers`) cuts it short of them.
fn beneath_covers(
    area: be_lib_geometry::Rect,
    whole: be_lib_geometry::Rect,
    covers: Insets,
) -> be_lib_geometry::Rect {
    let clear = covers.inside(whole);
    let out = |area: f32, clear: f32, whole: f32| match (area - clear).abs() < 0.5 {
        true => whole,
        false => area,
    };
    be_lib_geometry::Rect::from_min_max(
        be_lib_geometry::pos2(
            out(area.min.x, clear.min.x, whole.min.x),
            out(area.min.y, clear.min.y, whole.min.y),
        ),
        be_lib_geometry::pos2(
            out(area.max.x, clear.max.x, whole.max.x),
            out(area.max.y, clear.max.y, whole.max.y),
        ),
    )
}

/// Whether a child placed in `mode` takes the input where it is placed rather than leaving it to
/// its placer.
fn takes_input(mode: ChildMode) -> bool {
    matches!(
        mode,
        ChildMode::Active(_) | ChildMode::Live | ChildMode::InPlace
    )
}

/// The screen a child placed as `placement` asks of its editor `editor`: its main view the size
/// of its place, at its placer's `raster`, in a frame of its own when it was placed with one,
/// asked with windows, which the root floats (`Children::window_layers`).
/// Drawn at `zoom` (`Child::zoom`), it is laid out at its place's size over that zoom, painted at
/// its placer's pixels all the same, as be-host lays out a child placed with an intrinsic size.
/// What its placer draws over it (`insets`) is so far from its edges over that zoom too.
/// Placed to fit its content (`fit`), it is asked for at most that room, and takes what it needs.
pub fn child_screen(
    placement: &ChildPlacement,
    editor: EditorInstanceId,
    raster: f32,
    zoom: f32,
) -> ScreenRequest {
    let fit = placement
        .fit
        .map(|fit| be_lib_geometry::vec2(fit.x, fit.y))
        .filter(|fit| fit.x > 0.0 && fit.y > 0.0);
    let size = fit.unwrap_or(placement.rect.size()) / zoom;
    let raster = raster * zoom;
    let origin = placement.rect.min.to_vec2();
    ScreenRequest {
        screen: main_screen(editor),
        instance: editor,
        view: ViewId::MAIN,
        placement: ViewPlacement::Parent(ParentView::Main),
        frame: placement.own_frame.then(|| FrameSpec {
            chrome: FrameChrome::Drawn,
            top_bar: placement.top_bar,
            dialog: placement.dialog.clone(),
            anchor: placement
                .anchor
                .map(|anchor| scaled(anchor.translate(-origin), 1.0 / zoom)),
            ..FrameSpec::default()
        }),
        metrics: ViewportMetrics {
            logical: ViewVec2 {
                x: size.x,
                y: size.y,
            },
            visible: ViewPos2::ZERO,
            pixel_width: crate::pixels_over(size.x, raster),
            pixel_height: crate::pixels_over(size.y, raster),
            scale_factor: raster,
            raster,
        },
        // The windows it opens the root floats, as be-host's desktop floats every dock window.
        windows: true,
        host_place: None,
        docked: false,
        anchor_space: None,
        fit: fit.is_some(),
        origin: None,
        shown: be_sdk_api::EditorShown::default(),
        insets: Insets {
            left: placement.insets.left / zoom,
            top: placement.insets.top / zoom,
            right: placement.insets.right / zoom,
            bottom: placement.insets.bottom / zoom,
        },
        effects: Default::default(),
    }
}

/// How an editor placed at `placement` is shown, its placer being shown as `within` says.
fn shown_within(within: EditorShown, placement: Option<&ChildPlacement>) -> EditorShown {
    EditorShown {
        presenting: within.presenting,
        on_canvas: within.on_canvas || placement.is_some_and(|placed| placed.follows_view),
        on_phone: crate::phone(),
        hidden: within.hidden,
        ..EditorShown::default()
    }
}

/// The size a child placed as `placement` is laid out at and the zoom it is drawn at
/// (`Child::zoom`), placed with an intrinsic size and an editor that does not pan and zoom
/// (`pans`): its place's size over the zoom that fits its intrinsic size in it.
fn placed_zoom(placement: &ChildPlacement, pans: bool) -> Option<(be_lib_geometry::Vec2, f32)> {
    let size = placement.intrinsic.filter(|size| {
        !pans && size.x > 0.0 && size.y > 0.0 && size.x.is_finite() && size.y.is_finite()
    })?;
    let rect = placement.rect;
    let zoom = (rect.width() / size.x).min(rect.height() / size.y);
    (zoom.is_finite() && zoom > 0.0).then_some((rect.size() / zoom, zoom))
}

/// Where a child placed as `placement` in a view that may anchor views in `space`, laid out at
/// `zoom`, may anchor views of its own: its placer's, moved to its place and scaled by its zoom,
/// within its placer's bounds, as be-host's views hand theirs on. None where its placer may
/// anchor none (a preview).
fn placed_space(
    space: Option<AnchorSpace>,
    placement: &ChildPlacement,
    zoom: f32,
) -> Option<AnchorSpace> {
    let space = space?;
    let to_host = space.to_host;
    Some(AnchorSpace {
        to_host: HostTransform {
            origin: ViewPos2 {
                x: to_host.origin.x + placement.rect.min.x * to_host.scale.x,
                y: to_host.origin.y + placement.rect.min.y * to_host.scale.y,
            },
            scale: ViewVec2 {
                x: to_host.scale.x * zoom,
                y: to_host.scale.y * zoom,
            },
        },
        ..space
    })
}

/// `rect` with its corners scaled by `by` about the origin.
fn scaled(rect: Rect, by: f32) -> Rect {
    Rect::from_min_max(
        pos2(rect.min.x * by, rect.min.y * by),
        pos2(rect.max.x * by, rect.max.y * by),
    )
}

/// The part of its world a child placed as `placement` that pans and zooms shows, as be-host's
/// camera hands it (`Camera`'s `shown`): where its content shows in its main view, at that
/// rect's scale over the size its content wants (`intrinsic`), or 1 with none. Its content is
/// its place while it takes its placer's frame (`framing`), else its whole view
/// (`placed_content`).
fn placed_view(
    placement: &ChildPlacement,
    framing: bool,
    intrinsic: Option<be_lib_geometry::Vec2>,
) -> ViewFrame {
    let view = placed_content(placement, framing);
    let scale = intrinsic
        .filter(|intrinsic| intrinsic.x > 0.0 && intrinsic.y > 0.0)
        .map_or(1.0, |intrinsic| {
            (view.width() / intrinsic.x).min(view.height() / intrinsic.y)
        });
    ViewFrame {
        view,
        scale,
        placed: true,
    }
}

/// Where a child placed as `placement` shows its content in its main view's points: its whole
/// placed rect while it takes its placer's frame (`framing`), whose screen is its placer's, else
/// the whole of its view, the size of its place. Its clip is not taken off: a pan-and-zoom
/// editor's world stays where its place is however little of it shows, so a reveal it asks of
/// its placer's camera is met as the camera moves its place (the frame's `content`, where it
/// draws, is clipped).
fn placed_content(placement: &ChildPlacement, framing: bool) -> Rect {
    match framing {
        true => placement.rect,
        false => Rect::from_min_max(
            pos2(0.0, 0.0),
            pos2(placement.rect.width(), placement.rect.height()),
        ),
    }
}

/// The screen a child placed as a preview, as `placement`, asks of its editor `editor`: its
/// preview view the size of its place, at its placer's `raster` but no more than
/// `PREVIEW_PIXELS` along its longer side, in no frame. Placed with an intrinsic size it is laid out
/// at that, so a zoom of its placer changes only its pixels; without one, at `PREVIEW_POINTS`
/// along its longer side at the least, drawn smaller in a smaller place.
pub fn preview_screen(
    placement: &ChildPlacement,
    editor: EditorInstanceId,
    raster: f32,
) -> ScreenRequest {
    // A preview is drawn the size of its place, never sized to its content, and is a picture that
    // keeps clear of nothing.
    let placement = &ChildPlacement {
        fit: None,
        insets: Insets::default(),
        ..placement.clone()
    };
    let size = placement.rect.size();
    let longest = size.x.max(size.y);
    let zoom = match placed_zoom(placement, false) {
        Some((_, zoom)) => zoom,
        None if longest > 0.0 => (longest / PREVIEW_POINTS).min(1.0),
        None => 1.0,
    };
    let longest = longest * raster;
    let raster = match longest > PREVIEW_PIXELS {
        true => raster * PREVIEW_PIXELS / longest,
        false => raster,
    };
    ScreenRequest {
        screen: preview_screen_of(editor),
        view: ViewId::PREVIEW,
        placement: ViewPlacement::Parent(ParentView::Preview),
        frame: None,
        ..child_screen(placement, editor, raster, zoom)
    }
}

/// The screen a child placed as `placement` asks of its editor `editor` while it takes over the
/// frame of `placer`, the screen its placer is asked for: the whole of it, with its placer's
/// frame drawn and the child's placed rect, what shows of it, as the frame's content, where it
/// draws its content as it was placed.
pub fn framing_screen(
    placer: &ScreenRequest,
    placement: &ChildPlacement,
    editor: EditorInstanceId,
) -> ScreenRequest {
    ScreenRequest {
        screen: main_screen(editor),
        instance: editor,
        view: ViewId::MAIN,
        placement: ViewPlacement::Parent(ParentView::Main),
        frame: placer.frame.clone().map(|frame| FrameSpec {
            chrome: FrameChrome::Drawn,
            content: Some(placement.rect.intersect(placement.clip)),
            ..frame
        }),
        metrics: ViewportMetrics {
            visible: ViewPos2::ZERO,
            ..placer.metrics
        },
        windows: false,
        host_place: None,
        docked: false,
        // It is its placer's size where its placer is: it anchors views where its placer would.
        anchor_space: placer.anchor_space,
        fit: false,
        origin: None,
        shown: be_sdk_api::EditorShown::default(),
        insets: Default::default(),
        effects: Default::default(),
    }
}

/// The effects drawn under a view of a joined dock: a bar's (`bar`), which is clear but for what is on
/// it, is over the page, and a tab's body is a page.
fn bar_effects(bar: bool) -> ViewEffects {
    ViewEffects {
        under: crate::embedded::offered(crate::settings::effect().filter(|_| bar)),
        ..ViewEffects::default()
    }
}

/// The screen `screen` an editor `editor` is asked for the view of its dock's tab or bar that
/// `ask` places, the size of the body's place at its placer's raster, with a frame where it holds
/// the editor's `content`: where its camera, its chrome and a child taking its frame over are.
fn tab_screen(
    screen: ScreenId,
    editor: EditorInstanceId,
    ask: &TabAsk,
    content: bool,
) -> ScreenRequest {
    let mut request = child_screen(&ask.placement, editor, ask.raster, 1.0);
    request.anchor_space = placed_space(ask.space, &ask.placement, 1.0);
    let origin = ask.placement.rect.min.to_vec2();
    request.screen = screen;
    request.view = ViewId(ask.tab);
    request.placement = ViewPlacement::Dock;
    request.frame = content.then(|| FrameSpec {
        chrome: FrameChrome::Drawn,
        anchor: ask.placement.anchor.map(|anchor| anchor.translate(-origin)),
        ..FrameSpec::default()
    });
    request
}

/// What decides which child takes a view's frame over (`framing`).
struct Framing<'a> {
    /// The children taken back from their placers' frames, and as active children.
    frame_revoked: &'a TakenBack,
    revoked: &'a TakenBack,
    /// The view of each editor that holds its content (`content_view`).
    content: &'a dyn Fn(EditorInstanceId) -> ViewId,
    /// Whether a child shows its screen, which draws the frame it takes.
    shows: &'a dyn Fn(EditorInstanceId, ViewId, ChildId) -> bool,
}

/// Whether a child placed as `placement` would take its placer's frame over: active or live,
/// with no frame of its own, showing some of its block.
fn could_frame(placement: &ChildPlacement) -> bool {
    matches!(placement.mode, ChildMode::Active(_) | ChildMode::Live)
        && !placement.own_frame
        && placement.rect.is_positive()
        && matches!(placement.content, ChildContent::Block { .. })
}

/// For each editor of those that placed `placed` in the views `requests` asks for, the child
/// that takes the frame of its content view over, if any, as be-host's `Instances::framing`
/// says: the first that could (`could_frame`), in a content view with a frame, not taken back,
/// and showing, so its placer never loses its chrome to a child that draws none. By the editor,
/// the view, the child and its block.
fn framing(
    placed: &[ChildPlacements],
    requests: &[ScreenRequest],
    rules: &Framing<'_>,
) -> Vec<(EditorInstanceId, ViewId, ChildId, Uuid)> {
    let mut framing: Vec<(EditorInstanceId, ViewId, ChildId, Uuid)> = Vec::new();
    for placements in placed {
        let (editor, view) = (placements.instance, placements.view);
        if framing.iter().any(|framed| framed.0 == editor) || (rules.content)(editor) != view {
            continue;
        }
        let framed = requests.iter().any(|screen| {
            (screen.instance, screen.view) == (editor, view) && screen.frame.is_some()
        });
        if !framed {
            continue;
        }
        let taking = placements.children.iter().find_map(|child| {
            let ChildContent::Block { block_id, .. } = child.content else {
                return None;
            };
            let key = (editor, view, child.child);
            (could_frame(child)
                && !rules.frame_revoked.contains_key(&key)
                && !rules.revoked.contains_key(&key)
                && (rules.shows)(editor, view, child.child))
            .then_some((editor, view, child.child, block_id))
        });
        framing.extend(taking);
    }
    framing
}

/// The view of `editor`, among those `requests` asks for, that holds its content, as be-host's
/// `Instances::content_view` says: its main view if that reports content (`holds`), else the
/// first view of its dock that does, else its main view.
fn content_view(
    editor: EditorInstanceId,
    requests: &[ScreenRequest],
    holds: &dyn Fn(ScreenId) -> bool,
) -> ViewId {
    let of_editor = || {
        requests
            .iter()
            .filter(move |screen| screen.instance == editor)
    };
    if of_editor().any(|screen| screen.view == ViewId::MAIN && holds(screen.screen)) {
        return ViewId::MAIN;
    }
    of_editor()
        .find(|screen| screen.placement == ViewPlacement::Dock && holds(screen.screen))
        .map_or(ViewId::MAIN, |screen| screen.view)
}

thread_local! {
    /// The cameras the editors shown in the settle under way keep (`Editor::show`), which the
    /// settle hands the embedding once every editor is shown.
    static CAMERAS: RefCell<Vec<CameraSpec>> = const { RefCell::new(Vec::new()) };
    /// The children the settle under way promoted (`Child::took`): where each showed, its
    /// layer, its editor, which hears the press that promoted it (`Embedding::hand_down`), and
    /// whether it took its placer's frame.
    static PROMOTED: RefCell<Vec<(Rect, LayerId, Rc<Editor>, bool)>> =
        const { RefCell::new(Vec::new()) };
    /// The window's metrics, as its root last said (`set_window`): an editor that presents is
    /// asked for its main view at them.
    static WINDOW: std::cell::Cell<Option<(ViewportMetrics, Pos2)>> = const { std::cell::Cell::new(None) };
    /// The popups of the program windows placed, as the root's host last said
    /// (`set_host_popups`).
    static HOST_POPUPS: RefCell<Vec<(u64, Rect)>> = const { RefCell::new(Vec::new()) };
}

/// Tells the root's children where the popups of the program windows they place show
/// (`frame-request.host-popups`): each by its window's surface, in the window's logical pixels.
pub fn set_host_popups(popups: Vec<(u64, Rect)>) {
    if HOST_POPUPS.with_borrow(|held| *held != popups) {
        HOST_POPUPS.set(popups);
        changed();
    }
}

/// Tells the root's children the metrics of the window they show in and where in it they start,
/// past what covers its edges: an editor that presents is asked for its main view over all of that.
pub fn set_window(metrics: ViewportMetrics, at: Pos2) {
    if WINDOW.replace(Some((metrics, at))) != Some((metrics, at)) {
        changed();
    }
}

/// The layers of a view anchored outside its groups (`Children::anchored_layers`).
struct Hung {
    opened: u64,
    dims: Option<Dims>,
    shown: Vec<Layer>,
}

/// What such a view dims, as its app says.
struct Dims {
    scrim: Layer,
    /// The layer of the view it hangs from: none for one held to an edge.
    from: Option<LayerId>,
}

impl Dims {
    /// The layer filling it over `layers`: within what shows of the view it hangs from, and for
    /// one held to an edge all of its display of `displays`, what covers the display's edges too,
    /// where its app shows nothing.
    fn layer(self, layers: &[Layer], displays: &[Rect]) -> Option<Layer> {
        let said = self.scrim.bounds();
        let dimmed = match self.from {
            None => {
                let mut displays = displays.iter().copied();
                displays
                    .find(|display| display.contains(said.center()))
                    .unwrap_or(said)
            }
            Some(from) => {
                let from = layers.iter().find(|layer| layer.id == from)?;
                said.intersect(from.bounds())
            }
        };
        let color = self.scrim.fill.filter(|_| dimmed.is_positive())?;
        Some(Layer::filled(self.scrim.id, dimmed, color))
    }
}

/// The layers that escape where they are placed, which the layers made of children
/// (`Children::layers`, `window_layers`, `anchored_layers`) gather for the root to draw over
/// every window.
#[derive(Debug, Default)]
pub struct Escaping {
    /// The whole of each display the layers are for, in the window's points.
    displays: Vec<Rect>,
    /// The popups of the program windows placed (`set_host_popups`), each a layer of its
    /// window's surface clipped to it: over every window, as be-host's own UI drew a window's
    /// popups over everything.
    pub popups: Vec<Layer>,
    /// The editors that present (`editor-state.presents`), with the children each places: over
    /// everything of the session's, filling the window, taking every press.
    pub presented: Vec<Layer>,
    /// The layers placed only to be looked at (`LayerInput::inert`), as is each view anchored to one.
    inert: HashSet<LayerId>,
}

impl Escaping {
    /// None yet, of layers for `displays`: the whole of each in the window's points.
    pub fn on(displays: Vec<Rect>) -> Self {
        Self {
            displays,
            ..Self::default()
        }
    }
}

/// The screen an editor `editor` that presents is asked for: its main view over the whole window
/// (`set_window`, the root's main window, window 0, whatever window the editor showed in), its
/// frame drawn with no top bar, anchoring its views anywhere in the window.
fn presented_screen(editor: EditorInstanceId) -> Option<ScreenRequest> {
    let (metrics, at) = WINDOW.get()?;
    Some(ScreenRequest {
        screen: main_screen(editor),
        instance: editor,
        view: ViewId::MAIN,
        placement: ViewPlacement::Parent(ParentView::Main),
        frame: Some(FrameSpec {
            chrome: FrameChrome::Drawn,
            top_bar: TopBar::Hidden,
            ..FrameSpec::default()
        }),
        metrics: ViewportMetrics {
            visible: ViewPos2::ZERO,
            ..metrics
        },
        windows: false,
        host_place: None,
        docked: false,
        anchor_space: Some(AnchorSpace {
            to_host: HostTransform {
                origin: at,
                scale: ViewVec2 { x: 1.0, y: 1.0 },
            },
            bounds: Rect::from_min_size(at, metrics.logical),
            insets: Default::default(),
        }),
        fit: false,
        origin: None,
        shown: be_sdk_api::EditorShown::default(),
        insets: Default::default(),
        effects: Default::default(),
    })
}

/// The block children each editor placed in its dock tabs' bodies (`child-placement.docks`):
/// what its docks hear it places, which joins each child's dock to its own.
fn docked_children(placed: &[ChildPlacements]) -> HashMap<EditorInstanceId, Vec<DockedChild>> {
    let mut docked: HashMap<EditorInstanceId, Vec<DockedChild>> = HashMap::default();
    for placements in placed {
        for placement in &placements.children {
            if let (Some(tab), ChildContent::Block { block_id, .. }) =
                (placement.docks, &placement.content)
            {
                docked
                    .entry(placements.instance)
                    .or_default()
                    .push(DockedChild {
                        child: placement.child,
                        tab,
                        block: *block_id,
                    });
            }
        }
    }
    docked
}

/// How a root's docks name the app shown as `instance`, the handle of its instance.
fn app_key(instance: u64) -> String {
    instance.to_string()
}

/// Opens the editor `child` shows, at the frame clock's `now`, in the app running the staged
/// app that edits its block, spawned if none does yet (`reserve_app`): it shows once the host
/// opened it and its app runs. What apps stopped on too often is not opened (`stops`).
fn spawn(child: &Child, placer: u64, spawning: &Spawning, now: Duration) {
    if let Some(why) = stops::given_up(&thing(&child.shown), now) {
        return child.editor.show_closed(why, child.previewed());
    }
    *child.editor.showing.borrow_mut() = Showing::Opening;
    // A block placed as a preview is shown from its kept thumbnail where it has one.
    if child.previewed() && matches!(child.shown, Shown::Block(_)) {
        let last = child.editor.last.borrow_mut().take();
        thumbnails::spawn(child, placer, last, spawning, now);
        return;
    }
    let editor = Rc::downgrade(&child.editor);
    let shown = child.editor.shown.clone();
    let after = child.made_after(placer);
    let preview = child.previewed();
    let with = SpawnWith {
        surface: spawning.surface.clone(),
        fonts: Rc::clone(&spawning.fonts),
        now,
    };
    let wake = Rc::clone(&spawning.wake);
    let opening = Opening::new();
    be_wasm_ops::guest::spawn(async move {
        let opened = open(shown, after, preview, &with, opening).await;
        opened_editor(&editor, opened, preview, &wake);
    });
}

/// Shows what opening `editor`'s editor, for a preview only when `preview`, came to, once it did:
/// closed again if no place shows it any more.
fn opened_editor(
    editor: &Weak<Editor>,
    opened: Result<Hosted, Unopened>,
    preview: bool,
    wake: &Rc<dyn Fn()>,
) {
    let Some(editor) = editor.upgrade() else {
        // No place shows it any more: it closes as it opened.
        if let Ok(hosted) = opened {
            hosted.app.close_editor(hosted.editor);
            release_app(&hosted.app);
            // The app it was opened in may hold no editor now: the next settle lets it go.
            wake();
        }
        return;
    };
    let showing = match opened {
        Ok(hosted) => Showing::Shown {
            hosted,
            embedded: false,
        },
        Err(Unopened::Label) => Showing::Label,
        Err(Unopened::Failed(why)) => {
            if matches!(editor.shown, Shown::Dialog(_)) {
                stops::tell(&why);
            }
            Showing::Failed(why)
        }
        Err(Unopened::Closed(why)) => {
            editor.show_closed(why, preview);
            return wake();
        }
    };
    *editor.showing.borrow_mut() = showing;
    wake();
}

/// Why `open` opened no editor.
enum Unopened {
    /// Asked for a preview, its editor draws none: nothing failed, and its placer draws the
    /// block's label in its place.
    Label,
    Failed(String),
    /// It is not opened until the person asks for it (`closed_by`).
    Closed(Rc<str>),
}

/// Opens `shown`'s editor, for a preview only when `preview`, in the app the stack's instance names
/// for it (`stack.editor-of`): the one the root runs already, or one spawned for it.
async fn open(
    shown: Shown,
    after: Option<PlacedAfter>,
    preview: bool,
    with: &SpawnWith,
    opening: Opening,
) -> Result<Hosted, Unopened> {
    let editor = crate::stack::reached(|stack| stack.editor_of(shown.clone(), after))
        .await
        .map_err(|error| format!("the host did not answer which app edits the block: {error}"))
        .and_then(|editor| editor)
        .map_err(Unopened::Failed)?;
    // One whose app is not running yet starts it, which no frame waits for.
    let apart = stops::apart(thing(&shown), with.now);
    let running = POOL.with_borrow(|pool| {
        pool.running(&(editor.app.clone(), apart))
            .is_some_and(|instance| pool.apps[&instance].app.started())
    });
    let opening = running.then_some(opening);
    let opened = open_with(editor, shown, preview, with).await;
    drop(opening);
    opened
}

/// Opens `shown`'s editor in the app `editor`, as the host named it (`open`).
async fn open_with(
    editor: be_wasm_stack_api::EditorApp,
    shown: Shown,
    preview: bool,
    with: &SpawnWith,
) -> Result<Hosted, Unopened> {
    if preview && !editor.preview {
        return Err(Unopened::Label);
    }
    let kind = match preview {
        true => crate::embedded::Kind::Preview,
        false => crate::embedded::Kind::Editor,
    };
    loop {
        let app = reserve_app(
            editor.app.clone(),
            editor.module.clone(),
            editor.extensions.clone(),
            stops::apart(thing(&shown), with.now),
            with,
        );
        let why = match app.open_editor(shown.clone(), kind).await {
            Ok(opened) => {
                return Ok(Hosted {
                    app,
                    editor: opened,
                    name: editor.name,
                    preview: editor.preview,
                    pan_and_zoom: editor.pan_and_zoom,
                    pan: editor.pan,
                    shows: editor.editor,
                    // A child's windows float as the session's do (`child_screen`); the host
                    // names its own windows only for the session.
                    hosts_windows: false,
                });
            }
            Err(why) => why,
        };
        release_app(&app);
        let Some(stopped) = app.failure() else {
            let why = format!("{} could not start: {why}", editor.name);
            return Err(Unopened::Failed(why));
        };
        let name = &editor.name;
        if let Some(why) = closed_by(&app, name, &stopped, &shown, preview, crate::now()) {
            return Err(Unopened::Closed(why));
        }
    }
}

/// Why `shown` is not opened again after `app`, called `name`, stopped on it for `why` at the
/// frame clock's `now`, if it is not: a person ended the app, or apps stopped on it too often
/// (`stops`). The place of a block shown but as a preview says so, with a way to open it. A
/// preview shows its block's label and a dialog closes, so the root says it for them, unless the
/// person ended the app.
fn closed_by(
    app: &Embedded,
    name: &str,
    why: &str,
    shown: &Shown,
    preview: bool,
    now: Duration,
) -> Option<Rc<str>> {
    let thing = thing(shown);
    let dialog = matches!(shown, Shown::Dialog(_));
    let why = match app.ended() {
        true => stops::ended(thing.clone(), name, now),
        false => {
            let why = stops::stopped(thing.clone(), app.instance(), name, why, now)?;
            if preview || dialog {
                stops::tell(&why);
            }
            why
        }
    };
    // It closes, and shows again only as the person asks for it.
    if dialog {
        stops::try_again(&thing, now);
    }
    Some(why)
}

/// What names what `shown` shows, wherever it is placed.
fn thing(shown: &Shown) -> stops::Thing {
    match shown {
        Shown::Block(shown) => {
            let mut key = shown.block.as_bytes().to_vec();
            key.extend(shown.editor.iter().flat_map(Uuid::as_bytes));
            key.push(0);
            key.extend(shown.view_block.iter().flat_map(Uuid::as_bytes));
            key
        }
        // Whether it is a sheet is the host's to open it as (a rename form's role says it), so
        // a dialog whose view's anchor moves to or from an edge is another; `sheet_views`
        // knows it from the first layout, so it is not opened twice for a late paint.
        Shown::Dialog(dialog) => {
            let mut key = dialog.content.clone();
            key.push(u8::from(dialog.sheet.is_some()));
            key
        }
    }
}

/// Lets go of the place `child`: its editor closes (`close`).
fn release(child: &Child, embedding: &mut Embedding, docks: Option<&mut Docks>) {
    close(&child.editor, embedding, docks);
}

/// Closes `editor` in its app, which stops once it runs no editor, lets go of its own children
/// as embedded, and forgets its docks in `docks`.
fn close(editor: &Editor, embedding: &mut Embedding, mut docks: Option<&mut Docks>) {
    if let Some((app, opened)) = editor.hosted() {
        if let Some(docks) = docks.as_deref_mut() {
            docks.forget(opened);
        }
        app.close_editor(opened);
        release_app(&app);
    }
    editor.tabs.borrow_mut().clear();
    editor.nested.borrow_mut().release_in(embedding, docks);
}

/// How often one frame of the root asks its apps for theirs at most, however often it is drawn: every
/// app once, then those the answers, or what the root drew of them, had it tell something, each round
/// within the frame's one deadline. As many as going to a text's tab in a joined dock takes: three to
/// lay it out with its body, three for the keyboard, which the dock's app gets and passes on into the
/// text, and two for both to show that. So apps that answer each other for ever do not hold the
/// frame: the next has them answer on. What comes of the apps' calls to the host and the stack, a
/// round cannot wait for: for those the host steps the whole root again (`ROOT_PASSES` in be-host's
/// root.rs).
pub const FRAME_ROUNDS: usize = 8;

/// Has `apps` draw a frame of the root's for the frame clock's `now`, by `deadline` at the latest, in
/// the rounds it has `left` of its `FRAME_ROUNDS`: every app in the first, then, as long as there is
/// time, those that `settle`, which takes in what they answered, told something, so a child shows at
/// the size its placer gives it now and a tab's body with its tab. An editor `settle` had open is
/// waited for too, though no app was told anything. Answers how the last round ended: the frame has
/// time for more once they were all in by its deadline.
pub async fn frame_rounds(
    apps: impl Fn() -> Vec<Embedded>,
    settle: impl Fn(),
    now: Duration,
    left: &mut usize,
    mut deadline: Pin<&mut impl Future>,
) -> Answers {
    while *left > 0 {
        let mut asked = apps();
        if *left < FRAME_ROUNDS {
            asked.retain(Embedded::retold);
            if asked.is_empty() && !Opening::any() {
                return Answers::InTime;
            }
        }
        *left -= 1;
        let answers = frames(asked, now, deadline.as_mut()).await;
        if answers != Answers::InTime {
            Opening::leave();
        }
        settle();
        if answers != Answers::InTime {
            return answers;
        }
    }
    Answers::InTime
}

/// How a frame's wait for its apps ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answers {
    /// All were in by its deadline.
    InTime,
    /// Its deadline passed first.
    Late,
}

/// Asks each of `apps` for a frame for the frame clock's `now` (`Embedded::frame`), and answers
/// once each presented or needed none, and every child's editor being opened in an app that runs
/// is open (`Opening`), or once `deadline` passed. What comes after it is taken in as any answer
/// between frames is, and drawn in the next.
async fn frames(
    apps: Vec<Embedded>,
    now: Duration,
    mut deadline: Pin<&mut impl Future>,
) -> Answers {
    let frames = apps
        .iter()
        .cloned()
        .map(|app| -> Pin<Box<dyn Future<Output = ()>>> {
            Box::pin(async move { app.frame(now).await })
        });
    let opened: Pin<Box<dyn Future<Output = ()>>> = Box::pin(Opening::none_left());
    let mut all = All(frames.chain([opened]).collect());
    let in_time = std::future::poll_fn(|context| {
        if Pin::new(&mut all).poll(context).is_ready() {
            return Poll::Ready(true);
        }
        deadline.as_mut().poll(context).map(|_| false)
    })
    .await;
    if in_time {
        return Answers::InTime;
    }
    for app in &apps {
        app.missed();
    }
    Answers::Late
}

/// Every one of a list of futures, polled together until each finished.
pub(crate) struct All(pub(crate) Vec<Pin<Box<dyn Future<Output = ()>>>>);

impl Future for All {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        self.0
            .retain_mut(|future| future.as_mut().poll(context).is_pending());
        match self.0.is_empty() {
            true => Poll::Ready(()),
            false => Poll::Pending,
        }
    }
}

mod drawn_at;
mod most_open;
mod pictures;
mod root_dock;
pub(crate) mod stops;
pub(crate) mod thumbnails;

pub(crate) use pictures::kept as picture_kept;
pub use pictures::settle_pictures;
use root_dock::RootDock;
pub use root_dock::{DockAsk, OUTERMOST, RootBody};
pub use windows::WindowAsk;
pub(crate) mod windows;

#[cfg(test)]
pub(crate) mod tests;
