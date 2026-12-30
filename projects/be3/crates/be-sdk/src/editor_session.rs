use be_block_content::presence::{PresenceKind, UserActive};
use be_lib_geometry::{Pos2, Rect, Vec2, vec2};
use be_lib_stable_hash::{HashMap, HashSet};
use be_sdk_api::accesskit::{ActionRequest, NodeId, TreeUpdate};
use be_sdk_api::debug::debug::guest as debug;
use be_sdk_api::ops::guest::Sender;
use be_sdk_api::shell_types::{ActionOf, ShellMessage, SurfaceEvent, ViewEnd};
use be_sdk_api::{
    AnchorSpace, AnchoredPlacement, ChildContent, ChildId, ChildPlacement, ChildPlacements,
    ChildStatus, DockTabPath, EditorContext, EditorInstanceId, EditorReport, EditorShown,
    EditorState, Failure, FrameChrome, FrameReport, HostView, MAX_CHILDREN, MAX_COLLECTION_ITEMS,
    MenuEntry, Occluder, OpeningKind, ParentView, ScreenPlacement, ScreenRequest, ScreenWindow,
    TimedInput, View, ViewEffects, ViewId, ViewPlacement, ViewReport, ViewSize, ViewportMetrics,
};
use be_sdk_ui::BlockCatalog;
use std::{
    any::Any,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};
use uuid::Uuid;

#[cfg(target_arch = "wasm32")]
use crate::app::PaintTarget;
use crate::app::{Frame, Opening, ShownView, ViewHandler};
use crate::editor::OwnedEditor;
use crate::host::Host;
use crate::toolkit::{DragHeard, Toolkit};
use crate::{Artifact, Creation, Editor, Module, ShellRequest};
use be_sdk_api::{Insets, ViewRef};

/// `App::open` and `App::views` of an editor.
pub type Open = Box<dyn FnOnce(Opening) -> Box<dyn Any>>;
pub type Views = Box<dyn Fn(&Module) -> Box<dyn ViewHandler>>;

pub const FRAME_STEP: std::time::Duration = std::time::Duration::from_micros(16_667);

static NEXT_EPOCH: AtomicU64 = AtomicU64::new(1);

pub struct EditorSession {
    /// What opens it, until it hears what as.
    open: Option<Open>,
    /// What it opened, for as long as it is open.
    opened: Option<Box<dyn Any>>,
    /// The editor it opened that with: of no block until then, and for a dialog about none.
    editor: OwnedEditor,
    draws: Views,
    module: Module,
    instance: EditorInstanceId,
    views: HashMap<ViewId, ViewState>,
    host: Host,
    own_block: Option<Uuid>,
    /// Whether the block's others were shown that someone looks at it here (`tell_looking`).
    looking: bool,
    /// It opened as a host component or as an artifact it keeps made: given no frames, so
    /// `outbound` takes its turns instead.
    unseen: bool,
    creation: Option<Creation>,
    artifact: Option<Artifact>,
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
    link: crate::link::Link,
    asks: Vec<be_sdk_api::WindowRequest>,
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
    report: Option<Rc<FrameReport>>,
    reported_frame: Option<Rc<FrameReport>>,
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
    windows: bool,
    fit: bool,
    docked: bool,
    view_placement: Option<ViewPlacement>,
    host_place: Option<String>,
    origin: Option<Pos2>,
    insets: Insets,
    effects: ViewEffects,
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
    pub fn new(instance: EditorInstanceId, host: Host, open: Open, draws: Views) -> Self {
        host.set_instance(instance);
        let module = host.module().unwrap_or_default();
        module.enter(instance, &host);
        Self {
            open: Some(open),
            opened: None,
            editor: OwnedEditor::open(host.clone(), Uuid::nil()),
            draws,
            module,
            instance,
            views: HashMap::default(),
            host,
            own_block: None,
            looking: false,
            unseen: false,
            creation: None,
            artifact: None,
            context: EditorContext::default(),
            shown: EditorShown::default(),
            sent: None,
            sent_views: std::collections::BTreeMap::new(),
            restated: false,
            stopped_presenting: false,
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

    pub(crate) fn set_block_types(&self, catalog: Rc<BlockCatalog>) {
        self.host.set_block_types(catalog);
    }

    pub fn module(&self) -> &Module {
        &self.module
    }

    pub(crate) fn join(&mut self, module: &Module) {
        self.module.leave(self.instance);
        module.enter(self.instance, &self.host);
        self.module = module.clone();
    }

    fn view(&self, id: ViewId) -> View {
        let placement = self.views.get(&id).and_then(|state| state.view_placement);
        match placement {
            Some(placement) => View { id, placement },
            None => View::requested(id).unwrap_or(View::dock(id)),
        }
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

    /// Takes what the host says of the editor now: it hears each part that differs from what it
    /// last heard.
    pub(crate) fn set_context(&mut self, context: EditorContext) {
        let held = std::mem::replace(&mut self.context, context.clone());
        if held.editable != context.editable {
            self.host.set_editable(context.editable);
        }
        if held.focus != context.focus {
            self.host.set_focused(context.focus.unwrap_or_default());
        }
        if held.hosting != context.hosting {
            self.host.set_hosting(context.hosting);
        }
        if let Some(artifact) = &self.artifact {
            artifact.receive(context.artifact);
        }
        if held.presence != context.presence {
            self.presence_visible(context.presence);
        }
    }

    /// Takes how the host shows the editor now: it hears each part that differs from what it
    /// last heard.
    pub(crate) fn set_shown(&mut self, shown: EditorShown) {
        let held = std::mem::replace(&mut self.shown, shown);
        if shown.hidden {
            self.release();
        }
        if let Some(frame) = shown
            .view_frame
            .filter(|_| held.view_frame != shown.view_frame)
        {
            self.host.set_view(frame);
        }
        if held.presenting != shown.presenting {
            self.host.set_presenting(shown.presenting);
        }
        if held.on_canvas != shown.on_canvas {
            self.host.set_on_canvas(shown.on_canvas);
        }
        if held.on_phone != shown.on_phone {
            self.host.set_on_phone(shown.on_phone);
        }
        if let Some(size) = shown.size.filter(|_| held.size != shown.size) {
            self.host.resized(size);
        }
        self.tell_looking();
    }

    /// Whether nothing shows it (`editor-shown.hidden`).
    pub(crate) fn hidden(&self) -> bool {
        self.shown.hidden
    }

    /// Something happened to it where the host shows it.
    pub fn surface_event(&mut self, event: SurfaceEvent) {
        match event {
            SurfaceEvent::Dismiss => self.host.request_dismiss(),
            SurfaceEvent::StopPresenting => {
                self.editor.present(false);
                self.stopped_presenting = true;
            }
            SurfaceEvent::ChildDetails(child) => self.host.push_child_details(child),
            SurfaceEvent::ChildFocused(child) => self.host.push_child_focus(child),
            SurfaceEvent::Docks(updates) => self.host.receive_dock_updates(updates),
            SurfaceEvent::Drag(drag) => self.host.drag_heard(DragHeard::Over(drag)),
            SurfaceEvent::DragEnded { taken } => {
                self.host.drag_heard(DragHeard::Ended { taken });
            }
        }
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
        self.host.request(ShellRequest::Dialog(block_id, dialog));
    }

    pub fn presence_visible(&mut self, visible: bool) {
        self.host.set_visible(visible);
        self.tell_looking();
    }

    /// Shows the block's others whether someone looks at it here (`UserActive`): it has a frame,
    /// so it is neither a preview nor content of another that nobody has entered, and is no tab
    /// behind another.
    fn tell_looking(&mut self) {
        let framed = self.views.values().any(|view| view.frame.is_some());
        let looking = framed && !self.hidden() && self.host.visible() && self.own_block.is_some();
        if std::mem::replace(&mut self.looking, looking) != looking {
            let value = looking.then(|| UserActive.encoded());
            self.host.show_presence(None, UserActive::ID, value);
        }
    }

    /// Opens it as `kind`, of which the host says `context`.
    pub fn open(&mut self, kind: OpeningKind, context: EditorContext) {
        let own = match &kind {
            OpeningKind::Block(open) => Some((open.block_id, open.block_type)),
            OpeningKind::Host(open) => Some((open.block_id, open.block_type)),
            OpeningKind::Join(open) => Some((open.block_id, open.block_type)),
            _ => None,
        };
        if let Some((block, block_type)) = own {
            self.host.set_block_type(block_type);
            self.own_block = Some(block);
            self.link.connect(block, block_type);
        }
        let saved = context.artifact.clone();
        self.set_context(context);
        let host = self.host.clone();
        self.editor = match &kind {
            OpeningKind::Export(open) => OwnedEditor::reading(host.clone(), open.block_id),
            OpeningKind::Artifact(open) | OpeningKind::ArtifactSettings(open) => {
                OwnedEditor::reading(host.clone(), open.source)
            }
            _ => OwnedEditor::open(host.clone(), own.map_or(Uuid::nil(), |(block, _)| block)),
        };
        let editor = *self.editor;
        self.unseen = matches!(kind, OpeningKind::Host(_) | OpeningKind::Artifact(_));
        let opening = match kind {
            OpeningKind::Block(open) => {
                host.set_view_block(open.view_block);
                host.set_page_origin(open.page_origin);
                host.set_host_palette(open.host_palette);
                Opening::Editor(editor)
            }
            OpeningKind::Host(_) => Opening::Host(editor),
            OpeningKind::Join(open) => {
                host.set_page_origin(open.page_origin);
                host.set_host_palette(open.host_palette);
                Opening::Join(editor)
            }
            OpeningKind::Creation(open) => {
                let creation = Creation::new(editor, open.template);
                self.creation = Some(creation.clone());
                Opening::Creation(creation)
            }
            OpeningKind::Picker(open) => {
                host.asked_by_another_app();
                Opening::Picker(editor, open)
            }
            OpeningKind::Rename(open) => {
                host.asked_by_another_app();
                Opening::Rename(editor, open)
            }
            OpeningKind::Artifact(open) => {
                let artifact = Artifact::new(editor, open, saved);
                self.artifact = Some(artifact.clone());
                Opening::Artifact(artifact)
            }
            OpeningKind::ArtifactSettings(open) => {
                let artifact = Artifact::new(editor, open, saved);
                self.artifact = Some(artifact.clone());
                Opening::ArtifactSettings(artifact)
            }
            OpeningKind::Export(open) => {
                host.set_block_type(open.block_type);
                Opening::Export(editor, open.request)
            }
        };
        let open = self.open.take().expect("an editor is opened once");
        self.opened = Some(open(opening));
        if let Some(artifact) = &self.artifact {
            artifact.describe();
        }
    }

    /// Whether nothing shows it, by how it opened: no frame is asked of it.
    pub(crate) fn unseen(&self) -> bool {
        self.unseen
    }

    pub(crate) fn regenerate_artifact(
        &self,
        settings: Vec<u8>,
        regenerated: Sender<Result<(), Failure>>,
    ) {
        match &self.artifact {
            Some(artifact) => artifact.regenerate(settings, regenerated),
            None => regenerated.send(Err(Failure::Unavailable)),
        }
    }

    /// Makes the block it was opened to make, and answers `created` once that is on its way to
    /// the host.
    pub(crate) fn commit_creation(&self, created: Sender<Result<Uuid, Failure>>) {
        let Some(creation) = self.creation.clone() else {
            let why = "this editor is not creating a block".to_owned();
            return created.send(Err(Failure::Failed(why)));
        };
        let (instance, host) = (self.instance, self.host.clone());
        crate::asked::spawn(async move {
            let made = creation.create_block().await;
            crate::link::send_graph(Some(instance), &host);
            created.send(made.map_err(Failure::Failed));
        });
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
            state.insets = request.insets;
            state.effects.clone_from(&request.effects);
            state.anchor_space.clone_from(&request.anchor_space);
        }
        self.tell_looking();
    }

    pub fn commit(&mut self, commit: &mut be_sdk_api::LayoutCommit) {
        self.host.refuse_owed_drop();
        commit.sizes.extend(self.view_sizes());
        commit.reports.extend(self.frame_reports());
        commit.windows.extend(self.windows());
        commit.children.extend(self.children());
        commit.window_requests.append(&mut self.asks);
        self.retain_child_statuses();
    }

    /// Whether what it says of itself is other than it last sent.
    fn restates(&self) -> bool {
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
        self.restated || self.host.owes_docks() || self.restates()
    }

    /// Adds to `commit` what it says of itself and of its views, where it differs from what it
    /// last sent.
    pub fn report_states(&mut self, commit: &mut be_sdk_api::LayoutCommit) {
        if self.opening() {
            return;
        }
        let instance = self.instance;
        let docks = self.host.take_dock_messages(instance);
        commit.docks.extend(docks);
        if self.restates() {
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

    /// Has the next `outbound` send what it holds back (`Editor::set_view_state`).
    pub(crate) fn release(&self) {
        self.host.release_view_state();
    }

    /// Sends all it has left to say, as it closes.
    pub(crate) fn close(&mut self) {
        self.release();
        self.link.close();
        self.outbound();
    }

    pub fn outbound(&mut self) {
        let instance = self.instance;
        if self.unseen {
            Toolkit::of(*self.editor).take_turn();
            self.host.release_view_state();
        }
        self.link.exchange(instance, &self.host);
        crate::asked::asking(Some(instance), || {
            for (group, measurements) in self.host.take_performance() {
                debug::performance(group, measurements).detach();
            }
        });
        let mut tell: Vec<ShellMessage> = self.take_told();
        self.report_stopped(&mut tell);
        if !tell.is_empty() {
            crate::asked::tell(instance, tell);
        }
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
            state.reported_frame = Some(Rc::clone(report));
            let mut report = FrameReport::clone(report);
            report.description =
                state
                    .tree
                    .take()
                    .map(|tree| be_sdk_api::accessibility::Description {
                        tree: (&tree).into(),
                        kept: state.kept.drain().map(|(_, kept)| kept).collect(),
                    });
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
            .map_or(1.0, |placement| placement.scale_factor)
    }

    fn raster(&self, view: ViewId) -> f32 {
        self.placement(view)
            .map_or(1.0, |placement| placement.raster)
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
            editor: *self.editor,
            view: shown,
            block: self.own_block,
            rect: self.rect(view),
            visible: self.visible(view),
            scale_factor: self.scale_factor(view),
            raster: self.raster(view),
            pixels: self
                .placement(view)
                .map_or([0, 0], |placement| [placement.width, placement.height]),
            spec: self
                .views
                .get(&view)
                .and_then(|state| state.frame)
                .unwrap_or_default(),
            describe: state
                .filter(|_| shown.placement.reports())
                .map(|state| state.epoch),
            hidden: self.shown.hidden,
            windows: state.is_some_and(|state| state.windows),
            fit: state.is_some_and(|state| state.fit),
            docked: state.is_some_and(|state| state.docked),
            covered: state.is_some_and(|state| state.docked) && self.host.declares_dock(),
            host_place: state.and_then(|state| state.host_place.clone()),
            anchor_space: state.and_then(|state| state.anchor_space),
            origin: state.and_then(|state| state.origin),
            insets: state.map_or_else(Insets::default, |state| state.insets),
            effects: state.map_or_else(ViewEffects::default, |state| state.effects.clone()),
        }
    }

    pub fn run(&mut self, view: ViewId) -> Frame {
        self.frame(&[view]).pop().unwrap_or_default()
    }

    pub fn frame(&mut self, views: &[ViewId]) -> Vec<Frame> {
        crate::clock::step(FRAME_STEP);
        let begun: Vec<ShownView> = views.iter().map(|view| self.begin(*view)).collect();
        let module = self.module.clone();
        let mut frames = module.frame(|handler| handler.frame(&begun));
        frames.resize_with(begun.len(), Frame::default);
        begun
            .iter()
            .zip(frames)
            .map(|(view, frame)| self.finish(view.view.id, frame))
            .collect()
    }

    pub fn begin(&mut self, view: ViewId) -> ShownView {
        self.module.draw_with(&self.draws);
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
        // One docked whole is in its placer's tab, which has the frame; the views of its own tabs
        // each say theirs.
        let own_tabs = || {
            (self.views.values()).any(|state| {
                state.frame.is_some() && state.view_placement == Some(ViewPlacement::Dock)
            })
        };
        if frames || (view.is_main() && framed && !own_tabs()) {
            self.host.set_frame_anchor(context.spec.anchor);
        }
        if view.is_main() {
            self.host.set_placed_content(context.spec.content);
        }
        context
    }

    /// Has the next `outbound` send the view state it holds back if that is due, and says how long
    /// it is until then if not (`Editor::set_view_state`).
    pub(crate) fn settle_view_state(&self) -> Option<std::time::Duration> {
        if self.hidden() {
            self.release();
        }
        self.host.settle_view_state()
    }

    pub fn finish(&mut self, view: ViewId, mut frame: Frame) -> Frame {
        let host = self.rect(view);
        if let Some(state) = self.views.get_mut(&view)
            && state.stopped.is_none()
        {
            state.stopped = frame.stopped.take();
        }

        // What it shows so far is without its content, and it has yet to say what it has (its menu, its
        // docks).
        frame.loading |= self.opening();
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
            if let Some(description) = frame.description.take() {
                let be_sdk_api::Description { tree, kept } = description;
                merge_tree(&mut state.tree, &mut state.kept, tree, kept);
            }
            state.report = reports.then(|| {
                Rc::new(FrameReport {
                    screen,
                    content: reported_content
                        .map(|reported| be_sdk_api::Insets::between(host, reported)),
                    painted: frame.painted.clone(),
                    floating: frame.floating.clone(),
                    floating_painted: frame.floating_painted.clone(),
                    marks: frame.marks.clone(),
                    marks_painted: frame.marks_painted.clone(),
                    drawing: frame.drawing.clone(),
                    claims: frame.claims.clone(),
                    keeps_focus: frame.keeps_focus.clone(),
                    // Merged above, and taken in as the report is sent (`frame_reports`).
                    description: None,
                    anchored: state.anchored,
                    scrim: frame.scrim,
                    laid_view: self.host.view_frame(),
                    backdrop: frame.backdrop,
                })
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

    pub(crate) fn painting(&self, view: ViewId) -> Option<beui_paint_format::Painting> {
        let id = self.id(view);
        self.module.with_handler(|handler| handler.painting(id))?
    }

    pub(crate) fn overflows(&self, view: ViewId) -> Vec<String> {
        let id = self.id(view);
        self.module
            .with_handler(|handler| handler.overflows(id))
            .unwrap_or_default()
    }

    #[cfg(target_arch = "wasm32")]
    pub fn paint(
        &self,
        view: ViewId,
        target: &PaintTarget<'_>,
    ) -> Option<Vec<be_sdk_api::SurfaceRect>> {
        let id = self.id(view);
        self.module
            .with_handler(|handler| handler.paint(id, target))?
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn unrendered(&self, view: ViewId) {
        let id = self.id(view);
        self.module.with_handler(|handler| handler.unrendered(id));
    }

    pub(crate) fn dismiss_anchored(&mut self, view: ViewId, anchored: &[ViewId]) {
        self.module.draw_with(&self.draws);
        let context = self.context(view);
        self.module
            .with_handler(|handler| handler.dismiss_anchored(&context, anchored));
    }

    pub fn input(&mut self, view: ViewId, event: &TimedInput, over: Option<ViewRef>) {
        self.module.draw_with(&self.draws);
        let context = self.context(view);
        self.module
            .with_handler(|handler| handler.input(&context, event, over));
    }

    pub(crate) fn node_action(&mut self, view: ViewId, request: ActionRequest) {
        self.module.draw_with(&self.draws);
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
        self.module.draw_with(&self.draws);
        let context = self.context(view);
        self.module
            .with_handler(|handler| handler.run_action(&context, &id));
    }

    pub fn report(&self, view: ViewId) -> Option<&FrameReport> {
        self.views
            .get(&view)
            .and_then(|state| state.report.as_deref())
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

    pub fn host(&self) -> &Host {
        &self.host
    }

    pub fn editor(&self) -> Editor {
        *self.editor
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

#[cfg(test)]
mod tests;
