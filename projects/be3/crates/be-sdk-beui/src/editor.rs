use beui::dock::DockTabControl;
use beui::styled::MenuNode;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use be_block_content::presence::{ChannelKind, PresenceKind};
use be_block_content::{EditorViewContent, ViewState};
use be_sdk_api::{
    BlockPick, ChildId, ChildLayer, ChildMode, DialogFrame, HostPanel, Insets, TopBar, Watched,
};
use be_sdk_ui::BlockCatalog;
use beui::TextScale;
use beui::native::Document;
use beui::native::EmbedSlot;
use beui::native::WindowFit;
use beui::native::try_with_document;
use beui::reactive::*;
use beui::{CanvasView, Rect, Vec2};
use uuid::Uuid;

use crate::{
    ArtifactsCore, BlockFilter, BlockInfo, BlockList, BlockParent, BlockQuery, Blocks, ChildState,
    ContentCache, ContentProjection, CreationCore, EditorCore, EditorHost, OwnedContentProjection,
    PickedBlock, PlacedChild, PointScale, ShownEditor, SubregionContent, Subscription, Task, Waker,
};
use crate::{BlockHistory, FocusedBlock, Pushed};
use be_sdk_api::FitArea;
use be_sdk_beui_dock::{Placed, stacked};

#[derive(Clone)]
pub struct Artifacts(Rc<ArtifactSignals>);

type Regenerate = Rc<dyn Fn(&[u8])>;
type PollArtifact = Rc<dyn Fn() -> Option<Result<(), String>>>;

struct ArtifactSignals {
    core: ArtifactsCore,
    settings: OwnedSignal<Vec<u8>>,
    saved: OwnedSignal<Vec<u8>>,
    _changes: [Subscription; 2],
    /// How the artifact's exporter makes it again (`crate::export::ArtifactRun`).
    regenerate: RefCell<Option<Regenerate>>,
    poll: RefCell<Option<PollArtifact>>,
}

impl Artifacts {
    pub fn new(host: EditorHost, artifact: crate::Artifact) -> Self {
        defer_graph_changes(&host);
        run_async_memos();
        let core = ArtifactsCore::new(host, artifact);
        let settings = OwnedSignal::new(core.settings());
        let saved = OwnedSignal::new(core.saved_settings());
        let (drafted, kept) = (settings.handle(), saved.handle());
        let changes = [
            core.on_settings(move |data| drafted.set(data.to_vec())),
            core.on_saved_settings(move |data| kept.set(data.to_vec())),
        ];
        Self(Rc::new(ArtifactSignals {
            core,
            settings,
            saved,
            _changes: changes,
            regenerate: RefCell::new(None),
            poll: RefCell::new(None),
        }))
    }

    pub(crate) fn on_regenerate(&self, work: impl Fn(&[u8]) + 'static) {
        *self.0.regenerate.borrow_mut() = Some(Rc::new(work));
    }

    pub(crate) fn on_poll(&self, work: impl Fn() -> Option<Result<(), String>> + 'static) {
        *self.0.poll.borrow_mut() = Some(Rc::new(work));
    }

    pub(crate) fn regenerate(&self, data: &[u8]) {
        let work = self.0.regenerate.borrow().clone();
        if let Some(work) = work {
            work(data);
        }
    }

    pub(crate) fn poll(&self) -> Option<Result<(), String>> {
        let work = self.0.poll.borrow().clone();
        work.and_then(|work| work())
    }

    pub fn settings(&self) -> ReadSignal<Vec<u8>> {
        self.0.settings.read_only()
    }

    pub fn saved_settings(&self) -> ReadSignal<Vec<u8>> {
        self.0.saved.read_only()
    }

    pub fn blocks(&self) -> Blocks {
        Blocks::of(self.0.core.host())
    }
}

impl std::ops::Deref for Artifacts {
    type Target = ArtifactsCore;

    fn deref(&self) -> &ArtifactsCore {
        &self.0.core
    }
}

struct ChildRecord {
    slot: EmbedSlot,
    content: Prop<Option<SubregionContent>>,
    mode: Prop<ChildMode>,
    layer: Prop<ChildLayer>,
    own_frame: Prop<bool>,
    top_bar: Prop<TopBar>,
    rotation: Prop<f32>,
    opacity: Prop<f32>,
    intrinsic: Prop<Option<Vec2>>,
    fit: Prop<Option<Vec2>>,
    dialog: Prop<Option<DialogFrame>>,
    fullscreen: Prop<bool>,
    stands: u32,
    /// The serial of the editor's latest ask that the child take the keyboard (`keyboard-ask`).
    keyboard: ReadSignal<u64>,
    placed: Rc<PlacedChild>,
    zone: u64,
    dock_tab: Option<u64>,
    docks: bool,
    tab: Option<DockTabControl>,
    /// How far from each of its edges what the editor is placed in draws over it.
    insets: ReadSignal<beui::Sides>,
}

/// What `read` answers, read again each time `changed` fires. Its readiness is the graph's,
/// so whatever reads it waits until `read` answers.
fn answered<T: Clone + PartialEq + 'static>(
    changed: Trigger,
    read: impl Fn() -> Ready<T> + 'static,
) -> Memo<Ready<T>> {
    let answer = create_source();
    create_binding(move || {
        changed.track();
        answer.set(read());
    });
    create_memo(move || answer.get())
}

fn then<T: 'static>(
    host: &EditorHost,
    asked: impl std::future::Future<Output = Option<T>> + 'static,
    answered: impl FnOnce(T) + 'static,
) -> Task {
    let owner = owner_scope();
    host.then(asked, move |answer| {
        if owner.as_ref().is_none_or(ScopeContext::is_alive) {
            answered(answer);
        }
    })
}

#[derive(Clone, Copy)]
enum Changed {
    Pushed(Pushed),
    Watch(std::any::TypeId),
}

struct Mirror {
    host: EditorHost,
    pushed: [OwnedTrigger; Pushed::ALL.len()],
    watches: RefCell<be_lib_stable_hash::HashMap<std::any::TypeId, (Subscription, OwnedTrigger)>>,
    changed: Rc<RefCell<Vec<Changed>>>,
    _pushes: Vec<Subscription>,
}

impl Mirror {
    fn new(host: &EditorHost) -> Self {
        let changed: Rc<RefCell<Vec<Changed>>> = Rc::default();
        let pushes = Pushed::ALL
            .into_iter()
            .map(|pushed| {
                let changed = Rc::downgrade(&changed);
                host.on_pushed(pushed, move || {
                    if let Some(changed) = changed.upgrade() {
                        changed.borrow_mut().push(Changed::Pushed(pushed));
                    }
                })
            })
            .collect();
        Self {
            host: host.clone(),
            pushed: Pushed::ALL.map(|_| OwnedTrigger::new()),
            watches: RefCell::default(),
            changed,
            _pushes: pushes,
        }
    }

    fn watch(&self, pushed: Pushed) -> Trigger {
        self.pushed[pushed as usize].handle()
    }

    fn track(&self, pushed: Pushed) {
        self.pushed[pushed as usize].track();
    }

    fn watched(&self, watch: std::any::TypeId) -> Trigger {
        self.watches
            .borrow_mut()
            .entry(watch)
            .or_insert_with(|| {
                let changed = Rc::downgrade(&self.changed);
                let changes = self.host.on_watched_of(watch, move || {
                    if let Some(changed) = changed.upgrade() {
                        changed.borrow_mut().push(Changed::Watch(watch));
                    }
                });
                (changes, OwnedTrigger::new())
            })
            .1
            .handle()
    }

    fn sync(&self) {
        let changed = std::mem::take(&mut *self.changed.borrow_mut());
        for changed in changed {
            match changed {
                Changed::Pushed(pushed) => self.pushed[pushed as usize].notify(),
                Changed::Watch(watch) => {
                    let changes = self
                        .watches
                        .borrow()
                        .get(&watch)
                        .map(|(_, changes)| changes.handle());
                    if let Some(changes) = changes {
                        changes.notify();
                    }
                }
            }
        }
    }
}

pub(crate) fn defer_graph_changes(host: &EditorHost) {
    host.defer_graph_changes_unless(|| beui::native::try_with_document(|_| ()).is_some());
}

/// Runs async memos (`create_async_memo`) on be-sdk's executor. An answer arrives with a
/// message from the host, which the editor draws a frame for.
pub(crate) fn run_async_memos() {
    spawn_with(|future| {
        be_sdk_api::ops::guest::spawn(future);
        Ok(())
    });
}

#[derive(Default)]
pub(crate) struct Contents {
    live: Rc<ContentCache>,
    projections: RefCell<be_lib_stable_hash::HashMap<Option<Uuid>, Box<dyn std::any::Any>>>,
    /// What each view block read keeps of each kind (`ViewStateHandle::get`), by both.
    view_states:
        RefCell<be_lib_stable_hash::HashMap<(Option<Uuid>, Uuid), Memo<Option<ViewState>>>>,
    /// Where its projections are made, on their first read: the editor and its preview share
    /// them, and they outlive the view that first read each.
    shared: SharedScope,
}

#[derive(Clone, Copy)]
pub struct Editor(Stored<EditorState>);

/// What an editor's own undo can do, for one whose undo is not its block's history
/// (`Editor::keep_history`). `step` is given whether it steps forward (redo).
#[derive(Clone, Copy)]
pub struct OwnHistory {
    pub can_undo: Memo<bool>,
    pub can_redo: Memo<bool>,
    pub step: Callback<bool>,
}

impl PartialEq for OwnHistory {
    fn eq(&self, other: &Self) -> bool {
        self.can_undo == other.can_undo && self.can_redo == other.can_redo
    }
}

pub struct OwnedEditor {
    editor: Editor,
    _state: OwnedStored<EditorState>,
}

#[derive(Clone, Copy)]
struct ShownSignals {
    chrome: Signal<bool>,
    placed_content: Signal<Option<Rect>>,
    frame_anchor: Signal<Option<Rect>>,
    editable: Signal<bool>,
    presenting: Signal<bool>,
    on_canvas: Signal<bool>,
    placed: Signal<Rect>,
    canvas: Signal<Option<CanvasView>>,
    canvas_rect: Signal<Rect>,
    world: Signal<Option<Vec2>>,
    scale: Signal<f32>,
    pixels_per_point: Signal<f32>,
    resized: Signal<Option<Vec2>>,
    presence_visible: Signal<bool>,
    revealed: Signal<Option<u64>>,
}

impl ShownSignals {
    fn new(shown: &ShownEditor) -> Self {
        Self {
            chrome: create_signal(shown.chrome),
            placed_content: create_signal(shown.placed_content),
            frame_anchor: create_signal(shown.frame_anchor),
            editable: create_signal(shown.editable),
            presenting: create_signal(shown.presenting),
            on_canvas: create_signal(shown.on_canvas),
            placed: create_signal(shown.placed),
            canvas: create_signal(shown.canvas),
            canvas_rect: create_signal(Rect::ZERO),
            world: create_signal(shown.world),
            scale: create_signal(shown.scale),
            pixels_per_point: create_signal(shown.pixels_per_point),
            resized: create_signal(shown.resized),
            presence_visible: create_signal(shown.presence_visible),
            revealed: create_signal(shown.revealed),
        }
    }

    fn set(&self, shown: &ShownEditor) {
        self.chrome.set(shown.chrome);
        self.placed_content.set(shown.placed_content);
        self.frame_anchor.set(shown.frame_anchor);
        self.editable.set(shown.editable);
        self.presenting.set(shown.presenting);
        self.on_canvas.set(shown.on_canvas);
        self.placed.set(shown.placed);
        self.canvas.set(shown.canvas);
        self.world.set(shown.world);
        self.scale.set(shown.scale);
        self.pixels_per_point.set(shown.pixels_per_point);
        self.resized.set(shown.resized);
        self.presence_visible.set(shown.presence_visible);
        self.revealed.set(shown.revealed);
    }
}

impl OwnedEditor {
    pub fn new(host: EditorHost, block: Uuid) -> Self {
        Self::scaled(host, block, Rc::default(), Rc::default())
    }

    /// An editor reading `block`, which is not the instance's own: its `block_content` is the
    /// block's content as `content_of` reads another's. An exporter reads its source so in an
    /// instance opened for the export or the artifact it makes (`crate::export`).
    pub fn reading(host: EditorHost, block: Uuid) -> Self {
        let owned = Self::new(host, block);
        owned.editor.state().reads_another.set(true);
        owned
    }

    pub(crate) fn scaled(
        host: EditorHost,
        block: Uuid,
        scale: Rc<Cell<PointScale>>,
        contents: Rc<Contents>,
    ) -> Self {
        defer_graph_changes(&host);
        run_async_memos();
        let core = EditorCore::scaled(host.clone(), block, scale, Rc::clone(&contents.live));
        let owner = RootScope::new();
        let shown = ShownSignals::new(&core.shown());
        let showing = core.on_shown(move |now| shown.set(now));
        let frame_children = create_signal(Vec::<(u64, Memo<Vec<MenuNode>>)>::new());
        let picking = create_signal(None::<crate::picking::Picking>);
        let popped = create_signal(None::<crate::popover::Popped>);
        let on_displays = create_signal(None);
        let fitted = create_signal(WindowFit::Content);
        let zoom = create_signal(None);
        let fit = create_signal(None);
        let notices = create_signal(Vec::new());
        let own_history = create_signal(None);
        let pushed = Rc::new(Mirror::new(&host));
        let mirrored = Rc::downgrade(&pushed);
        let syncing = core.on_pumped(move || {
            if let Some(mirror) = mirrored.upgrade() {
                mirror.sync();
            }
        });
        let state = OwnedStored::new(EditorState {
            _scope: owner.into_scope(),
            shared: SharedScope::new(),
            core,
            _showing: [showing, syncing],
            shown,
            roots: RefCell::new(None),
            named: RefCell::default(),
            settings: RefCell::default(),
            content: RefCell::new(None),
            canvas: RefCell::new(None),
            contents,
            children: RefCell::new(Vec::new()),
            next_child: Cell::new(0),
            keyboard_asks: Cell::new(0),
            picking,
            popped,
            next_pick: Cell::new(0),
            picker_size: Cell::new(None),
            fitted,
            pushed,
            frame_children,
            zoom,
            fit,
            notices,
            own_history,
            reads_another: Cell::new(false),
            on_displays,
            exporters: RefCell::new(Rc::from([])),
        });
        Self {
            editor: Editor(state.handle()),
            _state: state,
        }
    }

    pub fn editor(&self) -> Editor {
        self.editor
    }

    pub(crate) fn contents(&self) -> Rc<Contents> {
        Rc::clone(&self.editor.state().contents)
    }
}

impl std::ops::Deref for OwnedEditor {
    type Target = Editor;

    fn deref(&self) -> &Editor {
        &self.editor
    }
}

/// What fits an editor whose content wants `size`.
fn sized_to(size: Option<Vec2>) -> WindowFit {
    size.map_or(WindowFit::Content, WindowFit::Size)
}

/// What `Editor::show_on_displays` was given, equal to itself.
#[derive(Clone)]
pub(crate) struct OnDisplays(Rc<RenderFn<u32, NodeId>>);

impl OnDisplays {
    pub(crate) fn on(&self, display: u32) -> NodeId {
        self.0.call(display)
    }
}

impl PartialEq for OnDisplays {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

struct EditorState {
    _scope: Scope,
    /// Where what its views read in common is made, on the first read (the settings it
    /// watches), so it outlives the view that first read it.
    shared: SharedScope,
    core: EditorCore,
    _showing: [Subscription; 2],
    shown: ShownSignals,
    roots: RefCell<Option<BlockList>>,
    /// The blocks the account's settings name, as asked for (`SettingsGraph::gone`).
    named: RefCell<BTreeMap<Uuid, BlockList>>,
    settings: RefCell<settings::SettingsCache>,
    content: RefCell<Option<(NodeRef, u64)>>,
    canvas: RefCell<Option<(NodeRef, u64)>>,
    contents: Rc<Contents>,
    children: RefCell<Vec<(u64, Rc<ChildRecord>)>>,
    next_child: Cell<u64>,
    /// The serial of the latest ask that one of its children take the keyboard
    /// (`keyboard-ask`).
    keyboard_asks: Cell<u64>,
    picking: Signal<Option<crate::picking::Picking>>,
    popped: Signal<Option<crate::popover::Popped>>,
    next_pick: Cell<u64>,
    picker_size: Cell<Option<Vec2>>,
    /// What its view is sized to where it is placed to fit its content.
    fitted: Signal<WindowFit>,
    pushed: Rc<Mirror>,
    frame_children: Signal<Vec<(u64, Memo<Vec<MenuNode>>)>>,
    /// The frame's zoom actions, while the manifest declares `pan_and_zoom` (`zoom.rs`).
    pub(crate) zoom: Signal<Option<crate::zoom::ZoomActions>>,
    /// What "fit" does here: what the editor keeps fitted (`keep_fitted`), or its own
    /// (`fit_with`).
    pub(crate) fit: Signal<Option<crate::zoom::Fitter>>,
    /// The toasts the frame shows over the editor (`notify`).
    notices: Signal<Vec<beui::styled::Toast>>,
    /// What the frame's undo steps, for an editor that keeps its own (`keep_history`).
    own_history: Signal<Option<OwnHistory>>,
    /// The block is not the instance's own (`OwnedEditor::reading`).
    reads_another: Cell<bool>,
    /// What it shows on the displays its main view is not on (`show_on_displays`).
    on_displays: Signal<Option<OnDisplays>>,
    /// What the editor exports its block as (`BeuiRoot::exporters`).
    exporters: RefCell<Rc<[crate::Exporter]>>,
}

impl Editor {
    pub(crate) fn zoom_state(
        &self,
    ) -> (
        Signal<Option<crate::zoom::ZoomActions>>,
        Signal<Option<crate::zoom::Fitter>>,
    ) {
        let state = self.state();
        (state.zoom, state.fit)
    }

    fn state(&self) -> Rc<EditorState> {
        self.0.value()
    }

    pub fn core(&self) -> EditorCore {
        self.state().core.clone()
    }

    /// Shows `toast` over the editor, in place of one with its id: a change the editor refused
    /// (a name too long), something done that needs saying.
    pub fn notify(&self, toast: beui::styled::Toast) {
        self.state().notices.update(|notices| {
            notices.retain(|shown| shown.id != toast.id);
            notices.push(toast);
        });
    }

    /// Has the frame's Undo and Redo, their keys and gestures step `history` rather than the
    /// block's own.
    pub fn keep_history(&self, history: OwnHistory) {
        self.state().own_history.set(Some(history));
    }

    pub(crate) fn own_history(&self) -> Option<OwnHistory> {
        self.state().own_history.get()
    }

    pub(crate) fn notices(&self) -> Signal<Vec<beui::styled::Toast>> {
        self.state().notices
    }

    pub fn host(&self) -> EditorHost {
        self.state().core.host().clone()
    }

    pub fn blocks(&self) -> Blocks {
        Blocks::of(self.state().core.host())
    }

    pub fn block_id(&self) -> Uuid {
        self.state().core.block_id()
    }

    pub fn watch_blocks(&self, query: BlockQuery) -> Memo<Ready<Vec<crate::BlockInfo>>> {
        let list = self.blocks().watch(query);
        create_memo(move || list.read())
    }

    /// Whether this viewer may change the block. The host cannot grey out an app's surface,
    /// so this is the only thing keeping a reader from editing: guard every gesture that
    /// would write the block with it, and don't write back derived values (a decoded size)
    /// on a reader's behalf.
    pub fn editable(&self) -> ReadSignal<bool> {
        self.state().shown.editable.read_only()
    }

    pub fn read_only(&self) -> Memo<bool> {
        let editable = self.state().shown.editable;
        create_memo(move || !editable.get())
    }

    /// The editor's own content, which reads as loading until it arrives.
    pub fn block_content<C>(&self) -> ContentProjection<C>
    where
        C: be_block_content::LiveEdit + Clone + Default,
    {
        let block = match self.state().reads_another.get() {
            true => Some(self.block_id()),
            false => None,
        };
        let projection = self.projection_of(block);
        // Read where it is asked for: an editor shows its own content, so a `Loaded` it is
        // asked for under holds until the content arrives, however the editor reads it later
        // (in an effect, a callback, a painting).
        if untrack(|| projection.ready()) == Err(Pending::Loading) {
            crate::loading::hold_picture_while(move || projection.ready().is_err());
        }
        projection
    }

    /// The content of `block`, which reads as loading until it arrives. A block this viewer
    /// cannot view (deleted elsewhere, or no longer shared) never arrives: its projection
    /// settles with the empty content once the graph says so.
    pub fn content_of<C>(&self, block: Uuid) -> ContentProjection<C>
    where
        C: be_block_content::LiveEdit + Clone + Default,
    {
        if block == self.block_id() {
            return self.block_content();
        }
        self.projection_of(Some(block))
    }

    pub fn view_block(&self) -> Option<Uuid> {
        self.state().core.host().view_block()
    }

    /// What the editor exports its block as (`BeuiRoot::exporters`; projects/be3/guides/apps/editor.md,
    /// "Exporting").
    pub fn exporters(&self) -> Rc<[crate::Exporter]> {
        Rc::clone(&self.state().exporters.borrow())
    }

    pub(crate) fn set_exporters(&self, exporters: Rc<[crate::Exporter]>) {
        *self.state().exporters.borrow_mut() = exporters;
    }

    /// The `K` kept in the editor's view block, which outlives the editor: where it was
    /// scrolled, what was open. Read it with `get` and write it on every change with `set`.
    pub fn view_state<K: be_block_content::ViewStateKind>(&self) -> ViewStateHandle<K> {
        ViewStateHandle::new(*self)
    }

    pub fn related_content<C>(&self, block: Memo<Option<Uuid>>) -> crate::RelatedContent<C>
    where
        C: be_block_content::LiveEdit + Clone + Default,
    {
        crate::RelatedContent::new(*self, block)
    }

    pub fn seed_content<C: be_block_content::BlockContent>(&self, block: Uuid, content: &C) {
        self.state().core.host().seed_content(block, content);
    }

    pub fn replace_content<C: be_block_content::BlockContent>(&self, block: Uuid, content: &C) {
        self.state().core.host().replace_content(block, content);
    }

    pub fn create_child<C: be_block_content::BlockContent>(&self, content: &C) -> Uuid {
        self.state().core.create_child(content)
    }

    /// A child block of the type that takes `file`, a file the host stored for this editor
    /// (one dropped on it), which the host's types decide.
    pub fn create_child_of_file(&self, file: &be_sdk::StoredFile) -> Uuid {
        self.state().core.create_child_of_file(file)
    }

    /// The head stored for `block`, loading until the host answers.
    pub fn stored_head(&self, block: Uuid) -> Memo<Ready<crate::HeadRead>> {
        let host = self.host();
        let watch = host.watch_head(block);
        answered(self.pushed(Pushed::Heads), move || {
            let _held = &watch;
            host.head(block).ok_or(Pending::Loading)
        })
    }

    /// The results of the full-text search `search` holds (projects/be3/guides/blocks/host.md, "Search"): none
    /// while it holds none or until the host answers, which it does again whenever an index
    /// changes.
    pub fn search(
        &self,
        search: Memo<Option<be_sdk::Search>>,
    ) -> Memo<Option<be_sdk::SearchResults>> {
        let host = self.host();
        let changed = self.pushed(Pushed::Searches);
        let watching = host.clone();
        create_effect(move || {
            let Some(asked) = search.get() else {
                return;
            };
            crate::content::keep(watching.watch_search(asked));
        });
        create_memo(move || {
            changed.track();
            search.with(|asked| asked.as_ref().and_then(|asked| host.search(asked)))
        })
    }

    pub(crate) fn projection_of<C>(&self, block: Option<Uuid>) -> ContentProjection<C>
    where
        C: be_block_content::LiveEdit + Clone + Default,
    {
        let state = self.state();
        let cached = state
            .contents
            .projections
            .borrow()
            .get(&block)
            .and_then(|held| held.downcast_ref::<OwnedContentProjection<C>>())
            .map(OwnedContentProjection::handle);
        if let Some(source) = cached {
            return source;
        }
        let owned = state.contents.shared.run(|| match block {
            // A reading editor's block is not its instance's own, so it is held as another's.
            Some(block) => OwnedContentProjection::unless_unviewable(
                match state.reads_another.get() {
                    true => state.core.watched_content::<C>(block),
                    false => state.core.content_of::<C>(block),
                },
                state.core.host().graph().watch(BlockQuery::Block(block)),
            ),
            None => OwnedContentProjection::from(state.core.content::<C>(None)),
        });
        let source = owned.handle();
        state
            .contents
            .projections
            .borrow_mut()
            .insert(block, Box::new(owned));
        source
    }

    /// What `view`, the content of a view block, keeps of the kind `kind`: its own signal, so what moves on every frame of a scroll wakes no reader of another kind.
    fn kept_in(
        &self,
        view: &ContentProjection<EditorViewContent>,
        kind: Uuid,
    ) -> Memo<Option<ViewState>> {
        let state = self.state();
        let key = (view.block(), kind);
        let kept = state.contents.view_states.borrow().get(&key).copied();
        kept.unwrap_or_else(|| {
            let kept = state
                .contents
                .shared
                .run(|| view.project(move |view| view.root().stored(kind).cloned()));
            state.contents.view_states.borrow_mut().insert(key, kept);
            kept
        })
    }

    /// Notified each time the host pushes `pushed`; `track` it and read what changed from the host.
    pub fn pushed(&self, pushed: Pushed) -> Trigger {
        self.state().pushed.watch(pushed)
    }

    pub fn then<T: 'static>(
        &self,
        asked: impl std::future::Future<Output = Option<T>> + 'static,
        answered: impl FnOnce(T) + 'static,
    ) -> Task {
        then(self.state().core.host(), asked, answered)
    }

    /// A waker, and a trigger notified in the frame that follows a wake of it, and in no other.
    pub fn woken(&self) -> (Waker, Trigger) {
        let woken = create_trigger();
        let (waker, wakes) = self.state().core.woken(move || woken.notify());
        crate::content::keep(wakes);
        (waker, woken)
    }

    /// The undo history of `block`, None until the host answers.
    pub fn history(&self, block: Uuid) -> Memo<Option<BlockHistory>> {
        let host = self.host();
        let watch = host.watch_history(block);
        let changed = self.pushed(Pushed::Histories);
        create_memo(move || {
            let _held = &watch;
            changed.track();
            host.history(block)
        })
    }

    /// Where the block stands against its repository, loading until the host knows.
    pub fn version_status(&self) -> Memo<Ready<be_sdk::VersionStatus>> {
        self.host().watch_version();
        let core = self.core();
        answered(self.pushed(Pushed::Version), move || {
            crate::content::ready(core.version_status())
        })
    }

    /// The accounts that may view the editor's own block, each named by its contact card or by
    /// what the server says (`BlockMember::verified`), loading until the host answers and
    /// answered again as they change.
    pub fn members(&self) -> Memo<Ready<Vec<be_sdk::BlockMember>>> {
        let host = self.host();
        host.watch_members();
        answered(self.pushed(Pushed::Members), move || match host.members() {
            None => Err(Pending::Loading),
            Some(Ok(members)) => Ok(members),
            Some(Err(failure)) => Err(Pending::Failed(failure.to_string())),
        })
    }

    pub fn version(&self, command: be_sdk::VersionCommand) {
        self.state().core.version(command);
    }

    /// Whether one of this editor's views has the keyboard: the host gave it to that view, not
    /// another of the app's. False while the editor is not shown in an app's beui program.
    pub fn has_keyboard(&self) -> Memo<bool> {
        let host = self.host();
        match (crate::module::Module::of(&host), host.instance()) {
            (Some(module), Some(instance)) => module.has_keyboard(instance),
            _ => create_memo(|| false),
        }
    }

    pub fn focused_block(&self) -> Memo<FocusedBlock> {
        let host = self.host();
        let changed = self.pushed(Pushed::Focus);
        create_memo(move || {
            changed.track();
            host.focused_block()
        })
    }

    pub fn take_panel_requests(&self) -> Vec<HostPanel> {
        self.state().core.host().take_panel_requests()
    }

    /// Copies references to blocks, each `(id, type, title)`: `be3/blocks`,
    /// and as plain text each title and its link, which needs the link base
    /// watched (`watch::<LinkBaseWatch>`). The copy replaces the clip, so the
    /// host forgets any cut: call `cut_blocks` after it, not before.
    pub fn copy_blocks(&self, blocks: &[(Uuid, Uuid, String)]) {
        if blocks.is_empty() {
            return;
        }
        self.host().cut_blocks(&[], Uuid::nil());
        let organization = self.host().organization_id();
        let base = self.host().watched::<be_sdk::LinkBaseWatch>();
        let clip = beui::clipboard::Blocks {
            blocks: blocks
                .iter()
                .map(|(id, block_type, title)| beui::clipboard::ClipBlock {
                    id: *id,
                    organization: (!organization.is_nil()).then_some(organization),
                    block_type: *block_type,
                    title: title.clone(),
                })
                .collect(),
        };
        // With no link base (a local server's, or none told yet), the text carries the URL's
        // fragment alone, which a text still reads as naming the block.
        let base = base.unwrap_or_default();
        let text = blocks
            .iter()
            .map(|(id, _, title)| match organization.is_nil() {
                false => format!(
                    "{title} {}",
                    be_block_content::block_url::block_url(&base, organization, *id)
                ),
                true => title.clone(),
            })
            .collect::<Vec<_>>()
            .join("\n");
        copy(
            be_lib_window_system::clip::Clip::new()
                .with(beui::clipboard::ClipFormat::to_item(&clip))
                .with(beui::ClipItem::text(text)),
        );
    }

    pub fn watch<W: Watched>(&self) -> Memo<W::Value>
    where
        W::Value: Default,
    {
        let host = self.host();
        let changed = self.watch_changes::<W>();
        create_memo(move || {
            changed.track();
            host.watched::<W>().unwrap_or_default()
        })
    }

    pub fn offered<W: Watched>(&self) -> Memo<bool> {
        let host = self.host();
        let changed = self.watch_changes::<W>();
        create_memo(move || {
            changed.track();
            host.offers::<W>()
        })
    }

    /// A watch of `W` of its own, open while `open` reads true. Each time it turns true a new
    /// watch opens and the value starts again from its `Default`; it closes when `open` turns
    /// false or the scope ends. For a watch whose opening starts something on the host, as an
    /// input capture's does; `watch` keeps one open for the editor's life.
    pub fn watch_while<W: Watched>(&self, open: impl Fn() -> bool + 'static) -> ReadSignal<W::Value>
    where
        W::Value: Default,
    {
        let host = self.host();
        let value = create_signal(W::Value::default());
        let following: Rc<RefCell<Option<Task>>> = Rc::default();
        let held = Rc::clone(&following);
        create_effect(move || {
            let open = open();
            untrack(|| {
                let mut following = held.borrow_mut();
                if open && following.is_none() {
                    value.set(W::Value::default());
                    *following = Some(host.follow_watch::<W>(move |answer| value.set(answer)));
                } else if !open && let Some(task) = following.take() {
                    task.cancel();
                }
            });
        });
        on_cleanup(move || {
            if let Some(task) = following.borrow_mut().take() {
                task.cancel();
            }
        });
        value.read_only()
    }

    fn watch_changes<W: Watched>(&self) -> Trigger {
        self.state().pushed.watched(std::any::TypeId::of::<W>())
    }

    pub fn act(&self, call: impl FnOnce() + 'static) {
        self.state().core.host().act(call);
    }

    /// The host's camera in the points of the canvas `name_canvas` named: hand it to that
    /// `Canvas`. A point the pointer gives, in the frame's points, is in the canvas's once the
    /// canvas's corner is taken off it.
    pub fn canvas(&self) -> ReadSignal<Option<CanvasView>> {
        self.state().shown.canvas.read_only()
    }

    /// Where the named canvas is laid out, in the frame's points: the corner to take off a
    /// point the pointer gives to have it in `canvas()`'s points. It changes in the layout
    /// that moved the canvas, together with `canvas()`, so the two never disagree for a
    /// frame. It is `Rect::ZERO` until the canvas is first laid out.
    pub fn canvas_rect(&self) -> ReadSignal<Rect> {
        self.state().shown.canvas_rect.read_only()
    }

    pub fn world(&self) -> ReadSignal<Option<Vec2>> {
        self.state().shown.world.read_only()
    }

    pub fn scale(&self) -> ReadSignal<f32> {
        self.state().shown.scale.read_only()
    }

    /// Whether the host shows this instance's chrome this frame. It is false for a block
    /// edited inside a canvas, a slide in a deck, or while a child has taken the frame; hide
    /// sidebars and bars when it reads false.
    pub fn chrome_shown(&self) -> ReadSignal<bool> {
        self.state().shown.chrome.read_only()
    }

    /// For a child that took its parent's frame: the rect it was placed at. Content outside
    /// it is where the parent's world shows, and a press there gives the frame back, so a
    /// child drawing a world of its own clips it here.
    pub fn placed_content(&self) -> ReadSignal<Option<Rect>> {
        self.state().shown.placed_content.read_only()
    }

    pub fn frame_anchor(&self) -> ReadSignal<Option<Rect>> {
        self.state().shown.frame_anchor.read_only()
    }

    pub fn presenting(&self) -> ReadSignal<bool> {
        self.state().shown.presenting.read_only()
    }

    /// The text size it is shown at: the person's, or the usual one where it lies on a canvas,
    /// which everyone sees the same amount of.
    pub(crate) fn text_scale(&self) -> ReadSignal<TextScale> {
        let on_canvas = self.state().shown.on_canvas.read_only();
        let person = use_text_scale();
        create_linked_signal(move || match on_canvas.get() {
            true => TextScale::default(),
            false => person.get(),
        })
        .read_only()
    }

    /// Asks for the whole window with no chrome. The host decides and may take it away
    /// (Escape, another instance on screen), so read `presenting()` instead of remembering
    /// the request.
    pub fn present(&self, presenting: bool) {
        self.state().core.host().present(presenting);
    }

    pub fn block_types(&self) -> Rc<BlockCatalog> {
        self.state().pushed.track(Pushed::Catalog);
        self.state().core.host().block_types()
    }

    /// Whether the host has told the block types yet: loading until it has. Read it beside
    /// `block_types` where an empty catalog must not show first.
    pub fn block_types_known(&self) -> Memo<Ready<()>> {
        let host = self.host();
        answered(self.pushed(Pushed::Catalog), move || {
            match host.block_types_known() {
                true => Ok(()),
                false => Err(Pending::Loading),
            }
        })
    }

    pub fn fit_to(&self, node: Option<NodeRef>) {
        let fit = match node {
            Some(node) => WindowFit::Node(node),
            None => sized_to(self.intrinsic_size()),
        };
        self.state().fitted.set(fit);
    }

    pub(crate) fn fitted(&self) -> WindowFit {
        self.state().fitted.get()
    }

    pub(crate) fn fit_intrinsic(&self, document: &mut Document, context: &beui::native::Context) {
        let WindowFit::Node(node) = self.state().fitted.get_untracked() else {
            return;
        };
        let Some(node) = node.try_get() else {
            return;
        };
        let node = document.content_of_overlay(node).unwrap_or(node);
        let measured = document
            .measure_node(context, node, Vec2::splat(f32::INFINITY))
            .filter(|size| {
                size.x.is_finite() && size.y.is_finite() && size.x > 0.0 && size.y > 0.0
            });
        if measured.is_some() && self.intrinsic_size() != measured {
            self.set_intrinsic_size(measured);
        }
    }

    pub fn set_intrinsic_size(&self, size: Option<Vec2>) {
        let state = self.state();
        state.core.set_intrinsic_size(size);
        if !matches!(state.fitted.get_untracked(), WindowFit::Node(_)) {
            state.fitted.set(sized_to(size));
        }
    }

    pub fn intrinsic_size(&self) -> Option<Vec2> {
        self.state().core.intrinsic_size()
    }

    /// Asks the person for a block with the host's picker, anchored at `anchor`. `picked` hears
    /// the block they chose; nothing, when they cancel. A pick that failed (the picker did not
    /// open, the host did not make the block) is reported to the host
    /// (`EditorHost::report_failure`), so the editor has nothing to show for it.
    pub fn pick_block(
        &self,
        filter: BlockFilter,
        anchor: impl Into<crate::PickAnchor>,
        picked: impl FnOnce(PickedBlock) + 'static,
    ) {
        let state = self.state();
        let anchor = anchor.into();
        let mut filter = filter;
        let parent = match self.block_id() {
            own if own.is_nil() => BlockParent::Unfiled,
            own => {
                if !filter.excluded.contains(&own.into_bytes()) {
                    filter.excluded.push(own.into_bytes());
                }
                BlockParent::Block(own)
            }
        };
        if let Some(open) = state.picking.get_untracked() {
            self.finish_pick(open.serial(), Ok(None));
            if anchor.reopens(open.anchor()) && open.asks_for(&filter) {
                return;
            }
        }
        let serial = state.next_pick.get() + 1;
        state.next_pick.set(serial);
        let touch =
            beui::native::try_with_document(|document| document.input().touched()).unwrap_or(false);
        state.picking.set(Some(crate::picking::Picking::new(
            serial,
            filter,
            parent,
            anchor,
            touch,
            Box::new(picked),
        )));
    }

    pub fn rename_block(&self, block: Uuid, anchor: impl Into<crate::PickAnchor>) {
        self.pop(crate::popover::Asked::Rename(block), anchor.into());
    }

    pub fn show_host_menu(&self, anchor: impl Into<crate::PickAnchor>) {
        self.pop(crate::popover::Asked::HostMenu, anchor.into());
    }

    fn pop(&self, asked: crate::popover::Asked, anchor: crate::PickAnchor) {
        let state = self.state();
        if let Some(open) = state
            .popped
            .get_untracked()
            .filter(|open| open.asked == asked && anchor.reopens(open.anchor))
        {
            self.close_popped(open.serial);
            return;
        }
        let serial = state.next_pick.get() + 1;
        state.next_pick.set(serial);
        let touch =
            beui::native::try_with_document(|document| document.input().touched()).unwrap_or(false);
        state.popped.set(Some(crate::popover::Popped {
            serial,
            asked,
            anchor,
            touch,
        }));
    }

    pub(crate) fn popped(&self) -> ReadSignal<Option<crate::popover::Popped>> {
        self.state().popped.read_only()
    }

    pub(crate) fn close_popped(&self, serial: u64) {
        let popped = self.state().popped;
        if popped.with_untracked(|popped| popped.is_some_and(|popped| popped.serial == serial)) {
            popped.set(None);
        }
    }

    pub(crate) fn frame_child_menu(&self) -> Option<Memo<Vec<MenuNode>>> {
        self.state()
            .frame_children
            .with(|held| held.last().map(|(_, menu)| *menu))
    }

    pub(crate) fn hold_frame_child_menu(&self, key: u64, menu: Option<Memo<Vec<MenuNode>>>) {
        let Some(state) = self.0.try_value() else {
            return;
        };
        let held = state.frame_children;
        if !held.is_alive() {
            return;
        }
        let present = held.with_untracked(|held| held.iter().any(|(at, _)| *at == key));
        match menu {
            Some(menu) if !present => held.update(|held| held.push((key, menu))),
            None if present => held.update(|held| held.retain(|(at, _)| *at != key)),
            _ => {}
        }
    }

    pub(crate) fn content_window(&self) -> Option<beui::WindowId> {
        let node = self
            .state()
            .content
            .borrow()
            .as_ref()
            .and_then(|(node, _)| node.try_get());
        try_with_document(|document| node.map(|node| document.window_of(node)))
            .flatten()
            .or_else(|| {
                use_context::<crate::popover::PopoverWindow>()?
                    .0
                    .get_untracked()
            })
    }

    pub(crate) fn picker_size(&self) -> Option<Vec2> {
        self.state().picker_size.get()
    }

    pub(crate) fn remember_picker_size(&self, size: Vec2) {
        self.state().picker_size.set(Some(size));
    }

    pub fn cancel_pick(&self) {
        if let Some(open) = self.state().picking.get_untracked() {
            self.finish_pick(open.serial(), Ok(None));
        }
    }

    pub(crate) fn picking(&self) -> ReadSignal<Option<crate::picking::Picking>> {
        self.state().picking.read_only()
    }

    pub(crate) fn finish_pick(&self, serial: u64, answer: BlockPick) {
        let state = self.state();
        let Some(picking) = state
            .picking
            .get_untracked()
            .filter(|picking| picking.serial() == serial)
        else {
            return;
        };
        state.picking.set(None);
        picking.answer(self, answer);
    }

    pub(crate) fn register_child(
        &self,
        slot: EmbedSlot,
        content: Prop<Option<SubregionContent>>,
        mode: Prop<ChildMode>,
        layer: Prop<ChildLayer>,
        own_frame: Prop<bool>,
        top_bar: Prop<TopBar>,
        rotation: Prop<f32>,
        opacity: Prop<f32>,
        intrinsic: Prop<Option<Vec2>>,
        fit: Prop<Option<Vec2>>,
        dialog: Prop<Option<DialogFrame>>,
        fullscreen: Prop<bool>,
        stands: u32,
        keyboard: Prop<u64>,
        report: Callback<ChildState>,
        details: Callback<()>,
        focus: Callback<()>,
        dock_tab: Option<u64>,
        docks: bool,
        tab: Option<DockTabControl>,
        insets: ReadSignal<beui::Sides>,
    ) -> ReadSignal<ChildState> {
        let editor_state = self.state();
        let state = create_signal(ChildState::default());
        // Each time the count of asks grows above the highest it reached, the child carries the
        // editor's next serial; a count that falls asks nothing.
        let ask = create_signal(0_u64);
        let counted = StoredCell::new(0_u64);
        let editor = self.0;
        create_effect(move || {
            let asks = keyboard.get();
            if asks <= counted.get() {
                return;
            }
            counted.set(asks);
            let serial = editor
                .try_with(|editor| {
                    let serial = editor.keyboard_asks.get() + 1;
                    editor.keyboard_asks.set(serial);
                    serial
                })
                .unwrap_or_default();
            untrack(|| ask.set(serial));
            // An ask changes nothing drawn: a frame carries it to the host in its layout commit.
            try_with_document(|document| document.request_repaint_after(std::time::Duration::ZERO));
        });
        let placed = editor_state.core.add_child(
            move |now: &ChildState| {
                state.set(now.clone());
                report.call(now.clone());
            },
            move || details.call(()),
            move || focus.call(()),
        );
        let placed = Rc::new(placed);
        let (shown, showing) = (Rc::clone(&placed), content.clone());
        create_effect(move || {
            let content = showing.get();
            untrack(|| shown.show(content.as_ref()));
        });
        let key = editor_state.next_child.get();
        editor_state.next_child.set(key + 1);
        editor_state.children.borrow_mut().push((
            key,
            Rc::new(ChildRecord {
                slot,
                content,
                mode,
                layer,
                own_frame,
                top_bar,
                rotation,
                opacity,
                intrinsic,
                fit,
                dialog,
                fullscreen,
                stands,
                keyboard: ask.read_only(),
                placed,
                zone: document_zone(),
                dock_tab,
                docks,
                tab,
                insets,
            }),
        ));
        on_cleanup(move || {
            editor.try_with(|editor| {
                editor
                    .children
                    .borrow_mut()
                    .retain(|(other, _)| *other != key);
            });
        });
        state.read_only()
    }

    fn records(&self) -> Vec<Rc<ChildRecord>> {
        self.state()
            .children
            .borrow()
            .iter()
            .map(|(_, record)| Rc::clone(record))
            .collect()
    }

    /// Names the node the editor's content is in. The framework reports its rect every
    /// layout, and the host pans, zooms and reads wheel gestures against it, so a wheel over
    /// a sidebar is not a wheel over the content. A move of the content reaches `placed()` in
    /// the layout that made it.
    pub fn content(&self, node: &NodeRef) {
        *self.state().content.borrow_mut() = Some((*node, document_zone()));
        self.follow_nodes();
    }

    /// Shows `content` on each display but the first, which the editor's view is on, for as long
    /// as the scope this is called in lasts: a transparent view over the whole of the display,
    /// given its number, which goes over the windows there.
    pub fn show_on_displays(&self, content: RenderFn<u32, NodeId>) {
        let shown = self.state().on_displays;
        shown.set(Some(OnDisplays(Rc::new(content))));
        on_cleanup(move || shown.set(None));
    }

    pub(crate) fn shown_on_displays(&self) -> ReadSignal<Option<OnDisplays>> {
        self.state().on_displays.read_only()
    }

    /// Names the `Canvas` the editor draws its world on. `canvas()` is the camera in that
    /// node's own points, which is what the `Canvas` takes: the framework follows where the
    /// node is laid out, so a canvas beside a sidebar or below a bar gets the view that puts
    /// the world where the host's camera shows it. A move of the canvas is answered in the
    /// layout that made it, before anything is painted or pressed.
    pub fn name_canvas(&self, node: &NodeRef) {
        *self.state().canvas.borrow_mut() = Some((*node, document_zone()));
        self.follow_nodes();
    }

    fn follow_nodes(&self) {
        FOLLOWED.with_borrow_mut(|named| {
            named.retain(|editor| editor.0.is_alive());
            // A component that mounts again names its nodes again: listed once.
            if !named.iter().any(|editor| editor.0 == self.0) {
                named.push(*self);
            }
        });
    }

    /// Where the node `named` is laid out in `document`: one a rebuild replaced is found through
    /// the node ref again.
    fn laid_out(
        named: &RefCell<Option<(NodeRef, u64)>>,
        document: &Document,
    ) -> Option<(NodeId, Rect)> {
        let zone = document.zone();
        let node = named
            .borrow()
            .as_ref()
            .filter(|(_, owner)| *owner == 0 || *owner == zone)
            .and_then(|(node, _)| node.try_get())?;
        Some((node, document.node_rect(node)?))
    }

    /// Reads where the content of this editor is laid out in `document`.
    fn follow_content(&self) {
        let state = self.state();
        let laid = beui::native::with_document(|document| Self::laid_out(&state.content, document));
        if let Some((_, rect)) = laid
            && state.core.place_content(rect)
        {
            state.shown.placed.set(rect);
        }
    }

    /// Reads where the named canvas of this editor is laid out in its document.
    fn follow_canvas(&self) {
        let state = self.state();
        let content = self.content_window();
        let laid = beui::native::with_document(|document| {
            // A canvas in a popup or a floated window is not laid out where the editor's
            // frame is: its rect is not the camera's corner.
            Self::laid_out(&state.canvas, document).filter(|(node, _)| {
                content.is_none_or(|window| document.window_of(*node) == window)
            })
        });
        if let Some((_, rect)) = laid
            && state.core.place_canvas(rect)
        {
            state.shown.canvas.set(state.core.shown().canvas);
            state.shown.canvas_rect.set(rect);
        }
    }

    pub fn content_rect(&self) -> Rect {
        self.state().core.content_rect()
    }

    pub fn placed(&self) -> ReadSignal<Rect> {
        self.state().shown.placed.read_only()
    }

    pub fn pixels_per_point(&self) -> ReadSignal<f32> {
        self.state().shown.pixels_per_point.read_only()
    }

    pub fn resized(&self) -> ReadSignal<Option<Vec2>> {
        self.state().shown.resized.read_only()
    }

    pub fn report_resize(&self, size: Vec2) {
        self.state().core.report_resize(size);
    }

    pub fn show<P: PresenceKind>(&self, value: Option<&P>) {
        self.state().core.show(value);
    }

    pub fn peers<P>(&self) -> ReadSignal<Vec<(u64, P)>>
    where
        P: PresenceKind + Clone + PartialEq + 'static,
    {
        let peers = create_signal(Vec::new());
        let core = self.core();
        core.host().hear_of();
        let changed = self.pushed(Pushed::Peers);
        let seen = Cell::new(0);
        create_effect(move || {
            changed.track();
            if let Some(decoded) = core.new_peers::<P>(&seen) {
                peers.set(decoded);
            }
        });
        peers.read_only()
    }

    pub fn send_to_peers<M: ChannelKind>(&self, to: Option<u64>, message: &M) {
        self.state().core.send_to_peers(to, message);
    }

    pub fn on_peer_message<M>(&self, receive: impl Fn(u64, M) + 'static)
    where
        M: ChannelKind + 'static,
    {
        let core = self.core();
        core.host().hear_of();
        let changed = self.pushed(Pushed::PeerMessages);
        let seen = Cell::new(core.host().peer_messages_seen());
        create_effect(move || {
            changed.track();
            let received = core.new_peer_messages::<M>(&seen);
            untrack(|| {
                for (from, message) in received {
                    receive(from, message);
                }
            });
        });
    }

    /// For a host component (`BeuiRoot::host`): calls `receive` with each member of the
    /// block's host channel that comes, speaks or goes (projects/be3/guides/blocks/hosted.md, "Hosting"), in
    /// order. A member is known by the number the host gives it while it stays.
    /// `Joined` means to send it the block's state, and may come more than once.
    pub fn on_member(&self, receive: impl Fn(be_sdk_api::blocks::MemberEvent) + 'static) {
        let core = self.core();
        let changed = self.pushed(Pushed::MemberEvents);
        create_effect(move || {
            changed.track();
            let events = core.host().take_member_events();
            untrack(|| {
                for event in events {
                    receive(event);
                }
            });
        });
    }

    /// For a host component: tells `member` of the block's host channel `payload`, sealed on
    /// its channel; nothing when it is no member the component heard join.
    pub fn tell_member(&self, member: u64, payload: Vec<u8>) {
        self.core()
            .host()
            .tell_member(self.block_id(), member, payload);
    }

    /// Whether the editor opened as a Join member of its block (`EditorHost::joined`): it has
    /// no content, only the block's host channel (`on_channel`, `tell_host`).
    pub fn joined(&self) -> bool {
        self.core().host().joined()
    }

    /// For a Join member: calls `receive` with each change of the block's host channel, in
    /// order: opened to the account that hosts, closed, or what the host said. The host's state may come
    /// at any time, after changes to it too, and replaces what the editor had.
    pub fn on_channel(&self, receive: impl Fn(be_sdk_api::blocks::ChannelEvent) + 'static) {
        let core = self.core();
        let changed = self.pushed(Pushed::Channel);
        create_effect(move || {
            changed.track();
            let events = core.host().take_channel_events();
            untrack(|| {
                for event in events {
                    receive(event);
                }
            });
        });
    }

    /// For a Join member: tells the block's host `payload`, sealed on its channel; lost while
    /// the channel is not open, and refused when empty.
    pub fn tell_host(&self, payload: Vec<u8>) {
        self.core().host().tell_host(self.block_id(), payload);
    }

    /// Whether this device hosts the block (projects/be3/guides/blocks/hosted.md, "Hosting"): runs its host
    /// component, and keeps hosting it after its editors here close (`keep_hosting`).
    pub fn hosting(&self) -> Memo<be_sdk_api::blocks::HostingHere> {
        let core = self.core();
        let changed = self.pushed(Pushed::Hosting);
        create_memo(move || {
            changed.track();
            core.host().hosting()
        })
    }

    /// Keeps this device hosting the block after its last editor here closes, or no longer.
    pub fn keep_hosting(&self, keep: bool) {
        self.core().host().keep_hosting(self.block_id(), keep);
    }

    pub fn presence_visible(&self) -> ReadSignal<bool> {
        self.state().shown.presence_visible.read_only()
    }

    pub fn report_presence_visible(&self, visible: bool) {
        self.state().core.report_presence_visible(visible);
    }

    pub fn revealed(&self) -> ReadSignal<Option<u64>> {
        self.state().shown.revealed.read_only()
    }

    pub fn report_reveal(&self, client_id: u64) {
        self.state().core.report_reveal(client_id);
    }

    pub fn pan(&self, delta: Vec2) {
        self.state().core.pan(delta);
    }

    pub fn zoom(&self, factor: f32) {
        self.state().core.zoom(factor);
    }

    /// Zooms to `scale`, what is in the middle of the content staying there.
    pub fn zoom_to(&self, scale: f32) {
        self.state().core.zoom_to(scale);
    }

    pub(crate) fn keep_fitted_area(&self, area: Option<FitArea>) {
        self.state().core.keep_fitted(area);
    }

    /// With `capabilities.pan: OneFinger`, call this when a press landed on nothing of the
    /// editor's own: the host cancels the pointer in the editor and pans the view with it
    /// until it lifts, with no round trip per move.
    pub fn pan_drag(&self) {
        self.state().core.pan_drag();
    }

    pub fn reveal(&self, target: Rect) {
        self.state().core.reveal(target);
    }

    pub fn begin_frame(&self) {
        let state = self.state();
        state.core.begin_frame();
    }

    pub fn end_frame(&self, document: &Document, window: beui::WindowId) {
        let state = self.state();
        let zone = document.zone();
        let records = self
            .records()
            .into_iter()
            .filter(|record| record.zone == 0 || record.zone == zone)
            .map(|record| (record.slot.node(), record))
            .filter(|(node, _)| node.is_none_or(|node| document.window_of(node) == window));
        for placed in stacked(document, window, records) {
            match placed {
                Placed::Child(record) => {
                    if record.placed.place(self.place_child(document, &record)) {
                        state.core.host().waker().wake();
                    }
                }
                Placed::Cover(rect) => state.core.occlude(rect),
            }
        }
        if let Some((node, rect)) = Self::laid_out(&state.content, document)
            && document.window_of(node) == window
        {
            state.core.report_content(rect);
        }
    }
}

thread_local! {
    /// The editors that named their content or a canvas (`Editor::content`,
    /// `Editor::name_canvas`), which `follow_laid_out` keeps where those are laid out.
    static FOLLOWED: RefCell<Vec<Editor>> = const { RefCell::new(Vec::new()) };
}

/// After each layout of an app's document: hands every editor whose content or named canvas moved
/// its new place, and the camera in the canvas's new points, which the document lays out again
/// before it paints.
pub(crate) fn follow_laid_out() {
    let named: Vec<Editor> = FOLLOWED.with_borrow_mut(|named| {
        named.retain(|editor| editor.0.is_alive());
        named.clone()
    });
    if named.is_empty() {
        return;
    }
    for editor in &named {
        editor.follow_canvas();
        editor.follow_content();
    }
}

fn document_zone() -> u64 {
    beui::native::try_with_document(|document| document.zone()).unwrap_or(0)
}

impl Editor {
    fn place_child(&self, document: &Document, record: &ChildRecord) -> Option<ChildId> {
        let state = self.state();
        let node = record.slot.node()?;
        let rect = document.node_rect(node)?;
        let placement = record.slot.placement()?;
        let content = record.content.get_untracked()?;
        let unscale = state.core.ratio().recip();
        let shown = document
            .window_rect(document.window_of(node))
            .unwrap_or_else(|| document.viewport_rect());
        let escaped = document.escaped_layer_of(node);
        let to_placed = |rect: Rect| match escaped {
            Some((_, to_host)) => to_host.rect(rect),
            None => rect.scaled(unscale),
        };
        let fills_tab =
            record.own_frame.get_untracked() || matches!(content, SubregionContent::DockTab(_));
        let anchor = match record.tab.filter(|_| fills_tab) {
            None => Some(to_placed(rect)),
            Some(tab) if untrack(|| tab.fullscreen()) => None,
            Some(tab) => match tab.handle() {
                Some(handle) => document.node_rect(handle).map(to_placed),
                None => state.core.host().frame_anchor(),
            },
        };
        let clear = record.insets.get_untracked().inside(rect);
        let placed = || {
            state.core.host().place_child(
                content.wire(),
                to_placed(rect),
                to_placed(placement.clip),
                record.mode.get_untracked(),
                record.layer.get_untracked(),
                record.own_frame.get_untracked(),
                record.top_bar.get_untracked(),
                record.rotation.get_untracked(),
                record.opacity.get_untracked(),
                to_placed(Rect::from_min_size(
                    rect.min,
                    beui::Vec2::new(placement.radius, 0.0),
                ))
                .width(),
                record.intrinsic.get_untracked(),
                record
                    .fit
                    .get_untracked()
                    .map(|fit| to_placed(Rect::from_min_size(rect.min, fit)).size()),
                document.panned_by_canvas(node),
                record.dialog.get_untracked().map(|dialog| DialogFrame {
                    bottom_inset: dialog.bottom_inset.max(rect.max.y - shown.max.y) * unscale,
                    ..dialog
                }),
                record.dock_tab,
                record.docks,
                anchor,
                record.fullscreen.get_untracked(),
                record.stands,
                record.keyboard.get_untracked(),
                Insets::between(to_placed(rect), to_placed(clear)),
            )
        };
        Some(match escaped {
            Some((id, _)) => state.core.host().in_view(
                be_sdk_api::View::anchored(be_sdk_beui_platform_api::anchored_view(id)),
                placed,
            ),
            None => placed(),
        })
    }
}

#[derive(Clone)]
pub struct Creation(Rc<CreationSignals>);

struct CreationSignals {
    core: CreationCore,
    children: OwnedEditor,
    pushed: Mirror,
}

impl Creation {
    pub const MAIN: &str = CreationCore::MAIN;

    pub fn new(host: EditorHost) -> Self {
        Self::for_template(host, Self::MAIN)
    }

    pub fn for_template(host: EditorHost, template: impl Into<String>) -> Self {
        defer_graph_changes(&host);
        run_async_memos();
        Self(Rc::new(CreationSignals {
            pushed: Mirror::new(&host),
            children: OwnedEditor::new(host.clone(), Uuid::nil()),
            core: CreationCore::new(host, template),
        }))
    }

    pub fn blocks(&self) -> Blocks {
        Blocks::of(self.0.core.host())
    }

    /// The host of the creation's editor, which picks its files (`FileChooser`).
    pub fn host(&self) -> EditorHost {
        self.0.core.host().clone()
    }

    pub fn then<T: 'static>(
        &self,
        asked: impl std::future::Future<Output = Option<T>> + 'static,
        answered: impl FnOnce(T) + 'static,
    ) -> Task {
        then(self.0.core.host(), asked, answered)
    }

    pub fn begin_frame(&self) {
        self.0.pushed.sync();
        self.0.children.begin_frame();
    }

    pub fn pick_block(
        &self,
        filter: BlockFilter,
        anchor: impl Into<crate::PickAnchor>,
        picked: impl FnOnce(PickedBlock) + 'static,
    ) {
        self.0.children.pick_block(filter, anchor, picked);
    }

    pub(crate) fn children(&self) -> Editor {
        *self.0.children
    }
}

impl std::ops::Deref for Creation {
    type Target = CreationCore;

    fn deref(&self) -> &CreationCore {
        &self.0.core
    }
}

fn is_gone(info: &BlockInfo) -> bool {
    info.unreadable == Some(be_sdk::Unreadable::Gone)
}

impl crate::root_settings::SettingsGraph for Editor {
    fn roots(&self) -> Option<Vec<(Uuid, Uuid, Uuid)>> {
        let state = self.state();
        let mut roots = state.roots.borrow_mut();
        let list = roots.get_or_insert_with(|| self.blocks().watch(BlockQuery::Roots));
        list.read().ok().map(|list| {
            list.into_iter()
                .filter_map(|info| Some((info.id, info.block_type, info.author?)))
                .collect()
        })
    }

    fn account(&self) -> Uuid {
        self.state().core.host().account_id()
    }

    fn settings(&self, block: Uuid) -> Option<be_block::Settings> {
        self.content_of::<be_block::SettingsContent>(block)
            .read(|settings| settings.root())
            .ok()
    }

    fn unopened(&self, block: Uuid) -> Option<be_block::root_settings::Unopened> {
        use be_block::root_settings::Unopened;
        let info = self.blocks().info(block);
        if info.as_ref().is_some_and(is_gone) {
            return Some(Unopened::ForGood);
        }
        let content = self.content_of::<be_block::SettingsContent>(block);
        let failed = matches!(content.ready(), Err(Pending::Failed(_)));
        (failed || info.is_some_and(|info| info.out_of_reach)).then_some(Unopened::ForNow)
    }

    fn gone(&self, block: Uuid) -> bool {
        let state = self.state();
        let mut named = state.named.borrow_mut();
        let list = named
            .entry(block)
            .or_insert_with(|| self.blocks().watch(BlockQuery::Block(block)));
        list.read()
            .is_ok_and(|found| found.first().is_none_or(is_gone))
    }

    fn report(&self, message: &'static str) {
        self.host().report_failure(message);
    }

    fn create(
        &self,
        block: Uuid,
        block_type: Uuid,
        content: be_lib_parts::WrittenContent,
        parent: be_block_graph::BlockParent,
        owner_only: bool,
    ) -> Uuid {
        // The graph's parent, as the app protocol names it.
        let parent = match parent {
            be_block_graph::BlockParent::Detached => BlockParent::Detached,
            be_block_graph::BlockParent::Root => BlockParent::Root,
            be_block_graph::BlockParent::Block(parent) => BlockParent::Block(parent),
        };
        self.blocks().create_at(
            block,
            block_type,
            Some(content),
            parent,
            be_block_content::BlockMetadata::default(),
            owner_only,
        )
    }

    fn settings_profile(&self, block: Uuid) -> Option<be_block::SettingsProfile> {
        self.content_of::<be_block::SettingsProfileContent>(block)
            .read(|profile| profile.root())
            .ok()
    }

    fn edit_settings(&self, block: Uuid, edit: be_block_content::Edit) {
        self.content_of::<be_block::SettingsContent>(block)
            .operate(edit);
    }

    fn edit_settings_profile(&self, block: Uuid, edit: be_block_content::Edit) {
        self.content_of::<be_block::SettingsProfileContent>(block)
            .operate(edit);
    }
}

pub(crate) fn node_anchor(node: &NodeRef) -> Option<Rect> {
    let node = node.try_get()?;
    try_with_document(|document| document.node_rect(node)).flatten()
}

mod settings;
mod tags;
mod view_state;

pub use settings::{KindsAbove, OrganizationLayers, SetKind};
pub use view_state::ViewStateHandle;

#[cfg(test)]
mod tests;
