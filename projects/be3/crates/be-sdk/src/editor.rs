use be_lib_stable_hash::HashMap;
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use be_block_content::presence::{ChannelKind, PresenceKind};
use be_block_content::{Edit, EditorViewContent, StateKey, ViewState, ViewStateKind};
use be_lib_geometry::{CanvasView, Pos2, Rect, Vec2};
use be_lib_ready::Pending;
use be_sdk_api::{ChildContent, HostPanel, HostWindowId, ViewChange, ViewTarget};
use uuid::Uuid;

use crate::host::Host;
use crate::live::Subject;
use crate::state::Subscription;
use crate::toolkit::hooks;
use crate::{BlockFilter, BlockParent, LiveContent, Waker};

mod artifact;
mod blocks;
mod children;
mod creation;
mod fitting;
mod framing;
mod services;
mod shown;
#[cfg(test)]
mod tests;

pub use artifact::{Artifact, Regenerate};
pub use blocks::NewBlock;
pub use children::{ChildState, Entered, PlacedChild};
pub use creation::Creation;
pub use fitting::Fit;
pub(crate) use shown::ShownValue;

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
                block_id: target.id,
                block_type: target.block_type,
                view_block: target.view_block,
                editor: target.editor,
            },
            Self::Host(panel) => ChildContent::Host(*panel),
            Self::Window(window) => ChildContent::Window(*window),
            Self::Creation { editor, template } => ChildContent::Creation {
                editor: *editor,
                template: template.clone(),
            },
            Self::ArtifactSettings { block } => ChildContent::ArtifactSettings { block_id: *block },
            Self::Picker { filter, parent } => ChildContent::Picker {
                filter: filter.clone(),
                parent: *parent,
            },
            Self::DockTab(tab) => ChildContent::DockTab(tab.clone()),
            Self::Rename(block) => ChildContent::Rename(*block),
            Self::Export {
                block,
                exporter,
                settings,
            } => ChildContent::Export {
                block_id: *block,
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

type Pump = Rc<dyn Fn()>;

#[derive(Default)]
struct ContentCache {
    contents: RefCell<HashMap<Option<Uuid>, Box<dyn Any>>>,
    pumps: RefCell<HashMap<Option<Uuid>, Pump>>,
    due: Rc<RefCell<Vec<Option<Uuid>>>>,
    /// The projections refused, by block and content type, so asking again is answered alike.
    refused: RefCell<HashMap<(Option<Uuid>, std::any::TypeId), Box<dyn Any>>>,
}

/// What was kept in a view block that is not read yet, for once it is.
struct EarlyViewState {
    view: LiveContent<EditorViewContent>,
    states: BTreeMap<StateKey, Option<ViewState>>,
    _read: Subscription,
}

type Wake = (u64, Arc<AtomicBool>, Rc<dyn Fn()>);

/// An editor of a block, as an app has it: what it reads, changes and asks. It is a handle, which
/// any closure of its thread may hold: once the editor closed, it reads as one of nothing and does
/// nothing. What a toolkit made for it (beui's signals) went with it.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Editor(u64, PhantomData<*const ()>);

thread_local! {
    static OPEN: RefCell<HashMap<u64, Rc<State>>> = RefCell::default();
    static NEXT: Cell<u64> = const { Cell::new(1) };
}

/// Closes its editor as it is dropped.
pub struct OwnedEditor(Editor);

impl std::ops::Deref for OwnedEditor {
    type Target = Editor;

    fn deref(&self) -> &Editor {
        &self.0
    }
}

impl Drop for OwnedEditor {
    fn drop(&mut self) {
        // What a toolkit keeps may ask the editor for something as it goes.
        drop(self.state().toolkit.take());
        let closed = OPEN.try_with(|open| open.borrow_mut().remove(&self.0.0));
        drop(closed);
    }
}

impl OwnedEditor {
    /// The editor of `block`, which is the one `host` has open: its own.
    pub(crate) fn open(host: Host, block: Uuid) -> Self {
        Self::opened(State::new(host, block))
    }

    /// One that reads `block` as any other of the blocks `host` lets it read, though it is about
    /// that one: an exporter's source.
    pub(crate) fn reading(host: Host, block: Uuid) -> Self {
        let state = State::new(host, block);
        Self::opened(State {
            own: false,
            ..state
        })
    }

    /// Another editor of the block of `editor`, for a view with children of its own: they share
    /// the content they read and the scale they are shown at.
    pub(crate) fn beside(editor: Editor) -> Self {
        let beside = editor.state();
        Self::opened(State {
            own: beside.own,
            scale: Rc::clone(&beside.scale),
            contents: Rc::clone(&beside.contents),
            ..State::new(beside.host.clone(), beside.block)
        })
    }

    fn opened(state: State) -> Self {
        let id = NEXT.replace(NEXT.get() + 1);
        OPEN.with_borrow_mut(|open| open.insert(id, Rc::new(state)));
        Self(Editor(id, PhantomData))
    }
}

pub(crate) struct State {
    pub(crate) host: Host,
    block: Uuid,
    /// Whether `block` is the one the host opened, whose content it is sent unasked.
    own: bool,
    scale: Rc<Cell<PointScale>>,
    contents: Rc<ContentCache>,
    content_rect: Cell<Rect>,
    /// How a toolkit takes a turn while no view of the editor does (`Toolkit::on_turn`).
    turn: RefCell<Option<Pump>>,
    pushed: Rc<Cell<bool>>,
    seen_ratio: Cell<Option<f32>>,
    shown: shown::ShownEditor,
    children: children::Children,
    wakes: Rc<RefCell<Vec<Wake>>>,
    next_wake: Cell<u64>,
    /// What a toolkit keeps of it (`Toolkit::kept`).
    toolkit: RefCell<Option<Rc<dyn Any>>>,
    early: RefCell<Option<EarlyViewState>>,
}

impl State {
    fn new(host: Host, block: Uuid) -> Self {
        Self {
            shown: shown::ShownEditor::of(&host),
            pushed: host.told().flag(),
            host,
            block,
            own: true,
            scale: Rc::default(),
            contents: Rc::default(),
            content_rect: Cell::new(Rect::ZERO),
            turn: RefCell::default(),
            seen_ratio: Cell::default(),
            children: children::Children::default(),
            wakes: Rc::default(),
            next_wake: Cell::default(),
            toolkit: RefCell::default(),
            early: RefCell::default(),
        }
    }
}

impl Editor {
    pub(crate) fn state(&self) -> Rc<State> {
        let open = OPEN.try_with(|open| open.borrow().get(&self.0).cloned());
        let open = open.ok().flatten();
        open.unwrap_or_else(|| Rc::new(State::new(Host::default(), Uuid::nil())))
    }

    pub(crate) fn is_open(&self) -> bool {
        let open = OPEN.try_with(|open| open.borrow().contains_key(&self.0));
        open.unwrap_or_default()
    }

    pub(crate) fn host(&self) -> Host {
        self.state().host.clone()
    }

    /// The block it is an editor of.
    pub fn block_id(&self) -> Uuid {
        self.state().block
    }

    /// Its block, as the parent of those made in it.
    pub fn here(&self) -> BlockParent {
        BlockParent::Block(self.block_id())
    }

    /// The content of `block`, the editor's own or any other it reads, which is asked for and
    /// followed for the editor's life.
    pub fn content<C>(&self, block: Uuid) -> LiveContent<C>
    where
        C: be_block_content::LiveEdit + Clone + Default,
    {
        let state = self.state();
        if state.own && block == state.block {
            return self.held(&state, None);
        }
        let live = self.held::<C>(&state, Some(block));
        // One refused as another type than the block is held as watches nothing: the watch
        // names the block's type, and the projection held follows it.
        if !live.is_refused() {
            state.host.watch_content(block, C::CONTENT_TYPE);
        }
        live
    }

    fn held<C>(&self, state: &State, block: Option<Uuid>) -> LiveContent<C>
    where
        C: be_block_content::LiveEdit + Clone + Default,
    {
        let contents = &state.contents;
        // Block data can name a block of another type than it is held as: it reads as failed,
        // kept out of every cache, so what holds it already goes on taking its updates.
        let refused = || {
            let key = (block, std::any::TypeId::of::<C>());
            if let Some(held) = contents.refused.borrow().get(&key)
                && let Some(live) = held.downcast_ref::<LiveContent<C>>()
            {
                return live.clone();
            }
            let live = LiveContent::<C>::refused(block, state.block);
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
        let Some(live) = state.host.projection::<C>(block, state.block) else {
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

    pub(crate) fn view_content(&self) -> Option<LiveContent<EditorViewContent>> {
        let view = self.host().view_block.get()?;
        Some(self.content(view))
    }

    /// Keeps `value` as the `K` in the view block, of the block `of` if the editor keeps the kind
    /// by block (none removes it), unless it is kept already: at once, or, over what is kept, as
    /// soon as the view block is read.
    /// It is what is kept from here on, and is sent, all written meanwhile folded into one edit,
    /// once none was written for a moment, or some waited a few seconds
    /// (`Host::hold_view_state`), or the editor hides or closes, or its app is put away
    /// (`Screens::release`): so what is sent is where an editor stands, not half of a change it
    /// makes over several frames.
    /// Each edit is written to the device, sent to the server and answered, which costs far more
    /// than a frame of a scroll, and nobody hears of where an editor stands but the next to open
    /// it.
    pub fn set_view_state<K: ViewStateKind>(&self, of: Option<Uuid>, value: Option<&K>) {
        let Some(view) = self.view_content() else {
            return;
        };
        let client = self.host().client_id.get();
        let now = now_milliseconds();
        let edit = match view.read(|held| held.root().set_view_state(of, value, now, client)) {
            Ok(edit) => edit,
            Err(Pending::Loading) => {
                let state = value.map(ViewState::encode).transpose();
                state.map(|state| {
                    self.keep_once_read(view.clone(), StateKey::new::<K>(of), state);
                    None
                })
            }
            Err(Pending::Failed(_)) => return,
        };
        match edit {
            Ok(Some(edit)) => self.write_view_state(view, edit),
            Ok(None) => {}
            // A kind that cannot be encoded is a bug in its type: what is kept stays.
            Err(error) => debug_assert!(false, "a view state cannot be encoded: {error}"),
        }
    }

    fn write_view_state(&self, view: LiveContent<EditorViewContent>, edit: Edit) {
        view.operate_anyway(edit);
        self.host().hold_view_state(Rc::new(move || view.release()));
    }

    fn keep_once_read(
        &self,
        view: LiveContent<EditorViewContent>,
        key: StateKey,
        state: Option<ViewState>,
    ) {
        let held = self.state();
        let mut early = held.early.borrow_mut();
        let early = match &mut *early {
            Some(early) if early.view == view => early,
            other => {
                let editor = *self;
                let read = view.on_revision(move |_| editor.write_early_view_state());
                other.insert(EarlyViewState {
                    view,
                    states: BTreeMap::new(),
                    _read: read,
                })
            }
        };
        early.states.insert(key, state);
    }

    fn write_early_view_state(&self) {
        let held = self.state();
        let read = |early: &mut EarlyViewState| early.view.ready().is_ok();
        let early = held.early.borrow_mut().take_if(read);
        let Some(EarlyViewState { view, states, .. }) = early else {
            return;
        };
        let (now, client) = (now_milliseconds(), self.host().client_id.get());
        let edit = view.visible(|held| {
            let held = held.root();
            let states = states.iter();
            let changed = states.filter(|(key, state)| held.stored(**key) != state.as_ref());
            let edits = changed.flat_map(|(key, state)| {
                let edit = held.put_stored(*key, state.as_ref(), now, client);
                edit.0
            });
            Edit::from_iter(edits)
        });
        if !edit.0.is_empty() {
            self.write_view_state(view, edit);
        }
    }

    /// A waker, and `run` in each frame that follows a wake of it, however many wakes came before
    /// that frame. A frame it did not wake does not run it.
    pub fn on_wake(&self, run: impl Fn() + 'static) -> (Waker, Subscription) {
        let (state, scope) = (self.state(), (hooks().scope)());
        let woken = Arc::new(AtomicBool::new(false));
        let id = state.next_wake.replace(state.next_wake.get() + 1);
        let run = Rc::new(move || scope(&run));
        state.wakes.borrow_mut().push((id, Arc::clone(&woken), run));
        let wakes = Rc::downgrade(&state.wakes);
        let unsubscribe = Subscription::new(move || {
            if let Some(wakes) = wakes.upgrade() {
                wakes.borrow_mut().retain(|(held, _, _)| *held != id);
            }
        });
        (state.host.waker.noting(woken), unsubscribe)
    }

    /// Shares `value` with the devices that show the block, or no longer (`peers`).
    pub fn show<P: PresenceKind>(&self, value: Option<&P>) {
        let value = value.map(P::encoded);
        self.host().show_presence(None, P::ID, value);
    }

    pub fn send_to_peers<M: ChannelKind>(&self, to: Option<u64>, message: &M) {
        self.host()
            .send_to_peers(None, to, M::ID, message.encoded());
    }

    /// Says the size its content wants, once a view of it knows one.
    pub fn set_intrinsic_size(&self, size: Vec2) {
        let host = self.host();
        if host.said().intrinsic != Some(size) {
            host.say(|said| said.intrinsic = Some(size));
            host.told().changed(Subject::Intrinsic);
        }
    }

    pub fn content_rect(&self) -> Rect {
        self.state().content_rect.get()
    }

    pub(crate) fn view_rect(&self) -> Option<Rect> {
        let ratio = self.state().scale.get().ratio;
        self.host().view().map(|rect| rect.scaled(ratio))
    }

    pub(crate) fn view_scale(&self) -> f32 {
        self.host().view_scale().unwrap_or(1.0)
    }

    /// The camera in the frame's points: where the world's origin shows in the frame, which
    /// is what the host's view and the room of `fit` are in.
    pub(crate) fn frame_view(&self) -> Option<CanvasView> {
        let scale = self.view_scale();
        self.view_rect()
            .map(|rect| CanvasView::new(rect.min, scale))
    }

    /// The camera in the points of the editor's canvas.
    pub(crate) fn canvas_view(&self) -> Option<CanvasView> {
        let corner = self.state().shown.canvas_rect.get().min.to_vec2();
        self.frame_view()
            .map(|view| CanvasView::new(view.origin - corner, view.scale))
    }

    pub fn pan(&self, delta: Vec2) {
        let change = ViewChange::Pan(delta / self.state().scale.get().ratio);
        self.host().change_view(change);
    }

    /// Zooms by `factor` from where the camera looks, or goes to: a step of zooming in or out.
    pub fn zoom(&self, factor: f32) {
        self.host().change_view(ViewChange::Zoom(factor));
    }

    /// Zooms to `scale`, what is in the middle of the content staying there.
    pub fn zoom_to(&self, scale: f32) {
        let middle = self.state().content_rect.get().center();
        if let Some(view) = self.frame_view() {
            self.show_at(middle, view.to_canvas(middle), Some(scale));
        }
    }

    /// Has the world's point `world` show at `at`, in the frame's points, at `scale`, or at the
    /// scale the camera has or goes to.
    pub(crate) fn show_at(&self, at: Pos2, world: Pos2, scale: Option<f32>) {
        let ratio = self.state().scale.get().ratio;
        self.host().change_view(ViewChange::Show(ViewTarget {
            world: Pos2::new(world.x / ratio, world.y / ratio),
            at: Pos2::new(at.x / ratio, at.y / ratio),
            scale,
        }));
    }

    pub fn pan_drag(&self) {
        self.host().change_view(ViewChange::PanDrag);
    }

    pub fn reveal(&self, target: Rect) {
        if self.frame_view().is_some() {
            let middle = self.state().content_rect.get().center();
            self.show_at(middle, target.center(), None);
        }
    }
}

fn now_milliseconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
}
