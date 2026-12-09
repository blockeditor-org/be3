use be_block_content::presence::{PresenceKind, UserActive, pick_free_color};
use be_lib_geometry::{Pos2, Rect, Vec2, vec2};
use be_lib_stable_hash::{HashMap, HashSet};
use be_sdk_api::WebViewCommand;
use be_sdk_api::accesskit::{ActionRequest, NodeId, TreeUpdate};
use be_sdk_api::debug::debug::guest as debug;
use be_sdk_api::ops::guest::{Sender, spawn};
use be_sdk_api::shell::guest as shell;
use be_sdk_api::shell_types::{MenuSet, ShellMessage, ViewEnd};
use be_sdk_api::{
    AnchorSpace, AnchoredPlacement, ArtifactDescription, ChildContent, ChildId, ChildPlacement,
    ChildPlacements, ChildStatus, DockMessage, DockTabPath, EditorInstanceId, Failure, FrameChrome,
    FrameReport, HostView, MAX_CHILDREN, MAX_COLLECTION_ITEMS, MenuEntry, Occluder, ParentView,
    ScreenPlacement, ScreenRequest, ScreenWindow, TimedInput, View, ViewId, ViewPlacement,
    ViewSize, ViewportMetrics, WebViewId,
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
use crate::{EditorHost, Module, Waker, host::Dragged};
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
    dragged: Option<(ViewId, Dragged)>,
    intrinsic: Option<Vec2>,
    artifact: Option<ArtifactState>,
    sent_menus: std::collections::BTreeMap<ViewId, Vec<MenuEntry>>,
    sent_card: bool,
    audio_watched: bool,
    docks_watched: bool,
    web_views: HashMap<WebViewId, Rc<shell::WebView>>,
    link: crate::link::Link,
    asks: Vec<be_sdk_api::WindowRequest>,
}

struct ArtifactState {
    data: Vec<u8>,
    draft: Vec<u8>,
    described: Option<Vec<u8>>,
    edited: bool,
    regenerating: Option<Sender<Result<(), Failure>>>,
    /// The failure last told the host (`artifact-failed`).
    failure: Option<String>,
}

impl ArtifactState {
    fn new(data: Vec<u8>) -> Self {
        Self {
            draft: data.clone(),
            data,
            described: None,
            edited: false,
            regenerating: None,
            failure: None,
        }
    }

    fn settings(&mut self, data: Vec<u8>) {
        self.draft.clone_from(&data);
        self.data = data;
        self.edited = false;
    }
}

type ReportedChildren = (Vec<ChildPlacement>, Vec<Occluder>);

#[derive(Default)]
struct ViewState {
    placement: Option<ScreenPlacement>,
    metrics: Option<ViewportMetrics>,
    frame: Option<be_sdk_api::FrameSpec>,
    used: Option<Vec2>,
    reported: Option<Vec2>,
    report: Option<FrameReport>,
    reported_frame: Option<FrameReport>,
    tree: Option<TreeUpdate>,
    /// What nodes of `tree` leave out, which the host holds (`Description::kept`).
    kept: HashMap<NodeId, be_sdk_api::accessibility::KeptNode>,
    /// Actions the view described that the host has yet to hear (`frame-report.actions`).
    actions: Option<Vec<be_sdk_api::DescribedAction>>,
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
        host.tell_focus();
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
            dragged: None,
            intrinsic: None,
            artifact: None,
            sent_menus: std::collections::BTreeMap::new(),
            sent_card: false,
            audio_watched: false,
            docks_watched: false,
            web_views: HashMap::default(),
            link: crate::link::Link::default(),
            asks: Vec::new(),
        }
    }

    pub fn pick_menu(&self, view: ViewId, id: String, anchor: Option<Rect>) {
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

    /// Hands the host where each placed child is, so a pick from a child's menu
    /// carries its anchor when the editor makes it.
    fn share_child_anchors(&self) {
        let mut anchors = HashMap::default();
        for (view, state) in &self.views {
            for placed in &state.children {
                if let Some(anchor) = self.host_anchor(*view, placed.anchor) {
                    anchors.entry(placed.child).or_insert(anchor);
                }
            }
        }
        self.host.set_child_anchors(anchors);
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

    pub(crate) fn set_editable(&self, editable: bool) {
        self.host.set_editable(editable);
    }

    pub(crate) fn set_host_palette(&self, host_palette: bool) {
        self.host.set_host_palette(host_palette);
    }

    pub(crate) fn set_focused_block(&self, focused: crate::host::FocusedBlock) {
        self.host.set_focused_block(focused);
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

    pub(crate) fn set_hosting(&self, hosting: be_sdk_api::blocks::HostingHere) {
        self.host.set_hosting(hosting);
    }

    pub(crate) fn show_dialog(&self, block_id: Uuid, dialog: be_sdk_api::ShellDialog) {
        self.host.show_dialog(block_id, dialog);
    }

    pub(crate) fn set_view(&self, view: Rect, scale: f32) {
        self.host.set_view(view, scale);
    }

    pub(crate) fn resized(&mut self, size: Vec2) {
        self.editor.resized(size);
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
                    .filter_map(|peer| serde_json::from_slice::<UserActive>(&peer.value).ok())
                    .map(|user| user.color);
                let color = pick_free_color(used);
                serde_json::to_vec(&UserActive { color }).unwrap_or_default()
            });
            self.host.show_presence(None, UserActive::ID, value);
        }
        self.editor.presence_visible(visible);
    }

    pub(crate) fn render_clip(
        &self,
        serial: u64,
        format: &str,
        rendered: Sender<Option<be_sdk_api::clipboard::ClipBody>>,
    ) {
        self.host
            .render_clip(serial, format, Box::new(move |data| rendered.send(data)));
    }

    pub(crate) fn set_presenting(&self, presenting: bool) {
        self.host.set_presenting(presenting);
    }

    pub(crate) fn set_drag(&mut self, dragged: Option<(ViewId, Dragged)>) {
        self.dragged = dragged;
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
        self.host.set_editable(true);
        self.host.set_picker(picker);
        self.editor.connect(Uuid::nil());
    }

    pub(crate) fn connect_rename(&mut self, rename: crate::host::RenameRequest) {
        self.host.set_editable(true);
        self.host.set_renaming(rename);
        self.editor.connect(Uuid::nil());
    }

    pub(crate) fn connect_export(&mut self, export: crate::host::ExportDialogRequest) {
        self.host.set_editable(true);
        self.editor.connect_export(export);
    }

    pub(crate) fn connect_creation(&mut self, template: String) {
        self.host.set_editable(true);
        self.editor.connect_creation(template);
    }

    pub(crate) fn connect_artifact(&mut self, artifact: crate::Artifact, data: Vec<u8>) {
        self.host.set_editable(true);
        self.editor.connect_artifact(artifact, &data);
        self.artifact = Some(ArtifactState::new(data));
    }

    pub(crate) fn artifact_settings(&mut self, data: Vec<u8>) {
        if let Some(artifact) = &mut self.artifact {
            artifact.settings(data);
        }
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
        self.views
            .retain(|view, _| placements.iter().any(|it| it.view == *view));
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
        self.share_child_anchors();
    }

    pub fn commit(&mut self, commit: &mut be_sdk_api::LayoutCommit) {
        commit.sizes.extend(self.view_sizes());
        commit.reports.extend(self.frame_reports());
        commit.windows.extend(self.windows());
        commit.children.extend(self.children());
        commit.window_requests.append(&mut self.asks);
        let mut docks = self.host.take_dock_messages(self.instance);
        for message in &mut docks {
            if let DockMessage::Pick(pick) = message {
                pick.anchor = self.dock_tab_anchor(pick.child.child, &pick.tab);
            }
        }
        commit.docks.extend(docks);
        self.retain_child_statuses();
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
        if self.host.plays_audio() {
            // Opened before the first command is sent, so its status is not missed.
            self.watch_audio();
        }
        let mut tell: Vec<ShellMessage> = self.host.take_told();
        self.report_stopped(&mut tell);
        let intrinsic = self.editor.intrinsic_size();
        if intrinsic != self.intrinsic {
            self.intrinsic = intrinsic;
            tell.push(ShellMessage::IntrinsicSize(intrinsic.map(|size| Vec2 {
                x: size.x,
                y: size.y,
            })));
        }
        if let Some(artifact) = &mut self.artifact {
            if artifact.described.as_deref() != Some(artifact.data.as_slice()) {
                artifact.described = Some(artifact.data.clone());
                let description = match self.editor.describe_artifact(&artifact.data) {
                    Ok(summary) => ArtifactDescription::Described(summary),
                    Err(error) => ArtifactDescription::Unreadable(error),
                };
                tell.push(ShellMessage::ArtifactDescribed(description));
            }
            if artifact.edited {
                artifact.edited = false;
                tell.push(ShellMessage::ArtifactEdited(artifact.draft.clone()));
            }
            let failure = self.editor.artifact_failure();
            if artifact.failure != failure {
                artifact.failure.clone_from(&failure);
                tell.push(ShellMessage::ArtifactFailed(failure));
            }
            if artifact.regenerating.is_some()
                && let Some(result) = self.editor.poll_artifact()
                && let Some(regenerated) = artifact.regenerating.take()
            {
                regenerated.send(result.map_err(Failure::Failed));
            }
        }
        let menus = self.host.menus();
        if self.sent_menus != menus {
            for (view, menu) in &menus {
                if self.sent_menus.get(view) != Some(menu) {
                    tell.push(ShellMessage::Menu(MenuSet {
                        view: *view,
                        items: MenuEntry::flatten(menu),
                    }));
                }
            }
            for view in self.sent_menus.keys() {
                if !menus.contains_key(view) {
                    tell.push(ShellMessage::Menu(MenuSet {
                        view: *view,
                        items: Vec::new(),
                    }));
                }
            }
            self.sent_menus = menus;
        }
        let card = self.host.card();
        if self.sent_card != card {
            tell.push(ShellMessage::ShowCard(card));
            self.sent_card = card;
        }
        flush(instance, &mut tell);
        for call in self.host.take_acts() {
            crate::asked::asking(Some(instance), call);
        }
        tell.extend(self.host.take_told());
        if self.host.plays_audio() {
            self.watch_audio();
        }
        for (web_view, command) in self.host.take_web_view_commands() {
            self.command_web_view(web_view, command);
        }
        flush(instance, &mut tell);
        for opening in self.host.take_watch_openings() {
            opening(&self.host, instance);
        }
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

    fn watch_audio(&mut self) {
        if std::mem::replace(&mut self.audio_watched, true) {
            return;
        }
        let instance = self.instance;
        let watch = crate::asked::asking(Some(instance), || shell::AudioStatusWatch::new(instance));
        let host = self.host.clone();
        spawn(async move {
            while let Ok(status) = watch.next().await {
                host.set_audio(status);
            }
        });
    }

    fn watch_docks(&mut self) {
        if self.docks_watched || !self.host.uses_docks() {
            return;
        }
        self.docks_watched = true;
        let instance = self.instance;
        let watch = crate::asked::asking(Some(instance), || be_sdk_api::DockWatch::new(instance));
        let host = self.host.clone();
        spawn(async move {
            while let Ok(updates) = watch.next().await {
                host.receive_dock_updates(updates);
            }
        });
    }

    fn command_web_view(&mut self, web_view: WebViewId, command: WebViewCommand) {
        match command {
            WebViewCommand::Open(url) => {
                let instance = self.instance;
                let shown = Rc::new(crate::asked::asking(Some(instance), || {
                    shell::WebView::new(instance, web_view, url)
                }));
                let watched = Rc::downgrade(&shown);
                let host = self.host.clone();
                spawn(async move {
                    while let Some(shown) = watched.upgrade() {
                        let next = shown.next_events();
                        drop(shown);
                        let Ok(events) = next.await else {
                            break;
                        };
                        for event in events {
                            host.push_web_view_event(web_view, event);
                        }
                    }
                });
                self.web_views.insert(web_view, shown);
            }
            WebViewCommand::Load(url) => {
                if let Some(shown) = self.web_views.get(&web_view) {
                    shown.load(url).detach();
                }
            }
            WebViewCommand::Reload => {
                if let Some(shown) = self.web_views.get(&web_view) {
                    shown.reload().detach();
                }
            }
            WebViewCommand::FocusHost => {
                if let Some(shown) = self.web_views.get(&web_view) {
                    shown.focus_host().detach();
                }
            }
            WebViewCommand::Close => {
                self.web_views.remove(&web_view);
            }
        }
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
            if state.reported_frame.as_ref() == Some(report)
                && state.tree.is_none()
                && state.actions.is_none()
            {
                continue;
            }
            state.reported_frame = Some(report.clone());
            let mut report = report.clone();
            report.actions = state.actions.take();
            if let Some(description) = &mut report.description {
                description.tree = state.tree.take().as_ref().map(Into::into);
                description.kept = state.kept.drain().map(|(_, kept)| kept).collect();
            }
            reports.push(report);
        }
        reports
    }

    fn view_sizes(&mut self) -> Vec<ViewSize> {
        let mut sizes = Vec::new();
        for state in self.views.values_mut() {
            let (Some(placement), Some(used)) = (state.placement, state.used) else {
                continue;
            };
            if state.reported == Some(used) {
                continue;
            }
            state.reported = Some(used);
            sizes.push(ViewSize {
                screen: placement.screen,
                logical: Vec2 {
                    x: used.x,
                    y: used.y,
                },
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

    pub(crate) fn set_child_statuses(&self, statuses: Vec<ChildStatus>) {
        self.host.set_child_statuses(statuses);
    }

    fn children(&mut self) -> Vec<ChildPlacements> {
        let instance = self.instance;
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
            seen: crate::screens::seen(),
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
        let dragged = self
            .dragged
            .as_ref()
            .and_then(|(over, dragged)| (*over == view).then(|| dragged.clone()));
        self.host.set_drag(view, dragged);
        if view == ViewId::ARTIFACT_SETTINGS {
            let draft = self.artifact.as_ref().map(|artifact| crate::SettingsDraft {
                saved: artifact.data.clone(),
                draft: artifact.draft.clone(),
            });
            self.host.open_settings_draft(draft);
        }
        context
    }

    pub fn finish(&mut self, view: ViewId, mut frame: Frame) -> Frame {
        let host = self.rect(view);
        let draft = match view {
            ViewId::ARTIFACT_SETTINGS => self.host.close_settings_draft(),
            _ => None,
        };
        let delivered_drop = self
            .dragged
            .as_ref()
            .is_some_and(|(over, dragged)| *over == view && dragged.dropped());
        if let Some(state) = self.views.get_mut(&view)
            && state.stopped.is_none()
        {
            state.stopped = frame.stopped.take();
        }

        self.asks.append(&mut frame.asks);
        if let Some(delay) = self.host.take_frame_request(view) {
            frame.repaint_after = Some(frame.repaint_after.map_or(delay, |held| held.min(delay)));
        }
        if let (Some(artifact), Some(draft)) = (self.artifact.as_mut(), draft) {
            artifact.edited |= artifact.draft != draft;
            artifact.draft = draft;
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
        self.host.set_drag(view, None);
        if delivered_drop {
            self.dragged = None;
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
            state.actions = Some(actions);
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
                actions: None,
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
        self.share_child_anchors();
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

    pub(crate) fn run_action(&mut self, view: ViewId, id: &str) {
        self.open(view);
        let context = self.context(view);
        self.module
            .with_handler(|handler| handler.run_action(&context, id));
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
