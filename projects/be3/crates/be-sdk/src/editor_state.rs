use be_lib_stable_hash::{HashMap, HashSet};
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use be_block_content::presence::{ChannelKind, PresenceKind};
use be_block_content::{EditorViewContent, ViewStateKind};
use be_lib_geometry::{CanvasView, Pos2, Rect, Vec2};
use be_sdk_api::{ChildContent, FitArea, HostPanel, HostWindowId};
use uuid::Uuid;

use crate::state::{Callbacks, Subscription};
use crate::{BlockFilter, BlockGraph, BlockParent, EditorHost, LiveContent, Waker};

mod artifacts;
mod children;
mod creation;
mod fitting;
#[cfg(test)]
mod tests;

pub use artifacts::ArtifactsCore;
pub use children::{ChildState, PlacedChild};
pub use creation::CreationCore;
pub use fitting::Fit;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointScale {
    pub ratio: f32,
    pub pixels_per_point: f32,
}

impl Default for PointScale {
    fn default() -> Self {
        Self {
            ratio: 1.0,
            pixels_per_point: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChildTarget {
    pub id: Uuid,
    pub block_type: Uuid,
    pub view_block: Option<Uuid>,
    pub editor: Option<Uuid>,
}

impl ChildTarget {
    pub fn new(id: Uuid, block_type: Uuid) -> Self {
        Self {
            id,
            block_type,
            view_block: None,
            editor: None,
        }
    }

    pub fn edited_with(mut self, editor: Option<Uuid>) -> Self {
        self.editor = editor;
        self
    }

    pub fn viewed_by(mut self, view_block: Uuid) -> Self {
        self.view_block = Some(view_block);
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SubregionContent {
    Block(ChildTarget),
    Host(HostPanel),
    Window(HostWindowId),
    Creation {
        editor: Uuid,
        template: String,
    },
    ArtifactSettings {
        block: Uuid,
    },
    Picker {
        filter: BlockFilter,
        parent: BlockParent,
    },
    DockTab(be_sdk_api::DockTabPath),
    Rename(Uuid),
    /// The Export dialog of `block`, running its editor's exporter `exporter` from `settings`
    /// (empty for the exporter's defaults), which the host runs in that editor's app.
    Export {
        block: Uuid,
        exporter: String,
        settings: Vec<u8>,
    },
}

impl From<ChildTarget> for SubregionContent {
    fn from(target: ChildTarget) -> Self {
        Self::Block(target)
    }
}

impl SubregionContent {
    pub fn wire(&self) -> ChildContent {
        match self {
            Self::Block(target) => ChildContent::Block {
                block_id: target.id.into_bytes(),
                block_type: target.block_type.into_bytes(),
                view_block: target.view_block.map(Uuid::into_bytes),
                editor: target.editor.map(Uuid::into_bytes),
            },
            Self::Host(panel) => ChildContent::Host(*panel),
            Self::Window(window) => ChildContent::Window(*window),
            Self::Creation { editor, template } => ChildContent::Creation {
                editor: editor.into_bytes(),
                template: template.clone(),
            },
            Self::ArtifactSettings { block } => ChildContent::ArtifactSettings {
                block_id: block.into_bytes(),
            },
            Self::Picker { filter, parent } => ChildContent::Picker {
                filter: filter.clone(),
                parent: parent.encode(),
            },
            Self::DockTab(tab) => ChildContent::DockTab(tab.clone()),
            Self::Rename(block) => ChildContent::Rename(block.into_bytes()),
            Self::Export {
                block,
                exporter,
                settings,
            } => ChildContent::Export {
                block_id: block.into_bytes(),
                request: be_sdk_api::ExportRequest {
                    exporter: exporter.clone(),
                    settings: settings.clone(),
                },
            },
        }
    }
}

pub fn fit_content(available: Rect, content: Vec2) -> Rect {
    if content.x <= 0.0 || content.y <= 0.0 {
        return Rect::ZERO;
    }
    let scale = (available.width() / content.x)
        .min(available.height() / content.y)
        .max(f32::EPSILON);
    let size = Vec2::new(content.x * scale, content.y * scale);
    Rect::from_min_size(
        Pos2::new(
            available.center().x - size.x / 2.0,
            available.center().y - size.y / 2.0,
        ),
        size,
    )
}

pub fn short_id(id: &[u8]) -> String {
    id.iter()
        .take(4)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[derive(Clone, PartialEq)]
pub struct ShownEditor {
    pub chrome: bool,
    pub placed_content: Option<Rect>,
    pub frame_anchor: Option<Rect>,
    pub editable: bool,
    pub presenting: bool,
    pub placed: Rect,
    pub canvas: Option<CanvasView>,
    pub world: Option<Vec2>,
    pub scale: f32,
    pub pixels_per_point: f32,
    pub resized: Option<Vec2>,
    pub presence_visible: bool,
    pub revealed: Option<u64>,
}

impl ShownEditor {
    fn of(host: &EditorHost) -> Self {
        Self {
            chrome: true,
            placed_content: None,
            frame_anchor: None,
            editable: host.editable(),
            presenting: false,
            placed: Rect::ZERO,
            canvas: None,
            world: None,
            scale: 1.0,
            pixels_per_point: 1.0,
            resized: None,
            presence_visible: false,
            revealed: None,
        }
    }
}

/// Writes of one view state no further apart than this are of something moving: a few frames.
const MOVES_WITHIN: Duration = Duration::from_millis(50);
/// The most of a movement that is lost should the app be killed in it.
const HELD_FOR: Duration = Duration::from_millis(500);

/// When a kind of view state was last written, and last sent as it was, on the frame clock.
#[derive(Default)]
struct Kept {
    written: Option<Duration>,
    sent: Option<Duration>,
}

impl Kept {
    /// Notes that it is written at `now`, and says whether that waits to be sent.
    fn waits(&mut self, now: Duration) -> bool {
        let since = |then: Option<Duration>, within| {
            then.is_some_and(|then| now.saturating_sub(then) <= within)
        };
        let waits = since(self.written, MOVES_WITHIN) && since(self.sent, HELD_FOR);
        self.written = Some(now);
        if !waits {
            self.sent = Some(now);
        }
        waits
    }
}

type Pump = Rc<dyn Fn()>;

#[derive(Default)]
pub struct ContentCache {
    contents: RefCell<HashMap<Option<Uuid>, Box<dyn Any>>>,
    pumps: RefCell<HashMap<Option<Uuid>, Pump>>,
    due: Rc<RefCell<Vec<Option<Uuid>>>>,
    /// The projections refused, by block and content type, so asking again is answered alike.
    refused: RefCell<HashMap<(Option<Uuid>, std::any::TypeId), Box<dyn Any>>>,
}

type Wake = (u64, Arc<AtomicBool>, Rc<dyn Fn()>);

#[derive(Clone)]
pub struct EditorCore(Rc<Inner>);

struct Inner {
    host: EditorHost,
    block: Uuid,
    scale: Rc<Cell<PointScale>>,
    contents: Rc<ContentCache>,
    content_rect: Cell<Rect>,
    canvas_rect: Cell<Option<Rect>>,
    intrinsic: Cell<Option<Vec2>>,
    pending_resize: Cell<Option<Vec2>>,
    pending_presence: Cell<Option<bool>>,
    pending_reveal: Cell<Option<u64>>,
    pushed: Rc<Cell<bool>>,
    seen_ratio: Cell<Option<f32>>,
    shown_rect: Cell<Option<(Rect, Option<Rect>)>>,
    shown: RefCell<ShownEditor>,
    on_shown: Callbacks<(), dyn Fn(&ShownEditor)>,
    on_pumped: Callbacks<(), dyn Fn()>,
    children: children::Children,
    wakes: Rc<RefCell<Vec<Wake>>>,
    next_wake: Cell<u64>,
    kept: RefCell<HashMap<Uuid, Kept>>,
    /// Whether view state was held since the last frame began (`set_view_state`).
    moved: Cell<bool>,
}

impl EditorCore {
    pub fn new(host: EditorHost, block: Uuid) -> Self {
        Self::scaled(host, block, Rc::default(), Rc::default())
    }

    pub fn scaled(
        host: EditorHost,
        block: Uuid,
        scale: Rc<Cell<PointScale>>,
        contents: Rc<ContentCache>,
    ) -> Self {
        let pushed = host.change_flag();
        Self(Rc::new(Inner {
            shown: RefCell::new(ShownEditor::of(&host)),
            host,
            block,
            scale,
            contents,
            content_rect: Cell::new(Rect::ZERO),
            canvas_rect: Cell::new(None),
            intrinsic: Cell::new(None),
            pending_resize: Cell::new(None),
            pending_presence: Cell::new(None),
            pending_reveal: Cell::new(None),
            pushed,
            seen_ratio: Cell::new(None),
            shown_rect: Cell::new(None),
            on_shown: Callbacks::default(),
            on_pumped: Callbacks::default(),
            children: children::Children::default(),
            wakes: Rc::default(),
            next_wake: Cell::new(0),
            kept: RefCell::default(),
            moved: Cell::new(false),
        }))
    }

    pub fn host(&self) -> &EditorHost {
        &self.0.host
    }

    pub fn graph(&self) -> BlockGraph {
        self.0.host.graph()
    }

    pub fn block_id(&self) -> Uuid {
        self.0.block
    }

    pub fn contents(&self) -> Rc<ContentCache> {
        Rc::clone(&self.0.contents)
    }

    pub fn scale(&self) -> PointScale {
        self.0.scale.get()
    }

    pub fn ratio(&self) -> f32 {
        self.0.scale.get().ratio
    }

    pub fn shown(&self) -> ShownEditor {
        self.0.shown.borrow().clone()
    }

    pub fn on_pumped(&self, run: impl Fn() + 'static) -> Subscription {
        self.0.on_pumped.add((), Rc::new(run))
    }

    pub fn on_shown(&self, run: impl Fn(&ShownEditor) + 'static) -> Subscription {
        self.0.on_shown.add((), Rc::new(run))
    }

    pub fn content<C>(&self, block: Option<Uuid>) -> LiveContent<C>
    where
        C: be_block_content::LiveEdit + Clone + Default,
    {
        let contents = &self.0.contents;
        // Block data can name a block of another type than it is held as: it reads as failed,
        // kept out of every cache, so what holds it already goes on taking its updates.
        let refused = || {
            let key = (block, std::any::TypeId::of::<C>());
            if let Some(held) = contents.refused.borrow().get(&key)
                && let Some(live) = held.downcast_ref::<LiveContent<C>>()
            {
                return live.clone();
            }
            let named = block.unwrap_or(self.0.block);
            let live = LiveContent::<C>::refused(block, crate::host::another_type(named));
            contents
                .refused
                .borrow_mut()
                .insert(key, Box::new(live.clone()));
            live
        };
        if let Some(held) = contents.contents.borrow().get(&block) {
            return match held.downcast_ref::<LiveContent<C>>() {
                Some(live) => live.clone(),
                None => refused(),
            };
        }
        // Another editor of the instance may hold it: they share it.
        let Some(live) = self.0.host.projection::<C>(block) else {
            return refused();
        };
        let due = Rc::downgrade(&contents.due);
        live.on_due_while(move || {
            let Some(due) = due.upgrade() else {
                return false;
            };
            due.borrow_mut().push(block);
            true
        });
        let pumped = live.clone();
        contents
            .pumps
            .borrow_mut()
            .insert(block, Rc::new(move || pumped.pump()));
        contents.due.borrow_mut().push(block);
        contents
            .contents
            .borrow_mut()
            .insert(block, Box::new(live.clone()));
        live
    }

    pub fn content_of<C>(&self, block: Uuid) -> LiveContent<C>
    where
        C: be_block_content::LiveEdit + Clone + Default,
    {
        if block == self.0.block {
            return self.content(None);
        }
        self.watched_content(block)
    }

    /// The content of `block` as the host sends it to an instance that holds it open, even
    /// when `block` is this editor's: an editor reading a block not its instance's own (an
    /// exporter's source) holds it so.
    pub fn watched_content<C>(&self, block: Uuid) -> LiveContent<C>
    where
        C: be_block_content::LiveEdit + Clone + Default,
    {
        let live = self.content(Some(block));
        // One refused as another type than the block is held as watches nothing: the watch
        // names the block's type, and the projection held follows it.
        if !live.is_refused() {
            self.0.host.watch_content(block, C::CONTENT_TYPE);
        }
        live
    }

    pub fn view_content(&self) -> Option<LiveContent<EditorViewContent>> {
        self.0
            .host
            .view_block()
            .map(|block| self.content_of::<EditorViewContent>(block))
    }

    /// Keeps `value` as the `K` in the view block (none removes it), unless it is kept already.
    /// It is what is kept from here on, and is sent at once, except that while it moves, written
    /// one frame after another as a scroll does, only its first and its last are, and one each
    /// `HELD_FOR` between: the others wait, folded into the next, which goes as a frame writes none,
    /// or as the editor hides or closes. Each edit is written to the device, sent to the server and
    /// answered, which costs far more than a frame of a scroll.
    pub fn set_view_state<K: ViewStateKind>(&self, value: Option<&K>) {
        let Some(view) = self.view_content() else {
            return;
        };
        let client = self.0.host.client_id();
        let now = now_milliseconds();
        let edit = view.read(|held| held.root().set_view_state(value, now, client));
        match edit {
            Ok(Ok(Some(edit))) => {
                let written = crate::clock::frame_now();
                let waits = {
                    let mut kept = self.0.kept.borrow_mut();
                    kept.entry(K::ID).or_default().waits(written)
                };
                view.operate_held(edit);
                if !waits {
                    return view.release();
                }
                self.0.moved.set(true);
                self.0.host.hold_view_state(Rc::new(move || view.release()));
            }
            Ok(Ok(None)) | Err(_) => {}
            // A kind that cannot be encoded is a bug in its type: what is kept stays.
            Ok(Err(error)) => debug_assert!(false, "a view state cannot be encoded: {error}"),
        }
    }

    pub fn create_child<C: be_block_content::BlockContent>(&self, content: &C) -> Uuid {
        self.graph()
            .create(content, BlockParent::Block(self.0.block))
    }

    /// A child block of the type that takes `file`, a file the host stored for this editor
    /// (`BlockGraph::create_of_file`).
    pub fn create_child_of_file(&self, file: &crate::StoredFile) -> Uuid {
        self.graph()
            .create_of_file(file, BlockParent::Block(self.0.block))
    }

    pub fn version_status(&self) -> Result<crate::VersionStatus, crate::Unready> {
        match self.0.host.version_known() {
            true => Ok(self.0.host.version_status()),
            false => Err(crate::Unready::Loading),
        }
    }

    pub fn version(&self, command: crate::VersionCommand) {
        self.0.host.version(self.0.block, command);
    }

    /// A waker, and `run` in each frame that follows a wake of it, however many wakes came before
    /// that frame. A frame it did not wake does not run it.
    pub fn woken(&self, run: impl Fn() + 'static) -> (Waker, Subscription) {
        let woken = Arc::new(AtomicBool::new(false));
        let id = self.0.next_wake.get();
        self.0.next_wake.set(id + 1);
        self.0
            .wakes
            .borrow_mut()
            .push((id, Arc::clone(&woken), Rc::new(run)));
        let wakes = Rc::downgrade(&self.0.wakes);
        let unsubscribe = Subscription::new(move || {
            if let Some(wakes) = wakes.upgrade() {
                wakes.borrow_mut().retain(|(held, _, _)| *held != id);
            }
        });
        (self.0.host.waker().noting(woken), unsubscribe)
    }

    pub fn new_peers<P: PresenceKind>(&self, seen: &Cell<u64>) -> Option<Vec<(u64, P)>> {
        let (latest, held) = self.0.host.peers_since(None, seen.get())?;
        seen.set(latest);
        Some(
            held.iter()
                .filter(|peer| peer.kind == P::ID)
                .filter_map(|peer| P::decoded(&peer.value).map(|value| (peer.client, value)))
                .collect(),
        )
    }

    pub fn new_peer_messages<M: ChannelKind>(&self, seen: &Cell<u64>) -> Vec<(u64, M)> {
        let received = self.0.host.peer_messages_since(None, seen.get());
        let Some((last, _)) = received.last() else {
            return Vec::new();
        };
        seen.set(*last);
        received
            .into_iter()
            .filter(|(_, message)| message.channel == M::ID)
            .filter_map(|(_, message)| {
                M::decoded(&message.payload).map(|decoded| (message.from, decoded))
            })
            .collect()
    }

    pub fn show<P: PresenceKind>(&self, value: Option<&P>) {
        let value = value.map(P::encoded);
        self.0.host.show_presence(None, P::ID, value);
    }

    pub fn send_to_peers<M: ChannelKind>(&self, to: Option<u64>, message: &M) {
        self.0
            .host
            .send_to_peers(None, to, M::ID, message.encoded());
    }

    pub fn set_intrinsic_size(&self, size: Option<Vec2>) {
        self.0.intrinsic.set(size);
    }

    pub fn intrinsic_size(&self) -> Option<Vec2> {
        self.0.intrinsic.get()
    }

    pub fn report_resize(&self, size: Vec2) {
        self.0.pending_resize.set(Some(size));
    }

    pub fn report_presence_visible(&self, visible: bool) {
        self.0.pending_presence.set(Some(visible));
    }

    pub fn report_reveal(&self, client_id: u64) {
        self.0.pending_reveal.set(Some(client_id));
    }

    pub fn content_rect(&self) -> Rect {
        self.0.content_rect.get()
    }

    pub fn to_host(&self, rect: Rect) -> Rect {
        rect.scaled(self.ratio().recip())
    }

    pub fn occlude(&self, rect: Rect) {
        self.0.host.occlude(self.to_host(rect));
    }

    pub fn report_content(&self, rect: Rect) {
        self.0.content_rect.set(rect);
        if self.0.shown.borrow().placed != rect {
            self.0.host.request_frame_in(std::time::Duration::ZERO);
        }
        self.0.host.report_content(self.to_host(rect));
    }

    /// Reports where the editor's canvas was laid out, in the frame's points: `canvas()` is
    /// the camera in its own points from then on. Whether it moved, which changes `canvas()`.
    ///
    /// A canvas-only move does not go through `begin_frame`'s `on_shown`: `shown.canvas` is
    /// set here, in the layout that moved it, by the caller (`Editor::follow_canvas`, which
    /// sets the signals itself), and `begin_frame` then finds nothing changed.
    pub fn report_canvas(&self, rect: Rect) -> bool {
        if self.0.canvas_rect.replace(Some(rect)) == Some(rect) {
            return false;
        }
        let canvas = self.canvas();
        self.0.shown.borrow_mut().canvas = canvas;
        true
    }

    fn view_rect(&self) -> Option<Rect> {
        let ratio = self.ratio();
        self.0.host.view().map(|rect| rect.scaled(ratio))
    }

    fn view_scale(&self) -> f32 {
        self.0.host.view_scale().unwrap_or(1.0)
    }

    /// The camera in the frame's points: where the world's origin shows in the frame, which
    /// is what the host's view and the anchors of `zoom_at` and `fit` are in.
    fn frame_view(&self) -> Option<CanvasView> {
        let scale = self.view_scale();
        self.view_rect()
            .map(|rect| CanvasView::new(rect.min, scale))
    }

    /// The camera in the points of the canvas the editor reported (`report_canvas`), what a
    /// `Canvas` there is handed. Until the canvas is first laid out it is taken to be at the
    /// frame's corner.
    pub fn canvas(&self) -> Option<CanvasView> {
        let corner = self.0.canvas_rect.get().map_or(Pos2::ZERO, |rect| rect.min);
        self.frame_view()
            .map(|view| CanvasView::new(view.origin - corner.to_vec2(), view.scale))
    }

    pub fn pan(&self, delta: Vec2) {
        self.0.host.pan_view(delta / self.ratio());
    }

    pub fn zoom(&self, factor: f32) {
        self.0.host.zoom_view(factor, None);
    }

    pub fn zoom_at(&self, factor: f32, anchor: Pos2) {
        let ratio = self.ratio();
        self.0
            .host
            .zoom_view(factor, Some(Pos2::new(anchor.x / ratio, anchor.y / ratio)));
    }

    pub fn pan_drag(&self) {
        self.0.host.pan_drag_view();
    }

    pub fn keep_fitted(&self, area: Option<FitArea>) {
        self.0.host.keep_fitted(area);
    }

    pub fn fit_view(&self) {
        self.0.host.fit_view();
    }

    pub fn reveal(&self, target: Rect) {
        let Some(placement) = self.frame_view() else {
            return;
        };
        let shown = placement.rect_to_screen(target).center();
        self.pan(self.0.content_rect.get().center() - shown);
    }

    pub fn begin_frame(&self) {
        let inner = &self.0;
        match inner.moved.replace(false) {
            // Whether it still moves shows by the next.
            true => inner.host.waker().wake(),
            false => inner.host.release_view_state(),
        }
        let ratio = self.ratio();
        let rescaled = inner.seen_ratio.replace(Some(ratio)) != Some(ratio);
        let pushed = inner.pushed.replace(false) | rescaled;
        if pushed {
            inner.host.flush_graph();
        }
        let mut due = std::mem::take(&mut *inner.contents.due.borrow_mut());
        if pushed {
            due.extend(inner.host.updated_content());
        }
        self.pump(due);
        let wakes = inner.wakes.borrow().clone();
        for (_, woken, run) in wakes {
            if woken.swap(false, Ordering::AcqRel) {
                run();
            }
        }
        for run in inner.on_pumped.all() {
            run();
        }
        let mut shown = inner.shown.borrow().clone();
        let host = &inner.host;
        if pushed {
            shown.chrome = host.chrome_shown();
            shown.placed_content = host.placed_content().map(|rect| rect.scaled(ratio));
            shown.frame_anchor = host.frame_anchor().map(|rect| rect.scaled(ratio));
            shown.editable = host.editable();
            shown.presenting = host.presenting();
        }
        let rect = inner.content_rect.get();
        let laid = (rect, inner.canvas_rect.get());
        if pushed || inner.shown_rect.replace(Some(laid)) != Some(laid) {
            shown.placed = rect;
            let scale = self.view_scale();
            let divisor = scale.max(f32::EPSILON);
            shown.canvas = self.canvas();
            shown.world = self
                .view_rect()
                .map(|rect| Vec2::new(rect.width() / divisor, rect.height() / divisor));
            shown.scale = scale;
        }
        shown.pixels_per_point = inner.scale.get().pixels_per_point;
        shown.resized = inner.pending_resize.take();
        if let Some(visible) = inner.pending_presence.take() {
            shown.presence_visible = visible;
        }
        shown.revealed = inner.pending_reveal.take();
        if *inner.shown.borrow() != shown {
            *inner.shown.borrow_mut() = shown.clone();
            for run in inner.on_shown.all() {
                run(&shown);
            }
        }
        if pushed || inner.children.take_moved() {
            inner.children.follow(host);
        }
    }

    fn pump(&self, blocks: Vec<Option<Uuid>>) {
        let pumps: Vec<_> = {
            let held = self.0.contents.pumps.borrow();
            let mut pumped = HashSet::default();
            blocks
                .into_iter()
                .filter(|block| pumped.insert(*block))
                .filter_map(|block| held.get(&block).cloned())
                .collect()
        };
        for pump in pumps {
            pump();
        }
    }

    pub fn add_child(
        &self,
        on_state: impl Fn(&ChildState) + 'static,
        on_details: impl Fn() + 'static,
        on_focus: impl Fn() + 'static,
    ) -> PlacedChild {
        self.0.children.add(on_state, on_details, on_focus)
    }
}

fn now_milliseconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
}
