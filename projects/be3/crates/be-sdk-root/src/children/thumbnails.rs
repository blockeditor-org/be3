//! Previews drawn from kept thumbnails (projects/be3/guides/blocks/host.md, "Thumbnails"). A block placed as a
//! preview first asks the stack's instance for its thumbnail (`stack.thumbnail`): one that is current is its
//! picture, and no editor opens. One with none, or a stale one (shown meanwhile), waits for a render: at most
//! `RENDERS_AT_ONCE` at a time, in the order asked, opening its editor for its preview view at
//! the thumbnail's size; once a frame of it has nothing left to load the stack's instance keeps it
//! (`stack.keep-thumbnail`), the editor closes, and the kept picture shows. A place that goes
//! drops its editor, and with it its turn in the queue. A thumbnail is of its block's one shape: a
//! place of another shape has a picture of its own drawn in the same queue, not kept. One for a
//! light theme where the thumbnail is of a dark one, or the other way round, is the stack's to keep.
//! One in a place larger than a thumbnail is drawn live, at its place's size, if it is one of the
//! few that are (`most_open`), and so is one whose block the root shows live elsewhere, until
//! neither is so; the other large ones have a picture as large drawn in the queue. One whose block's
//! head moves (`stack.previewed-heads`), or anything it was drawn from of other blocks, is asked for
//! again, its picture showing meanwhile; one whose block, or one it was drawn from, cannot be read any
//! more shows no picture.
//! What an editor drawing one of these places as previews is drawn in turns of its own, as its
//! render waits for them. One whose content
//! does not come is late: at most `LATE_AT_ONCE` keep their editors waiting for it. All are asked for
//! again once the stack connects, and one each time a render is kept, as content does come then.

use std::{
    cell::{OnceCell, RefCell},
    collections::VecDeque,
    rc::{Rc, Weak},
    sync::Arc,
    time::Duration,
};

use crate::stack::ThumbnailAnswer;
use be_wasm_stack_api::EditorApp;
use be_wasm_stack_api::Given;
use be_wasm_stack_api::GivenOf;
use be_wasm_stack_api::IntrinsicSize;
use be_wasm_stack_api::OpenedIn;
use be_wasm_stack_api::PictureGiven;
use be_wasm_stack_api::PictureStands;
use be_wasm_stack_api::PreviewPicture;
use be_wasm_stack_api::PreviewedHeads;
use be_wasm_stack_api::Shown;

use crate::changes::changed;
use crate::stack::{Drawn, Keep};

use super::drawn_at::same_shape;
use super::{
    ALREADY_OPEN_ABOVE, Child, Editor, Embedded, Embedding, Opener, PREVIEW_PIXELS, Showing,
    SpawnWith, Spawning, Unopened, close, most_open, open_with, preview_screen_of,
};
use be_lib_geometry::{Vec2, vec2};
use uuid::Uuid;

/// How many renders run at once, so a folder of many blocks never starts their apps together.
pub(super) const RENDERS_AT_ONCE: usize = 2;

/// How long a render keeps its turn waiting for a frame with nothing left to load, from when its
/// app runs: an app's own start is bounded apart (`LOAD_TIMEOUT`), and says nothing of the block.
/// One whose app has drawn nothing by then gives up; one whose view says that it still loads (its
/// content is on its way, or could not be read yet) goes on without a turn, and is kept once that
/// has come.
pub(super) const RENDER_TIMEOUT: Duration = Duration::from_secs(10);

/// How many renders past `RENDER_TIMEOUT` keep their editors, waiting for what they show: one
/// more has the one that waited longest give up its own, so a folder of blocks whose content is
/// not on the device never has them all run.
pub(super) const LATE_AT_ONCE: usize = 2;

/// The most pixels along a thumbnail's longer side (be-block's `THUMBNAIL_PIXELS`).
pub(super) const THUMBNAIL_PIXELS: f32 = 384.0;

/// A picture a preview shows that no editor draws any more, offered to its placer already.
#[derive(Clone, Debug)]
pub(super) struct Picture {
    pub(super) image: u64,
    /// The size in pixels it was drawn at, exactly.
    pub(super) size: Vec2,
    /// Whether it was drawn in a light theme.
    pub(super) light: bool,
    pub(super) of: Rc<Contents>,
}

/// What a picture may show of other blocks, those inside it among them, and how that stood, by an id
/// the stack says by how it stands since: once the stack has said it.
#[derive(Debug)]
pub(super) struct Shows {
    id: u64,
    given: OnceCell<Arc<[Given]>>,
}

impl Shows {
    fn unsaid() -> Self {
        let id = RENDERS.with_borrow_mut(|renders| {
            renders.next_id += 1;
            renders.next_id
        });
        let given = OnceCell::new();
        Self { id, given }
    }

    pub(super) fn of(given: Vec<Given>) -> Rc<Self> {
        let shows = Self::unsaid();
        shows.say(given);
        Rc::new(shows)
    }

    fn say(&self, given: Vec<Given>) {
        let _ = self.given.set(given.into());
    }

    /// How that stands, where it is otherwise than it did.
    fn stands(&self) -> Option<PictureStands> {
        STANDS.with_borrow(|stands| {
            let mut pictures = stands.pictures.iter();
            pictures.find(|stands| stands.id == self.id).copied()
        })
    }

    /// Whether some of it cannot be read any more.
    fn gone(&self) -> bool {
        self.stands().is_some_and(|stands| stands.now.is_none())
    }
}

/// What a picture shows.
#[derive(Clone, Debug)]
pub(super) struct Contents {
    pub(super) shows: Rc<Shows>,
    /// Whether it lacks nothing that may yet come: no preview in it is a label or an older picture in
    /// place of one that failed or came late.
    pub(super) whole: bool,
    /// The blocks it leaves out as they are open above it, not in it themselves: drawn anywhere
    /// else it would show them.
    pub(super) above: Vec<Uuid>,
    /// How large its block wants to be shown, in points, if it says.
    pub(super) intrinsic: Option<IntrinsicSize>,
    /// Whether it shows nothing, as its block has nothing to picture: its label shows in its place.
    pub(super) empty: bool,
}

impl Contents {
    /// Whether it is its block's wherever that is shown: only such a one is kept.
    fn anywhere(&self) -> bool {
        self.whole && self.above.is_empty()
    }
}

impl Default for Contents {
    fn default() -> Self {
        Self {
            shows: Shows::of(Vec::new()),
            whole: true,
            above: Vec::new(),
            intrinsic: None,
            empty: false,
        }
    }
}

impl Picture {
    /// Whether it shows as it should in a place `place` pixels big, in a theme that is `light` or
    /// not, if maybe blurred.
    fn suits(&self, place: Vec2, light: bool) -> bool {
        self.light == light && same_shape(self.size, place, SHAPE)
    }

    /// Whether it is as good there as one drawn for it.
    fn serves(&self, place: Vec2, light: bool) -> bool {
        let wanted = place.x.max(place.y).min(PREVIEW_PIXELS);
        self.suits(place, light) && self.size.x.max(self.size.y) >= wanted * LEAST_PART
    }
}

/// Where a preview's picture comes from.
#[derive(Default)]
pub(super) enum Thumb {
    /// Its editor draws it live: its block has no content to draw a thumbnail from, or it is not
    /// placed as a preview.
    #[default]
    Live,
    /// Its editor draws it live while it is one of the large ones that are open (`most_open`), or its
    /// block is shown live elsewhere in the root, where it may be edited: once neither is so, its
    /// thumbnail is asked for as for one newly placed. Shows the picture it had until its editor
    /// presents its block's content.
    Open { stale: Option<Picture> },
    /// Its kept thumbnail is asked for, the picture it had shown meanwhile.
    Asking { stale: Option<Picture> },
    /// A picture that serves its place, or what a render that failed left of one: asked for again
    /// once its block changes, or it serves its place no more.
    Kept(Picture),
    /// Waiting its turn to be drawn from its block's content `source`, showing its stale
    /// picture meanwhile if it has one.
    Queued {
        stale: Option<Picture>,
        editor: EditorApp,
        source: Vec<u8>,
        /// Whether its picture is its place's alone, whose shape is not that of the thumbnail its
        /// block has: not kept as its block's.
        own: bool,
    },
    /// Being drawn by its editor, which the host keeps a frame of once nothing in it loads.
    Rendering {
        stale: Option<Picture>,
        app: String,
        /// The content it is drawn from, as read before its editor opened: edits made while
        /// it draws leave the kept picture stale, not wrongly current.
        source: Vec<u8>,
        /// As `Queued` says.
        own: bool,
        /// Whether it is drawn as large as its place, larger than a thumbnail, for that alone.
        large: bool,
        keeping: bool,
        /// Its place among the renders running, freed as it ends or its editor goes, or once it
        /// has waited for `RENDER_TIMEOUT`.
        slot: Option<Slot>,
    },
    /// Its render ended: the next settle closes its editor and shows the picture kept, or else its
    /// stale one if that suits its place.
    Rendered {
        stale: Option<Picture>,
        kept: Option<Picture>,
        large: bool,
    },
    /// Its render failed, or its editor did not open, and it has no picture that suits its place: it
    /// shows its label, until its block or one inside it changes, or its place does.
    Failed(Failed),
    /// Its place is under a pixel high or wide, or its turn came in a page that nothing shows: nothing
    /// is drawn for it.
    Unseen { stale: Option<Picture> },
    /// What it shows could not be read while the stack was not connected, or had not come when its
    /// render gave up its editor: its stale picture, or its label, until it is asked for `again`, or
    /// its block's head moves.
    Late { stale: Option<Picture>, again: bool },
}

/// What a render that failed was for.
#[derive(Clone, Debug)]
pub(super) struct Failed {
    pub(super) large: bool,
    /// The size of its place in pixels.
    pub(super) place: Vec2,
    pub(super) light: bool,
    /// What it may have shown of other blocks, any of which may be why.
    pub(super) shows: Rc<Shows>,
}

impl Failed {
    /// Whether another place, or theme, may show it.
    fn elsewhere(&self, place: Vec2, light: bool) -> bool {
        (large(place) && !self.large)
            || self.light != light
            || !same_shape(self.place, place, SHAPE)
    }
}

impl Thumb {
    /// What the picture it shows may show of other blocks, or the render that failed.
    fn shows(&self) -> Option<&Rc<Shows>> {
        match self {
            Self::Failed(failed) => Some(&failed.shows),
            _ => Some(&self.picture()?.of.shows),
        }
    }

    /// The picture it shows that no editor of its draws.
    fn picture(&self) -> Option<&Picture> {
        match self {
            Self::Live | Self::Failed(_) => None,
            Self::Kept(picture) => Some(picture),
            Self::Open { stale }
            | Self::Asking { stale }
            | Self::Queued { stale, .. }
            | Self::Rendering { stale, .. }
            | Self::Rendered { stale, .. }
            | Self::Unseen { stale }
            | Self::Late { stale, .. } => stale.as_ref(),
        }
    }
}

/// How far a render's editor got.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Progress {
    /// Its app does not run yet.
    Starting,
    /// The view it draws still loads.
    Loading,
    /// Nothing is left to load.
    Loaded,
}

/// A render's place among the `RENDERS_AT_ONCE` that may run.
pub(super) struct Slot {
    /// When its `RENDER_TIMEOUT` started, on the frame clock: put off as long as its app
    /// starts, and anew with each `progress` after.
    started: Duration,
    progress: Progress,
    lane: usize,
}

impl Slot {
    /// Takes a place in the lane `lane` for a render started at the frame clock's `started`.
    pub(super) fn taken(started: Duration, lane: usize) -> Self {
        RENDERS.with_borrow_mut(|renders| renders.running.push((started, lane)));
        Self {
            started,
            progress: Progress::Starting,
            lane,
        }
    }

    /// Takes in how far its editor is at the frame clock's `now`.
    fn progressed(&mut self, progress: Progress, now: Duration) {
        if self.progress == progress && progress != Progress::Starting {
            return;
        }
        RENDERS.with_borrow_mut(|renders| {
            renders.loading -= usize::from(self.progress == Progress::Loading);
            renders.loading += usize::from(progress == Progress::Loading);
            *renders.at((self.started, self.lane)) = now;
        });
        self.progress = progress;
        self.started = now;
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        RENDERS.with_borrow_mut(|renders| {
            renders.loading -= usize::from(self.progress == Progress::Loading);
            let of = (self.started, self.lane);
            let own = renders.running.iter().position(|at| *at == of);
            renders
                .running
                .swap_remove(own.expect("a slot is among those running"));
        });
    }
}

#[derive(Default)]
struct Renders {
    /// When the time of each of those running started (`Slot::started`), and its lane: how many
    /// renders it is drawn for, each inside the one before. `RENDERS_AT_ONCE` run in each lane, as
    /// one waits for those inside it.
    running: Vec<(Duration, usize)>,
    /// The frame clock as `due` was last told it.
    now: Duration,
    /// How many of those running show a view that still loads.
    loading: usize,
    queued: VecDeque<Weak<Editor>>,
    /// Those past `RENDER_TIMEOUT` that wait on with their editors, the longest first.
    waiting: VecDeque<Weak<Editor>>,
    /// The editors of those `Thumb::Late` that are not asked for again yet, the first to be first.
    late: VecDeque<Weak<Editor>>,
    connected: bool,
    /// The image the next kept thumbnail is offered as.
    next_image: u64,
    /// The last `Shows::id`.
    next_id: u64,
    /// The blocks, with the content they were drawn from, whose renders failed.
    failed: be_lib_stable_hash::HashSet<(Uuid, Vec<u8>)>,
}

impl Renders {
    /// When the time of the one running `of` (when its time started, and its lane) did, to start it
    /// anew.
    fn at(&mut self, of: (Duration, usize)) -> &mut Duration {
        let mut running = self.running.iter_mut();
        let found = running.find(|at| **at == of);
        &mut found.expect("a slot is among those running").0
    }

    /// Whether another may start in the lane `lane`.
    fn free(&self, lane: usize) -> bool {
        self.running
            .iter()
            .filter(|(_, held)| *held == lane)
            .count()
            < RENDERS_AT_ONCE
    }
}

thread_local! {
    static RENDERS: RefCell<Renders> = RefCell::new(Renders::default());
    /// How the previews stand, as the stack said last.
    static STANDS: RefCell<PreviewedHeads> = RefCell::default();
}

/// When the next render running has had its turn (`RENDER_TIMEOUT`), on the frame clock.
pub(super) fn next() -> Option<Duration> {
    RENDERS.with_borrow(|renders| {
        let ends = renders
            .running
            .iter()
            .map(|(started, _)| *started + RENDER_TIMEOUT);
        ends.filter(|end| *end > renders.now).min()
    })
}

/// Marks that something changed once the frame clock's `now` passes the end of a render's turn, for
/// the settle that follows to give it up.
pub(super) fn due(now: Duration) {
    let due = next().is_some_and(|end| end <= now);
    RENDERS.with_borrow_mut(|renders| renders.now = now);
    if due {
        changed();
    }
}

/// Takes in whether the stack is connected, as it says: once it is again, the renders that waited
/// for content are asked for again. Answers whether it has just connected.
pub(crate) fn connected(now: bool) -> bool {
    let waited = RENDERS.with_borrow_mut(|renders| {
        let was = std::mem::replace(&mut renders.connected, now);
        (now && !was).then(|| std::mem::take(&mut renders.waiting))
    });
    let Some(waited) = waited else {
        return false;
    };
    for editor in waited.iter().filter_map(Weak::upgrade) {
        give_way(&editor);
    }
    while late_again() {}
    true
}

/// Has the first of those late asked for again, by the next settle. Answers whether there was one.
fn late_again() -> bool {
    while let Some(late) = RENDERS.with_borrow_mut(|renders| renders.late.pop_front()) {
        if let Some(editor) = late.upgrade()
            && let Thumb::Late { again, .. } = &mut *editor.thumbnail.borrow_mut()
        {
            *again = true;
            return true;
        }
    }
    false
}

/// `editor`'s thumbnail is late, showing its `stale` picture meanwhile.
fn late(editor: &Rc<Editor>, stale: Option<Picture>) {
    *editor.thumbnail.borrow_mut() = Thumb::Late {
        stale,
        again: false,
    };
    RENDERS.with_borrow_mut(|renders| {
        let held = |held: &Weak<Editor>| {
            held.upgrade()
                .is_some_and(|held| !Rc::ptr_eq(&held, editor))
        };
        renders.late.retain(held);
        renders.late.push_back(Rc::downgrade(editor));
    });
}

/// What a preview's thumbnail was asked for at.
#[derive(Default)]
pub(super) struct Heads {
    /// The head the last answer read it at, empty for a block it could not read.
    read: Vec<u8>,
    /// The one the stack said that it was last asked for again at.
    heard: Vec<u8>,
    /// How what its picture shows of others stood (`PictureStands::now`) as it was last asked for
    /// again for that: once for each change, whatever comes of it.
    asked: Option<u64>,
}

/// Takes in how the previews stand now, as the stack says.
pub(crate) fn previewed_at(heads: PreviewedHeads) {
    STANDS.set(heads);
    changed();
}

/// How the content of `child`'s block stands, where that is known.
fn head_now(child: &Child) -> Option<Vec<u8>> {
    let block = child.block?;
    STANDS.with_borrow(|stands| {
        let mut heads = stands.heads.iter();
        let found = heads.find(|head| head.block == block)?;
        Some(found.head.clone())
    })
}

/// Whether `child`'s block has a head its thumbnail was not asked for at yet, or what that shows of
/// others stands otherwise: it was edited since, here or elsewhere. Once for each.
fn moved(child: &Child) -> bool {
    let mut heads = child.editor.heads.borrow_mut();
    let own = head_now(child).filter(|own| *own != heads.read && *own != heads.heard);
    if let Some(own) = own {
        heads.heard = own;
        return true;
    }
    let thumbnail = child.editor.thumbnail.borrow();
    let now = thumbnail.shows().and_then(|shows| shows.stands()?.now);
    if now.is_none() || now == heads.asked {
        return false;
    }
    heads.asked = now;
    // It may have failed for what changed.
    if let Some(block) = child.block {
        forget_failed(block);
    }
    true
}

/// Whether `child`'s block was edited since its picture was drawn.
fn edited(child: &Child) -> bool {
    head_now(child).is_some_and(|head| head != child.editor.heads.borrow().read)
}

/// Whether `child`'s block, which could be read as its thumbnail was asked for, cannot be any more:
/// it was deleted, or is shared with this account no more. Once.
fn gone(child: &Child) -> bool {
    let mut heads = child.editor.heads.borrow_mut();
    if heads.read.is_empty() || !head_now(child).is_some_and(|head| head.is_empty()) {
        return false;
    }
    *heads = Heads::default();
    true
}

/// `editor`'s thumbnail was read at its block's head `head`. What it was asked for again at stays:
/// where the answer says another head than the stack's graph for good, as for one whose content
/// has yet to be sealed, it is asked for once more and not for ever.
pub(super) fn read_at(editor: &Editor, head: &[u8]) {
    editor.heads.borrow_mut().read = head.to_vec();
}

/// A new image id for a kept thumbnail offered to `placer`, within the 48 bits a painting
/// names a picture by.
fn next_image(placer: u64) -> u64 {
    let count = RENDERS.with_borrow_mut(|renders| {
        renders.next_image += 1;
        renders.next_image
    });
    use std::hash::{Hash, Hasher};
    let mut hasher = std::hash::DefaultHasher::new();
    ("thumbnail", placer, count).hash(&mut hasher);
    (hasher.finish() & super::PICTURE_IDS).max(1)
}

/// The picture a preview shows from its thumbnail, if it shows one: kept, or stale while it
/// waits or its editor has not presented its block's content yet.
pub(super) fn picture(child: &Child) -> Option<PreviewPicture> {
    Some(PreviewPicture {
        surface: None,
        image: shown(child).or_else(|| last(child))?.image,
        offered: None,
    })
}

/// Whether its picture is asked for or drawn anew, a stale one meanwhile.
pub(super) fn waits(editor: &Editor) -> bool {
    matches!(
        &*editor.thumbnail.borrow(),
        Thumb::Asking { .. }
            | Thumb::Queued { .. }
            | Thumb::Rendering { .. }
            | Thumb::Rendered { .. }
    )
}

/// Whether one that `editor` places does, or the stack has yet to say what it shows of others.
fn inner_waits(editor: &Editor) -> bool {
    let children = editor.nested.borrow();
    let mut placed = children
        .shown
        .iter()
        .filter(|child| child.placed && child.previewed());
    placed.any(|child| {
        let shows = shown(child).map(|picture| Rc::clone(&picture.of.shows));
        waits(&child.editor) || shows.is_some_and(|shows| shows.given.get().is_none())
    })
}

/// The picture `child`, not shown as a preview, shows until its editor draws it: the last of the
/// one that showed it as one (`Editor::last`).
pub(super) fn last(child: &Child) -> Option<Picture> {
    let editor = &child.editor;
    if child.previewed() || matches!(&*editor.showing.borrow(), Showing::Failed(_)) {
        return None;
    }
    let drawn = (child.hosted()).is_some_and(|(app, editor)| app.has_content(child.screen(editor)));
    if drawn && editor.last.borrow().is_some() {
        // What it shows is newer from here on.
        *editor.last.quietly() = None;
    }
    editor.last.borrow().clone()
}

/// The last picture `child` showed in the app `placer`, for the editor that takes its place.
pub(super) fn left(child: &Child, placer: u64) -> Option<Picture> {
    let own = || shown(child).or_else(|| drawn(child, placer));
    let picture = match child.previewed() {
        true => own(),
        false => last(child),
    };
    picture.filter(|picture| !gone(child) && !picture.of.shows.gone())
}

/// How large the block of that picture wants to be shown, if it says: what its editor would say,
/// were one open.
pub(super) fn intrinsic(child: &Child) -> Option<IntrinsicSize> {
    shown(child).filter(|_| child.previewed())?.of.intrinsic
}

/// Whether the block of a preview has nothing to picture, by the picture it shows or else by its
/// editor.
pub(super) fn empty(child: &Child) -> bool {
    match shown(child) {
        Some(picture) => picture.of.empty,
        None => child.hosted().is_some_and(says_empty),
    }
}

/// Whether what `app` drew last of the preview of its editor `opened` is of nothing.
fn says_empty((app, opened): (Embedded, be_sdk_api::EditorInstanceId)) -> bool {
    let screen = preview_screen_of(opened);
    !app.loading(screen) && app.empty(screen)
}

/// What the picture `child` shows was given of other blocks, or its render that failed.
pub(super) fn given(child: &Child) -> Option<PictureGiven> {
    let shows = match &*child.editor.thumbnail.borrow() {
        Thumb::Failed(failed) => Rc::clone(&failed.shows),
        _ => Rc::clone(&shown(child).or_else(|| last(child))?.of.shows),
    };
    let given = shows.given.get().filter(|given| !given.is_empty())?;
    Some(PictureGiven {
        id: shows.id,
        given: Arc::clone(given),
    })
}

fn shown(child: &Child) -> Option<Picture> {
    let thumb = child.editor.thumbnail.borrow();
    let picture = thumb.picture()?;
    let presented = child.hosted().is_some_and(|(app, editor)| {
        let screen = preview_screen_of(editor);
        match &*thumb {
            // What else it shows may never come.
            Thumb::Open { .. } => app.has_content(screen),
            Thumb::Rendering { .. } => app.presented(screen).is_some() && !lacks(&app, screen),
            _ => false,
        }
    });
    (!presented).then(|| picture.clone())
}

/// Whether its editor is drawing its thumbnail at the thumbnail's size, which its preview view is
/// asked at then.
pub(super) fn drawn_small(editor: &Editor) -> bool {
    matches!(
        &*editor.thumbnail.borrow(),
        Thumb::Rendering { large: false, .. }
    )
}

/// Whether its editor is drawing its picture in the queue's turn, to close once it is kept.
pub(super) fn rendering(editor: &Editor) -> bool {
    matches!(&*editor.thumbnail.borrow(), Thumb::Rendering { .. })
}

/// Whether it shows its kept thumbnail, or came too late for one, and opens no editor: nothing is
/// opening for it. One still asked for or waiting to be drawn is, so a settle waits for its
/// picture, but not for its turn while the renders running wait for content that cannot come, as
/// the stack is not connected.
pub(super) fn kept(editor: &Editor) -> bool {
    match &*editor.thumbnail.borrow() {
        Thumb::Kept { .. } | Thumb::Late { .. } | Thumb::Failed(_) | Thumb::Unseen { .. } => true,
        Thumb::Queued { .. } => {
            RENDERS.with_borrow(|renders| !renders.connected && renders.loading >= RENDERS_AT_ONCE)
        }
        _ => false,
    }
}

/// The raster a preview being drawn as a thumbnail is asked at: its longer side
/// `THUMBNAIL_PIXELS`.
pub(super) fn raster(size: Vec2) -> f32 {
    THUMBNAIL_PIXELS / size.x.max(size.y).max(1.0)
}

/// The screen a preview placed as `placement` asks of its editor `editor` while it is drawn as
/// its thumbnail: its preview view at `raster`, never more than `THUMBNAIL_PIXELS` along a
/// side, which a rounding up of the raster's pixels could pass and the host would refuse.
pub(super) fn screen(
    placement: &be_sdk_api::ChildPlacement,
    editor: be_sdk_api::EditorInstanceId,
) -> be_sdk_api::ScreenRequest {
    let mut screen = super::preview_screen(placement, editor, raster(placement.rect.size()));
    let most = THUMBNAIL_PIXELS as u32;
    screen.metrics.pixel_width = screen.metrics.pixel_width.min(most);
    screen.metrics.pixel_height = screen.metrics.pixel_height.min(most);
    screen
}

/// Opens `child`, a block placed as a preview by an editor of the app `placer`: from its kept
/// thumbnail when the host has a current one, else queued to be drawn, showing `stale` meanwhile.
pub(super) fn spawn(
    child: &Child,
    placer: u64,
    stale: Option<Picture>,
    spawning: &Spawning,
    now: Duration,
) {
    let Shown::Block(block) = &child.shown else {
        return;
    };
    let block = block.block;
    let place = place_of(child);
    if unseen(place) {
        return hide(&child.editor, stale);
    }
    let editor = Rc::downgrade(&child.editor);
    *child.editor.thumbnail.borrow_mut() = Thumb::Asking {
        stale: stale.clone(),
    };
    let shown = child.editor.shown.clone();
    let after = child.made_after(placer);
    let with = SpawnWith {
        surface: spawning.surface.clone(),
        fonts: Rc::clone(&spawning.fonts),
        now,
    };
    let wake = Rc::clone(&spawning.wake);
    be_wasm_ops::guest::spawn(async move {
        let app = crate::stack::reached(|stack| stack.editor_of(shown.clone(), after)).await;
        let app = match app {
            Ok(Ok(app)) => app,
            Ok(Err(why)) => return fail(&editor, why, &wake),
            Err(error) => {
                let why = format!("the host did not answer which app edits the block: {error}");
                return fail(&editor, why, &wake);
            }
        };
        if !app.preview {
            if let Some(editor) = asking(&editor) {
                *editor.thumbnail.borrow_mut() = Thumb::Live;
                *editor.showing.borrow_mut() = Showing::Label;
            }
            return wake();
        }
        let image = next_image(placer);
        let light = crate::settings::light();
        // A host that draws nothing has no picture to keep, nor to offer.
        let answer = match with.surface.render {
            true => {
                crate::stack::reached(|stack| stack.thumbnail(placer, block, image, light)).await
            }
            false => Ok(Ok(ThumbnailAnswer::default())),
        };
        let answer = match answer {
            Ok(Ok(answer)) => answer,
            // Its content is not on the device: drawing it would wait for the same.
            _ if !RENDERS.with_borrow(|renders| renders.connected) => {
                if let Some(editor) = asking(&editor) {
                    if stale.is_none() {
                        *editor.showing.borrow_mut() = Showing::Label;
                    }
                    late(&editor, stale);
                }
                return wake();
            }
            // Not to be read yet, as before its key has come: its editor draws it once it is.
            _ => ThumbnailAnswer::default(),
        };
        // The host offered a kept one as it answered: the placer holds it until no child of it
        // names it (`pictures`).
        if let Some(kept) = &answer.kept {
            super::pictures::kept(placer, image, kept.width, kept.height);
        }
        let Some(held) = asking(&editor) else {
            return;
        };
        let ThumbnailAnswer { head, source, kept } = answer;
        read_at(&held, &head);
        let place = drawn_place(&held).unwrap_or(place);
        let light = crate::settings::light();
        let large = large(place);
        let current = (kept.as_ref()).is_some_and(|kept| kept.current && kept.app == app.app);
        if current {
            held.wanted.set(None);
        }
        let kept = kept.map(|kept| Picture {
            image,
            size: vec2(kept.width as f32, kept.height as f32),
            light: kept.light,
            of: Rc::new(Contents {
                shows: Shows::of(kept.given),
                intrinsic: kept.intrinsic,
                empty: kept.empty,
                ..Contents::default()
            }),
        });
        // One of another shape alone: the stack keeps one for another theme beside it.
        let own = current && (kept.as_ref()).is_some_and(|kept| kept.light == light);
        let suits = |picture: &Picture| picture.suits(place, light);
        // The picture it had is as new as a stale one kept, or newer. A render waits for the
        // pictures inside it, so one there shows none that is stale, which it would be kept with.
        let picture = match current || held.lane.get() == 0 {
            true => (stale.clone().filter(suits))
                .or(kept.clone().filter(suits))
                .or(stale),
            false => None,
        };
        let thumb = match kept.filter(|kept| current && kept.serves(place, light)) {
            // Its editor draws it at its place's size, its thumbnail stretched until it has.
            _ if large && held.rank.open() == Some(true) => Some(Thumb::Open { stale: picture }),
            Some(kept) => Some(Thumb::Kept(kept)),
            // A block with no content (or whose content could not be read) has nothing a kept
            // picture could be current for.
            None if source.is_empty() && !large => None,
            // Drawn from this content already and failed.
            None if !large && failed(block, &source) => {
                let failed = Failed {
                    large,
                    place,
                    light,
                    shows: Shows::of(Vec::new()),
                };
                let thumb = failure(picture, failed);
                if matches!(thumb, Thumb::Failed(_)) {
                    *held.showing.borrow_mut() = Showing::Label;
                }
                Some(thumb)
            }
            None => Some(queue(&editor, picture, app.clone(), source, own || large)),
        };
        let draw_live = matches!(thumb, None | Some(Thumb::Open { .. }));
        *held.thumbnail.borrow_mut() = thumb.unwrap_or(Thumb::Live);
        let opener = draw_live.then(|| Opener::new(&held));
        drop(held);
        match opener {
            Some(opener) => live(app, shown, &with, &opener, &wake).await,
            None => wake(),
        }
    });
}

/// `editor`, while its kept thumbnail is still asked for: not gone, nor drawn live meanwhile.
fn asking(editor: &Weak<Editor>) -> Option<Rc<Editor>> {
    editor
        .upgrade()
        .filter(|editor| matches!(&*editor.thumbnail.borrow(), Thumb::Asking { .. }))
}

/// The size in pixels `editor`'s preview is drawn at, once it was placed (`drawn_at`).
fn drawn_place(editor: &Editor) -> Option<Vec2> {
    Some(editor.drawn_at.borrow().size()?.pixels())
}

/// The size in pixels `child`'s preview is drawn at: as it is placed now, if it is for the first
/// time.
fn place_of(child: &Child) -> Vec2 {
    drawn_place(&child.editor).unwrap_or(child.placement.rect.size() * child.raster)
}

/// Whether a place `place` pixels big is larger than a thumbnail is, which stretched to it would
/// show blurred: its editor draws its preview for it.
pub(super) fn large(place: Vec2) -> bool {
    place.x.max(place.y) * LEAST_PART > THUMBNAIL_PIXELS
}

/// How much of a place's longer side a picture shown there covers at least.
const LEAST_PART: f32 = 0.95;

/// How far the shape of a thumbnail may be from its place's, as a part of it.
const SHAPE: f32 = 0.1;

/// Whether a place `place` pixels big has none to draw a picture on.
fn unseen(place: Vec2) -> bool {
    place.x < 1.0 || place.y < 1.0
}

/// Whether `editor` lies in one that nothing shows, as in a hidden tab: nothing it draws is painted
/// (`EditorShown::hidden`), so a render would only hold its turn.
fn hidden(editor: &Editor) -> bool {
    let placer = editor.placer.borrow();
    (placer.as_ref()).is_some_and(|(placer, placing)| placer.shows(*placing).hidden)
}

/// Has `editor` draw nothing, its place being `unseen` or `hidden`, showing `stale` there, or its label in
/// one `unseen`: in one `hidden` its picture is on its way, as it is asked for once that shows.
fn hide(editor: &Editor, stale: Option<Picture>) {
    let stale = stale.filter(|stale| !stale.of.empty);
    let waits = stale.is_some() || hidden(editor);
    *editor.showing.borrow_mut() = match waits {
        true => Showing::Opening,
        false => Showing::Label,
    };
    *editor.thumbnail.borrow_mut() = Thumb::Unseen { stale };
}

/// What a render that `failed` leaves of one whose picture was `stale`.
fn failure(stale: Option<Picture>, failed: Failed) -> Thumb {
    match stale.filter(|stale| stale.suits(failed.place, failed.light)) {
        Some(stale) => Thumb::Kept(Picture {
            // As good as it gets until its block changes.
            size: failed.place,
            of: Rc::new(Contents {
                whole: false,
                ..Contents::clone(&stale.of)
            }),
            ..stale
        }),
        None => Thumb::Failed(failed),
    }
}

/// Opens an editor for `opener` to draw its preview live.
async fn live(
    app: EditorApp,
    shown: Shown,
    with: &SpawnWith,
    opener: &Opener,
    wake: &Rc<dyn Fn()>,
) {
    let opened = open_with(app, shown, true, with).await;
    super::opened_editor(opener, opened, true, wake);
}

/// Opens `child`'s editor to draw its preview live, in place of a picture kept,
/// queued or asked for, showing `stale` meanwhile.
fn go_live(child: &Child, stale: Option<Picture>, spawning: &Spawning, now: Duration) {
    *child.editor.thumbnail.borrow_mut() = Thumb::Open { stale };
    *child.editor.showing.borrow_mut() = Showing::Opening;
    let editor = Rc::downgrade(&child.editor);
    let opener = Opener::new(&child.editor);
    let shown = child.editor.shown.clone();
    let with = SpawnWith {
        surface: spawning.surface.clone(),
        fonts: Rc::clone(&spawning.fonts),
        now,
    };
    let wake = Rc::clone(&spawning.wake);
    be_wasm_ops::guest::spawn(async move {
        match crate::stack::reached(|stack| stack.editor_of(shown.clone(), None)).await {
            Ok(Ok(app)) => live(app, shown, &with, &opener, &wake).await,
            Ok(Err(why)) => fail(&editor, why, &wake),
            Err(error) => fail(
                &editor,
                format!("the host did not answer which app edits the block: {error}"),
                &wake,
            ),
        }
    });
}

fn fail(editor: &Weak<Editor>, why: String, wake: &Rc<dyn Fn()>) {
    if let Some(editor) = editor.upgrade() {
        *editor.thumbnail.borrow_mut() = Thumb::Live;
        *editor.showing.borrow_mut() = Showing::Failed(why);
    }
    wake();
}

pub(super) fn queue(
    editor: &Weak<Editor>,
    stale: Option<Picture>,
    app: EditorApp,
    source: Vec<u8>,
    own: bool,
) -> Thumb {
    RENDERS.with_borrow_mut(|renders| renders.queued.push_back(editor.clone()));
    Thumb::Queued {
        stale,
        editor: app,
        source,
        own,
    }
}

/// Starts the renders queued while fewer than `RENDERS_AT_ONCE` run in their lane, skipping those whose place
/// went (their editor is gone) or that no longer wait.
pub(super) fn pump(spawning: &Spawning, now: Duration) {
    while let Some((editor, app)) = start_next(now) {
        let opener = Opener::new(&editor);
        let shown = editor.shown.clone();
        let with = SpawnWith {
            surface: spawning.surface.clone(),
            fonts: Rc::clone(&spawning.fonts),
            now,
        };
        let wake = Rc::clone(&spawning.wake);
        be_wasm_ops::guest::spawn(async move {
            let opened = open_with(app, shown, true, &with).await;
            match (&opened, opener.waits()) {
                // Shows its label, or its stale picture, and is tried again as any that failed.
                (Err(Unopened::Failed(_)), Some(editor)) => {
                    kept_as(&editor, None);
                    return wake();
                }
                // Its editor draws no preview, or its app stopped too often.
                (Err(_), Some(editor)) => *editor.thumbnail.borrow_mut() = Thumb::Live,
                _ => {}
            }
            super::opened_editor(&opener, opened, true, &wake);
        });
    }
}

/// Starts the next render queued, at the frame clock's `now`, if fewer than `RENDERS_AT_ONCE`
/// run in its lane, passing over a large one that may yet be drawn live (`most_open`): its editor, now `Thumb::Rendering`, and the app to open it in.
pub(super) fn start_next(now: Duration) -> Option<(Rc<Editor>, EditorApp)> {
    let editor = RENDERS.with_borrow_mut(|renders| {
        renders.queued.retain(|queued| {
            queued
                .upgrade()
                .is_some_and(|editor| matches!(&*editor.thumbnail.borrow(), Thumb::Queued { .. }))
        });
        let starts = |editor: &Editor| renders.free(editor.lane.get()) && !editor.rank.waits();
        let next = (renders.queued.iter())
            .position(|queued| queued.upgrade().is_some_and(|editor| starts(&editor)))?;
        renders.queued.remove(next)?.upgrade()
    })?;
    let Thumb::Queued {
        stale,
        editor: app,
        source,
        own,
    } = std::mem::take(&mut *editor.thumbnail.borrow_mut())
    else {
        unreachable!("only a queued thumbnail is started");
    };
    *editor.thumbnail.borrow_mut() = Thumb::Rendering {
        stale,
        app: app.app.clone(),
        source,
        own,
        large: drawn_place(&editor).is_some_and(large),
        keeping: false,
        slot: Some(Slot::taken(now, editor.lane.get())),
    };
    Some((editor, app))
}

/// Gives up `editor`'s render if it has had its `RENDER_TIMEOUT` by the frame clock's `now`,
/// its keep under way or not: an app may never answer for its picture. One whose view is still
/// loading gives its turn to the next, and waits on (`wait_on`), and one whose app still starts
/// keeps it. Answers whether it gave up.
pub(super) fn gave_up(editor: &Rc<Editor>, now: Duration, progress: Progress) -> bool {
    let loading = progress == Progress::Loading;
    match &mut *editor.thumbnail.quietly() {
        Thumb::Rendering { slot: held, .. } => {
            let Some(slot) = held else {
                return false;
            };
            slot.progressed(progress, now);
            if now < slot.started + RENDER_TIMEOUT {
                return false;
            }
            if loading {
                *held = None;
            }
        }
        _ => return false,
    }
    if loading {
        wait_on(editor);
        return false;
    }
    kept_as(editor, None)
}

/// Has `editor`'s render wait on without a turn, in place of the one that waited longest if
/// `LATE_AT_ONCE` do already.
fn wait_on(editor: &Rc<Editor>) {
    let gives_way = RENDERS.with_borrow_mut(|renders| {
        renders.waiting.retain(|waiting| {
            waiting.upgrade().is_some_and(|editor| {
                let thumbnail = editor.thumbnail.borrow();
                // One being kept has what it waited for.
                matches!(
                    &*thumbnail,
                    Thumb::Rendering {
                        slot: None,
                        keeping: false,
                        ..
                    }
                )
            })
        });
        renders.waiting.push_back(Rc::downgrade(editor));
        match renders.waiting.len() > LATE_AT_ONCE {
            true => renders.waiting.pop_front(),
            false => None,
        }
    });
    if let Some(longest) = gives_way.and_then(|longest| longest.upgrade()) {
        give_way(&longest);
    }
}

/// Ends `editor`'s render while it still waits for what it shows, for the next settle to close
/// its editor.
fn give_way(editor: &Rc<Editor>) {
    let stale = match &*editor.thumbnail.borrow() {
        Thumb::Rendering {
            keeping: false,
            stale,
            ..
        } => stale.clone(),
        _ => return,
    };
    late(editor, stale);
}

/// Moves `child`'s render on, in a settle, `lane` renders drawing what it lies in: keeps a frame of
/// its preview with nothing left to load, gives up past `RENDER_TIMEOUT` if its app drew nothing, and
/// once it ended closes its editor and shows the picture kept.
#[expect(clippy::too_many_arguments, reason = "what a settle hands every child")]
pub(super) fn step(
    child: &Child,
    placer: u64,
    lane: usize,
    spawning: &Spawning,
    now: Duration,
    embedding: &mut Embedding,
    live: &be_lib_stable_hash::HashSet<Uuid>,
) {
    let editor = &child.editor;
    if !child.previewed() {
        return;
    }
    editor.lane.set(lane);
    let place = place_of(child);
    let large = large(place);
    // One a render draws is never open: it is closed with that.
    let area = (large && lane == 0).then_some(place.x * place.y);
    most_open::placed(child, area, now);
    if matches!(&*editor.showing.borrow(), Showing::Failed(_))
        || editor.closed.borrow().is_some()
        || !matches!(child.shown, Shown::Block(_))
    {
        return;
    }
    turn(child, placer, place, spawning, now, embedding, live);
    // Its editor may be open in an app that is told of it only once it runs.
    let progress = match child.hosted().filter(|(embedded, _)| embedded.started()) {
        None => Progress::Starting,
        Some((embedded, opened)) if lacks(&embedded, preview_screen_of(opened)) => {
            Progress::Loading
        }
        // One inside it may be drawn anew for the place its last frame gave it.
        Some(_) if inner_waits(editor) => Progress::Loading,
        Some(_) => Progress::Loaded,
    };
    if !gave_up(editor, now, progress) && progress == Progress::Loaded {
        keep_drawn(child, placer, spawning);
    }
    if !matches!(&*editor.thumbnail.borrow(), Thumb::Rendered { .. }) {
        return;
    }
    let Thumb::Rendered { stale, kept, large } =
        std::mem::take(&mut *editor.thumbnail.borrow_mut())
    else {
        return;
    };
    // Kept: shown from what was kept, as any preview with a current thumbnail is. Not kept (it took
    // too long, or the picture could not be read): its stale picture, or its label.
    let thumb = match kept {
        Some(kept) => Thumb::Kept(kept),
        None => {
            let failed = Failed {
                large,
                place,
                light: crate::settings::light(),
                shows: asked_given(child),
            };
            failure(stale, failed)
        }
    };
    // The stack is asked what it shows before that.
    close(editor, embedding, None);
    *editor.showing.borrow_mut() = match &thumb {
        Thumb::Failed(_) => Showing::Label,
        _ => Showing::Opening,
    };
    *editor.thumbnail.borrow_mut() = thumb;
}

/// Whether what `app` drew on `screen` lacks something that may yet come: what could not be read
/// while the stack is not connected may too.
pub(super) fn lacks(app: &Embedded, screen: be_sdk_api::ScreenId) -> bool {
    let connected = || RENDERS.with_borrow(|renders| renders.connected);
    app.loading(screen) || (app.failed(screen) && !connected())
}

/// What a preview is to do next.
#[derive(Debug, PartialEq)]
pub(super) enum Turn {
    Stay,
    /// Drawn by its editor from now on, which is to open.
    Open,
    /// The same, which is open.
    Stand,
    /// Its block, or one its picture shows, cannot be read any more, as its editor says itself: no
    /// picture of it is shown.
    Unread,
    /// Its thumbnail asked for again, showing the picture it has meanwhile.
    Ask,
    /// The same, showing none.
    Forget,
    /// Nothing drawn for it.
    Hide,
    /// The picture its editor drew last, for its place, kept as its own.
    Rest,
}

/// What `child`'s preview, in a place `place` pixels big, is to do next, its block shown live
/// `beside` it or not.
pub(super) fn next_turn(child: &Child, place: Vec2, beside: bool) -> Turn {
    let editor = &child.editor;
    let hosted = editor.hosted().is_some();
    let light = crate::settings::light();
    let large = large(place);
    let hidden = hidden(editor);
    // Drawn live too while its block is, not from a picture the edits made there would outdate.
    let opens = beside || editor.rank.open() == Some(true);
    let gone = gone(child)
        || editor
            .thumbnail
            .borrow()
            .picture()
            .is_some_and(|picture| picture.of.shows.gone());
    match &*editor.thumbnail.borrow() {
        Thumb::Unseen { .. } if gone => Turn::Forget,
        // Its editor was still opening as it was hidden.
        Thumb::Unseen { .. } if hosted => Turn::Hide,
        Thumb::Unseen { .. } if unseen(place) || hidden => Turn::Stay,
        Thumb::Unseen { .. } => Turn::Ask,
        // Its label, which its editor draws no preview for, or one that is opening.
        Thumb::Live if !hosted => Turn::Stay,
        _ if unseen(place) => Turn::Hide,
        Thumb::Live | Thumb::Open { .. } if gone => Turn::Unread,
        _ if gone => Turn::Forget,
        Thumb::Queued { .. } | Thumb::Rendering { keeping: false, .. } if hidden => Turn::Hide,
        // It may have something to picture by now, which it shows with no label before it.
        Thumb::Kept(picture) if hidden && picture.of.empty && edited(child) => Turn::Hide,
        _ if hidden => Turn::Stay,
        Thumb::Asking { .. } if beside => Turn::Open,
        Thumb::Kept(_) | Thumb::Queued { .. } | Thumb::Late { .. } | Thumb::Failed(_) if opens => {
            Turn::Open
        }
        Thumb::Kept(picture) if !picture.serves(place, light) || moved(child) => Turn::Ask,
        Thumb::Failed(failed) if failed.elsewhere(place, light) || moved(child) => Turn::Ask,
        Thumb::Late { again, .. } if *again || moved(child) => Turn::Ask,
        Thumb::Live if opens => Turn::Stand,
        // One with no content to draw a thumbnail from yet has some now, maybe.
        Thumb::Live if !editor.rank.waits() && (large || moved(child)) => Turn::Ask,
        Thumb::Open { .. } if !hosted || opens || editor.rank.waits() => Turn::Stay,
        Thumb::Open { .. } if large => Turn::Rest,
        Thumb::Open { .. } => Turn::Ask,
        _ => Turn::Stay,
    }
}

/// Has `child`'s preview, in a place `place` pixels big, take another turn where that changed, or
/// its block did.
fn turn(
    child: &Child,
    placer: u64,
    place: Vec2,
    spawning: &Spawning,
    now: Duration,
    embedding: &mut Embedding,
    live: &be_lib_stable_hash::HashSet<Uuid>,
) {
    let editor = &child.editor;
    let hosted = editor.hosted().is_some();
    if hosted && matches!(&*editor.thumbnail.borrow(), Thumb::Late { .. }) {
        close(editor, embedding, None);
        *editor.showing.borrow_mut() = match editor.thumbnail.borrow().picture() {
            Some(_) => Showing::Opening,
            None => Showing::Label,
        };
    }
    let beside = child.block.is_some_and(|block| live.contains(&block));
    let next = next_turn(child, place, beside);
    // The last its editor drew, if it has one open.
    let stale = || shown(child).or_else(|| drawn(child, placer));
    match next {
        Turn::Stay => {}
        Turn::Stand => *editor.thumbnail.borrow_mut() = Thumb::Open { stale: None },
        Turn::Unread => {
            if let Thumb::Open { stale } = &mut *editor.thumbnail.borrow_mut() {
                *stale = None;
            }
        }
        Turn::Open => go_live(child, stale(), spawning, now),
        Turn::Ask | Turn::Forget => {
            let stale = stale().filter(|_| matches!(next, Turn::Ask));
            close(editor, embedding, None);
            *editor.showing.borrow_mut() = Showing::Opening;
            spawn(child, placer, stale, spawning, now);
        }
        Turn::Hide => {
            let stale = stale();
            close(editor, embedding, None);
            hide(editor, stale);
        }
        Turn::Rest => {
            let stale = stale();
            let loads = child.hosted().is_some_and(|(app, opened)| {
                let screen = preview_screen_of(opened);
                app.loading(screen) || app.presented(screen).is_none()
            });
            close(editor, embedding, None);
            *editor.showing.borrow_mut() = Showing::Opening;
            match stale {
                Some(drawn) if !loads => *editor.thumbnail.borrow_mut() = Thumb::Kept(drawn),
                stale => spawn(child, placer, stale, spawning, now),
            }
        }
    }
}

/// The picture `child`'s open editor drew last that `placer` was offered.
fn drawn(child: &Child, placer: u64) -> Option<Picture> {
    let (app, opened) = child.hosted()?;
    let screen = preview_screen_of(opened);
    let image = super::pictures::shown(placer, child.child.0)?;
    let (width, height) = app.painted_size(screen)?;
    // Exactly, unless it has yet to draw it at the size it was asked for since.
    let exact = asked(child).filter(|(_, pixels)| *pixels == (width, height));
    Some(Picture {
        image,
        size: exact.map_or(vec2(width as f32, height as f32), |(size, _)| size),
        light: app.painted_light(screen)?,
        of: Rc::new(contents(child, asked_given(child))),
    })
}

/// What the picture `child`'s open editor drew may show of others, which the stack is asked for now,
/// before that editor is given more, or closed.
fn asked_given(child: &Child) -> Rc<Shows> {
    let shows = Rc::new(Shows::unsaid());
    let (editors, shown) = given_in(child);
    let said = crate::stack::reached(|stack| stack.given(editors, shown));
    let saying = Rc::clone(&shows);
    be_wasm_ops::guest::spawn(async move {
        saying.say(match said.await {
            Ok(Ok(given)) => given,
            // It is not known what it shows.
            _ => vec![Given {
                of: GivenOf::Other,
                was: Vec::new(),
            }],
        });
        changed();
    });
    shows
}

/// The size in pixels `child`'s editor is asked to draw its preview at, exactly, and in whole ones.
fn asked(child: &Child) -> Option<(Vec2, (u32, u32))> {
    let request = child.editor.preview.borrow();
    let metrics = &request.as_ref()?.metrics;
    let pixels = (metrics.pixel_width, metrics.pixel_height);
    Some((metrics.logical * metrics.raster, pixels))
}

/// What the picture `child`'s editor draws now shows, `shows` of others.
pub(super) fn contents(child: &Child, shows: Rc<Shows>) -> Contents {
    let mut above = Vec::new();
    let whole = whole(child, &mut child.block.into_iter().collect(), &mut above);
    let wants = (child.hosted()).and_then(|(app, editor)| app.intrinsic(editor));
    let wants = wants.map(|size| IntrinsicSize {
        width: size.x.round() as u32,
        height: size.y.round() as u32,
    });
    Contents {
        shows,
        whole,
        above,
        intrinsic: wants.filter(|size| size.width > 0 && size.height > 0),
        empty: child.hosted().is_some_and(says_empty),
    }
}

/// Whether what `child`'s editor draws, and each preview it places, any number deep, shows as it
/// should (`Contents::whole`), with those it leaves out as they are open above it, but for the ones
/// `inside` the picture themselves (`Contents::above`). One that cannot be read, or is gone, says so,
/// as it should.
fn whole(child: &Child, inside: &mut Vec<Uuid>, above: &mut Vec<Uuid>) -> bool {
    let failed = |(app, opened): (Embedded, _)| app.failed(preview_screen_of(opened));
    if child.hosted().is_some_and(failed) && !child.editor.heads.borrow().read.is_empty() {
        return false;
    }
    let children = child.editor.nested.borrow();
    let mut placed = children
        .shown
        .iter()
        .filter(|child| child.placed && child.previewed());
    placed.all(|child| {
        let editor = &child.editor;
        match &*editor.thumbnail.borrow() {
            Thumb::Failed(_) | Thumb::Late { .. } => return false,
            Thumb::Unseen { .. } => return true,
            _ if waits(editor) || editor.closed.borrow().is_some() => return false,
            _ => {}
        }
        if let Some(picture) = shown(child) {
            let left_out = picture
                .of
                .above
                .iter()
                .filter(|block| !inside.contains(block));
            above.extend(left_out);
            return picture.of.whole;
        }
        if child.hosted().is_some() {
            inside.extend(child.block);
            let whole = whole(child, inside, above);
            inside.truncate(inside.len() - usize::from(child.block.is_some()));
            return whole;
        }
        match &*editor.showing.borrow() {
            // Its label, as its editor draws no preview.
            Showing::Label => true,
            Showing::Failed(why) if why == ALREADY_OPEN_ABOVE => {
                above.extend(child.block.filter(|block| !inside.contains(block)));
                true
            }
            // No app opens it, wherever it is drawn: one offline knows too little to say so.
            Showing::Failed(_) => RENDERS.with_borrow(|renders| renders.connected),
            Showing::Opening | Showing::Shown { .. } => false,
        }
    })
}

/// The editors that draw `child`'s picture, its own and those of the previews in it, any number deep,
/// and what the pictures in it show, each its block as that was read before it was drawn. That an
/// editor was shown a block at all the stack counts itself, as it was told (`show-children`).
pub(super) fn given_in(child: &Child) -> (Vec<OpenedIn>, Vec<Given>) {
    let (mut editors, mut shown) = (Vec::new(), Vec::new());
    add_given(child, &mut editors, &mut shown);
    (editors, shown)
}

fn add_given(child: &Child, editors: &mut Vec<OpenedIn>, given: &mut Vec<Given>) {
    editors.extend(child.hosted().map(|(app, opened)| OpenedIn {
        instance: app.instance(),
        editor: opened.0,
    }));
    let children = child.editor.nested.borrow();
    for child in &children.shown {
        let Some(picture) = shown(child) else {
            add_given(child, editors, given);
            continue;
        };
        let read = child.editor.heads.borrow().read.clone();
        given.extend(child.block.filter(|_| !read.is_empty()).map(|block| Given {
            of: GivenOf::Content(block),
            was: read,
        }));
        given.extend(
            picture
                .of
                .shows
                .given
                .get()
                .into_iter()
                .flat_map(|given| given.iter().cloned()),
        );
    }
}

/// Has the frame `child`'s render drew kept, if it is of the size it was asked for: not one painted
/// before it was asked for that.
fn keep_drawn(child: &Child, placer: u64, spawning: &Spawning) {
    let (Some((embedded, opened)), Shown::Block(block)) = (child.hosted(), &child.shown) else {
        return;
    };
    let screen = preview_screen_of(opened);
    let (Some((size, asked)), Some((surface, _)), Some(light)) = (
        asked(child),
        embedded.presented(screen),
        embedded.painted_light(screen),
    ) else {
        return;
    };
    if embedded.painted_size(screen) != Some(asked) {
        return;
    }
    let mut thumbnail = child.editor.thumbnail.quietly();
    let Thumb::Rendering {
        app,
        source,
        own,
        large,
        keeping: keeping @ false,
        ..
    } = &mut *thumbnail
    else {
        return;
    };
    *keeping = true;
    let of = contents(child, Rc::new(Shows::unsaid()));
    let (editors, shown) = given_in(child);
    let kept = !*large && !*own && of.anywhere();
    let keep = Keep {
        placer,
        instance: embedded.instance(),
        surface,
        editors,
        shown,
        thumbnail: kept.then(|| Drawn {
            width: asked.0,
            height: asked.1,
            block: block.block,
            app: app.clone(),
            source: source.clone(),
            light,
            intrinsic: of.intrinsic,
            empty: of.empty,
        }),
    };
    let picture = Picture {
        image: next_image(placer),
        size,
        light,
        of: Rc::new(of),
    };
    let editor = Rc::downgrade(&child.editor);
    let wake = Rc::clone(&spawning.wake);
    be_wasm_ops::guest::spawn(async move {
        let kept = crate::stack::reached(|stack| stack.keep_picture(keep, picture.image)).await;
        let kept = kept.ok().and_then(Result::ok).map(|given| {
            picture.of.shows.say(given);
            picture
        });
        if let Some(editor) = editor.upgrade() {
            kept_as(&editor, kept);
        }
        wake();
    });
}

/// Ends `editor`'s render, its picture kept as `kept` (or not), for the next settle to show:
/// only while it still renders. One not kept is
/// remembered, so its block is not drawn again from the same content (`failed`), and one kept has
/// one that came late asked for again. Answers whether it still rendered.
pub(super) fn kept_as(editor: &Editor, kept: Option<Picture>) -> bool {
    if !rendering(editor) {
        return false;
    }
    let Thumb::Rendering {
        stale,
        source,
        large,
        ..
    } = std::mem::take(&mut *editor.thumbnail.borrow_mut())
    else {
        return false;
    };
    match (&kept, &editor.shown) {
        (None, Shown::Block(block)) => remember_failed(block.block, source),
        (None, _) => {}
        (Some(_), _) => {
            late_again();
        }
    }
    *editor.thumbnail.borrow_mut() = Thumb::Rendered { stale, kept, large };
    true
}

/// `block` may be drawn again from any content: one shown inside it changed.
fn forget_failed(block: Uuid) {
    RENDERS.with_borrow_mut(|renders| renders.failed.retain(|(failed, _)| *failed != block));
}

/// Remembers that a render of `block` from its content `source` failed (`failed`). Each block's
/// every content would be remembered otherwise: past `MOST_FAILED`, all go, and one that fails
/// again is drawn once more before it is remembered again.
pub(super) fn remember_failed(block: Uuid, source: Vec<u8>) {
    RENDERS.with_borrow_mut(|renders| {
        if renders.failed.len() >= MOST_FAILED {
            renders.failed.clear();
        }
        renders.failed.insert((block, source));
    });
}

/// How many failed renders are remembered now.
#[cfg(test)]
pub(super) fn failed_count() -> usize {
    RENDERS.with_borrow(|renders| renders.failed.len())
}

/// The most failed renders remembered at once (`failed`).
pub(super) const MOST_FAILED: usize = 1024;

/// Whether a render of `block` from its content `source` failed already (it timed out, its
/// editor did not open, or its picture was not kept): one that would fail again is not run
/// for each place it shows in, until its content changes.
pub(super) fn failed(block: Uuid, source: &[u8]) -> bool {
    RENDERS.with_borrow(|renders| renders.failed.contains(&(block, source.to_vec())))
}

/// How many renders run now.
#[cfg(test)]
pub(super) fn running() -> usize {
    RENDERS.with_borrow(|renders| renders.running.len())
}
