use be_lib_stable_hash::{HashMap, HashSet};
use be_sdk_api::{
    AnchorSpace, AnchoredPlacement, Catalog, DebugTemplate, EditorContext, EditorInstanceId,
    EditorShown, HostTransform, HostView, LayoutCommit, MAX_COLLECTION_ITEMS, Opening, OpeningKind,
    Pos2, Rect, ScreenId, ScreenLayout, ScreenPlacement, ScreenRequest, SurfaceSpec,
    TemplateCategory, Vec2, ViewId, ViewPlacement, ViewRef, ViewportMetrics, WindowRequest,
};
use be_sdk_ui::{BlockCatalog, BlockTypeEntry, EditorEntry, TemplateEntry};
use beui_lucide::Glyph;
use std::{
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
use uuid::Uuid;

use crate::{
    Frame, Module, ShownView, Waker,
    app::Anchored,
    editor_session::{EditorSession, Open},
    wire::Delivery,
};

/// How an editor of this app is opened, and what its manifest says it can do
/// (`EditorHost::capabilities`).
pub(crate) type Opener = (Open, crate::EditorCapabilities);

pub(crate) struct Screens {
    sessions: HashMap<EditorInstanceId, EditorSession>,
    module: Module,
    openers: Vec<(Uuid, Opener)>,
    waker: Waker,
    requests: Vec<ScreenRequest>,
    opened: Vec<ScreenRequest>,
    anchored: Vec<AnchoredScreen>,
    next_opened: u64,
    layout: ScreenLayout,
    block_types: Rc<BlockCatalog>,
    catalog: Catalog,
    debug_templates: Vec<DebugTemplate>,
    surface: Option<SurfaceSpec>,
    dirty: Arc<Marks>,
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    everything: bool,
    reporting: HashSet<EditorInstanceId>,
    reporting_everything: bool,
    laid_out: HashSet<EditorInstanceId>,
    serial: u64,
    fitted: HashMap<ScreenId, (u32, u32)>,
    /// How each editor is shown, as it was last handed (`screen-request.shown`), so one asked
    /// for again unchanged changes nothing.
    shown: Handed,
}

/// The editors that changed since the last frame took them in, marked from any thread.
#[derive(Default)]
struct Marks {
    editors: Mutex<HashSet<EditorInstanceId>>,
    /// The app is in a step, which sees to what is marked before it ends: marking then wakes the
    /// app for no step of its own (`Screens::end_step`).
    stepping: AtomicBool,
    /// An editor was marked since the step last saw to them (`Screens::take_woken`).
    woken: AtomicBool,
}

impl Marks {
    fn editors(&self) -> std::sync::MutexGuard<'_, HashSet<EditorInstanceId>> {
        self.editors.lock().unwrap_or_else(|held| held.into_inner())
    }
}

/// How each editor is shown, as it was last handed (`screen-request.shown`), so one asked for
/// again unchanged is not handed again.
#[derive(Debug, Default)]
pub(crate) struct Handed(HashMap<EditorInstanceId, EditorShown>);

impl Handed {
    /// How `requests` show the editors (those `open` says are) that were not handed that last,
    /// each editor's first, now taken as handed. An editor's requests carry the same and of two
    /// that differ the first wins.
    pub(crate) fn changed(
        &mut self,
        requests: &[ScreenRequest],
        open: impl Fn(EditorInstanceId) -> bool,
    ) -> Vec<(EditorInstanceId, EditorShown)> {
        let mut changed: Vec<(EditorInstanceId, EditorShown)> = Vec::new();
        for request in requests {
            let shown = request.shown;
            if changed
                .iter()
                .any(|(instance, _)| *instance == request.instance)
                || self.0.get(&request.instance).copied().unwrap_or_default() == shown
                || !open(request.instance)
            {
                continue;
            }
            self.0.insert(request.instance, shown);
            changed.push((request.instance, shown));
        }
        changed
    }

    /// The editor `instance` closed: opened again, it is handed how it is shown anew.
    pub(crate) fn forget(&mut self, instance: EditorInstanceId) {
        self.0.remove(&instance);
    }
}

#[cfg(target_arch = "wasm32")]
pub(crate) enum Dirty {
    Everything,
    Instances(HashSet<EditorInstanceId>),
}

#[cfg(target_arch = "wasm32")]
impl Dirty {
    pub(crate) fn contains(&self, instance: EditorInstanceId) -> bool {
        match self {
            Self::Everything => true,
            Self::Instances(instances) => instances.contains(&instance),
        }
    }
}

impl Screens {
    pub(crate) fn new(openers: Vec<(Uuid, Opener)>, waker: Waker) -> Self {
        Self {
            sessions: HashMap::default(),
            module: Module::default(),
            openers,
            waker,
            requests: Vec::new(),
            opened: Vec::new(),
            anchored: Vec::new(),
            next_opened: 0,
            layout: ScreenLayout::default(),
            block_types: Rc::new(BlockCatalog::default()),
            catalog: Catalog::default(),
            debug_templates: Vec::new(),
            surface: None,
            dirty: Arc::default(),
            everything: true,
            reporting: HashSet::default(),
            reporting_everything: true,
            laid_out: HashSet::default(),
            serial: 0,
            fitted: HashMap::default(),
            shown: Handed::default(),
        }
    }

    pub(crate) fn adopt(&mut self, instance: EditorInstanceId, mut session: EditorSession) {
        session.join(&self.module);
        self.sessions.insert(instance, session);
        self.touch_everything();
    }

    fn touch_everything(&mut self) {
        self.everything = true;
        self.reporting_everything = true;
    }

    pub(crate) fn ran(&mut self, instance: EditorInstanceId) {
        self.reporting.insert(instance);
        self.laid_out.insert(instance);
    }

    pub(crate) fn frame(
        &mut self,
        shown: &[(ScreenPlacement, u32)],
    ) -> Vec<(ScreenPlacement, Frame)> {
        let mut begun = Vec::new();
        for (placement, age) in shown {
            if self.is_anchored(placement.screen) {
                continue;
            }
            if let Some(session) = self.sessions.get_mut(&placement.instance) {
                begun.push((*placement, session.begin(placement.view, *age)));
            }
        }
        let regions: Vec<ShownView> = begun.iter().map(|(_, region)| region.clone()).collect();
        let mut frames = self
            .module
            .with_handler(|handler| handler.frame(&regions))
            .unwrap_or_default();
        frames.resize_with(regions.len(), Frame::default);
        let mut framed = Vec::new();
        let mut opened = Vec::new();
        let mut anchored = Vec::new();
        let mut refitted = false;
        for ((placement, region), mut frame) in begun.into_iter().zip(frames) {
            refitted |= self.refit(placement.screen, frame.fitted);
            self.open_windows(&region, &mut frame.asks, &mut opened);
            let hung = std::mem::take(&mut frame.anchored);
            self.anchor(&region, hung, &mut anchored);
            if let Some(session) = self.sessions.get_mut(&region.instance) {
                framed.push((placement, session.finish(region.view.id, frame)));
                self.ran(region.instance);
            }
        }
        if refitted {
            self.relayout();
        }
        let ages: HashMap<ScreenId, u32> = shown
            .iter()
            .map(|(placement, age)| (placement.screen, *age))
            .collect();
        framed.extend(self.frame_created(opened, anchored, &ages));
        framed
    }

    /// Has the next `outbound` send the view state its editors hold that is due, and says how long it
    /// is until the next is (`EditorCore::set_view_state`).
    pub(crate) fn settle_view_state(&mut self) -> Option<std::time::Duration> {
        let mut next: Option<std::time::Duration> = None;
        for (instance, session) in &self.sessions {
            if !session.host().holds_view_state() {
                continue;
            }
            match session.settle_view_state() {
                Some(left) => next = Some(next.map_or(left, |next| next.min(left))),
                None => drop(self.reporting.insert(*instance)),
            }
        }
        next
    }

    fn refit(&mut self, screen: ScreenId, fitted: Option<be_lib_geometry::Vec2>) -> bool {
        let Some(request) = self
            .requests
            .iter()
            .find(|request| request.screen == screen && request.fit)
        else {
            return self.fitted.remove(&screen).is_some();
        };
        let Some(fitted) = fitted else {
            return false;
        };
        let size = crate::app::fitted_pixels(fitted, request.metrics.raster);
        self.fitted.insert(screen, size) != Some(size)
    }

    fn open_windows(
        &mut self,
        region: &ShownView,
        asks: &mut [WindowRequest],
        opened: &mut Vec<ScreenRequest>,
    ) {
        let instance = region.instance;
        for ask in asks {
            match ask {
                WindowRequest::Open(open) => {
                    let held = self
                        .layout
                        .screens
                        .iter()
                        .map(|placement| (placement.instance, placement.view, placement.screen))
                        .chain(
                            opened
                                .iter()
                                .map(|request| (request.instance, request.view, request.screen)),
                        )
                        .find(|(held, view, _)| *held == instance && *view == open.view);
                    if let Some((_, _, screen)) = held {
                        open.screen = screen;
                        continue;
                    }
                    self.next_opened += 1;
                    open.screen = ScreenId::opened(self.next_opened);
                    opened.push(opened_window(region, open.view, open.screen, open.size));
                }
                WindowRequest::Close(view) => {
                    let view = *view;
                    self.opened
                        .retain(|held| (held.instance, held.view) != (instance, view));
                }
                _ => {}
            }
        }
    }

    fn is_anchored(&self, screen: ScreenId) -> bool {
        self.anchored
            .iter()
            .any(|anchored| anchored.request.screen == screen)
    }

    fn anchor(&mut self, region: &ShownView, hung: Vec<Anchored>, out: &mut Vec<AnchoredScreen>) {
        let Some(space) = region
            .anchor_space
            .filter(|_| region.view.placement.anchors())
        else {
            return;
        };
        let instance = region.instance;
        let mut kept: Vec<ViewId> = Vec::new();
        for anchored in hung.into_iter().take(MAX_COLLECTION_ITEMS) {
            let view = anchored.view;
            let parent = anchored.placement.parent;
            let taken = view == region.view.id
                || kept.contains(&view)
                || out
                    .iter()
                    .any(|held| (held.request.instance, held.request.view) == (instance, view))
                || self
                    .requests
                    .iter()
                    .chain(&self.opened)
                    .any(|request| (request.instance, request.view) == (instance, view));
            if taken || (parent != region.view.id && !kept.contains(&parent)) {
                continue;
            }
            kept.push(view);
            let screen = self
                .anchored
                .iter()
                .find(|held| (held.request.instance, held.request.view) == (instance, view))
                .map(|held| held.request.screen)
                .unwrap_or_else(|| {
                    self.next_opened += 1;
                    ScreenId::opened(self.next_opened)
                });
            out.push(AnchoredScreen {
                request: anchored_request(region, &space, screen, view, anchored.placement.rect),
                placement: anchored.placement,
            });
        }
    }

    fn frame_created(
        &mut self,
        opened: Vec<ScreenRequest>,
        anchored: Vec<AnchoredScreen>,
        ages: &HashMap<ScreenId, u32>,
    ) -> Vec<(ScreenPlacement, Frame)> {
        let mut created: Vec<ScreenId> = opened.iter().map(|request| request.screen).collect();
        created.extend(anchored.iter().map(|anchored| anchored.request.screen));
        let previous = self.layout.clone();
        let moved = !opened.is_empty()
            || anchored.len() != self.anchored.len()
            || anchored
                .iter()
                .zip(&self.anchored)
                .any(|(now, was)| now.request != was.request);
        for gone in self.anchored.iter().filter(|was| {
            !anchored
                .iter()
                .any(|now| now.request.screen == was.request.screen)
        }) {
            if let Some(session) = self.sessions.get_mut(&gone.request.instance) {
                session.close_anchored(gone.request.view);
            }
        }
        self.opened.extend(opened);
        self.anchored = anchored;
        if moved {
            self.relayout();
        }
        let mut begun = Vec::new();
        for screen in created {
            let Some(placement) = self.layout.placement(screen).copied() else {
                continue;
            };
            let kept = previous.placement(screen).is_some_and(|held| {
                (held.surface, held.width, held.height)
                    == (placement.surface, placement.width, placement.height)
            });
            let age = match kept {
                true => ages.get(&screen).copied().unwrap_or(0),
                false => 0,
            };
            if let Some(session) = self.sessions.get_mut(&placement.instance) {
                begun.push((placement, kept, session.begin(placement.view, age)));
            }
        }
        if begun.is_empty() {
            return Vec::new();
        }
        let regions: Vec<ShownView> = begun.iter().map(|(_, _, region)| region.clone()).collect();
        let mut frames = self
            .module
            .with_handler(|handler| handler.frame_opened(&regions))
            .unwrap_or_default();
        frames.resize_with(regions.len(), Frame::default);
        let mut framed = Vec::new();
        for ((placement, kept, region), mut frame) in begun.into_iter().zip(frames) {
            frame.changed |= !kept;
            frame.anchored.clear();
            let anchored = self
                .anchored
                .iter()
                .find(|held| held.request.screen == placement.screen)
                .map(|held| held.placement);
            if let Some(session) = self.sessions.get_mut(&region.instance) {
                session.set_anchored(region.view.id, anchored);
                framed.push((placement, session.finish(region.view.id, frame)));
                self.ran(region.instance);
            }
        }
        framed
    }

    pub(crate) fn module(&self) -> &Module {
        &self.module
    }

    /// The serial the host last configured.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn serial(&self) -> u64 {
        self.serial
    }

    pub(crate) fn commit(&mut self) -> LayoutCommit {
        let mut commit = LayoutCommit {
            serial: self.serial,
            sizes: Vec::new(),
            reports: Vec::new(),
            windows: Vec::new(),
            children: Vec::new(),
            window_requests: Vec::new(),
            docks: Vec::new(),
            editors: Vec::new(),
            views: Vec::new(),
        };
        let mut laid_out: Vec<_> = self.laid_out.drain().collect();
        laid_out.sort_by_key(|instance| instance.0);
        for instance in laid_out {
            if let Some(session) = self.sessions.get_mut(&instance) {
                session.commit(&mut commit);
            }
        }
        let mut sessions: Vec<_> = self.sessions.iter_mut().collect();
        sessions.sort_by_key(|(instance, _)| instance.0);
        for (_, session) in sessions {
            session.report_states(&mut commit);
        }
        commit
    }

    /// The app begins a step, which sees to every editor marked before it ends.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn begin_step(&self) {
        self.dirty.stepping.store(true, Ordering::SeqCst);
    }

    /// Whether an editor was marked since last asked.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn take_woken(&self) -> bool {
        self.dirty.woken.swap(false, Ordering::SeqCst)
    }

    /// The step ends: what was marked since it last looked (`take_woken`) wakes the app for
    /// another.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn end_step(&self) {
        self.dirty.stepping.store(false, Ordering::SeqCst);
        if self.dirty.woken.load(Ordering::SeqCst) {
            self.waker.wake();
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn dirty(&self) -> bool {
        self.everything || !self.dirty.editors().is_empty()
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn take_dirty(&mut self) -> Dirty {
        let dirty = std::mem::take(&mut *self.dirty.editors());
        match std::mem::take(&mut self.everything) {
            true => Dirty::Everything,
            false => Dirty::Instances(dirty),
        }
    }

    /// Hands each editor how its requests show it (`screen-request.shown`), once that changed
    /// (`Handed::changed`). The editors handed it.
    fn hand_shown(&mut self, requests: &[ScreenRequest]) -> Vec<EditorInstanceId> {
        let sessions = &self.sessions;
        let changed = self
            .shown
            .changed(requests, |instance| sessions.contains_key(&instance));
        let mut handed = Vec::new();
        for (instance, shown) in changed {
            if let Some(session) = self.sessions.get_mut(&instance) {
                session.set_shown(shown);
                handed.push(instance);
            }
        }
        handed
    }

    fn mark(&mut self, instance: EditorInstanceId) {
        if self.sessions.contains_key(&instance) {
            self.dirty.editors().insert(instance);
            self.reporting.insert(instance);
        }
    }

    fn open(&mut self, instance: EditorInstanceId, editor: Uuid) -> &mut EditorSession {
        let openers = &self.openers;
        let marks = Arc::clone(&self.dirty);
        let inner = self.waker.clone();
        let waker = Waker::default();
        waker.install(move || {
            marks.editors().insert(instance);
            marks.woken.store(true, Ordering::SeqCst);
            if !marks.stepping.load(Ordering::SeqCst) {
                inner.wake();
            }
        });
        let module = &self.module;
        self.sessions.entry(instance).or_insert_with(|| {
            let (open, capabilities) = openers
                .iter()
                .find(|(declared, _)| *declared == editor)
                .map(|(_, opener)| *opener)
                .unwrap_or_else(|| panic!("this app has no editor {editor}"));
            EditorSession::joining(instance, waker, open, capabilities, module)
        })
    }

    pub(crate) fn paintings(&mut self) -> Vec<u8> {
        let mut paintings = beui_paint_format::ScreenPaintings::default();
        for placement in self.layout.screens.clone() {
            let Some(session) = self.sessions.get_mut(&placement.instance) else {
                continue;
            };
            let overflows = session.overflows(placement.view);
            if !overflows.is_empty() {
                paintings.overflows.push((placement.screen.0, overflows));
            }
            if let Some(painting) = session.painting(placement.view) {
                paintings.screens.push((placement.screen.0, painting));
                if paintings.encode().len() > be_sdk_api::MAX_BLOB_BYTES {
                    paintings.screens.pop();
                }
            }
        }
        paintings.encode()
    }

    pub(crate) fn node_action(
        &mut self,
        screen: ScreenId,
        request: be_sdk_api::accesskit::ActionRequest,
    ) {
        let Some((instance, region)) = self.screen(screen) else {
            return;
        };
        if let Some(session) = self.sessions.get_mut(&instance) {
            session.node_action(region, request);
            self.mark(instance);
        }
    }

    pub(crate) fn run_action(&mut self, view: ViewRef, id: String, anchor: Option<Rect>) {
        if let Some(session) = self.sessions.get_mut(&view.instance) {
            session.run_action(view.view, id, anchor);
            self.mark(view.instance);
        }
    }

    pub(crate) fn layout(&self) -> &ScreenLayout {
        &self.layout
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn surface(&self) -> Option<SurfaceSpec> {
        self.surface
    }

    pub(crate) fn deliver(&mut self, delivery: Delivery) -> bool {
        match delivery {
            Delivery::Accepted(accepted) => {
                self.surface = accepted.surface;
                crate::preferences::receive(accepted.preferences);
            }
            Delivery::Preferences(preferences) => crate::preferences::receive(preferences),
            Delivery::Fonts(fonts) => crate::fonts::receive(&fonts),
            Delivery::UtcOffset(seconds) => crate::clock::receive(seconds),
            Delivery::Configure(serial) => {
                self.serial = serial;
                return false;
            }
            Delivery::Draw {
                now_micros,
                wall_micros,
            } => {
                crate::clock::set_frame_time(
                    std::time::Duration::from_micros(now_micros),
                    std::time::Duration::from_micros(wall_micros),
                );
                return false;
            }
            Delivery::New(_) => return false,
            Delivery::Ended(instance) => {
                self.let_go(instance);
                return false;
            }
            Delivery::Open(opening) => {
                let instance = opening.instance;
                self.open_editor(opening);
                // Its screens may have come first.
                let requests = std::mem::take(&mut self.requests);
                self.hand_shown(&requests);
                self.requests = requests;
                self.relayout();
                self.mark(instance);
                return true;
            }
            Delivery::Close(instance, closed) => {
                self.let_go(instance);
                self.requests.retain(|request| request.instance != instance);
                self.relayout();
                closed.send(());
            }
            Delivery::Screens(screens) => {
                self.opened.retain(|opened| {
                    !screens.iter().any(|request| {
                        (request.instance, request.view) == (opened.instance, opened.view)
                    })
                });
                // How each request shows its editor, handed to it before the
                // views are laid out against it.
                let viewed = self.hand_shown(&screens);
                // A camera's move asks for the same screens with another view: what is laid out
                // is laid out as ever, so nothing waiting delays it (a view the app anchored that
                // opened, moved or closed), but only the editors whose view moved or whose
                // screens the layout changed are drawn again, not every editor of the app.
                if !viewed.is_empty() && same_but_shown(&self.requests, &screens) {
                    let before = self.layout.clone();
                    self.requests = screens;
                    self.relayout();
                    let mut drawn = viewed;
                    for placement in before.screens.iter().chain(&self.layout.screens) {
                        let instance = placement.instance;
                        let of = |layout: &ScreenLayout| -> Vec<ScreenPlacement> {
                            layout
                                .screens
                                .iter()
                                .filter(|placement| placement.instance == instance)
                                .copied()
                                .collect()
                        };
                        if !drawn.contains(&instance) && of(&before) != of(&self.layout) {
                            drawn.push(instance);
                        }
                    }
                    for instance in drawn {
                        self.mark(instance);
                    }
                    return true;
                }
                let before = std::mem::replace(&mut self.requests, screens);
                // An editor of no screen is laid out no more, which would send what it holds
                // back once that is due (`settle_view_state`).
                for request in &before {
                    let of = |other: &ScreenRequest| other.instance == request.instance;
                    if !self.requests.iter().any(of)
                        && let Some(session) = self.sessions.get(&request.instance)
                    {
                        session.release();
                        self.reporting.insert(request.instance);
                    }
                }
                self.relayout();
            }
            Delivery::Input(batch) => {
                let Some((instance, region)) = self.screen(batch.screen) else {
                    return false;
                };
                let Some(session) = self.sessions.get_mut(&instance) else {
                    return false;
                };
                if !batch.dismissed.is_empty() {
                    session.dismiss_anchored(region, &batch.dismissed);
                }
                for event in &batch.events {
                    let over = event.over.and_then(|over| {
                        self.layout.placement(over).map(|placement| ViewRef {
                            instance: placement.instance,
                            view: placement.view,
                        })
                    });
                    session.input(region, event, over);
                }
                self.mark(instance);
                return true;
            }
            Delivery::Editor(instance, call) => return self.call(instance, call),
            Delivery::Call(call, _) => {
                call(self);
                return true;
            }
            Delivery::Shutdown | Delivery::Paintings(_) | Delivery::PutAway(_) => return false,
        }
        self.touch_everything();
        true
    }

    /// Lets go of the session of `instance`, once it sent what it has yet to say.
    fn let_go(&mut self, instance: EditorInstanceId) {
        if let Some(mut session) = self.sessions.remove(&instance) {
            session.close();
        }
        self.shown.forget(instance);
        self.opened.retain(|request| request.instance != instance);
        self.anchored
            .retain(|anchored| anchored.request.instance != instance);
    }

    fn open_editor(&mut self, opening: Opening) {
        let block_types = Rc::clone(&self.block_types);
        let Opening {
            instance,
            editor,
            account_id,
            organization_id,
            client_id,
            settings,
            offers_share,
            kind,
            context,
        } = opening;
        let session = self.open(instance, Uuid::from_bytes(editor));
        session.set_block_types(block_types);
        session.set_client_id(Uuid::from_bytes(client_id));
        session.set_settings_blocks(
            (settings.into_iter())
                .map(|(block, block_type)| (Uuid::from_bytes(block), Uuid::from_bytes(block_type)))
                .collect(),
        );
        session.set_account_id(Uuid::from_bytes(account_id));
        session.set_organization_id(Uuid::from_bytes(organization_id));
        session.set_offers_share(offers_share);
        // Whether others see it is for an editor connected.
        session.set_context(EditorContext {
            presence: false,
            ..context.clone()
        });
        match kind {
            OpeningKind::Block(open) => {
                session.set_view_block(open.view_block.map(Uuid::from_bytes));
                session.set_page_origin(open.page_origin);
                session.set_host_palette(open.host_palette);
                session.connect(
                    Uuid::from_bytes(open.block_id),
                    Uuid::from_bytes(open.block_type),
                );
            }
            // A host component: the same session on its block, which the host never gives a
            // screen, so it lays out and paints nothing.
            OpeningKind::Host(open) => {
                session.connect_host(
                    Uuid::from_bytes(open.block_id),
                    Uuid::from_bytes(open.block_type),
                );
            }
            // A Join member: an editor on its block that is given no content, only the block's
            // host channel.
            OpeningKind::Join(open) => {
                session.set_page_origin(open.page_origin);
                session.set_host_palette(open.host_palette);
                session.connect_join(
                    Uuid::from_bytes(open.block_id),
                    Uuid::from_bytes(open.block_type),
                );
            }
            OpeningKind::Creation(open) => session.connect_creation(open.template),
            OpeningKind::Picker(open) => session.connect_picker(crate::host::PickerRequest {
                filter: open.filter,
                parent: crate::graph::BlockParent::decode(open.parent),
                sheet: open.sheet,
            }),
            OpeningKind::Rename(open) => session.connect_rename(crate::host::RenameRequest {
                block: Uuid::from_bytes(open.block_id),
                sheet: open.sheet,
            }),
            OpeningKind::Artifact(open) => session.connect_artifact(artifact(open)),
            OpeningKind::ArtifactSettings(open) => {
                session.connect_artifact_settings(artifact(open));
            }
            OpeningKind::Export(open) => session.connect_export(crate::host::ExportDialogRequest {
                source: Uuid::from_bytes(open.block_id),
                source_type: Uuid::from_bytes(open.block_type),
                exporter: open.request.exporter,
                settings: open.request.settings,
            }),
        }
        session.set_context(context);
    }

    pub(crate) fn call(
        &mut self,
        instance: EditorInstanceId,
        call: crate::wire::EditorCall,
    ) -> bool {
        let Some(session) = self.sessions.get_mut(&instance) else {
            return false;
        };
        call(session);
        self.mark(instance);
        true
    }

    pub(crate) fn set_catalog(&mut self, catalog: Catalog) {
        self.catalog = catalog;
        self.catalogued();
    }

    pub(crate) fn set_debug_templates(&mut self, templates: Vec<DebugTemplate>) {
        self.debug_templates = templates;
        self.catalogued();
    }

    fn catalogued(&mut self) {
        self.block_types = Rc::new(self::catalog(&self.catalog, &self.debug_templates));
        for session in self.sessions.values() {
            session.set_block_types(Rc::clone(&self.block_types));
        }
        self.touch_everything();
    }

    /// Has the next `outbound` send all its editors hold back.
    pub(crate) fn release(&mut self) {
        for session in self.sessions.values() {
            session.release();
        }
        self.reporting_everything = true;
    }

    /// Sends what its editors asked and told since the last call. Whether one says something
    /// of itself or of a view that waits for the next layout commit (`EditorSession::report_states`),
    /// which the host is asked for a frame for.
    pub(crate) fn outbound(&mut self) -> bool {
        let missing = crate::fonts::take_missing();
        if !missing.is_empty() {
            be_sdk_api::host::guest::missing_characters(missing).detach();
        }
        let woken = self.dirty.editors().clone();
        let everything = std::mem::take(&mut self.reporting_everything);
        let reporting = std::mem::take(&mut self.reporting);
        let mut passed = Vec::new();
        let mut owes = false;
        for (instance, session) in &mut self.sessions {
            if everything || reporting.contains(instance) || woken.contains(instance) {
                session.outbound();
                owes |= session.owes_report();
                if session.hosting() {
                    passed.push(*instance);
                }
            }
        }
        // A host component is never drawn, so no frame takes its mark: its pass just did.
        let mut dirty = self.dirty.editors();
        for instance in passed {
            dirty.remove(&instance);
        }
        owes
    }

    pub(crate) fn get(&self, instance: EditorInstanceId) -> Option<&EditorSession> {
        self.sessions.get(&instance)
    }

    pub(crate) fn session(&mut self, instance: EditorInstanceId) -> Option<&mut EditorSession> {
        self.sessions.get_mut(&instance)
    }

    fn screen(&self, screen: ScreenId) -> Option<(EditorInstanceId, ViewId)> {
        self.layout
            .placement(screen)
            .map(|placement| (placement.instance, placement.view))
    }

    /// The screens to lay out: none of an editor that has yet to hear what it opens as.
    fn requested(&self) -> Vec<ScreenRequest> {
        let mut requested = self.requests.clone();
        requested.retain(|request| self.sessions.contains_key(&request.instance));
        requested.extend(
            self.opened
                .iter()
                .filter(|opened| {
                    !self.requests.iter().any(|request| {
                        (request.instance, request.view) == (opened.instance, opened.view)
                    })
                })
                .cloned(),
        );
        let mut hanging: Vec<(EditorInstanceId, ViewId)> = requested
            .iter()
            .map(|request| (request.instance, request.view))
            .collect();
        for anchored in &self.anchored {
            let request = &anchored.request;
            if hanging.contains(&(request.instance, anchored.placement.parent)) {
                hanging.push((request.instance, request.view));
                requested.push(request.clone());
            }
        }
        requested
    }

    fn relayout(&mut self) {
        let previous = std::mem::take(&mut self.layout);
        let requests = self.requested();
        self.layout = ScreenLayout::placed(&requests, |screen| {
            previous
                .placement(screen)
                .map_or_else(new_surface, |placement| placement.surface)
        });
        self.fitted.retain(|screen, _| {
            requests
                .iter()
                .any(|request| request.screen == *screen && request.fit)
        });
        for placement in &mut self.layout.screens {
            if let Some((width, height)) = self.fitted.get(&placement.screen) {
                placement.width = *width;
                placement.height = *height;
            }
        }
        let mut placements: HashMap<EditorInstanceId, Vec<_>> = HashMap::default();
        for placement in &self.layout.screens {
            placements
                .entry(placement.instance)
                .or_default()
                .push(*placement);
        }
        for (instance, session) in &mut self.sessions {
            session.place(
                placements.get(instance).map_or(&[], Vec::as_slice),
                &requests,
            );
        }
        let views: Vec<ViewRef> = self
            .layout
            .screens
            .iter()
            .map(|placement| ViewRef {
                instance: placement.instance,
                view: placement.view,
            })
            .collect();
        self.module.with_handler(|handler| handler.laid_out(&views));
    }
}

fn catalog(catalog: &Catalog, debug: &[DebugTemplate]) -> BlockCatalog {
    BlockCatalog::new(catalog.types.iter().map(|descriptor| {
        (
            Uuid::from_bytes(descriptor.block_type),
            BlockTypeEntry {
                display_name: descriptor.display_name.clone(),
                color: descriptor.color,
                icon: Glyph::from_codepoint(&descriptor.icon_codepoint),
                children: descriptor.children,
                press: descriptor.press,
                plain_file: descriptor.plain_file,
            },
        )
    }))
    .with_templates(catalog.templates.iter().map(|template| {
        TemplateEntry {
            color: catalog
                .types
                .iter()
                .find(|kind| kind.block_type == template.block_type)
                .and_then(|kind| kind.color),
            editor: Uuid::from_bytes(template.editor),
            template: template.template.clone(),
            block_type: Uuid::from_bytes(template.block_type),
            name: template.name.clone(),
            icon: Glyph::from_codepoint(&template.icon_codepoint),
            category: match template.category {
                _ if debug.iter().any(|listed| {
                    listed.editor == template.editor && listed.template == template.template
                }) =>
                {
                    be_sdk_ui::TemplateCategory::Debug
                }
                TemplateCategory::Important => be_sdk_ui::TemplateCategory::Important,
                TemplateCategory::Regular => be_sdk_ui::TemplateCategory::Regular,
                TemplateCategory::Template => be_sdk_ui::TemplateCategory::Template,
            },
            dialog: template.dialog,
        }
    }))
    .with_editors(catalog.editors.iter().map(|editor| {
        EditorEntry {
            editor: Uuid::from_bytes(editor.editor),
            edits: editor.edits,
            name: editor.name.clone(),
            icon: Glyph::from_codepoint(&editor.icon_codepoint),
            extensions: editor.extensions.clone(),
            exporters: editor
                .exporters
                .iter()
                .map(|exporter| be_sdk_ui::ExporterEntry {
                    name: exporter.name.clone(),
                    label: exporter.label.clone(),
                })
                .collect(),
        }
    }))
}

const LARGEST_WINDOW: f32 = 16384.0;

struct AnchoredScreen {
    request: ScreenRequest,
    placement: AnchoredPlacement,
}

fn anchored_request(
    region: &ShownView,
    space: &AnchorSpace,
    screen: ScreenId,
    view: ViewId,
    rect: be_sdk_api::Rect,
) -> ScreenRequest {
    let raster = match region.raster.is_finite() && region.raster > 0.0 {
        true => region.raster,
        false => 1.0,
    };
    let per = |scale: f32| match scale.is_finite() && scale > 0.0 {
        true => raster / scale,
        false => raster,
    };
    let density = Vec2::new(per(space.to_host.scale.x), per(space.to_host.scale.y));
    let side = |points: f32| match points.is_finite() {
        true => points.clamp(0.0, LARGEST_WINDOW),
        false => 0.0,
    };
    let (width, height) = (side(rect.width()), side(rect.height()));
    let pixels = |points: f32, density: f32| ((points * density).ceil() as u32).max(1);
    ScreenRequest {
        screen,
        instance: region.instance,
        view,
        placement: ViewPlacement::Anchored,
        metrics: ViewportMetrics {
            logical: Vec2 {
                x: width,
                y: height,
            },
            visible: Pos2::ZERO,
            pixel_width: pixels(width, density.x),
            pixel_height: pixels(height, density.y),
            scale_factor: density.x,
            raster: density.x,
        },
        frame: None,
        windows: false,
        host_place: None,
        origin: None,
        docked: false,
        anchor_space: Some(AnchorSpace {
            to_host: HostTransform {
                origin: rect.min,
                scale: Vec2::new(1.0, 1.0),
            },
            bounds: space.bounds,
        }),
        fit: false,
        shown: be_sdk_api::EditorShown::default(),
    }
}

/// Whether `new` asks for the same screens as `old` but for how they show their editors.
fn same_but_shown(old: &[ScreenRequest], new: &[ScreenRequest]) -> bool {
    old.len() == new.len()
        && old.iter().zip(new).all(|(old, new)| {
            ScreenRequest {
                shown: be_sdk_api::EditorShown::default(),
                ..old.clone()
            } == ScreenRequest {
                shown: be_sdk_api::EditorShown::default(),
                ..new.clone()
            }
        })
}

fn opened_window(region: &ShownView, view: ViewId, screen: ScreenId, size: Vec2) -> ScreenRequest {
    let side = |points: f32| match points.is_finite() {
        true => points.clamp(1.0, LARGEST_WINDOW),
        false => 1.0,
    };
    let (width, height) = (side(size.x), side(size.y));
    let scale_factor = match region.scale_factor.is_finite() && region.scale_factor > 0.0 {
        true => region.scale_factor,
        false => 1.0,
    };
    let raster = match region.raster.is_finite() && region.raster > 0.0 {
        true => region.raster,
        false => scale_factor,
    };
    let pixels = |points: f32| ((points * raster).round() as u32).max(1);
    ScreenRequest {
        screen,
        instance: region.instance,
        view,
        placement: ViewPlacement::Host(HostView::Window),
        metrics: ViewportMetrics {
            logical: Vec2 {
                x: width,
                y: height,
            },
            visible: Pos2::ZERO,
            pixel_width: pixels(width),
            pixel_height: pixels(height),
            scale_factor,
            raster,
        },
        frame: None,
        windows: true,
        host_place: None,
        origin: None,
        docked: false,
        anchor_space: None,
        fit: false,
        shown: be_sdk_api::EditorShown::default(),
    }
}

static NEXT_SURFACE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

pub(crate) fn new_surface() -> u32 {
    NEXT_SURFACE.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// The artifact `open` names.
fn artifact(open: be_sdk_api::OpenArtifact) -> crate::Artifact {
    crate::Artifact {
        block_id: Uuid::from_bytes(open.block_id),
        block_type: Uuid::from_bytes(open.block_type),
        source: Uuid::from_bytes(open.source),
        exporter: open.exporter,
    }
}

#[cfg(test)]
mod tests;
