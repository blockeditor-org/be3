use be_block_content::presence::{PresenceKind, UserActive, pick_free_color};
use be_lib_geometry::{Pos2, Rect, Vec2, vec2};
use be_lib_stable_hash::{HashMap, HashSet};
use be_sdk_api::accesskit::{ActionRequest, NodeId, TreeUpdate};
use be_sdk_api::debug::debug::guest as debug;
use be_sdk_api::ops::guest::{Sender, spawn};
use be_sdk_api::shell::guest as shell;
use be_sdk_api::shell_types::{ActionOf, ShellMessage, ViewEnd};
use be_sdk_api::{
    AnchorSpace, AnchoredPlacement, ArtifactDescription, ChildContent, ChildId, ChildPlacement,
    ChildPlacements, ChildStatus, DockTabPath, EditorContext, EditorInstanceId, EditorReport,
    EditorShown, EditorState, Failure, FrameChrome, FrameReport, HostView, MAX_CHILDREN,
    MAX_COLLECTION_ITEMS, MenuEntry, Occluder, ParentView, ScreenPlacement, ScreenRequest,
    ScreenWindow, TimedInput, View, ViewId, ViewPlacement, ViewReport, ViewSize, ViewportMetrics,
};
use be_sdk_ui::BlockCatalog;
use std::{
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};
use uuid::Uuid;

#[cfg(target_arch = "wasm32")]
use crate::app::PaintTarget;
use crate::app::{Frame, Instance, ShownView};
use crate::{EditorHost, Module, Waker};
use be_sdk_api::ViewRef;

pub type Open = fn(EditorHost) -> Box<dyn Instance>;

pub const FRAME_STEP: std::time::Duration = std::time::Duration::from_micros(16_667);

static NEXT_EPOCH: AtomicU64 = AtomicU64::new(1);

pub struct EditorSession {
    editor: Box<dyn Instance>,
    module: Module,
    opened: HashSet<ViewId>,
    instance: EditorInstanceId,
    views: HashMap<ViewId, ViewState>,
    host: EditorHost,
    own_block: Option<Uuid>,
    /// Opened as a host component: given no frames, so `outbound` passes it instead.
    hosting: bool,
    artifact: Option<ArtifactState>,
    /// What the host last said of it.
    context: EditorContext,
    shown: EditorShown,
    /// What it last sent of itself, none before its first, and of each of its views
    /// (`report_states`).
    sent: Option<EditorState>,
    sent_views: std::collections::BTreeMap<ViewId, be_sdk_api::ViewState>,
    /// Whether a view may say other than it last sent.
    restated: bool,
    /// Whether the person ended the full screen it asked for since it last sent what it says.
    stopped_presenting: bool,
    docks_watched: bool,
    link: crate::link::Link,
    asks: Vec<be_sdk_api::WindowRequest>,
}

struct ArtifactState {
    data: Vec<u8>,
    regenerating: Option<Sender<Result<(), Failure>>>,
}

type ReportedChildren = (Vec<ChildPlacement>, Vec<Occluder>);

#[derive(Default)]
struct ViewState {
    placement: Option<ScreenPlacement>,
    metrics: Option<ViewportMetrics>,
    frame: Option<be_sdk_api::FrameSpec>,
    used: Option<Vec2>,
    /// The room and whether a card fills it (`view-size.card`).
    reported: Option<(Vec2, bool)>,
    report: Option<FrameReport>,
    reported_frame: Option<FrameReport>,
    tree: Option<TreeUpdate>,
    /// What nodes of `tree` leave out, which the host holds (`Description::kept`).
    kept: HashMap<NodeId, be_sdk_api::accessibility::KeptNode>,
    /// The actions the view last described (`view-state.actions`).
    actions: Vec<be_sdk_api::Action>,
    epoch: u64,
    window: be_sdk_api::WindowRequests,
    reported_window: Option<be_sdk_api::WindowRequests>,
    stopped: Option<be_sdk_api::Stopped>,
    reported_stopped: bool,
    children: Vec<ChildPlacement>,
    occluders: Vec<Occluder>,
    reported_children: Option<ReportedChildren>,
    age: u32,
    windows: bool,
    fit: bool,
    docked: bool,
    view_placement: Option<ViewPlacement>,
    host_place: Option<String>,
    origin: Option<Pos2>,
    anchor_space: Option<AnchorSpace>,
    anchored: Option<AnchoredPlacement>,
}

fn holds_content_anyway(state: &ViewState) -> bool {
    !state.docked
        && matches!(
            state.view_placement,
            None | Some(
                ViewPlacement::Parent(ParentView::Main) | ViewPlacement::Host(HostView::Display(_))
            )
        )
}

impl Drop for EditorSession {
    fn drop(&mut self) {
        self.host.cancel_tasks();
        self.module.leave(self.instance);
    }
}

impl EditorSession {
    pub fn new(instance: EditorInstanceId, waker: Waker, open: Open) -> Self {
        Self::joining(
            instance,
            waker,
            open,
            crate::EditorCapabilities::default(),
            &Module::default(),
        )
    }

    pub(crate) fn joining(
        instance: EditorInstanceId,
        waker: Waker,
        open: Open,
        capabilities: crate::EditorCapabilities,
        module: &Module,
    ) -> Self {
        let host = EditorHost::new(waker);
        host.set_instance(instance);
        host.set_capabilities(capabilities);
        module.enter(instance, &host);
        Self::adopt(instance, open(host.clone()), host)
    }

    pub fn adopt(instance: EditorInstanceId, editor: Box<dyn Instance>, host: EditorHost) -> Self {
        host.set_instance(instance);
        let module = host.module().unwrap_or_default();
        module.enter(instance, &host);
        Self {
            editor,
            module,
            opened: HashSet::default(),
            instance,
            views: HashMap::default(),
            host,
            own_block: None,
            hosting: false,
            artifact: None,
            context: EditorContext::default(),
            shown: EditorShown::default(),
            sent: None,
            sent_views: std::collections::BTreeMap::new(),
            restated: false,
            stopped_presenting: false,
            docks_watched: false,
            link: crate::link::Link::default(),
            asks: Vec::new(),
        }
    }

    fn pick_menu(&self, view: ViewId, id: String, anchor: Option<Rect>) {
        let space = self
            .views
            .get(&view)
            .and_then(|state| state.anchor_space.as_ref());
        let anchor = anchor
            .zip(space)
            .map(|(rect, space)| space.to_host.inverse_rect(rect));
        self.host.push_menu_pick(view, id, anchor);
    }

    fn host_anchor(&self, view: ViewId, anchor: Option<Rect>) -> Option<Rect> {
        let space = self.views.get(&view)?.anchor_space.as_ref()?;
        Some(space.to_host.rect(anchor?))
    }

    fn child_anchor(&self, child: ChildId) -> Option<Rect> {
        self.views.iter().find_map(|(view, state)| {
            let placed = state.children.iter().find(|placed| placed.child == child)?;
            self.host_anchor(*view, placed.anchor)
        })
    }

    fn dock_tab_anchor(&self, child: ChildId, tab: &DockTabPath) -> Option<Rect> {
        let mut via = vec![child];
        via.extend(tab.via.iter().copied());
        let shown = DockTabPath { via, tab: tab.tab };
        self.views
            .iter()
            .find_map(|(view, state)| {
                let placed = state.children.iter().find(|placed| {
                    matches!(&placed.content, ChildContent::DockTab(path) if *path == shown)
                })?;
                Some(self.host_anchor(*view, placed.anchor))
            })
            .unwrap_or_else(|| self.child_anchor(child))
    }

    pub fn dismiss(&self) {
        self.host.request_dismiss();
    }

    pub(crate) fn set_block_types(&self, catalog: Rc<BlockCatalog>) {
        self.host.set_block_types(catalog);
    }

    pub fn instance(&self) -> &dyn Instance {
        self.editor.as_ref()
    }

    pub fn instance_mut(&mut self) -> &mut dyn Instance {
        self.editor.as_mut()
    }

    pub fn module(&self) -> &Module {
        &self.module
    }

    pub(crate) fn join(&mut self, module: &Module) {
        self.module.leave(self.instance);
        module.enter(self.instance, &self.host);
        self.module = module.clone();
    }

    fn open(&mut self, view: ViewId) {
        if self.view(view).is_anchored() {
            return;
        }
        if self.opened.insert(view) {
            let view = self.view(view);
            self.editor.open_view(view);
        }
    }

    fn view(&self, id: ViewId) -> View {
        let placement = self.views.get(&id).and_then(|state| state.view_placement);
        match placement {
            Some(placement) => View { id, placement },
            None => View::requested(id).unwrap_or(View::dock(id)),
        }
    }

    pub(crate) fn set_view_block(&self, view_block: Option<Uuid>) {
        self.host.set_view_block(view_block);
    }

    pub(crate) fn set_settings_blocks(&self, blocks: Rc<[(Uuid, Uuid)]>) {
        self.host.set_settings_blocks(blocks);
    }

    pub(crate) fn set_client_id(&self, client_id: Uuid) {
        self.host.set_client_id(client_id);
    }

    pub(crate) fn set_account_id(&self, account: Uuid) {
        self.host.set_account_id(account);
    }

    pub(crate) fn set_organization_id(&self, organization: Uuid) {
        self.host.set_organization_id(organization);
    }

    pub(crate) fn set_offers_share(&self, offered: bool) {
        self.host.set_offers_share(offered);
    }

    pub(crate) fn set_page_origin(&self, origin: String) {
        self.host.set_page_origin(origin);
    }

    pub(crate) fn set_host_palette(&self, host_palette: bool) {
        self.host.set_host_palette(host_palette);
    }

    /// Takes what the host says of the editor now: it hears each part that differs from what it
    /// last heard.
    pub(crate) fn set_context(&mut self, context: EditorContext) {
        let held = std::mem::replace(&mut self.context, context.clone());
        if held.editable != context.editable {
            self.host.set_editable(context.editable);
        }
        if held.focus != context.focus {
            self.host
                .set_focused_block(crate::host::FocusedBlock::decode(context.focus));
        }
        if held.hosting != context.hosting {
            self.host.set_hosting(context.hosting);
        }
        if let Some(artifact) = &mut self.artifact
            && artifact.data != context.artifact
        {
            artifact.data.clone_from(&context.artifact);
            self.host.set_saved_settings(context.artifact);
            self.host.say(|said| said.artifact = None);
        }
        if held.presence != context.presence {
            self.presence_visible(context.presence);
        }
    }

    /// Takes how the host shows the editor now: it hears each part that differs from what it
    /// last heard.
    pub(crate) fn set_shown(&mut self, shown: EditorShown) {
        let held = std::mem::replace(&mut self.shown, shown);
        if let Some(frame) = shown
            .view_frame
            .filter(|_| held.view_frame != shown.view_frame)
        {
            self.host.set_view(frame.view, frame.scale);
        }
        if held.presenting != shown.presenting {
            self.host.set_presenting(shown.presenting);
        }
        if let Some(size) = shown.size.filter(|_| held.size != shown.size) {
            self.editor.resized(size);
        }
    }

    /// Whether nothing shows it (`editor-shown.hidden`).
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn hidden(&self) -> bool {
        self.shown.hidden
    }

    /// The person ended the full screen it asked for.
    pub(crate) fn stop_presenting(&mut self) {
        self.host.present(false);
        self.stopped_presenting = true;
    }

    pub(crate) fn reveal(&self, at: be_sdk_api::SearchLocation) {
        self.host.reveal(at);
    }

    pub(crate) fn member(&self, event: be_sdk_api::blocks::MemberEvent) {
        self.host.member(event);
    }

    pub(crate) fn channel(&self, event: be_sdk_api::blocks::ChannelEvent) {
        self.host.channel(event);
    }

    pub(crate) fn show_dialog(&self, block_id: Uuid, dialog: be_sdk_api::ShellDialog) {
        self.host.show_dialog(block_id, dialog);
    }

    pub fn presence_visible(&mut self, visible: bool) {
        if self.own_block.is_some() {
            let value = visible.then(|| {
                let peers = self
                    .host
                    .peers_since(None, 0)
                    .map(|(_, peers)| peers)
                    .unwrap_or_default();
                let used = peers
                    .iter()
                    .filter(|peer| peer.kind == UserActive::ID)
                    .filter_map(|peer| UserActive::decoded(&peer.value))
                    .map(|user| user.color);
                let color = pick_free_color(used);
                UserActive { color }.encoded()
            });
            self.host.show_presence(None, UserActive::ID, value);
        }
        self.editor.presence_visible(visible);
    }

    pub(crate) fn drag_heard(&self, heard: crate::DragHeard) {
        self.host.drag_heard(heard);
    }

    pub fn connect(&mut self, block_id: Uuid, block_type: Uuid) {
        self.host.set_block_type(block_type);
        self.own_block = Some(block_id);
        self.link.connect(block_id, block_type);
        self.editor.connect(block_id);
    }

    /// A Join member's session: its block, given no content, only the host channel.
    pub(crate) fn connect_join(&mut self, block_id: Uuid, block_type: Uuid) {
        self.host.set_block_type(block_type);
        self.host.set_joined(true);
        self.own_block = Some(block_id);
        self.link.connect(block_id, block_type);
        self.editor.connect_join(block_id);
    }

    /// A host component's session: its block, with no screen ever given it.
    pub(crate) fn connect_host(&mut self, block_id: Uuid, block_type: Uuid) {
        self.host.set_block_type(block_type);
        self.own_block = Some(block_id);
        self.hosting = true;
        self.link.connect(block_id, block_type);
        self.editor.connect_host(block_id);
    }

    pub(crate) fn hosting(&self) -> bool {
        self.hosting
    }

    pub(crate) fn connect_picker(&mut self, picker: crate::host::PickerRequest) {
        self.host.set_picker(picker);
        self.editor.connect(Uuid::nil());
    }

    pub(crate) fn connect_rename(&mut self, rename: crate::host::RenameRequest) {
        self.host.set_renaming(rename);
        self.editor.connect(Uuid::nil());
    }

    pub(crate) fn connect_export(&mut self, export: crate::host::ExportDialogRequest) {
        self.editor.connect_export(export);
    }

    pub(crate) fn connect_creation(&mut self, template: String) {
        self.editor.connect_creation(template);
    }

    pub(crate) fn connect_artifact(&mut self, artifact: crate::Artifact) {
        self.editor
            .connect_artifact(artifact, &self.context.artifact);
        self.hold_artifact();
    }

    pub(crate) fn connect_artifact_settings(&mut self, artifact: crate::Artifact) {
        self.editor.connect_artifact_settings(artifact);
        self.hold_artifact();
    }

    /// Holds the settings of the artifact it opened on, as stored.
    fn hold_artifact(&mut self) {
        let data = self.context.artifact.clone();
        self.host.set_saved_settings(data.clone());
        self.artifact = Some(ArtifactState {
            data,
            regenerating: None,
        });
    }

    pub(crate) fn regenerate_artifact(
        &mut self,
        data: &[u8],
        regenerated: Sender<Result<(), Failure>>,
    ) {
        let Some(artifact) = &mut self.artifact else {
            regenerated.send(Err(Failure::Unavailable));
            return;
        };
        artifact.regenerating = Some(regenerated);
        self.editor.regenerate_artifact(data);
    }

    pub(crate) fn commit_creation(&mut self) -> Result<[u8; 16], Failure> {
        self.editor
            .create_block()
            .map(Uuid::into_bytes)
            .map_err(Failure::Failed)
    }

    pub fn place(&mut self, placements: &[ScreenPlacement], requests: &[ScreenRequest]) {
        let held = self.views.len();
        self.views
            .retain(|view, _| placements.iter().any(|it| it.view == *view));
        // What a view given no screen described is said no longer.
        self.restated |= self.views.len() != held;
        for placement in placements {
            let Some(request) = requests
                .iter()
                .find(|request| request.screen == placement.screen)
            else {
                continue;
            };
            let state = self.views.entry(placement.view).or_default();
            if state.placement.map(|placed| placed.screen) != Some(placement.screen) {
                state.epoch = NEXT_EPOCH.fetch_add(1, Ordering::Relaxed);
                state.tree = None;
                state.kept.clear();
            }
            state.placement = Some(*placement);
            state.metrics = Some(request.metrics);
            state.frame = request.frame;
            state.windows = request.windows;
            state.fit = request.fit;
            state.docked = request.docked;
            state.view_placement = Some(request.placement);
            state.host_place.clone_from(&request.host_place);
            state.origin = request.origin;
            state.anchor_space.clone_from(&request.anchor_space);
        }
    }

    pub fn commit(&mut self, commit: &mut be_sdk_api::LayoutCommit) {
        self.host.refuse_owed_drop();
        commit.sizes.extend(self.view_sizes());
        commit.reports.extend(self.frame_reports());
        commit.windows.extend(self.windows());
        commit.children.extend(self.children());
        commit.window_requests.append(&mut self.asks);
        if !self.opening() {
            commit
                .docks
                .extend(self.host.take_dock_messages(self.instance));
        }
        self.retain_child_statuses();
    }

    /// Brings what the editor says of itself up to date with what it is asked for: its size, and
    /// what it makes of its artifact. Answers whether it has yet to send that.
    fn restate(&mut self) -> bool {
        let intrinsic = self.editor.intrinsic_size();
        self.host.say(|said| said.intrinsic = intrinsic);
        if let Some(artifact) = &self.artifact {
            if self.host.said().artifact.is_none() {
                let described = match self.editor.describe_artifact(&artifact.data) {
                    Ok(summary) => ArtifactDescription::Described(summary),
                    Err(error) => ArtifactDescription::Unreadable(error),
                };
                self.host.say(|said| said.artifact = Some(described));
            }
            let failure = self.editor.artifact_failure();
            self.host.say(|said| said.artifact_failure = failure);
        }
        self.stopped_presenting || self.sent.as_ref() != Some(&*self.host.said())
    }

    /// Whether it has yet to say its first word, which waits for its content: its placer shows
    /// what it says of itself (its menu, its docks) with the editor itself, not ahead of it.
    fn opening(&self) -> bool {
        self.sent.is_none() && self.host.awaits_content()
    }

    /// Whether it says something of itself or of a view that it has yet to send.
    pub(crate) fn owes_report(&mut self) -> bool {
        if self.opening() {
            return false;
        }
        self.restated |= self.host.take_menus_changed();
        self.restated || self.restate()
    }

    /// Adds to `commit` what it says of itself and of its views, where it differs from what it
    /// last sent.
    pub fn report_states(&mut self, commit: &mut be_sdk_api::LayoutCommit) {
        if self.opening() {
            return;
        }
        let instance = self.instance;
        if self.restate() {
            let state = self.host.said().clone();
            if std::mem::take(&mut self.stopped_presenting) && state.presents {
                // It asks for the full screen anew: its host hears that it ended the last first.
                commit.editors.push(EditorReport {
                    instance,
                    opened: self.sent.is_none(),
                    state: EditorState {
                        presents: false,
                        ..state.clone()
                    },
                });
                self.sent = Some(state.clone());
            }
            commit.editors.push(EditorReport {
                instance,
                opened: self.sent.is_none(),
                state: state.clone(),
            });
            self.sent = Some(state);
        }
        self.restated |= self.host.take_menus_changed();
        if !std::mem::take(&mut self.restated) {
            return;
        }
        let said = self.view_states();
        for (view, state) in &said {
            if self.sent_views.get(view) != Some(state) {
                commit.views.push(ViewReport {
                    instance,
                    view: *view,
                    state: state.clone(),
                });
            }
        }
        for view in self.sent_views.keys() {
            if !said.contains_key(view) {
                commit.views.push(ViewReport {
                    instance,
                    view: *view,
                    state: be_sdk_api::ViewState::default(),
                });
            }
        }
        self.sent_views = said;
    }

    /// What each view that says anything says: the actions it described, those its menu names
    /// that it did not (a view given no screen describes none), and its menu.
    fn view_states(&self) -> std::collections::BTreeMap<ViewId, be_sdk_api::ViewState> {
        let mut said = self.host.menus().clone();
        for (view, state) in &self.views {
            if state.actions.is_empty() {
                continue;
            }
            let said = said.entry(*view).or_default();
            let named = std::mem::replace(&mut said.actions, state.actions.clone());
            let listed: HashSet<&str> = state
                .actions
                .iter()
                .map(|action| action.id.as_str())
                .collect();
            let unlisted = named
                .into_iter()
                .filter(|action| !listed.contains(action.id.as_str()));
            said.actions.extend(unlisted);
        }
        said
    }

    /// Sends all it has left to say, as it closes.
    pub(crate) fn close(&mut self) {
        self.link.close();
        self.outbound();
    }

    pub fn outbound(&mut self) {
        let instance = self.instance;
        // A host component and an artifact instance are given no frame: each takes in what
        // arrived here instead.
        if self.hosting || self.artifact.is_some() {
            self.editor.pass();
        }
        self.link.exchange(instance, &self.host);
        self.watch_docks();
        crate::asked::asking(Some(instance), || {
            for (group, measurements) in self.host.take_performance() {
                debug::performance(group, measurements).detach();
            }
            for (block, access) in self.host.take_simulated_access() {
                debug::simulate_access(block.into_bytes(), access).detach();
            }
        });
        let mut tell: Vec<ShellMessage> = self.take_told();
        self.report_stopped(&mut tell);
        if let Some(artifact) = &mut self.artifact
            && artifact.regenerating.is_some()
            && let Some(result) = self.editor.poll_artifact()
            && let Some(regenerated) = artifact.regenerating.take()
        {
            regenerated.send(result.map_err(Failure::Failed));
        }
        flush(instance, &mut tell);
        for call in self.host.take_acts() {
            crate::asked::asking(Some(instance), call);
        }
        tell.extend(self.take_told());
        flush(instance, &mut tell);
        for opening in self.host.take_watch_openings() {
            opening(&self.host, instance);
        }
    }

    /// What it told the shell, each command it runs of what it placed with where that is.
    fn take_told(&self) -> Vec<ShellMessage> {
        let mut told = self.host.take_told();
        for message in &mut told {
            if let ShellMessage::RunAction(run) = message {
                run.anchor = match &run.of {
                    ActionOf::Child(child) => self.child_anchor(*child),
                    ActionOf::DockTab(docked) => self.dock_tab_anchor(docked.child, &docked.tab),
                };
            }
        }
        told
    }

    fn windows(&mut self) -> Vec<ScreenWindow> {
        let mut windows = Vec::new();
        for state in self.views.values_mut() {
            let Some(placement) = state.placement else {
                continue;
            };
            if state.reported_window.as_ref() != Some(&state.window) {
                state.reported_window = Some(state.window.clone());
                windows.push(ScreenWindow {
                    screen: placement.screen,
                    window: state.window.clone(),
                });
            }
        }
        windows
    }

    fn watch_docks(&mut self) {
        if self.docks_watched || !self.host.uses_docks() {
            return;
        }
        self.docks_watched = true;
        let instance = self.instance;
        let watch = crate::asked::asking(Some(instance), be_sdk_api::DockWatch::new);
        let host = self.host.clone();
        spawn(async move {
            while let Ok(updates) = watch.next().await {
                host.receive_dock_updates(updates);
            }
        });
    }

    fn report_stopped(&mut self, tell: &mut Vec<ShellMessage>) {
        for (view, state) in &mut self.views {
            if let Some(stopped) = &state.stopped
                && !std::mem::replace(&mut state.reported_stopped, true)
            {
                tell.push(ShellMessage::ViewStopped(ViewEnd {
                    view: *view,
                    stopped: stopped.clone(),
                }));
            }
        }
    }

    fn frame_reports(&mut self) -> Vec<FrameReport> {
        let mut reports = Vec::new();
        let mut views: Vec<_> = self.views.iter_mut().collect();
        views.sort_by_key(|(view, _)| **view);
        for (_, state) in views {
            let Some(report) = &state.report else {
                continue;
            };
            if state.reported_frame.as_ref() == Some(report) && state.tree.is_none() {
                continue;
            }
            state.reported_frame = Some(report.clone());
            let mut report = report.clone();
            if let Some(description) = &mut report.description {
                description.tree = state.tree.take().as_ref().map(Into::into);
                description.kept = state.kept.drain().map(|(_, kept)| kept).collect();
            }
            reports.push(report);
        }
        reports
    }

    fn view_sizes(&mut self) -> Vec<ViewSize> {
        let card = self.host.card();
        let mut sizes = Vec::new();
        for state in self.views.values_mut() {
            let (Some(placement), Some(used)) = (state.placement, state.used) else {
                continue;
            };
            if state.reported.replace((used, card)) == Some((used, card)) {
                continue;
            }
            sizes.push(ViewSize {
                screen: placement.screen,
                logical: Vec2 {
                    x: used.x,
                    y: used.y,
                },
                card,
            });
        }
        sizes
    }

    fn fitted(&mut self, view: ViewId, fitted: Vec2) {
        let Some(state) = self.views.get_mut(&view) else {
            return;
        };
        let raster = state.metrics.as_ref().map_or(1.0, |metrics| metrics.raster);
        let raster = match raster.is_finite() && raster > 0.0 {
            true => raster,
            false => 1.0,
        };
        let (width, height) = crate::app::fitted_pixels(fitted, raster);
        state.used = Some(vec2(width as f32 / raster, height as f32 / raster));
    }

    fn used(&mut self, view: ViewId, content: Rect) {
        let Some(state) = self.views.get_mut(&view) else {
            return;
        };
        let used = content.max.to_vec2().max(Vec2::ZERO);
        state.used = Some(vec2(used.x.round(), used.y.round()));
    }

    pub(crate) fn child_details(&self, child: ChildId) {
        self.host.push_child_details(child);
    }

    pub fn child_focused(&self, child: ChildId) {
        self.host.push_child_focus(child);
    }

    pub(crate) fn child_grabbed(&self, grab: be_sdk_api::shell_types::ChildGrab) {
        self.host.push_child_grab(grab);
    }

    pub(crate) fn set_child_statuses(&self, statuses: Vec<ChildStatus>) {
        self.host.set_child_statuses(statuses);
    }

    fn children(&mut self) -> Vec<ChildPlacements> {
        let instance = self.instance;
        // A child's block is made before it is placed (`child-placements.after`).
        crate::link::send_graph(Some(instance), &self.host);
        let mut messages = Vec::new();
        for (view, state) in &mut self.views {
            let current = bounded(&state.children, &state.occluders);
            if state.reported_children.as_ref() == Some(&current) {
                continue;
            }
            state.reported_children = Some(current.clone());
            let (children, occluders) = current;
            messages.push(ChildPlacements {
                instance,
                view: *view,
                after: crate::asked::last_made(instance),
                children,
                occluders,
            });
        }
        messages
    }

    fn retain_child_statuses(&self) {
        let live: HashSet<ChildId> = self
            .views
            .values()
            .flat_map(|state| state.children.iter().map(|child| child.child))
            .collect();
        self.host.retain_child_statuses(&live);
    }

    fn scale_factor(&self, view: ViewId) -> f32 {
        self.placement(view)
            .map_or(1.0, |placement| placement.scale_factor())
    }

    fn raster(&self, view: ViewId) -> f32 {
        self.placement(view)
            .map_or(1.0, |placement| placement.raster())
    }

    fn placement(&self, view: ViewId) -> Option<&ScreenPlacement> {
        self.views
            .get(&view)
            .and_then(|state| state.placement.as_ref())
    }

    fn metrics(&self, view: ViewId) -> Option<&ViewportMetrics> {
        let state = self.views.get(&view)?;
        state.placement.as_ref()?;
        state.metrics.as_ref()
    }

    fn rect(&self, view: ViewId) -> Rect {
        self.metrics(view).map_or(Rect::ZERO, |metrics| {
            Rect::from_min_size(Pos2::ZERO, metrics.logical)
        })
    }

    fn visible(&self, view: ViewId) -> Vec2 {
        self.metrics(view).map_or(Vec2::ZERO, |metrics| {
            vec2(metrics.visible.x, metrics.visible.y)
        })
    }

    fn context(&self, view: ViewId) -> ShownView {
        let state = self.views.get(&view);
        let shown = self.view(view);
        ShownView {
            instance: self.instance,
            view: shown,
            block: self.own_block,
            rect: self.rect(view),
            visible: self.visible(view),
            scale_factor: self.scale_factor(view),
            raster: self.raster(view),
            pixels: self
                .placement(view)
                .map_or([0, 0], |placement| [placement.width, placement.height]),
            age: state.map_or(0, |state| state.age),
            spec: self
                .views
                .get(&view)
                .and_then(|state| state.frame)
                .unwrap_or_default(),
            describe: state
                .filter(|_| shown.placement.reports() && crate::screens::describing())
                .map(|state| (state.epoch << 32) ^ crate::screens::described()),
            hidden: self.shown.hidden,
            windows: state.is_some_and(|state| state.windows),
            fit: state.is_some_and(|state| state.fit),
            docked: state.is_some_and(|state| state.docked),
            host_place: state.and_then(|state| state.host_place.clone()),
            anchor_space: state.and_then(|state| state.anchor_space),
            origin: state.and_then(|state| state.origin),
        }
    }

    pub fn run(&mut self, view: ViewId, age: u32) -> Frame {
        self.frame(&[(view, age)]).pop().unwrap_or_default()
    }

    pub fn frame(&mut self, views: &[(ViewId, u32)]) -> Vec<Frame> {
        crate::clock::step(FRAME_STEP);
        let begun: Vec<ShownView> = views
            .iter()
            .map(|(view, age)| self.begin(*view, *age))
            .collect();
        let module = self.module.clone();
        let mut frames = module
            .with_handler(|handler| handler.frame(&begun))
            .unwrap_or_default();
        frames.resize_with(begun.len(), Frame::default);
        begun
            .iter()
            .zip(frames)
            .map(|(view, frame)| self.finish(view.view.id, frame))
            .collect()
    }

    pub fn begin(&mut self, view: ViewId, age: u32) -> ShownView {
        self.open(view);
        if let Some(state) = self.views.get_mut(&view) {
            state.age = age;
        }
        let context = self.context(view);
        if !context.view.is_anchored() {
            self.host.begin_view(view);
        }
        let framed = self
            .views
            .get(&view)
            .is_some_and(|state| state.frame.is_some());
        let frames = match context.view.placement {
            ViewPlacement::Parent(ParentView::Main) => !context.docked,
            ViewPlacement::Dock => framed,
            _ => false,
        };
        if frames {
            self.host
                .set_chrome_shown(context.spec.chrome == FrameChrome::Drawn);
        }
        if frames {
            self.host.set_frame_anchor(context.spec.anchor);
        }
        if view.is_main() {
            self.host.set_placed_content(context.spec.content);
        }
        context
    }

    pub fn finish(&mut self, view: ViewId, mut frame: Frame) -> Frame {
        let host = self.rect(view);
        if let Some(state) = self.views.get_mut(&view)
            && state.stopped.is_none()
        {
            state.stopped = frame.stopped.take();
        }

        self.asks.append(&mut frame.asks);
        if let Some(delay) = self.host.take_frame_request(view) {
            frame.repaint_after = Some(frame.repaint_after.map_or(delay, |held| held.min(delay)));
        }
        let (mut placed, mut occluders) = self.host.end_view(view);
        if let Some(anchored) = self.views.get(&view).and_then(|state| state.anchored) {
            let from = anchored.rect.min.to_vec2();
            for child in &mut placed {
                child.rect = child.rect.translate(-from);
                child.clip = child.clip.translate(-from);
            }
            for occluder in &mut occluders {
                occluder.rect = occluder.rect.translate(-from);
            }
        }
        let screen = self.placement(view).map(|placement| placement.screen);
        let content = frame.content.unwrap_or(host);
        match frame.fitted {
            Some(fitted) => self.fitted(view, fitted),
            None => self.used(view, content),
        }
        let reported_content = self
            .host
            .take_content(view)
            .map(|reported| reported.intersect(content))
            .filter(|reported| reported.is_positive());
        let reported_content = match self.views.get(&view) {
            Some(state) if holds_content_anyway(state) => Some(reported_content.unwrap_or(content)),
            _ => reported_content,
        };
        if let (Some(actions), Some(state)) = (frame.actions.take(), self.views.get_mut(&view)) {
            state.actions = actions;
            self.restated = true;
        }
        if let (Some(state), Some(screen)) = (self.views.get_mut(&view), screen) {
            state.children = placed;
            state.occluders = occluders;
            state.window = frame.window.clone();
            let reports = state
                .view_placement
                .unwrap_or(ViewPlacement::Parent(ParentView::Main))
                .reports();
            match frame.description.as_mut() {
                Some(description) => {
                    if let Some(tree) = description.tree.take() {
                        let kept = std::mem::take(&mut description.kept);
                        merge_tree(&mut state.tree, &mut state.kept, tree, kept);
                    }
                }
                None => {
                    state.tree = None;
                    state.kept.clear();
                }
            }
            state.report = reports.then(|| FrameReport {
                screen,
                content: reported_content
                    .map(|reported| be_sdk_api::Insets::between(host, reported)),
                painted: frame.painted.clone(),
                floating: frame.floating.clone(),
                floating_painted: frame.floating_painted.clone(),
                marks: frame.marks.clone(),
                marks_painted: frame.marks_painted.clone(),
                scrims: frame.scrims.clone(),
                drawing: frame.drawing.clone(),
                claims: frame
                    .claims
                    .iter()
                    .map(|claim| be_sdk_api::PressClaim {
                        modifiers: claim.modifiers,
                        rect: claim.rect,
                    })
                    .collect(),
                description: frame.description.as_ref().map(|_| {
                    be_sdk_api::accessibility::Description {
                        tree: None,
                        kept: Vec::new(),
                    }
                }),
                anchored: state.anchored,
                work_area: frame
                    .work_area
                    .map(|area| be_sdk_api::Insets::between(host, area)),
                laid_view: self
                    .host
                    .view()
                    .zip(self.host.view_scale())
                    .map(|(view, scale)| be_sdk_api::ViewFrame { view, scale }),
                backdrop: frame.backdrop,
            });
        }
        frame
    }

    pub(crate) fn set_anchored(&mut self, view: ViewId, anchored: Option<AnchoredPlacement>) {
        if let Some(state) = self.views.get_mut(&view) {
            state.anchored = anchored;
        }
    }

    pub(crate) fn close_anchored(&mut self, view: ViewId) {
        self.host.end_view(view);
    }

    fn id(&self, view: ViewId) -> ViewRef {
        ViewRef {
            instance: self.instance,
            view,
        }
    }

    pub(crate) fn painting(&mut self, view: ViewId) -> Option<beui_paint_format::Painting> {
        let id = self.id(view);
        self.module.with_handler(|handler| handler.painting(id))?
    }

    pub(crate) fn overflows(&mut self, view: ViewId) -> Vec<String> {
        let id = self.id(view);
        self.module
            .with_handler(|handler| handler.overflows(id))
            .unwrap_or_default()
    }

    #[cfg(target_arch = "wasm32")]
    pub fn paint(
        &mut self,
        view: ViewId,
        target: &PaintTarget<'_>,
    ) -> Vec<be_sdk_api::SurfaceRect> {
        let id = self.id(view);
        self.module
            .with_handler(|handler| handler.paint(id, target))
            .unwrap_or_default()
    }

    pub(crate) fn dismiss_anchored(&mut self, view: ViewId, anchored: &[ViewId]) {
        self.open(view);
        let context = self.context(view);
        self.module
            .with_handler(|handler| handler.dismiss_anchored(&context, anchored));
    }

    pub(crate) fn input(&mut self, view: ViewId, event: &TimedInput, over: Option<ViewRef>) {
        self.open(view);
        let context = self.context(view);
        self.module
            .with_handler(|handler| handler.input(&context, event, over));
    }

    pub(crate) fn node_action(&mut self, view: ViewId, request: ActionRequest) {
        self.open(view);
        let context = self.context(view);
        self.module
            .with_handler(|handler| handler.node_action(&context, request));
    }

    /// Runs the action `id` of its view `view`, picked from a menu at `anchor` if from one.
    pub fn run_action(&mut self, view: ViewId, id: String, anchor: Option<Rect>) {
        let menued = self
            .host
            .menus()
            .get(&view)
            .is_some_and(|said| MenuEntry::action(&said.menu, &id).is_some());
        if menued {
            return self.pick_menu(view, id, anchor);
        }
        // Its app stopped showing the view since the host listed it.
        if !self.views.contains_key(&view) {
            return;
        }
        self.open(view);
        let context = self.context(view);
        self.module
            .with_handler(|handler| handler.run_action(&context, &id));
    }

    pub fn report(&self, view: ViewId) -> Option<&FrameReport> {
        self.views
            .get(&view)
            .and_then(|state| state.report.as_ref())
    }

    pub fn placed_children(&self, view: ViewId) -> &[ChildPlacement] {
        self.views
            .get(&view)
            .map_or(&[], |state| state.children.as_slice())
    }

    pub fn occluders(&self, view: ViewId) -> &[Occluder] {
        self.views
            .get(&view)
            .map_or(&[], |state| state.occluders.as_slice())
    }

    pub fn host(&self) -> &EditorHost {
        &self.host
    }
}

fn bounded(
    children: &[ChildPlacement],
    occluders: &[Occluder],
) -> (Vec<ChildPlacement>, Vec<Occluder>) {
    let kept = children.len().min(MAX_CHILDREN);
    (
        children[..kept].to_vec(),
        occluders
            .iter()
            .take(MAX_COLLECTION_ITEMS)
            .map(|occluder| Occluder {
                after: occluder.after.min(kept as u32),
                rect: occluder.rect,
            })
            .collect(),
    )
}

/// Merges `update`, whose nodes in `update_kept` leave out what the host holds of them, into
/// what the view has yet to report. Over a node not reported yet, what it leaves out is taken
/// from that one, which the host has not had: its children, or its value with the edits made,
/// unless that one left it out too, when the edits add to its own.
fn merge_tree(
    held: &mut Option<TreeUpdate>,
    kept: &mut HashMap<NodeId, be_sdk_api::accessibility::KeptNode>,
    mut update: TreeUpdate,
    update_kept: Vec<be_sdk_api::accessibility::KeptNode>,
) {
    let mut update_kept: HashMap<NodeId, be_sdk_api::accessibility::KeptNode> = update_kept
        .into_iter()
        .map(|kept| (NodeId(kept.node), kept))
        .collect();
    for (id, node) in &mut update.nodes {
        let Some(mut now) = update_kept.remove(id) else {
            kept.remove(id);
            continue;
        };
        let earlier = held
            .as_ref()
            .and_then(|held| held.nodes.iter().find(|(held_id, _)| held_id == id))
            .map(|(_, earlier)| earlier);
        if let Some(earlier) = earlier {
            let before = kept.get(id);
            if now.children {
                node.set_children(earlier.children().to_vec());
                now.children = before.is_some_and(|before| before.children);
            }
            if let Some(splices) = now.value.take() {
                now.value = match before.and_then(|before| before.value.clone()) {
                    Some(mut earlier_splices) => {
                        earlier_splices.extend(splices);
                        Some(earlier_splices)
                    }
                    None => {
                        let mut value = earlier.value().unwrap_or_default().to_owned();
                        for splice in &splices {
                            value = splice.apply(&value).unwrap_or(value);
                        }
                        node.set_value(value);
                        None
                    }
                };
            }
        }
        match now.children || now.value.is_some() {
            true => kept.insert(*id, now),
            false => kept.remove(id),
        };
    }
    let Some(held) = held else {
        *held = Some(update);
        return;
    };
    let replaced: HashSet<NodeId> = update.nodes.iter().map(|(id, _)| *id).collect();
    held.nodes.retain(|(id, _)| !replaced.contains(id));
    held.nodes.extend(update.nodes);
    if update.tree.is_some() {
        held.tree = update.tree;
    }
    held.focus = update.focus;
}

/// Sends what the editor told the shell, in order.
fn flush(instance: EditorInstanceId, tell: &mut Vec<ShellMessage>) {
    if !tell.is_empty() {
        shell::tell(instance, std::mem::take(tell)).detach();
    }
}

#[cfg(test)]
mod tests;
