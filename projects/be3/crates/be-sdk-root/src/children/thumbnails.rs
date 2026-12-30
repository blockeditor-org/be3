//! Previews drawn from kept thumbnails (projects/be3/guides/blocks/host.md, "Thumbnails"). A block placed as a
//! preview first asks the stack's instance for its thumbnail (`stack.thumbnail`): one that is current is its
//! picture, and no editor opens. One with none, or a stale one (shown meanwhile), waits for a render: at most
//! `RENDERS_AT_ONCE` at a time, in the order asked, opening its editor for its preview view at
//! the thumbnail's size; once a frame of it has nothing left to load the stack's instance keeps it
//! (`stack.keep-thumbnail`), the editor closes, and the kept picture shows. A place that goes
//! drops its editor, and with it its turn in the queue. A thumbnail is of its block's one shape:
//! a place of another shape, or in a light theme where it was drawn in a dark one or the other way
//! round, has a picture of its own drawn in the same queue, not kept. One in a place larger than a thumbnail,
//! or whose block the root shows live elsewhere, is drawn live, at its place's size, until
//! neither is so, its picture showing until its editor has drawn. One whose block's head moves
//! (`stack.previewed-heads`) is asked for again, its picture showing meanwhile. One whose content
//! does not come is late: at most `LATE_AT_ONCE` keep their editors waiting for it. All are asked for
//! again once the stack connects, and one each time a render is kept, as content does come then.

use std::{
    cell::RefCell,
    collections::VecDeque,
    rc::{Rc, Weak},
    time::Duration,
};

use crate::stack::ThumbnailAnswer;
use be_lib_stable_hash::HashMap;
use be_wasm_stack_api::EditorApp;
use be_wasm_stack_api::PreviewPicture;
use be_wasm_stack_api::PreviewedHead;
use be_wasm_stack_api::Shown;

use crate::changes::changed;
use crate::stack::Keep;

use super::drawn_at::same_shape;
use super::{
    Child, Editor, Embedding, Showing, SpawnWith, Spawning, close, open_with, preview_screen_of,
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

/// Where a preview's picture comes from.
#[derive(Default)]
pub(super) enum Thumb {
    /// Its editor draws it live: no kept picture serves its place, or it is not placed as a
    /// preview.
    #[default]
    Live,
    /// Its editor draws it live while its place is larger than a thumbnail (`large`), or its block
    /// is shown live elsewhere in the root, where it may be edited: once neither is so, its
    /// thumbnail is asked for as for one newly placed. Shows the picture it had until its editor
    /// presents one with nothing left to load.
    Open { stale: Option<u64> },
    /// Its kept thumbnail is asked for, the picture it had shown meanwhile.
    Asking { stale: Option<u64> },
    /// Its kept thumbnail, current, offered to its placer as this image, for a place `place` pixels
    /// big, in a theme that is `light` or not: one of another shape, or in another theme, has it
    /// asked for again.
    Kept {
        image: u64,
        place: Vec2,
        light: bool,
    },
    /// Waiting its turn to be drawn from its block's content `source`, showing its stale
    /// thumbnail meanwhile if it has one.
    Queued {
        stale: Option<u64>,
        editor: EditorApp,
        source: Vec<u8>,
        /// Whether its picture is its place's alone, whose shape or theme is not that of the
        /// thumbnail its block has: not kept as its block's.
        own: bool,
    },
    /// Being drawn by its editor, which the host keeps a frame of once nothing in it loads.
    Rendering {
        stale: Option<u64>,
        app: String,
        /// The content it is drawn from, as read before its editor opened: edits made while
        /// it draws leave the kept picture stale, not wrongly current.
        source: Vec<u8>,
        /// As `Queued` says.
        own: bool,
        /// Whether the theme is a light one, as its turn began.
        light: bool,
        keeping: bool,
        /// Its place among the renders running, freed as it ends or its editor goes, or once it
        /// has waited for `RENDER_TIMEOUT`.
        slot: Option<Slot>,
    },
    /// Its render ended: the next settle closes its editor and shows the picture kept, offered
    /// as `kept`, or else its stale one.
    Rendered {
        stale: Option<u64>,
        kept: Option<u64>,
        light: bool,
    },
    /// What it shows could not be read while the stack was not connected, or had not come when its
    /// render gave up its editor: its stale picture, or its label, until it is asked for `again`, or
    /// its block's head moves.
    Late { stale: Option<u64>, again: bool },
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
}

impl Slot {
    /// Takes a place for a render started at the frame clock's `started`.
    pub(super) fn taken(started: Duration) -> Self {
        RENDERS.with_borrow_mut(|renders| renders.running.push(started));
        Self {
            started,
            progress: Progress::Starting,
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
            *renders.at(self.started) = now;
        });
        self.progress = progress;
        self.started = now;
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        RENDERS.with_borrow_mut(|renders| {
            renders.loading -= usize::from(self.progress == Progress::Loading);
            let own = renders.running.iter().position(|at| *at == self.started);
            renders
                .running
                .swap_remove(own.expect("a slot is among those running"));
        });
    }
}

#[derive(Default)]
struct Renders {
    /// When the time of each of those running started (`Slot::started`).
    running: Vec<Duration>,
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
    /// The blocks, with the content they were drawn from, whose renders failed.
    failed: be_lib_stable_hash::HashSet<(Uuid, Vec<u8>)>,
}

impl Renders {
    /// When the time of the one running whose time started at `started` did, to start it anew.
    fn at(&mut self, started: Duration) -> &mut Duration {
        let mut running = self.running.iter_mut();
        running
            .find(|at| **at == started)
            .expect("a slot is among those running")
    }
}

thread_local! {
    static RENDERS: RefCell<Renders> = RefCell::new(Renders::default());
    /// The heads of the blocks shown as previews, as the stack said them last.
    static HEADS: RefCell<HashMap<Uuid, Vec<u8>>> = RefCell::new(HashMap::default());
}

/// When the next render running has had its turn (`RENDER_TIMEOUT`), on the frame clock.
pub(super) fn next() -> Option<Duration> {
    RENDERS.with_borrow(|renders| {
        let ends = renders
            .running
            .iter()
            .map(|started| *started + RENDER_TIMEOUT);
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
fn late(editor: &Rc<Editor>, stale: Option<u64>) {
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

/// The heads a preview's thumbnail was asked for at.
#[derive(Default)]
pub(super) struct Heads {
    /// The one the last answer read it at.
    read: Vec<u8>,
    /// The one the stack said that it was last asked for again at.
    heard: Vec<u8>,
}

/// Takes in where the blocks shown as previews are now, as the stack says.
pub(crate) fn previewed_at(heads: Vec<PreviewedHead>) {
    HEADS.set(
        heads
            .into_iter()
            .map(|previewed| (previewed.block, previewed.head))
            .collect(),
    );
    changed();
}

/// Whether `child`'s block has a head its thumbnail was not asked for at yet: it was edited since,
/// here or elsewhere. Once for each.
fn moved(child: &Child) -> bool {
    let Some(now) = child
        .block
        .and_then(|block| HEADS.with_borrow(|heads| heads.get(&block).cloned()))
    else {
        return false;
    };
    let mut heads = child.editor.heads.borrow_mut();
    if now == heads.read || now == heads.heard {
        return false;
    }
    heads.heard = now;
    true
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
/// waits or its render has not presented yet.
pub(super) fn picture(child: &Child) -> Option<PreviewPicture> {
    let image = match &*child.editor.thumbnail.borrow() {
        Thumb::Live => return None,
        Thumb::Kept { image, .. } => Some(*image),
        Thumb::Asking { stale }
        | Thumb::Queued { stale, .. }
        | Thumb::Rendered { stale, .. }
        | Thumb::Late { stale, .. } => *stale,
        Thumb::Open { stale } | Thumb::Rendering { stale, .. } => {
            let presented = child.hosted().is_some_and(|(app, editor)| {
                let screen = preview_screen_of(editor);
                app.presented(screen).is_some() && (stale.is_none() || !app.loading(screen))
            });
            if presented {
                return None;
            }
            *stale
        }
    }?;
    Some(PreviewPicture {
        surface: None,
        image,
        offered: None,
    })
}

/// Whether its editor is drawing its thumbnail, so its preview view is asked at the
/// thumbnail's size.
pub(super) fn rendering(editor: &Editor) -> bool {
    matches!(&*editor.thumbnail.borrow(), Thumb::Rendering { .. })
}

/// Whether its preview draws live, as every view that is not a preview does.
pub(super) fn drawn_live(editor: &Editor) -> bool {
    matches!(&*editor.thumbnail.borrow(), Thumb::Live)
}

/// Whether it shows its kept thumbnail, or came too late for one, and opens no editor: nothing is
/// opening for it. One still asked for or waiting to be drawn is, so a settle waits for its
/// picture, but not for its turn while the renders running wait for content that cannot come, as
/// the stack is not connected.
pub(super) fn kept(editor: &Editor) -> bool {
    match &*editor.thumbnail.borrow() {
        Thumb::Kept { .. } | Thumb::Late { .. } => true,
        Thumb::Queued { .. } => {
            RENDERS.with_borrow(|renders| !renders.connected && renders.loading >= RENDERS_AT_ONCE)
        }
        _ => false,
    }
}

/// Whether it shows a picture from its thumbnail with no editor open, to open once placed to
/// run its editor.
pub(super) fn pictured(editor: &Editor) -> bool {
    matches!(
        &*editor.thumbnail.borrow(),
        Thumb::Asking { .. } | Thumb::Kept { .. } | Thumb::Queued { .. }
    ) || matches!(&*editor.thumbnail.borrow(), Thumb::Late { .. } if editor.hosted().is_none())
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
    stale: Option<u64>,
    spawning: &Spawning,
    now: Duration,
) {
    let Shown::Block(block) = &child.shown else {
        return;
    };
    let block = block.block;
    let place = place_of(child);
    let editor = Rc::downgrade(&child.editor);
    *child.editor.thumbnail.borrow_mut() = Thumb::Asking { stale };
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
        // A host that draws nothing has no picture to keep, nor to offer.
        let answer = match with.surface.render {
            true => crate::stack::reached(|stack| stack.thumbnail(placer, block, image)).await,
            false => Ok(Ok(ThumbnailAnswer::default())),
        };
        let answer = match answer {
            Ok(Ok(answer)) => answer,
            // Its content is not on the device: drawing it would wait for the same.
            _ if !RENDERS.with_borrow(|renders| renders.connected) => {
                if let Some(editor) = asking(&editor) {
                    late(&editor, stale);
                    if stale.is_none() {
                        *editor.showing.borrow_mut() = Showing::Label;
                    }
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
        held.heads.borrow_mut().read = head;
        let place = drawn_place(&held).unwrap_or(place);
        let light = crate::settings::light();
        let served = kept
            .as_ref()
            .is_none_or(|kept| kept.light == light && fits(kept.width, kept.height, place));
        let current = kept
            .as_ref()
            .is_some_and(|kept| kept.current && kept.app == app.app);
        let kept = kept.map(|_| image);
        let picture = kept.filter(|_| served).or(stale);
        let thumb = match kept {
            // Its editor draws it at its place's size, its thumbnail stretched until it has.
            _ if large(place) => Some(Thumb::Open { stale: picture }),
            Some(image) if current && served => Some(Thumb::Kept {
                image,
                place,
                light,
            }),
            // A block with no content (or whose content could not be read) has nothing a kept
            // picture could be current for.
            _ if source.is_empty() => None,
            // Drawn from this content already and failed: its stale picture, or its label.
            Some(image) if failed(block, &source) => Some(Thumb::Kept {
                image,
                place,
                light,
            }),
            None if failed(block, &source) => {
                *held.showing.borrow_mut() = Showing::Label;
                Some(Thumb::Live)
            }
            // The picture it had is as new as a stale one kept, or newer.
            _ => Some(queue(&editor, stale.or(picture), app.clone(), source, !served)),
        };
        let draw_live = matches!(thumb, None | Some(Thumb::Open { .. }));
        *held.thumbnail.borrow_mut() = thumb.unwrap_or(Thumb::Live);
        drop(held);
        match draw_live {
            true => live(app, shown, &with, &editor, &wake).await,
            false => wake(),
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

/// Whether a thumbnail `width` by `height` pixels serves a place `place` pixels big: of its
/// shape, and as large as the place or as large as a thumbnail is.
fn fits(width: u32, height: u32, place: Vec2) -> bool {
    let (width, height) = (width as f32, height as f32);
    let wanted = place.x.max(place.y).min(THUMBNAIL_PIXELS);
    same_shape(vec2(width, height), place, SHAPE) && width.max(height) >= wanted * LEAST_PART
}

/// Opens `editor`'s editor to draw its preview live.
async fn live(
    app: EditorApp,
    shown: Shown,
    with: &SpawnWith,
    editor: &Weak<Editor>,
    wake: &Rc<dyn Fn()>,
) {
    let opened = open_with(app, shown, true, with).await;
    super::opened_editor(editor, opened, true, wake);
}

/// Opens `child`'s editor to draw its preview live, in place of a picture kept,
/// queued or asked for, showing `stale` meanwhile.
fn go_live(child: &Child, stale: Option<u64>, spawning: &Spawning, now: Duration) {
    *child.editor.thumbnail.borrow_mut() = Thumb::Open { stale };
    *child.editor.showing.borrow_mut() = Showing::Opening;
    let editor = Rc::downgrade(&child.editor);
    let shown = child.editor.shown.clone();
    let with = SpawnWith {
        surface: spawning.surface.clone(),
        fonts: Rc::clone(&spawning.fonts),
        now,
    };
    let wake = Rc::clone(&spawning.wake);
    be_wasm_ops::guest::spawn(async move {
        match crate::stack::reached(|stack| stack.editor_of(shown.clone(), None)).await {
            Ok(Ok(app)) => live(app, shown, &with, &editor, &wake).await,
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
    stale: Option<u64>,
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

/// Starts the renders queued while fewer than `RENDERS_AT_ONCE` run, skipping those whose place
/// went (their editor is gone) or that no longer wait.
pub(super) fn pump(spawning: &Spawning, now: Duration) {
    while let Some((editor, app)) = start_next(now) {
        let weak = Rc::downgrade(&editor);
        let shown = editor.shown.clone();
        let with = SpawnWith {
            surface: spawning.surface.clone(),
            fonts: Rc::clone(&spawning.fonts),
            now,
        };
        let wake = Rc::clone(&spawning.wake);
        be_wasm_ops::guest::spawn(async move {
            let opened = open_with(app, shown, true, &with).await;
            if opened.is_err()
                && let Some(editor) = weak.upgrade()
            {
                kept_as(&editor, None);
            }
            super::opened_editor(&weak, opened, true, &wake);
        });
    }
}

/// Starts the next render queued, at the frame clock's `now`, if fewer than `RENDERS_AT_ONCE`
/// run: its editor, now `Thumb::Rendering`, and the app to open it in.
pub(super) fn start_next(now: Duration) -> Option<(Rc<Editor>, EditorApp)> {
    let editor = RENDERS.with_borrow_mut(|renders| {
        if renders.running.len() >= RENDERS_AT_ONCE {
            return None;
        }
        while let Some(queued) = renders.queued.pop_front() {
            let Some(editor) = queued.upgrade() else {
                continue;
            };
            if matches!(&*editor.thumbnail.borrow(), Thumb::Queued { .. }) {
                return Some(editor);
            }
        }
        None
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
        light: crate::settings::light(),
        keeping: false,
        slot: Some(Slot::taken(now)),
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
        } => *stale,
        _ => return,
    };
    late(editor, stale);
}

/// Moves `child`'s render on, in a settle: keeps a frame of its preview with nothing left to
/// load, gives up past `RENDER_TIMEOUT` if its app drew nothing, and once it ended closes its
/// editor and asks for the kept thumbnail again.
pub(super) fn step(
    child: &Child,
    placer: u64,
    spawning: &Spawning,
    now: Duration,
    embedding: &mut Embedding,
    live: &be_lib_stable_hash::HashSet<Uuid>,
) {
    let editor = &child.editor;
    // Drawn live too while its block is, not from a picture the edits made there would outdate.
    let beside = child.previewed() && child.block.is_some_and(|block| live.contains(&block));
    let place = place_of(child);
    let large = child.previewed() && large(place);
    let light = crate::settings::light();
    let late = match &*editor.thumbnail.borrow() {
        Thumb::Late { stale, .. } => Some(*stale),
        _ => None,
    };
    if let Some(stale) = late
        && editor.hosted().is_some()
    {
        close(editor, embedding, None);
        *editor.showing.borrow_mut() = match stale {
            Some(_) => Showing::Opening,
            None => Showing::Label,
        };
    }
    let thumbnail = editor.thumbnail.borrow();
    match &*thumbnail {
        Thumb::Kept { .. } | Thumb::Queued { .. } | Thumb::Asking { .. } | Thumb::Late { .. }
            if beside =>
        {
            drop(thumbnail);
            let stale = picture(child).map(|picture| picture.image);
            return go_live(child, stale, spawning, now);
        }
        Thumb::Kept { .. } | Thumb::Queued { .. } if large => {
            drop(thumbnail);
            let stale = picture(child).map(|picture| picture.image);
            return go_live(child, stale, spawning, now);
        }
        Thumb::Kept {
            image,
            place: drawn,
            light: drawn_in,
        } if !same_shape(place, *drawn, SHAPE) || *drawn_in != light || moved(child) => {
            let stale = Some(*image);
            drop(thumbnail);
            *editor.showing.borrow_mut() = Showing::Opening;
            return self::spawn(child, placer, stale, spawning, now);
        }
        Thumb::Late { stale, again } if *again || moved(child) => {
            let stale = *stale;
            drop(thumbnail);
            *editor.showing.borrow_mut() = Showing::Opening;
            return self::spawn(child, placer, stale, spawning, now);
        }
        Thumb::Live if beside || (large && editor.hosted().is_some()) => {
            drop(thumbnail);
            *editor.thumbnail.borrow_mut() = Thumb::Open { stale: None };
            return;
        }
        // One with no content to draw a thumbnail from yet has some now, maybe.
        Thumb::Live if child.previewed() && editor.hosted().is_some() && moved(child) => {
            drop(thumbnail);
            let stale = super::pictures::shown(placer, child.child.0);
            close(editor, embedding, None);
            *editor.showing.borrow_mut() = Showing::Opening;
            return self::spawn(child, placer, stale, spawning, now);
        }
        Thumb::Open { .. }
            if !beside && !large && child.previewed() && child.hosted().is_some() =>
        {
            drop(thumbnail);
            let stale = super::pictures::shown(placer, child.child.0);
            close(editor, embedding, None);
            *editor.showing.borrow_mut() = Showing::Opening;
            return self::spawn(child, placer, stale, spawning, now);
        }
        _ => {}
    }
    drop(thumbnail);
    // Its editor may be open in an app that is told of it only once it runs.
    let progress = match child.hosted().filter(|(embedded, _)| embedded.started()) {
        None => Progress::Starting,
        Some((embedded, opened)) if embedded.loading(preview_screen_of(opened)) => {
            Progress::Loading
        }
        Some(_) => Progress::Loaded,
    };
    if !gave_up(editor, now, progress)
        && let Thumb::Rendering {
            app,
            source,
            own,
            light,
            keeping: keeping @ false,
            ..
        } = &mut *editor.thumbnail.quietly()
        && let (Some((embedded, opened)), Shown::Block(block)) = (child.hosted(), &child.shown)
    {
        let screen = preview_screen_of(opened);
        // A frame of the size it was asked for, with nothing left to load: not one painted
        // before it was asked for the thumbnail's size.
        let asked = child
            .editor
            .preview
            .borrow()
            .as_ref()
            .map(|request| (request.metrics.pixel_width, request.metrics.pixel_height));
        if let Some((surface, _)) = embedded.presented(screen)
            && let Some((width, height)) = asked
            && embedded.painted_size(screen) == asked
            && progress == Progress::Loaded
        {
            *keeping = true;
            keep(
                Rc::downgrade(editor),
                Keep {
                    placer,
                    instance: embedded.instance(),
                    surface,
                    width,
                    height,
                    block: block.block,
                    app: app.clone(),
                    source: source.clone(),
                    light: *light,
                    own: *own,
                },
                Rc::clone(&spawning.wake),
            );
        }
    }
    if !matches!(&*editor.thumbnail.borrow(), Thumb::Rendered { .. }) {
        return;
    }
    let Thumb::Rendered {
        stale,
        kept,
        light: drawn_in,
    } = std::mem::take(&mut *editor.thumbnail.borrow_mut())
    else {
        return;
    };
    close(editor, embedding, None);
    *editor.showing.borrow_mut() = Showing::Opening;
    match kept.or(stale) {
        // Kept: shown from what was kept, as any preview with a current thumbnail is. Not
        // kept (it took too long, or the picture could not be read): its stale picture, or
        // its label, until it is placed again.
        Some(image) => {
            *editor.thumbnail.borrow_mut() = Thumb::Kept {
                image,
                place,
                light: drawn_in,
            };
        }
        None => *editor.showing.borrow_mut() = Showing::Label,
    }
}

/// Asks the host to keep what a render shows as its block's thumbnail, offered to its placer
/// as a new image, then marks the render ended for the next settle.
fn keep(editor: Weak<Editor>, keep: Keep, wake: Rc<dyn Fn()>) {
    be_wasm_ops::guest::spawn(async move {
        let image = next_image(keep.placer);
        let placer = keep.placer;
        let kept = crate::stack::reached(|stack| stack.keep_thumbnail(keep, image)).await;
        // The host offered it as it answered: the placer holds it until no child of it names
        // it, which is at once for one placed live meanwhile, or whose place went (`pictures`).
        if let Ok(Ok(kept)) = &kept {
            super::pictures::kept(placer, image, kept.width, kept.height);
        }
        let kept = matches!(kept, Ok(Ok(_))).then_some(image);
        if let Some(editor) = editor.upgrade() {
            kept_as(&editor, kept);
        }
        wake();
    });
}

/// Ends `editor`'s render, its picture kept as `kept` (or not), for the next settle to show:
/// only while it still renders, so one placed live meanwhile keeps its editor. One not kept is
/// remembered, so its block is not drawn again from the same content (`failed`), and one kept has
/// one that came late asked for again. Answers whether it still rendered.
pub(super) fn kept_as(editor: &Editor, kept: Option<u64>) -> bool {
    if !rendering(editor) {
        return false;
    }
    let Thumb::Rendering {
        stale,
        source,
        light,
        ..
    } =
        std::mem::take(&mut *editor.thumbnail.borrow_mut())
    else {
        return false;
    };
    match (kept, &editor.shown) {
        (None, Shown::Block(block)) => remember_failed(block.block, source),
        (None, _) => {}
        (Some(_), _) => {
            late_again();
        }
    }
    *editor.thumbnail.borrow_mut() = Thumb::Rendered { stale, kept, light };
    true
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
