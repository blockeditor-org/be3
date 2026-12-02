use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, HashMap},
    rc::Rc,
};

use be_block_graph::Access;
use be_sdk_api::{
    ChildId, ChildMode, ChildPreview, CreationProgress, DialogFrame, DialogStatus,
    EditorInstanceId, FrameChrome, FrameSpec, HostPanel, HostWindowId, PanMode, ParentView, TopBar,
    View, ViewId,
};
use beui::KeyPhase;
use beui::reactive::*;
use beui::styled::*;
use beui::{Color32, Dismiss, Key, KeyEvent, NodeId, Pos2, Rect, Vec2, vec2};
use uuid::Uuid;

use be_host_runtime::InstanceEvent;

use be_host_desktop::desktop_host::{DesktopHost, Host, PlacedWindow};

use super::app_view::{AppView, ChildView, ViewEditor};
use crate::editors::app::{AppPicker, InstanceSource};
use crate::editors::{AppEditor, Chrome, EditorRegistry, PendingCreation, editor_access_ceiling};
use crate::surfaces::{ConflictNotice, HostedSurface, HostedView, StaleBlock, SurfaceId};
use crate::ui::HostPanelSurface;
use be_host_blocks::serving::HostChildStatus;
use be_host_desktop::host_item::{HostItem, HostItemFace};
use be_host_desktop::window_body::WindowStatus;
use be_host_runtime::{ChildCommit, HostChild, HostContent};
use beui::{Align, Direction, Placement};

const CHILD_UNAVAILABLE: &str = "the block is already open above this editor";
const NO_PICKER: &str = "No editor can pick blocks here.";

pub(crate) struct State {
    registry: RefCell<Rc<EditorRegistry>>,
    client_id: Cell<Uuid>,
    open: RefCell<HashMap<Uuid, AppEditor>>,
    parents: RefCell<HashMap<Uuid, Uuid>>,
    simulated: RefCell<HashMap<Uuid, Access>>,
    creations: RefCell<HashMap<CreationKey, CreationChild>>,
    pickers: RefCell<HashMap<CreationKey, AppPicker>>,
    commits: RefCell<HashMap<(Uuid, ChildId), ChildCommit>>,
    settings_children: RefCell<HashMap<(Uuid, ChildId), Uuid>>,
    settings_shown: RefCell<HashMap<CreationKey, Uuid>>,
    settings_status: RefCell<Option<(Uuid, f32, DialogStatus)>>,
    windows: RefCell<HashMap<(Uuid, ChildId), HostWindowId>>,
    shown: RefCell<Shown>,
}

pub(crate) type CreationKey = (Uuid, View, ChildId);

/// Where a placer shows a child: the placer's key in `open`, its view and the child.
type PlaceKey = (Uuid, ViewId, ChildId);

/// The keys placed children have in `open`. The first placement of a block holds the block's
/// own id, and every other one shares its editor there, unless it asks for another editor:
/// then it is a twin, an instance of its own under a key of its own, so a settings page in a
/// tab and the settings list beside it each keep their editor at their own size.
#[derive(Default)]
struct Shown {
    claims: HashMap<Uuid, PlaceKey>,
    places: HashMap<PlaceKey, Uuid>,
    twins: HashMap<Uuid, Uuid>,
    next_twin: u64,
}

const TWIN_KEYS: u64 = 0x7477_696e_0000_0000;

struct CreationChild {
    creation: Box<dyn PendingCreation>,
    commit: Option<ChildCommit>,
    progress: Option<CreationProgress>,
}

#[derive(Clone, Copy)]
pub(crate) struct Editors(Stored<State>);

pub(crate) struct OwnedEditors {
    _state: OwnedStored<State>,
    editors: Editors,
}

impl std::ops::Deref for OwnedEditors {
    type Target = Editors;

    fn deref(&self) -> &Editors {
        &self.editors
    }
}

thread_local! {
    static EDITORS: Cell<Option<Editors>> = const { Cell::new(None) };
}

pub(crate) fn release_revisions(ids: &[Uuid]) {
    if let Some(editors) = EDITORS.get() {
        let removed = editors.with(|open| {
            ids.iter()
                .filter_map(|id| open.remove(id))
                .collect::<Vec<_>>()
        });
        for id in ids {
            editors.forget_parent(*id);
        }
        drop(removed);
        be_host_base::host::changed();
    }
}

pub(crate) fn editors() -> Editors {
    EDITORS
        .get()
        .filter(|editors| editors.0.is_alive())
        .expect("the editors are installed before the document is built")
}

impl OwnedEditors {
    pub(crate) fn install(registry: Rc<EditorRegistry>, client_id: Uuid) -> Self {
        let state = OwnedStored::new(State {
            registry: RefCell::new(registry),
            client_id: Cell::new(client_id),
            open: RefCell::new(HashMap::new()),
            parents: RefCell::new(HashMap::new()),
            simulated: RefCell::new(HashMap::new()),
            creations: RefCell::new(HashMap::new()),
            pickers: RefCell::new(HashMap::new()),
            commits: RefCell::new(HashMap::new()),
            settings_children: RefCell::new(HashMap::new()),
            settings_shown: RefCell::new(HashMap::new()),
            settings_status: RefCell::new(None),
            windows: RefCell::new(HashMap::new()),
            shown: RefCell::new(Shown::default()),
        });
        let editors = Editors(*state);
        EDITORS.set(Some(editors));
        Self {
            _state: state,
            editors,
        }
    }
}

impl Editors {
    pub(crate) fn reset(&self, registry: Rc<EditorRegistry>) {
        let state = self.0.value();
        *state.registry.borrow_mut() = registry;
        let closed: Vec<AppEditor> =
            self.with(|open| open.drain().map(|(_, editor)| editor).collect());
        drop(closed);
        state.parents.borrow_mut().clear();
        state.creations.borrow_mut().clear();
        state.commits.borrow_mut().clear();
        state.settings_children.borrow_mut().clear();
        state.settings_shown.borrow_mut().clear();
        state.simulated.borrow_mut().clear();
        *state.shown.borrow_mut() = Shown::default();
        be_host_base::host::changed();
    }

    /// The key in `open` of the child `place` shows.
    fn placed(&self, place: PlaceKey) -> Option<Uuid> {
        let state = self.0.value();
        state.shown.borrow().places.get(&place).copied()
    }

    /// The block shown under `key` in `open`: the key itself, unless the key is a twin.
    pub(crate) fn block(&self, key: Uuid) -> Uuid {
        let state = self.0.value();
        state.shown.borrow().twins.get(&key).copied().unwrap_or(key)
    }

    pub(crate) fn simulated(&self, id: Uuid) -> Option<Access> {
        let state = self.0.value();
        state.simulated.borrow().get(&id).copied()
    }

    pub(crate) fn registry(&self) -> Rc<EditorRegistry> {
        let state = self.0.value();
        Rc::clone(&state.registry.borrow())
    }

    pub(crate) fn client_id(&self) -> Uuid {
        let state = self.0.value();
        state.client_id.get()
    }

    pub(crate) fn with<R>(&self, act: impl FnOnce(&mut HashMap<Uuid, AppEditor>) -> R) -> R {
        let state = self.0.value();
        act(&mut state.open.borrow_mut())
    }

    pub(crate) fn with_simulated<R>(&self, act: impl FnOnce(&mut HashMap<Uuid, Access>) -> R) -> R {
        let state = self.0.value();
        let result = act(&mut state.simulated.borrow_mut());
        be_host_base::host::changed();
        result
    }

    fn access(&self, id: Uuid, above: Access) -> Access {
        let state = self.0.value();
        let simulated = state
            .simulated
            .borrow()
            .get(&id)
            .copied()
            .unwrap_or(Access::Manage);
        above.min(editor_access_ceiling(id)).min(simulated)
    }

    pub(crate) fn parent_of(&self, id: Uuid) -> Option<Uuid> {
        let state = self.0.value();
        state.parents.borrow().get(&id).copied()
    }

    pub(crate) fn forget_parent(&self, id: Uuid) {
        let state = self.0.value();

        state.parents.borrow_mut().remove(&id);
    }

    /// The key in `open` of the editor running `instance` of `app_id`.
    pub(crate) fn key_of(&self, app_id: &str, instance: EditorInstanceId) -> Option<Uuid> {
        self.with(|open| {
            open.iter()
                .find(|(_, editor)| {
                    editor.instance() == instance
                        && editor.app().is_some_and(|app| app.identity.id == app_id)
                })
                .map(|(key, _)| *key)
        })
    }

    fn ensure(
        &self,
        id: Uuid,
        block_type: Uuid,
        view_block: Option<Uuid>,
        editor: Option<Uuid>,
        parent: Uuid,
    ) {
        let state = self.0.value();
        if parent != id {
            state.parents.borrow_mut().insert(id, parent);
        }
        self.open_as(id, id, block_type, view_block, editor);
    }

    /// Opens `id` for the child `place` shows and returns its key in `open`. Every placement
    /// of a block shares the editor under the block's own id, the one the host's own requests
    /// (focus, menus, `ensure_editor`, renaming a new block) reach, except one asking for
    /// another editor than the placement holding that id has: that one is a twin, an instance
    /// of its own under a key of its own, closed when it goes.
    fn place(
        &self,
        place: PlaceKey,
        id: Uuid,
        block_type: Uuid,
        view_block: Option<Uuid>,
        editor: Option<Uuid>,
    ) -> Uuid {
        let state = self.0.value();
        let registry = self.registry();
        let opened = crate::editors::Opened {
            id,
            block_type,
            view_block,
        };
        let wanted = editor.filter(|editor| registry.edits(*editor, opened));
        let held_by_other = state
            .shown
            .borrow()
            .claims
            .get(&id)
            .is_some_and(|holder| *holder != place);
        let held_editor = self.with(|open| open.get(&id).and_then(AppEditor::editor_id));
        let twinned = held_by_other && wanted.is_some_and(|wanted| held_editor != Some(wanted));
        let (key, left) = {
            let mut shown = state.shown.borrow_mut();
            let held = shown.places.get(&place).copied();
            let key = match twinned {
                true => match held {
                    Some(twin) if shown.twins.get(&twin) == Some(&id) => twin,
                    _ => {
                        shown.next_twin += 1;
                        let twin = Uuid::from_u64_pair(TWIN_KEYS, shown.next_twin);
                        shown.twins.insert(twin, id);
                        twin
                    }
                },
                false => {
                    if !held_by_other {
                        shown.claims.insert(id, place);
                    }
                    id
                }
            };
            shown.places.insert(place, key);
            (key, held.filter(|held| *held != key))
        };
        if let Some(left) = left {
            self.release(place, left);
        }
        let (parent, _, _) = place;
        if parent != key {
            state.parents.borrow_mut().insert(key, parent);
        }
        self.open_as(key, id, block_type, view_block, editor);
        key
    }

    /// The child `place` shows is gone: a twin it held closes, and the block it held is free
    /// for the next placement to hold.
    fn unplace(&self, place: PlaceKey) {
        let state = self.0.value();
        let held = state.shown.borrow_mut().places.remove(&place);
        if let Some(key) = held {
            self.release(place, key);
        }
    }

    fn release(&self, place: PlaceKey, key: Uuid) {
        let state = self.0.value();
        let twin = {
            let mut shown = state.shown.borrow_mut();
            if shown.claims.get(&key) == Some(&place) {
                shown.claims.remove(&key);
            }
            shown.twins.remove(&key).is_some()
        };
        if twin {
            state.parents.borrow_mut().remove(&key);
            let closed = self.with(|open| open.remove(&key));
            drop(closed);
            be_host_base::host::changed();
        }
    }

    fn open_as(
        &self,
        key: Uuid,
        id: Uuid,
        block_type: Uuid,
        view_block: Option<Uuid>,
        editor: Option<Uuid>,
    ) {
        let registry = self.registry();
        let opened = crate::editors::Opened {
            id,
            block_type,
            view_block,
        };
        let wanted = editor.filter(|editor| registry.edits(*editor, opened));
        let replaced = self.with(|open| {
            let kept = open.get(&key).is_some_and(|existing| {
                wanted.is_none_or(|wanted| existing.editor_id() == Some(wanted))
            });
            if kept {
                return None;
            }
            open.insert(key, registry.open_with(opened, wanted))
        });
        drop(replaced);
    }

    fn ensure_creation(&self, key: CreationKey, editor: Uuid, template: &str) -> bool {
        let state = self.0.value();
        if state.creations.borrow().contains_key(&key) {
            return true;
        }
        let Some((_, creation)) = self.registry().create(editor, template) else {
            return false;
        };
        let (parent, _, child) = key;
        let commit = state.commits.borrow_mut().remove(&(parent, child));
        state.creations.borrow_mut().insert(
            key,
            CreationChild {
                creation,
                commit,
                progress: None,
            },
        );
        true
    }

    fn forget_creation(&self, key: &CreationKey) {
        let state = self.0.value();
        let (parent, _, child) = key;
        state.commits.borrow_mut().remove(&(*parent, *child));
        let forgotten = state.creations.borrow_mut().remove(key);
        drop(forgotten);
    }

    fn creation_view(&self, key: &CreationKey) -> Option<HostedView> {
        let state = self.0.value();
        let registry = self.registry();
        state
            .creations
            .borrow()
            .get(key)?
            .creation
            .region(&registry, self.client_id())
    }

    fn creation_status(
        &self,
        key: &CreationKey,
    ) -> Option<(Option<CreationProgress>, Option<f32>, DialogStatus)> {
        let state = self.0.value();
        let creations = state.creations.borrow();
        let child = creations.get(key)?;
        Some((
            child.progress.clone(),
            child.creation.height(),
            child.creation.dialog(),
        ))
    }

    pub(crate) fn dismiss_creations(&self, parent: Uuid, children: &[ChildId]) {
        let state = self.0.value();
        let mut dismissed = false;
        for ((owner, _, child), creation) in state.creations.borrow_mut().iter_mut() {
            if *owner == parent && children.contains(child) {
                creation.creation.dismiss();
                dismissed = true;
            }
        }
        if dismissed {
            be_host_base::host::changed();
        }
    }

    pub(crate) fn close_children(&self, parent: Uuid, children: &[ChildId]) {
        let state = self.0.value();
        let closed: Vec<HostWindowId> = children
            .iter()
            .filter_map(|child| state.windows.borrow().get(&(parent, *child)).copied())
            .collect();
        for window in closed {
            Host::close(window);
        }
    }

    fn place_window(&self, parent: Uuid, child: ChildId, window: Option<HostWindowId>) {
        let state = self.0.value();
        let mut windows = state.windows.borrow_mut();
        match window {
            Some(window) => windows.insert((parent, child), window),
            None => windows.remove(&(parent, child)),
        };
    }

    pub(crate) fn commit_creations(&self, parent: Uuid, commits: Vec<ChildCommit>) {
        let state = self.0.value();
        let mut creations = state.creations.borrow_mut();
        for commit in commits {
            let held = creations
                .iter_mut()
                .find(|((owner, _, child), _)| *owner == parent && *child == commit.child);
            match held {
                Some((_, creation)) => creation.commit = Some(commit),
                None => {
                    state
                        .commits
                        .borrow_mut()
                        .insert((parent, commit.child), commit);
                }
            }
        }
    }

    fn show_settings(&self, key: CreationKey, block: Uuid) {
        let state = self.0.value();
        let (parent, _, child) = key;
        state
            .settings_children
            .borrow_mut()
            .insert((parent, child), block);
        state.settings_shown.borrow_mut().insert(key, block);
    }

    fn hide_settings(&self, key: &CreationKey) {
        let state = self.0.value();
        state.settings_shown.borrow_mut().remove(key);
    }

    pub(crate) fn forget_hidden_settings(&self) {
        let state = self.0.value();
        let shown: Vec<(Uuid, ChildId)> = state
            .settings_shown
            .borrow()
            .keys()
            .map(|(parent, _, child)| (*parent, *child))
            .collect();
        state
            .settings_children
            .borrow_mut()
            .retain(|key, _| shown.contains(key));
    }

    pub(crate) fn requested_settings(&self) -> Option<Uuid> {
        let state = self.0.value();
        state.settings_shown.borrow().values().next().copied()
    }

    pub(crate) fn settings_block(&self, parent: Uuid, child: ChildId) -> Option<Uuid> {
        let state = self.0.value();
        state
            .settings_children
            .borrow()
            .get(&(parent, child))
            .copied()
    }

    pub(crate) fn set_settings_status(&self, status: Option<(Uuid, f32, DialogStatus)>) {
        let state = self.0.value();
        if *state.settings_status.borrow() == status {
            return;
        }
        *state.settings_status.borrow_mut() = status;
        be_host_base::host::changed();
    }

    fn settings_status(&self, block: Uuid) -> Option<(f32, DialogStatus)> {
        let state = self.0.value();
        state
            .settings_status
            .borrow()
            .as_ref()
            .filter(|(shown, _, _)| *shown == block)
            .map(|(_, height, dialog)| (*height, *dialog))
    }

    pub(crate) fn hosted_sources(&self) -> Vec<(Uuid, InstanceSource)> {
        let state = self.0.value();
        let creations = state.creations.borrow();
        let pickers = state.pickers.borrow();
        creations
            .values()
            .map(|child| child.creation.source())
            .chain(pickers.values().map(AppPicker::source))
            .map(|source| (hosted_parent(source.instance), source))
            .collect()
    }

    fn ensure_picker(
        &self,
        key: CreationKey,
        make: impl FnOnce(&EditorRegistry) -> Option<AppPicker>,
    ) -> bool {
        let state = self.0.value();
        if state.pickers.borrow().contains_key(&key) {
            return true;
        }
        let Some(picker) = make(&self.registry()) else {
            return false;
        };
        state.pickers.borrow_mut().insert(key, picker);
        true
    }

    fn forget_picker(&self, key: &CreationKey) {
        let forgotten = self.0.value().pickers.borrow_mut().remove(key);
        drop(forgotten);
    }

    fn picker_view(&self, key: &CreationKey) -> Option<HostedView> {
        let state = self.0.value();
        let registry = self.registry();
        let pickers = state.pickers.borrow();
        Some(pickers.get(key)?.region(&registry, self.client_id()))
    }

    fn picker_status(
        &self,
        key: &CreationKey,
    ) -> Option<(
        Option<be_sdk_api::BlockPick>,
        Option<Vec2>,
        bool,
        DialogStatus,
    )> {
        let state = self.0.value();
        let pickers = state.pickers.borrow();
        let picker = pickers.get(key)?;
        Some((
            picker.picked(),
            picker.intrinsic(),
            picker.card(),
            picker.dialog(),
        ))
    }

    pub(crate) fn step_creations(&self) {
        let state = self.0.value();
        let registry = self.registry();
        let client_id = self.client_id();
        let mut changed = false;
        for child in state.creations.borrow_mut().values_mut() {
            if !matches!(child.progress, Some(CreationProgress::Created(_))) {
                child.creation.step(&registry, client_id);
            }
            let name = child.creation.name();
            let creation = &mut child.creation;
            changed |=
                crate::editors::step_creation(name, &mut child.commit, &mut child.progress, || {
                    creation.create()
                });
        }
        if changed {
            be_host_base::host::changed();
        }
    }

    fn handle(&self, id: Uuid) -> Option<Handle> {
        self.with(|open| open.get(&id).map(Handle::of))
    }

    fn region(&self, handle: &Handle) -> Option<ViewEditor> {
        Some(ViewEditor {
            app: handle.app.clone()?,
            role: handle.role,
            instance: handle.instance,
            block_types: self.registry().app_block_types().clone(),
            client_id: self.client_id(),
        })
    }
}

#[derive(Clone)]
struct Handle {
    block_type: Uuid,
    app: Option<std::sync::Arc<be_sdk_manifest::AppManifest>>,
    instance: be_sdk_api::EditorInstanceId,
    role: be_host_blocks::serving::InstanceRole,
    pan_and_zoom: bool,
    max_zoom: Option<u32>,
    pan: PanMode,
    preview: bool,
}

impl Handle {
    fn of(editor: &AppEditor) -> Self {
        let capabilities = editor.direct_editor_capabilities();
        Self {
            block_type: editor.block_type(),
            app: editor.app().cloned(),
            instance: editor.instance(),
            role: editor.role(),
            pan_and_zoom: capabilities.supports_pan_and_zoom,
            max_zoom: capabilities.max_zoom,
            pan: capabilities.pan,
            preview: editor.has_view(ParentView::Preview),
        }
    }

    fn app_id(&self) -> Option<&str> {
        self.app.as_ref().map(|app| app.identity.id.as_str())
    }
}

#[derive(Clone, Copy)]
struct Nesting {
    above: Stored<Vec<Uuid>>,
    access: Access,
}

impl Nesting {
    fn root() -> Self {
        Self {
            above: store(Vec::new()),
            access: Access::Manage,
        }
    }

    fn within(&self, id: Uuid, access: Access) -> Self {
        let mut above = self.above.with(Vec::clone);
        above.push(id);
        Self {
            above: store(above),
            access,
        }
    }
}

#[derive(Clone, Copy)]
struct TabContext {
    stack: Memo<Vec<Uuid>>,
    top_bar: Prop<TopBar>,
    portals: Signal<Vec<(Uuid, NodeId)>>,
    exit: Callback<()>,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct ChildReporter {
    details: Callback<()>,
    focus: Callback<()>,
}

#[derive(Clone, Copy)]
struct FocusedWithin(Callback<()>);

#[derive(Clone, Copy)]
pub(crate) struct ChildReports {
    statuses: Signal<BTreeMap<u64, HostChildStatus>>,
}

#[component]
pub(crate) fn ShellSurface(shell: Memo<Option<Uuid>>) -> NodeId {
    view! {
        <Layers>
            <Dynamic value={shell} fallback=()>|block: Uuid| {
                provide_context(Nesting::root());
                view! {
                    <TabFrame block top_bar=TopBar::Hidden />
                }
            }</Dynamic>
        </Layers>
    }
}

#[component]
pub(crate) fn ShellDisplay(shell: Memo<Option<Uuid>>, display: u32) -> NodeId {
    view! {
        <Layers>
            <Dynamic value={shell} fallback=()>|block: Uuid| {
                provide_context(Nesting::root());
                view! {
                    <BlockView block region={View::display(display)} />
                }
            }</Dynamic>
        </Layers>
    }
}

#[component]
pub(crate) fn PresentingSurface() -> NodeId {
    let editors = editors();
    let any = super::any();
    let presenting = create_memo(move || {
        any.track();
        editors.with(|open| {
            open.iter()
                .find(|(_, editor)| editor.presenting_now())
                .map(|(key, _)| *key)
        })
    });
    let open = create_memo(move || presenting.with(Option::is_some));
    let overlay = NodeRef::new();
    stop_on_escape(overlay);
    view! {
        <beui::unstyled::Overlay
            @node_ref=&overlay
            anchor=OverlayAnchor::Point(Pos2::ZERO)
            placement=Placement::Fill
            open={open}
            on_dismiss={move |reason: Dismiss| {
                if matches!(reason, Dismiss::Escape | Dismiss::Back) {
                    editors.with(|open| {
                        for editor in open.values_mut().filter(|editor| editor.presenting_now()) {
                            editor.stop_presenting_now();
                        }
                    });
                }
            }}
        >
            <beui::primitives::Backdrop color=Color32::BLACK>
            <Layers>
                <Dynamic value={presenting} fallback=()>|block: Uuid| {
                    provide_context(Nesting::root());
                    be_host_base::host::set_fullscreen(true);
                    on_cleanup(move || {
                        be_host_base::host::set_fullscreen(false);
                        editors.with(|open| {
                            if let Some(editor) = open.get_mut(&block) {
                                editor.stop_presenting_now();
                            }
                        });
                    });
                    view! {
                        <BlockFrame
                            block
                            chrome=Chrome::Drawn
                            content=None
                            top_bar=TopBar::Hidden
                            embedded=false
                            passive=false
                            presented=true
                        />
                    }
                }</Dynamic>
            </Layers>
            </beui::primitives::Backdrop>
        </beui::unstyled::Overlay>
    }
}

#[component]
pub(crate) fn ConflictSurface() -> NodeId {
    let any = super::any();
    let comparison = create_memo(move || {
        any.track();
        be_host_stack::conflicts::comparing()
    });
    view! {
        <ConflictDialog comparison />
    }
}

#[component]
fn ConflictDialog(comparison: Memo<Option<be_host_stack::conflicts::Comparison>>) -> NodeId {
    let open = create_memo(move || comparison.with(Option::is_some));
    view! {
        <Dialog
            open={open}
            title="Both versions"
            width={Size::Custom(960.0)}
            size=DialogSize::Large
            id="conflict.compare"
            actions={vec![
                DialogAction::primary("Keep merged", move || {
                    if let Some(comparison) = comparison.get_untracked() {
                        be_host_stack::conflicts::dismiss(comparison.block);
                    }
                }),
                DialogAction::cancel("Close"),
            ]}
            on_dismiss={be_host_stack::conflicts::stop_comparing}
        >
            <List spacing=Space::Lg>
                <Text style=TextStyle::CAPTION>
                    "Both devices changed this block while apart, and the block now holds both changes merged. Keep the merge, or go back to one of the versions."
                </Text>
                <List direction=Direction::Horizontal spacing=Space::Lg>
                    <ListItem grow=0.5>
                        <ConflictSide comparison side=be_host_stack::conflicts::Side::Ours />
                    </ListItem>
                    <ListItem grow=0.5>
                        <ConflictSide comparison side=be_host_stack::conflicts::Side::Theirs />
                    </ListItem>
                </List>
                <Show
                    value={move || comparison.get().and_then(|comparison| comparison.error)}
                >|error: ReadSignal<String>|
                    <Text color=TextColor::Danger>{error}</Text>
                </Show>
            </List>
        </Dialog>
    }
}

#[component]
fn ConflictSide(
    comparison: Memo<Option<be_host_stack::conflicts::Comparison>>,
    side: be_host_stack::conflicts::Side,
) -> NodeId {
    use be_host_stack::conflicts::Side;
    let title = match side {
        Side::Ours => "On this device",
        Side::Theirs => "From another device",
    };
    let side_id = match side {
        Side::Ours => "conflict.compare.ours",
        Side::Theirs => "conflict.compare.theirs",
    };
    let shown = create_memo(move || {
        let comparison = comparison.get()?;
        let preview = match side {
            Side::Ours => comparison.ours,
            Side::Theirs => comparison.theirs,
        };
        Some((comparison.block, preview))
    });
    let block = create_memo(move || shown.get().map(|(block, _)| block));
    view! {
        <List @test_id={side_id} spacing=Space::Md>
            <Text style=TextStyle::HEADING>{title}</Text>
            <Frame
                height={Size::Custom(360.0)}
                fill=ColorRole::Background
                border={Border::DEFAULT}
                radius=Radius::Md
            >
                <Dynamic value={shown}>|shown: Option<(Uuid, Option<Result<Uuid, String>>)>| {
                    match shown.and_then(|(_, preview)| preview) {
                        None => view! {
                            <Frame align=beui::Align::Center>
                                <Progress width=INLINE_PROGRESS_WIDTH />
                            </Frame>
                        },
                        Some(Err(error)) => view! {
                            <Frame align=beui::Align::Center padding={Padding::all(Space::Lg)}>
                                <Text color=TextColor::Muted>{error}</Text>
                            </Frame>
                        },
                        Some(Ok(preview)) => view! {
                            <ConflictPreview preview />
                        },
                    }
                }</Dynamic>
            </Frame>
            <List direction=Direction::Horizontal spacing=Space::Md>
                <Button
                    @test_id={format!("{side_id}.keep")}
                    label="Use this version"
                    variant=ButtonVariant::Secondary
                    disabled={move || {
                        !shown
                            .get()
                            .is_some_and(|(_, preview)| matches!(preview, Some(Ok(_))))
                    }}
                    on_click={move || {
                        if let Some(block) = block.get_untracked() {
                            be_host_stack::conflicts::keep(block, side);
                        }
                    }}
                />
            </List>
        </List>
    }
}

#[component]
fn ConflictPreview(preview: Uuid) -> NodeId {
    let editors = editors();
    if let Some(node) = be_host_stack::node(preview) {
        editors.ensure(preview, node.content_type, None, None, preview);
    }
    provide_context(Nesting {
        above: store(Vec::new()),
        access: Access::View,
    });
    view! {
        <BlockFrame
            block=preview
            chrome=Chrome::None
            content=None
            top_bar=TopBar::Hidden
            embedded=true
            passive=false
        />
    }
}

fn stop_on_escape(overlay: NodeRef) {
    on_key(
        KeyAt::Window,
        KeyPhase::Capture,
        KeyReveal::Focus,
        move |event: KeyEvent| {
            if event.held() {
                return true;
            }
            let Some(press) = event.press() else {
                return false;
            };
            if press.key != Key::Escape || !press.pressed || !event.target.program {
                return false;
            }
            let Some(overlay) = overlay.try_get() else {
                return false;
            };
            let reaches = beui::unstyled::escape_layer() == Some(overlay);
            if reaches {
                beui::unstyled::dismiss_layer(overlay, Dismiss::Escape);
            }
            reaches
        },
    );
}

#[component]
fn BlockView(block: Uuid, region: View) -> NodeId {
    let editors = editors();
    let nesting = use_context::<Nesting>().unwrap_or_else(Nesting::root);
    provide_context(nesting.within(block, nesting.access));
    let any = super::any();
    let child_view = child_view(block, region);
    view! {
        <Layers>
            <Dynamic
                value={move || {
                    any.track();
                    view_key(&editors, block, false)
                }}
                fallback=()
            >|_key: ViewKey| {
                let Some(view_editor) = editors.handle(block).and_then(|handle| editors.region(&handle)) else {
                    return view! {
                        <Frame />
                    };
                };
                view! {
                    <AppView
                        editor={view_editor}
                        region
                        frame={Some(FrameSpec::default())}
                        child_view
                    />
                }
            }</Dynamic>
        </Layers>
    }
}

#[component]
fn TabFrame(
    block: Uuid,
    top_bar: Prop<TopBar>,
    #[prop(default = ChildReporter::default())] reporter: ChildReporter,
) -> NodeId {
    view! {
        <FrameStack block top_bar holds=Prop::Static(true)>|stack: Memo<Vec<Uuid>>| {
            let chrome = create_memo(move || match stack.with(Vec::is_empty) {
                true => Chrome::Drawn,
                false => Chrome::None,
            });
            view! {
                <BlockFrame
                    block
                    chrome={chrome}
                    content=None
                    top_bar={top_bar}
                    embedded=false
                    passive=false
                    reporter
                />
            }
        }</FrameStack>
    }
}

#[component]
fn FrameStack(
    block: Uuid,
    top_bar: Prop<TopBar>,
    holds: Prop<bool>,
    #[prop(children)] body: RenderFn<Memo<Vec<Uuid>>, NodeId>,
) -> NodeId {
    let editors = editors();
    let any = super::any();
    let stack = create_memo(move || {
        any.track();
        let mut stack = Vec::new();
        if !holds.get() {
            return stack;
        }
        let mut next = frame_child(&editors, block);
        while let Some(id) = next {
            if id == block || stack.contains(&id) {
                break;
            }
            stack.push(id);
            next = frame_child(&editors, id);
        }
        stack
    });
    let portals = create_signal(Vec::<(Uuid, NodeId)>::new());
    let exit = Callback::new(move |()| {
        let stack = stack.get_untracked();
        let parent = match stack.len() {
            0 | 1 => block,
            depth => stack[depth - 2],
        };
        revoke_frame_child(&editors, parent);
        be_host_base::host::request_repaint();
    });
    provide_context(TabContext {
        stack,
        top_bar,
        portals,
        exit,
    });
    let shown = create_memo(move || {
        portals.with(|held| {
            stack
                .get()
                .into_iter()
                .filter(|id| held.iter().any(|(block, _)| block == id))
                .collect::<Vec<_>>()
        })
    });
    let body = body.call(stack);
    view! {
        <Layers>
            {body}
            <ForEach value={shown}>|id: Uuid| {
                let node = create_memo(move || {
                    portals.with(|held| {
                        held.iter().find(|(block, _)| *block == id).map(|(_, node)| *node)
                    })
                });
                view! {
                    <Portal node={node} />
                }
            }</ForEach>
        </Layers>
    }
}

fn frame_child(editors: &Editors, block: Uuid) -> Option<Uuid> {
    let handle = editors.handle(block)?;
    let (view, child, id) = be_host_runtime::frame_child(handle.app_id()?, handle.instance)?;
    Some(editors.placed((block, view, child)).unwrap_or(id))
}

fn chrome_owner(editors: &Editors, block: Uuid) -> Uuid {
    let mut stack = Vec::new();
    let mut next = frame_child(editors, block);
    while let Some(id) = next {
        if id == block || stack.contains(&id) {
            break;
        }
        stack.push(id);
        next = frame_child(editors, id);
    }
    stack.last().copied().unwrap_or(block)
}

fn frame_menu(editors: &Editors, block: Uuid) -> Vec<be_sdk_api::MenuEntry> {
    let owner = chrome_owner(editors, block);
    editors
        .with(|open| open.get(&owner).map(AppEditor::menu))
        .unwrap_or_default()
}

pub(crate) fn pick_frame_menu(block: Uuid, pick: String, anchor: Option<Rect>) {
    let editors = editors();
    let owner = chrome_owner(&editors, block);
    let anchor = anchor.filter(|_| owner == block);
    editors.with(|open| {
        if let Some(editor) = open.get(&owner) {
            editor.pick_menu(pick, anchor);
        }
    });
}

fn revoke_frame_child(editors: &Editors, block: Uuid) {
    if let Some(handle) = editors.handle(block)
        && let Some(app_id) = handle.app_id()
    {
        be_host_runtime::revoke_frame_child(app_id, handle.instance);
    }
}

pub(crate) mod camera;
use camera::{Camera, CameraSpec, CameraView};

#[component]
fn BlockFrame(
    block: Uuid,
    chrome: Prop<Chrome>,
    content: Prop<Option<Rect>>,
    top_bar: Prop<TopBar>,
    embedded: bool,
    passive: Prop<bool>,
    #[prop(default = false)] presented: bool,
    #[prop(default = ChildReporter::default())] reporter: ChildReporter,
) -> NodeId {
    let any = super::any();
    let counted = StoredCell::new(false);
    let count = move || {
        if counted.get() {
            return;
        }
        let shown = editors().with(|open| match open.get_mut(&block) {
            Some(editor) => {
                editor.shown(true);
                true
            }
            None => false,
        });
        counted.set(shown);
    };
    count();
    create_effect(move || {
        any.track();
        count();
    });
    on_cleanup(move || {
        if counted.get() {
            editors().with(|open| {
                if let Some(editor) = open.get_mut(&block) {
                    editor.shown(false);
                }
            });
        }
    });
    let shown = create_memo(move || {
        any.track();
        presented
            || editors()
                .with(|open| open.get(&block).map(|editor| !editor.presenting_now()))
                .unwrap_or(true)
    });
    view! {
        <Layers>
            <Show value={shown}>
                <BlockFrameBody
                    block
                    chrome={chrome}
                    content={content}
                    top_bar={top_bar}
                    embedded
                    passive={passive}
                    reporter={reporter}
                />
            </Show>
        </Layers>
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct ViewKey {
    app: String,
    instance: EditorInstanceId,
}

fn view_key(editors: &Editors, block: Uuid, preview: bool) -> Option<ViewKey> {
    let handle = editors.handle(block)?;
    if preview && !handle.preview {
        return None;
    }
    Some(ViewKey {
        app: handle.app_id()?.to_owned(),
        instance: handle.instance,
    })
}

#[derive(Clone, PartialEq)]
enum Resolution {
    NoAccess,
    Missing,
    Locked,
    OutOfReach,
    Unsupported(Uuid),
    Stale(Uuid, be_host_stack::Stale),
    Ready { region: ViewKey, access: Access },
}

#[component]
fn ProgramSurface(block: Uuid, focus: Trigger) -> NodeId {
    let any = super::any();
    view! {
        <Dynamic
            value={move || {
                any.track();
                be_host_desktop::programs::shown(block)
            }}
            fallback={|| view! {
                <Frame />
            }}
        >|shown: be_host_desktop::programs::Shown| {
            match shown {
                be_host_desktop::programs::Shown::Window(window) => view! {
                    <PlacedWindow window={window} focus />
                },
                be_host_desktop::programs::Shown::Closed(name) => view! {
                    <ProgramClosed name block />
                },
                be_host_desktop::programs::Shown::Failed(problem) => view! {
                    <Notice
                        item={HostItem::Notice {
                            text: problem,
                            busy: false,
                            icon: Some(beui::icons::ICON_APP_WINDOW),
                        }}
                    />
                },
                be_host_desktop::programs::Shown::Opening(name) => view! {
                    <Notice
                        item={HostItem::Notice {
                            text: format!("Opening in {name}…"),
                            busy: true,
                            icon: Some(beui::icons::ICON_APP_WINDOW),
                        }}
                    />
                },
            }
        }</Dynamic>
    }
}

#[component]
fn ProgramClosed(name: String, block: Uuid) -> NodeId {
    let content = create_memo(move || HostItem::Notice {
        text: format!("{name} is closed."),
        busy: false,
        icon: Some(beui::icons::ICON_APP_WINDOW),
    });
    view! {
        <Frame align=beui::Align::Center>
            <List spacing=Space::Sm align=Align::Center>
                <HostItemFace content />
                <Button
                    label="Open again"
                    variant=ButtonVariant::Primary
                    @test_id={"program.reopen"}
                    on_click={move || be_host_desktop::programs::reopen(block)}
                />
            </List>
        </Frame>
    }
}

#[component]
fn Notice(item: HostItem) -> NodeId {
    let content = create_memo(move || item.clone());
    view! {
        <Frame align=beui::Align::Center>
            <HostItemFace content />
        </Frame>
    }
}

#[component]
fn BlockFrameBody(
    block: Uuid,
    chrome: Prop<Chrome>,
    content: Prop<Option<Rect>>,
    top_bar: Prop<TopBar>,
    embedded: bool,
    passive: Prop<bool>,
    reporter: ChildReporter,
) -> NodeId {
    let editors = editors();
    let nesting = use_context::<Nesting>().unwrap_or_else(Nesting::root);
    let any = super::any();
    let key = block;
    let block = editors.block(key);
    let resolution = create_memo(move || {
        any.track();
        let access = editors.access(block, nesting.access);
        // A block this account may only join opens its editor as a Join member, with no
        // content (guides/blocks/hosted.md).
        if !access.can_join() {
            return Resolution::NoAccess;
        }
        let Some(handle) = editors.handle(key) else {
            return Resolution::Missing;
        };
        if be_host_stack::locked(block) {
            return Resolution::Locked;
        }
        if be_host_stack::out_of_reach(block) {
            return Resolution::OutOfReach;
        }
        if let Some(stale) = be_host_stack::staleness(block) {
            return Resolution::Stale(handle.block_type, stale);
        }
        match view_key(&editors, key, false) {
            Some(region) => Resolution::Ready { region, access },
            None => Resolution::Unsupported(handle.block_type),
        }
    });
    view! {
        <Layers>
            <Dynamic value={resolution}>|resolution: Resolution| {
                match resolution {
                    Resolution::NoAccess => {
                        let item = HostItem::Notice {
                            text: "No access".to_owned(),
                            busy: false,
                            icon: Some(beui::icons::ICON_LOCK),
                        };
                        view! {
                            <Notice item />
                        }
                    }
                    Resolution::Missing => view! {
                        <Frame />
                    },
                    Resolution::Locked => {
                        let item = HostItem::Notice {
                            text: "Locked: its key has not been shared with you yet"
                                .to_owned(),
                            busy: false,
                            icon: Some(beui::icons::ICON_LOCK),
                        };
                        view! {
                            <Notice item />
                        }
                    }
                    Resolution::OutOfReach => {
                        let item = HostItem::Notice {
                            text: "Not on this device yet: it opens once you're back online"
                                .to_owned(),
                            busy: false,
                            icon: Some(beui::icons::ICON_CLOUD_OFF),
                        };
                        view! {
                            <Notice item />
                        }
                    }
                    Resolution::Unsupported(block_type) => {
                        let item = HostItem::Unsupported { block, block_type };
                        view! {
                            <Notice item />
                        }
                    }
                    Resolution::Stale(block_type, stale) => view! {
                        <StaleBlock block block_type stale />
                    },
                    Resolution::Ready { access, .. } => {
                        let editors = self::editors();
                        let Some(handle) = editors.handle(key) else {
                            return view! {
                                <Frame />
                            };
                        };
                        let Some(view_editor) = editors.region(&handle) else {
                            return view! {
                                <Frame />
                            };
                        };
                        view! {
                            <BlockFrameView
                                block=key
                                access
                                handle
                                view_editor
                                chrome={chrome}
                                content={content}
                                top_bar={top_bar}
                                embedded
                                passive={passive}
                                reporter={reporter}
                            />
                        }
                    }
                }
            }</Dynamic>
            <Dynamic
                value={move || {
                    any.track();
                    match resolution.get() {
                        Resolution::Ready { .. } => {
                            be_host_stack::conflicts::conflicted(block).map(|conflicted| conflicted.count)
                        }
                        _ => None,
                    }
                }}
                fallback=()
            >|count: usize|
                <ConflictNotice block count />
            </Dynamic>
        </Layers>
    }
}

#[component]
fn BlockFrameView(
    block: Uuid,
    access: Access,
    handle: Handle,
    view_editor: ViewEditor,
    chrome: Prop<Chrome>,
    content: Prop<Option<Rect>>,
    top_bar: Prop<TopBar>,
    embedded: bool,
    passive: Prop<bool>,
    reporter: ChildReporter,
) -> NodeId {
    let ChildReporter {
        details: on_details,
        focus: on_focus,
    } = reporter;
    provide_context(FocusedWithin(on_focus));
    let nesting = use_context::<Nesting>().unwrap_or_else(Nesting::root);
    provide_context(nesting.within(editors().block(block), access));
    let app_id = store(view_editor.app_id().to_owned());
    let instance = view_editor.instance;
    let framed = create_memo(move || content.with(Option::is_some));
    create_effect(move || {
        framed.track();
        be_host_runtime::hold(&app_id.value(), instance, ViewId::MAIN);
    });
    let revision = super::listen(&app_id.value());
    let read_only = !access.can_edit();
    let placed = embedded || content.get_untracked().is_some();
    let spec = CameraSpec {
        block,
        app_id,
        instance,
        view: ViewId::MAIN,
        pan_and_zoom: handle.pan_and_zoom,
        max_zoom: handle.max_zoom,
        pan: handle.pan,
        placed,
        read_only,
        revision,
    };
    let tab = use_context::<TabContext>();
    super::own_frame(&app_id.value(), instance, move |event| match event {
        InstanceEvent::Details => on_details.call(()),
        InstanceEvent::Leaving => {
            if let Some(tab) = tab {
                tab.exit.call(());
            }
        }
        _ => {}
    });
    let fits = create_memo(move || chrome.get() == Chrome::Drawn);
    let zoomable = handle.pan_and_zoom;
    let child_view = child_view(block, View::MAIN);
    let anchor = placed_anchor();
    view! {
        <Camera spec content fits={fits}>|camera: CameraView| {
            let CameraView { view: editor_view, pan_drag, rect } = camera;
            let placed_zoom = create_memo(move || {
                if zoomable || !embedded || content.with(Option::is_some) {
                    return 1.0;
                }
                revision.track();
                let shown = rect.get();
                be_host_runtime::assigned_size(&app_id.value(), instance)
                    .filter(|assigned| assigned.x > 0.0 && assigned.y > 0.0)
                    .map_or(1.0, |assigned| {
                        (shown.width() / assigned.x).min(shown.height() / assigned.y)
                    })
            });
            let frame = create_memo(move || {
                let origin = rect.get().min;
                let zoom = placed_zoom.get().max(f32::EPSILON);
                Some(FrameSpec {
                    chrome: match chrome.get() {
                        Chrome::Drawn => FrameChrome::Drawn,
                        Chrome::None => FrameChrome::None,
                    },
                    content: content
                        .get()
                        .map(|content| content.translate(-origin.to_vec2())),
                    top_bar: top_bar.get(),
                    dialog: None,
                    anchor: anchor.get().map(|anchor| anchor.scaled(zoom.recip())),
                    // be-host-runtime sets it on every frame, from the shell's word.
                    phone: false,
                })
            });
            view! {
                <AppView
                    editor={view_editor.clone()}
                    region=View::MAIN
                    frame={frame}
                    view={editor_view}
                    zoom={placed_zoom}
                    passive={passive}
                    pan_drag
                    on_focus
                    child_view
                />
            }
        }</Camera>
    }
}

pub(super) fn child_view(parent: Uuid, region: View) -> ChildView {
    store(Box::new(
        move |key: ChildId, child: Memo<Option<HostChild>>, rect: Memo<Rect>| {
            view! {
                <HostedChild parent region key child rect />
            }
        },
    ))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Kind {
    Missing,
    Unavailable,
    Preview,
    OwnFrame,
    FrameChild,
    Embedded,
    Panel(HostPanel),
    Window(HostWindowId),
    HiddenWindow(HostWindowId),
    Program(Uuid),
    Creation,
    ArtifactSettings(Uuid),
    DockTab(Uuid, u64),
    Picker,
    NoPicker,
}

#[derive(Clone, Copy)]
pub(crate) struct PanelReport {
    pub(crate) done: Signal<bool>,
    pub(crate) size: Signal<Option<Vec2>>,
    pub(crate) sheet: Memo<bool>,
}

pub(crate) fn hosted_parent(instance: EditorInstanceId) -> Uuid {
    Uuid::from_u64_pair(0x686f_7374_6564_0000, instance.0)
}

#[component]
fn HostedChild(
    parent: Uuid,
    region: View,
    key: ChildId,
    child: Memo<Option<HostChild>>,
    rect: Memo<Rect>,
) -> NodeId {
    let editors = editors();
    let nesting = use_context::<Nesting>().unwrap_or_else(Nesting::root);
    let tab = use_context::<TabContext>();
    let any = super::any();
    provide_context(super::app_view::ChildFit(create_memo(move || {
        child.with(|child| child.as_ref().and_then(|child| child.fit))
    })));
    // Occluders order what a view holds: they hide the children placed before them, and the
    // children those place in turn. A child placed in one of its placer's anchored views (a
    // menu's or popover's) is in a layer over everything its placers hold, so none of their
    // occluders hide it: the layer above takes the pointer over its whole area.
    let inherited = be_host_desktop::occlusion::occlusion();
    provide_context(be_host_desktop::occlusion::Occlusion(create_memo(
        move || {
            child.with(|child| match child {
                Some(child) if child.anchored.is_some() => Vec::new(),
                child => {
                    let mut rects = inherited
                        .as_ref()
                        .map(|inherited| inherited.get())
                        .unwrap_or_default();
                    rects.extend(
                        child
                            .as_ref()
                            .map(|child| child.occluders.clone())
                            .unwrap_or_default(),
                    );
                    rects
                }
            })
        },
    )));
    provide_context(super::app_view::GivenKeyboard(create_memo(move || {
        child.with(|child| child.as_ref().is_some_and(|child| child.keyboard))
    })));
    provide_context(super::app_view::Rounded(create_memo(move || {
        child.with(|child| child.as_ref().map_or(0.0, |child| child.corner_radius))
    })));
    let content = create_memo(move || child.get().map(|child| child.content));
    let sheet =
        create_memo(move || child.with(|child| child.as_ref().is_some_and(|child| child.sheet)));
    let panel = PanelReport {
        done: create_signal(false),
        size: create_signal(None),
        sheet,
    };
    provide_context(panel);
    let creation_key: CreationKey = (parent, region, key);
    on_cleanup(move || {
        editors.forget_creation(&creation_key);
        editors.forget_picker(&creation_key);
        editors.hide_settings(&creation_key);
    });
    let hidden = create_memo(move || {
        child.with(|child| {
            child
                .as_ref()
                .is_some_and(|child| child.mode == ChildMode::Hidden)
        })
    });
    let place: PlaceKey = (parent, region.id, key);
    on_cleanup(move || editors.unplace(place));
    let placed = create_memo(move || {
        any.track();
        let mut frame = None;
        let kind = (|| {
            let (id, block_type, view_block, editor) = match content.get() {
                None => return Kind::Missing,
                Some(HostContent::Window(window)) => {
                    return window_kind(window, super::shell().get() == Some(parent), hidden.get());
                }
                Some(_) if hidden.get() => return Kind::Unavailable,
                Some(HostContent::Panel(panel)) => return Kind::Panel(panel),
                Some(HostContent::DockTab { block, tab }) => {
                    let shown = child.with(|child| {
                        child
                            .as_ref()
                            .is_some_and(|child| child.mode != ChildMode::Preview)
                    });
                    return match shown && editors.handle(block).is_some() {
                        true => Kind::DockTab(block, tab),
                        false => Kind::Unavailable,
                    };
                }
                Some(HostContent::ArtifactSettings(block)) => {
                    editors.show_settings(creation_key, block);
                    return Kind::ArtifactSettings(block);
                }
                Some(HostContent::Creation { editor, template }) => {
                    return match editors.ensure_creation(creation_key, editor, &template) {
                        true => Kind::Creation,
                        false => Kind::Unavailable,
                    };
                }
                Some(HostContent::Picker { filter, parent }) => {
                    let request = be_host_runtime::PickerRequest {
                        filter,
                        parent,
                        sheet: sheet.get(),
                    };
                    return match editors
                        .ensure_picker(creation_key, |registry| registry.picker(request))
                    {
                        true => Kind::Picker,
                        false => Kind::NoPicker,
                    };
                }
                Some(HostContent::Export { block, request }) => {
                    let Some(node) = be_host_stack::node(block) else {
                        return Kind::Unavailable;
                    };
                    return match editors.ensure_picker(creation_key, |registry| {
                        registry.export(block, node.content_type, request)
                    }) {
                        true => Kind::Picker,
                        false => Kind::Unavailable,
                    };
                }
                Some(HostContent::Rename(block)) => {
                    let sheet = sheet.get();
                    return match editors
                        .ensure_picker(creation_key, |registry| registry.rename(block, sheet))
                    {
                        true => Kind::Picker,
                        false => Kind::Unavailable,
                    };
                }
                Some(HostContent::Block {
                    block_id,
                    block_type,
                    view_block,
                    editor,
                }) => (block_id, block_type, view_block, editor),
            };
            if be_host_stack::revisions::released(id) {
                return Kind::Unavailable;
            }
            if nesting.above.with(|above| above.contains(&id)) {
                return Kind::Unavailable;
            }
            if let Some(program) = editor.filter(|editor| be_host_desktop::programs::opens(*editor))
            {
                be_host_desktop::programs::show(id, block_type, program, parent);
                return Kind::Program(id);
            }
            let Some(child) = child.get() else {
                return Kind::Missing;
            };
            if child.mode == ChildMode::Preview {
                // A block previewed in several places is drawn once, by the editor under
                // its own id, and each place shows its part.
                editors.ensure(id, block_type, view_block, editor, parent);
                return Kind::Preview;
            }
            let key = editors.place(place, id, block_type, view_block, editor);
            frame = Some(key);
            let in_stack = tab
                .as_ref()
                .is_some_and(|tab| tab.stack.get().contains(&key));
            match child.mode {
                ChildMode::Preview => Kind::Preview,
                _ if child.frame_owner && child.own_frame => Kind::OwnFrame,
                // One that takes its placer's frame (`HostChild::takes_frame`), drawn in the
                // tab's stack of frames, which holds it once its placer is there too.
                _ if child.takes_frame && in_stack => Kind::FrameChild,
                _ => Kind::Embedded,
            }
        })();
        if frame.is_none() {
            editors.unplace(place);
        }
        (kind, frame)
    });
    let kind = create_memo(move || placed.get().0);
    let frame = create_memo(move || placed.get().1);
    let placed_window = create_memo(move || match kind.get() {
        Kind::Program(block) => {
            any.track();
            match be_host_desktop::programs::shown(block) {
                Some(be_host_desktop::programs::Shown::Window(window)) => Some(window),
                _ => None,
            }
        }
        kind => heard_window(kind),
    });
    create_effect(move || editors.place_window(parent, key, placed_window.get()));
    on_cleanup(move || editors.place_window(parent, key, None));
    let window_focus = follow_window(parent, key, child, placed_window);
    create_effect(move || {
        let Some(child) = child.get() else {
            return;
        };
        if let (Some(size), Some(handle)) = (
            child.intrinsic,
            frame.get().and_then(|key| editors.handle(key)),
        ) && let Some(app_id) = handle.app_id()
        {
            be_host_runtime::resized(app_id, handle.instance, size);
        }
    });
    if let Some(reports) = use_context::<ChildReports>() {
        let status = create_memo(move || {
            any.track();
            let child = child.get()?;
            let available = !matches!(
                kind.get(),
                Kind::Unavailable | Kind::Missing | Kind::NoPicker
            );
            let mut status = status_of(&editors, &child, frame.get(), available);
            // `Hosted` is for a preview the host composites in place (a root's): be-host's own
            // are pictures, or the block's label where it has none to show.
            if kind.get() == Kind::Preview {
                status.preview = frame
                    .get()
                    .or(child.block_id())
                    .map_or(ChildPreview::Label, |key| preview_of(&editors, key));
            }
            if let Some((progress, height, dialog)) = editors.creation_status(&creation_key) {
                status.creation = progress;
                status.intrinsic = height.map(|height| vec2(0.0, height));
                status.dialog = dialog;
            }
            if let Some(window) = placed_window.get()
                && let Some(shown) = Host::window_status(window)
            {
                with_window(&mut status, shown);
            }
            if kind.get() == Kind::NoPicker {
                status.error = Some(NO_PICKER.to_owned());
            }
            if let Some((picked, intrinsic, card, dialog)) = editors.picker_status(&creation_key) {
                status.picked = picked;
                status.card = card;
                status.intrinsic = intrinsic;
                status.dialog = dialog;
            }
            if let Kind::Panel(_) = kind.get() {
                if let Some(size) = panel.size.get() {
                    status.intrinsic = Some(size);
                }
                if panel.done.get() {
                    status.dialog.answer = Some(be_sdk_api::DialogAnswer::Accepted);
                }
            }
            if let Kind::ArtifactSettings(block) = kind.get()
                && let Some((height, dialog)) = editors.settings_status(block)
            {
                status.intrinsic = Some(vec2(0.0, height));
                status.dialog = dialog;
            }
            Some(status)
        });
        create_effect(move || {
            let status = status.get();
            reports.statuses.update(|statuses| {
                match status {
                    Some(status) => statuses.insert(key.0, status),
                    None => statuses.remove(&key.0),
                };
            });
        });
        on_cleanup(move || {
            reports.statuses.update(|statuses| {
                statuses.remove(&key.0);
            });
        });
    }
    let local = create_memo(move || {
        child.get().map_or(Rect::ZERO, |child| {
            child.rect.translate(-child.clip.min.to_vec2())
        })
    });
    let x = create_memo(move || local.get().min.x);
    let y = create_memo(move || local.get().min.y);
    let width = create_memo(move || local.get().width());
    let height = create_memo(move || local.get().height());
    let _ = rect;
    let within = use_context::<FocusedWithin>().map_or_else(Callback::default, |within| within.0);
    view! {
        <Canvas>
            <CanvasItem x={x} y={y} width={width} height={height}>
                <Layers>
                    <Dynamic
                        value={move || {
                            content.get().map(|content| {
                                (
                                    frame.get().or(content.block_id()).unwrap_or_default(),
                                    kind.get(),
                                    content.editor(),
                                )
                            })
                        }}
                        fallback=()
                    >|(id, kind, _): (Uuid, Kind, Option<Uuid>)| {
                        provide_context(PlacedAnchor(create_memo(move || {
                            child.get().and_then(|child| {
                                let anchor = child.anchor?;
                                Some(anchor.translate(-child.rect.min.to_vec2()))
                            })
                        })));
                        let reporter = reporter_for(parent, key, within);
                        match kind {
                            Kind::Missing | Kind::Unavailable | Kind::NoPicker | Kind::HiddenWindow(_) => view! {
                                <Frame />
                            },
                            Kind::Picker => match editors.picker_view(&creation_key) {
                                Some(hosted) => {
                                    let dialog = create_memo(move || child.get().and_then(|child| child.dialog));
                                    view! {
                                        <CreationSurface hosted dialog />
                                    }
                                }
                                None => view! {
                                    <Frame />
                                },
                            },
                            Kind::Panel(panel) => view! {
                                <PlacedPanel panel={panel} reporter />
                            },
                            Kind::Window(window) => view! {
                                <PlacedWindow window={window} focus={window_focus} />
                            },
                            Kind::Program(block) => view! {
                                <ProgramSurface block focus={window_focus} />
                            },
                            Kind::DockTab(block, tab) => view! {
                                <DockTabSurface block tab reporter />
                            },
                            Kind::ArtifactSettings(_) => {
                                let dialog = create_memo(move || child.get().and_then(|child| child.dialog));
                                view! {
                                    <HostedSurface id=SurfaceId::ArtifactSettings dialog />
                                }
                            }
                            Kind::Creation => match editors.creation_view(&creation_key) {
                                Some(hosted) => {
                                    let dialog = create_memo(move || child.get().and_then(|child| child.dialog));
                                    view! {
                                        <CreationSurface hosted dialog />
                                    }
                                }
                                None => view! {
                                    <Frame />
                                },
                            },
                            Kind::Preview => view! {
                                <BlockPreview block=id />
                            },
                            Kind::OwnFrame => {
                                let top_bar = create_memo(move || {
                                    child.get().map_or(TopBar::Hidden, |child| child.top_bar)
                                });
                                view! {
                                    <TabFrame block=id top_bar={top_bar} reporter />
                                }
                            }
                            Kind::FrameChild => {
                                let Some(tab) = use_context::<TabContext>() else {
                                    return view! {
                                        <Frame />
                                    };
                                };
                                let content = create_memo(move || {
                                    child.get().map(|child| child.view_rect.intersect(child.clip))
                                });
                                let chrome = create_memo(move || {
                                    match tab.stack.get().last() == Some(&id) {
                                        true => Chrome::Drawn,
                                        false => Chrome::None,
                                    }
                                });
                                let top_bar = tab.top_bar;
                                let node = view! {
                                    <BlockFrame
                                        block=id
                                        chrome={chrome}
                                        content={content}
                                        top_bar={top_bar}
                                        embedded=false
                                        passive=false
                                        reporter
                                    />
                                };
                                tab.portals.update(|held| {
                                    held.retain(|(block, _)| *block != id);
                                    held.push((id, node));
                                });
                                on_cleanup(move || {
                                    tab.portals.update(|held| {
                                        held.retain(|entry| *entry != (id, node));
                                    });
                                });
                                view! {
                                    <Frame />
                                }
                            }
                            Kind::Embedded => {
                                let passive = create_memo(move || {
                                    child.get().is_none_or(|child| child.mode == ChildMode::Passive)
                                });
                                view! {
                                    <BlockFrame
                                        block=id
                                        chrome=Chrome::None
                                        content=None
                                        top_bar=TopBar::Hidden
                                        embedded=true
                                        passive={passive}
                                        reporter
                                    />
                                }
                            }
                        }
                    }</Dynamic>
                </Layers>
            </CanvasItem>
        </Canvas>
    }
}

fn window_kind(window: HostWindowId, by_shell: bool, hidden: bool) -> Kind {
    match (by_shell, hidden) {
        (true, false) => Kind::Window(window),
        (true, true) => Kind::HiddenWindow(window),
        (false, _) => Kind::Unavailable,
    }
}

fn heard_window(kind: Kind) -> Option<HostWindowId> {
    match kind {
        Kind::Window(window) | Kind::HiddenWindow(window) => Some(window),
        _ => None,
    }
}

fn follow_window(
    parent: Uuid,
    key: ChildId,
    child: Memo<Option<HostChild>>,
    window: Memo<Option<HostWindowId>>,
) -> Trigger {
    let editors = editors();
    let asks = create_trigger();
    let given =
        create_memo(move || child.with(|child| child.as_ref().is_some_and(|child| child.keyboard)));
    create_effect_on(
        move || given.get() && window.with(Option::is_some),
        move |&given, held| {
            if given && held != Some(&true) {
                asks.notify();
            }
        },
    );
    let placer = move || {
        editors
            .handle(parent)
            .and_then(|placer| Some((placer.app_id()?.to_owned(), placer.instance)))
    };
    let asked = create_memo(move || {
        placer()
            .is_some_and(|(app_id, instance)| super::app_view::asks::asks(&app_id, instance, key))
    });
    create_effect(move || {
        if !asked.get() || window.with(Option::is_none) {
            return;
        }
        untrack(|| {
            let Some((app_id, instance)) = placer() else {
                return;
            };
            // The host gives a window the keyboard itself.
            super::app_view::asks::taken(&app_id, instance);
            asks.notify();
        });
    });
    let fullscreen = create_memo(move || {
        child.with(|child| child.as_ref().is_some_and(|child| child.fullscreen))
    });
    // What the window was last told, kept while there is no window to tell.
    let applied = create_memo(
        move |previous: Option<&bool>| match window.with(Option::is_some) {
            true => fullscreen.get(),
            false => previous.copied().unwrap_or(false),
        },
    );
    create_effect_on(
        move || applied.get(),
        move |&fullscreen, previous| {
            if fullscreen != previous.copied().unwrap_or(false)
                && let Some(window) = window.get_untracked()
            {
                Host::fullscreen(window, fullscreen);
            }
        },
    );
    asks
}

#[derive(Clone, Copy)]
struct PlacedAnchor(Memo<Option<Rect>>);

fn placed_anchor() -> Memo<Option<Rect>> {
    match use_context::<PlacedAnchor>() {
        Some(PlacedAnchor(anchor)) => anchor,
        None => create_memo(|| None),
    }
}

#[component]
fn DockTabSurface(block: Uuid, tab: u64, reporter: ChildReporter) -> NodeId {
    let editors = editors();
    let nesting = use_context::<Nesting>().unwrap_or_else(Nesting::root);
    let Some((handle, view_editor)) = editors
        .handle(block)
        .and_then(|handle| Some((handle.clone(), editors.region(&handle)?)))
    else {
        return view! {
            <Frame />
        };
    };
    let access = editors.access(block, nesting.access);
    provide_context(FocusedWithin(reporter.focus));
    provide_context(nesting.within(block, access));
    let region = View::dock(ViewId(tab));
    let app_id = store(view_editor.app_id().to_owned());
    let instance = view_editor.instance;
    let revision = super::listen(&app_id.value());
    let holds = create_memo(move || {
        revision.track();
        be_host_runtime::content_view(&app_id.value(), instance) == region.id
    });
    let spec = CameraSpec {
        block,
        app_id,
        instance,
        view: region.id,
        pan_and_zoom: handle.pan_and_zoom,
        max_zoom: handle.max_zoom,
        pan: handle.pan,
        placed: false,
        read_only: !access.can_edit(),
        revision,
    };
    let child_view = child_view(block, region);
    let on_focus = reporter.focus;
    let anchor = placed_anchor();
    view! {
        <FrameStack block top_bar=TopBar::Hidden holds={holds}>|stack: Memo<Vec<Uuid>>| {
            let view_editor = view_editor.clone();
            let frame = create_memo(move || {
                holds.get().then(|| FrameSpec {
                    chrome: match stack.with(Vec::is_empty) {
                        true => FrameChrome::Drawn,
                        false => FrameChrome::None,
                    },
                    anchor: anchor.get(),
                    ..FrameSpec::default()
                })
            });
            view! {
                <Camera spec>|camera: CameraView| {
                    let CameraView { view: editor_view, pan_drag, .. } = camera;
                    view! {
                        <AppView
                            editor={view_editor.clone()}
                            region
                            frame={frame}
                            view={editor_view}
                            pan_drag
                            child_view
                            on_focus
                        />
                    }
                }</Camera>
            }
        }</FrameStack>
    }
}

#[component]
fn CreationSurface(hosted: HostedView, dialog: Memo<Option<DialogFrame>>) -> NodeId {
    let child_view = child_view(hosted_parent(hosted.editor.instance), hosted.region);
    let frame = hosted.frame;
    view! {
        <AppView
            editor={hosted.editor}
            region={hosted.region}
            frame={move || {
                frame.map(|frame| FrameSpec {
                    dialog: dialog.get(),
                    ..frame
                })
            }}
            child_view
        />
    }
}

fn status_of(
    editors: &Editors,
    child: &HostChild,
    frame: Option<Uuid>,
    available: bool,
) -> HostChildStatus {
    let block = child.block_id().unwrap_or_default();
    let key = frame.unwrap_or(block);
    let (interaction, capabilities, resize, intrinsic) =
        editors.with(|open| match open.get_mut(&key) {
            Some(editor) if available => (
                match editor.direct_editor_interaction() {
                    crate::editors::DirectEditorInteraction::Live => {
                        be_sdk_api::InteractionMode::Live
                    }
                    crate::editors::DirectEditorInteraction::Playback => {
                        be_sdk_api::InteractionMode::Playback
                    }
                    crate::editors::DirectEditorInteraction::Preview => {
                        be_sdk_api::InteractionMode::Preview
                    }
                },
                {
                    let capabilities = editor.direct_editor_capabilities();
                    be_sdk_api::EditorCapabilities {
                        rotation: capabilities.allow_rotation,
                        preserve_aspect_ratio: capabilities.preserve_aspect_ratio,
                        pan_and_zoom: capabilities.supports_pan_and_zoom,
                        max_zoom: capabilities.max_zoom,
                        pan: capabilities.pan,
                    }
                },
                match editor.direct_editor_resize() {
                    crate::editors::DirectEditorResize::Horizontal => {
                        be_sdk_api::ResizeMode::Horizontal
                    }
                    crate::editors::DirectEditorResize::Vertical => {
                        be_sdk_api::ResizeMode::Vertical
                    }
                    crate::editors::DirectEditorResize::Both => be_sdk_api::ResizeMode::Both,
                    crate::editors::DirectEditorResize::None => be_sdk_api::ResizeMode::None,
                },
                editor.direct_editor_intrinsic_size(),
            ),
            _ => (
                be_sdk_api::InteractionMode::Preview,
                be_sdk_api::EditorCapabilities::default(),
                be_sdk_api::ResizeMode::None,
                None,
            ),
        });
    HostChildStatus {
        child: child.child,
        available,
        intrinsic,
        active: available
            && match child.mode {
                ChildMode::Active => child.frame_owner,
                _ => child.is_active(),
            },
        interaction,
        capabilities,
        resize,
        error: be_host_stack::revisions::error(block)
            .or_else(|| (!available).then(|| CHILD_UNAVAILABLE.to_owned())),
        creation: None,
        preview: ChildPreview::Hosted,
        dialog: DialogStatus::default(),
        picked: None,
        card: false,
        title: None,
        icon: None,
        group: None,
        raised: 0,
        rung: 0,
        minimized: 0,
        fullscreen: false,
        notice: None,
        menu_asked: None,
        menu: match available && child.frame_owner {
            true => frame_menu(editors, key),
            false => Vec::new(),
        },
    }
}

/// Words the status of a window child from its window's, as the host keeps it
/// (`DesktopHost::window_status`).
pub(crate) fn with_window(status: &mut HostChildStatus, shown: WindowStatus) {
    let intrinsic = shown.intrinsic();
    status.title = Some(shown.title);
    status.icon = shown.icon;
    status.group = Some(shown.group).filter(|group| !group.is_empty());
    status.raised = shown.raised;
    status.rung = shown.rung;
    status.minimized = shown.minimized;
    status.fullscreen = shown.fullscreen;
    status.notice = shown.notice;
    status.menu_asked = shown.menu;
    status.intrinsic = intrinsic;
}

/// A host panel an editor placed, which be-host draws in its own document: it takes the keyboard
/// as the root's does, when its placer asks (a dock giving its tab the keyboard) or on a press,
/// and its placer hears its child has it.
#[component]
fn PlacedPanel(panel: HostPanel, reporter: ChildReporter) -> NodeId {
    let catcher = NodeRef::new();
    super::app_view::drawn_child_takes_asked_keyboard(catcher);
    let focused = reporter.focus;
    view! {
        <Interactive
            @node_ref={&catcher}
            focusable=true
            on_focus_change={move |now: bool| {
                if now {
                    focused.call(());
                }
            }}
        >
            <HostPanelSurface panel={panel} />
        </Interactive>
    }
}

fn reporter_for(parent: Uuid, key: ChildId, within: Callback<()>) -> ChildReporter {
    let report_to = editors().handle(parent);
    let on_details = report_to.clone().and_then(|parent| {
        let app_id = parent.app_id()?.to_owned();
        Some(Callback::new(move |()| {
            be_host_runtime::report_child_details(&app_id, parent.instance, key);
        }))
    });
    let app_id = report_to
        .as_ref()
        .and_then(|parent| parent.app_id().map(str::to_owned));
    let instance = report_to.map(|parent| parent.instance);
    let on_focus = Callback::new(move |()| {
        if let (Some(app_id), Some(instance)) = (&app_id, instance) {
            be_host_runtime::report_child_focus(app_id, instance, key);
        }
        within.call(());
    });
    ChildReporter {
        details: on_details.unwrap_or_default(),
        focus: on_focus,
    }
}

#[component]
fn BlockPreview(block: Uuid) -> NodeId {
    let editors = editors();
    let any = super::any();
    let child_view = child_view(block, View::PREVIEW);
    view! {
        <Layers>
            <Dynamic
                value={move || {
                    any.track();
                    view_key(&editors, block, true)
                }}
                fallback=()
            >|_key: ViewKey| {
                let Some(view_editor) = editors.handle(block).and_then(|handle| editors.region(&handle)) else {
                    return view! {
                        <Frame />
                    };
                };
                view! {
                    <AppView editor={view_editor} region=View::PREVIEW offscreen=true child_view />
                }
            }</Dynamic>
        </Layers>
    }
}

fn preview_of(editors: &Editors, block: Uuid) -> ChildPreview {
    let Some(handle) = editors.handle(block).filter(|handle| handle.preview) else {
        return ChildPreview::Label;
    };
    let Some(app) = handle.app_id() else {
        return ChildPreview::Label;
    };
    be_host_runtime::preview_image(app, handle.instance)
        .map_or(ChildPreview::Waiting, ChildPreview::Image)
}

pub(super) fn reports() -> ChildReports {
    ChildReports {
        statuses: create_signal(BTreeMap::new()),
    }
}

pub(super) fn provide_reports(reports: ChildReports) {
    provide_context(reports);
}

pub(super) fn statuses(reports: &ChildReports) -> Vec<HostChildStatus> {
    reports
        .statuses
        .with(|statuses| statuses.values().cloned().collect())
}

#[cfg(test)]
mod tests;
