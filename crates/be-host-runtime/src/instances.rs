use be_lib_stable_hash::{HashMap, HashSet};
use be_sdk_api::DescribedAction;
use be_sdk_api::HostView;
use be_sdk_api::WindowOpen;
use be_sdk_api::WindowRequests;
use be_sdk_api::debug::debug::embed::Call as DebugCall;
use be_sdk_api::ops::OpError;
use be_sdk_api::shell::embed::Call as ShellCall;
use be_sdk_api::shell_types::ChildMenuChoice;
use be_sdk_api::shell_types::ShellMessage;
use be_sdk_api::shell_types::ViewEnd;
use be_sdk_api::{
    AnchorSpace, AnchoredPlacement, AudioCommand, ChildContent,
    ChildId, ChildMode, ChildPlacement, ChildPlacements, ChildStatus,
    EditorInstanceId, FrameReport, Occluder, ScreenId, ScreenLayout, ScreenRequest,
    ScreenWindow, Stopped, ViewId, ViewPlacement, ViewSize, ViewportMetrics,
};
use be_sdk_app_host::{accessibility::Graft, run::Descriptions};
use beui::{Rect, Vec2};
use std::sync::Arc;
use uuid::Uuid;

use super::{
    InstanceRole,
    calls::{self, AppCall, BlockIds, EditorAnswer, EditorCall, Outbound},
    events::InstanceEvent,
    input::{InputForwarder, viewport_metrics},
    sent::Sent,
};
use be_host_base::host;

mod serving;

use be_host_blocks::serving::{
    AppCatalog, EditorView, Focus, InstanceBlocks, ScreenTelling, Screens, Serving,
};
pub use serving::Outside;

thread_local! {
    static PRESENCE_WANTED: std::cell::RefCell<be_lib_stable_hash::HashSet<EditorInstanceId>> =
        std::cell::RefCell::default();
}

pub(super) fn want_presence(instance: EditorInstanceId, visible: bool) {
    PRESENCE_WANTED.with_borrow_mut(|wanted| match visible {
        true => wanted.insert(instance),
        false => wanted.remove(&instance),
    });
}

pub(crate) fn presence_wanted(instance: EditorInstanceId) -> bool {
    PRESENCE_WANTED.with_borrow(|wanted| wanted.contains(&instance))
}

thread_local! {
    /// The blocks this device hosts, and whether it keeps hosting each (`set_hosting`): the
    /// host's, not an app's, so it outlives an app that restarts on purpose, and its editors
    /// hear it again once reopened.
    static HOSTING: std::cell::RefCell<HashMap<Uuid, be_sdk_api::blocks::HostingHere>> =
        std::cell::RefCell::new(HashMap::default());
}

fn hosting_of(block: Uuid) -> be_sdk_api::blocks::HostingHere {
    HOSTING.with(|held| {
        held.borrow()
            .get(&block)
            .copied()
            .unwrap_or(be_sdk_api::blocks::HostingHere::No)
    })
}

#[derive(Default)]
pub(super) struct Instances {
    entries: HashMap<EditorInstanceId, Instance>,
    announced: HashSet<ScreenId>,
    mail: Mail,
    mailed: Vec<Outbound>,
    /// What the serving code reaches of the rest (`ServingHost`).
    outside: Outside,
    serial: u64,
    heard: beui::Heard,
    /// What the host serves the app's editors of their blocks (`Serving`).
    pub(super) serving: Serving,
}

struct Mail {
    desk: host::Desk<Instances>,
    audio_changes: (host::Mailbox, host::Post<EditorInstanceId>),
}

impl Default for Mail {
    fn default() -> Self {
        let desk = host::Desk::default();
        Self {
            desk,
            audio_changes: desk.mailbox(Instances::audio_changed),
        }
    }
}

struct Instance {
    /// The highest `keyboard-ask` a child it placed carried that the host acted on: a commit
    /// carrying a higher one moves the keyboard to that child (`set_children`).
    keyboard_ask: u64,
    /// The child its latest ask names, until the ask is withdrawn: when the child is no longer
    /// placed, the compositor hears the ask stands no more.
    asked_child: Option<ChildId>,
    screens: HashMap<ViewId, Screen>,
    anchored: Vec<AnchoredScreen>,
    /// The actions each view last described (`frame-report.actions`), kept while nothing asks
    /// the app to describe.
    actions: HashMap<ViewId, Vec<DescribedAction>>,
    /// The backdrop its views last reported (`FrameReport::backdrop`), which a view it has not
    /// reported yet is filled with.
    backdrop: Option<be_sdk_api::accessibility::Color>,
    drag_accepted: bool,
    intrinsic: Option<Vec2>,
    audio: Option<Box<dyn super::audio::AudioPlayer>>,
    views: Sent<EditorView>,
}

pub(super) type OpenRequest = crate::BlockOpen;

impl Instance {
    fn new() -> Self {
        Self {
            keyboard_ask: 0,
            asked_child: None,
            screens: HashMap::default(),
            anchored: Vec::new(),
            actions: HashMap::default(),
            backdrop: None,
            drag_accepted: false,
            intrinsic: None,
            audio: None,
            views: Sent::default(),
        }
    }
}

struct Screen {
    input: InputForwarder,
    request: ScreenRequest,
    last_seen: u64,
    mounted: u32,
    used: Option<Vec2>,
    report: Option<FrameReport>,
    accessibility: Graft,
    window: WindowRequests,
    stopped: Option<Stopped>,
    children: ChildTable,
    reported_statuses: HashMap<ChildId, ChildStatus>,
    revoked: HashSet<ChildId>,
    frame_revoked: HashSet<ChildId>,
    scales: Sent<f32>,
    spaces: Sent<Option<(AnchorSpace, f32)>>,
    fresh_space: Option<AnchorSpace>,
    serial: u64,
    kept: Option<ViewportMetrics>,
}

impl Screen {
    fn new(request: ScreenRequest, pass: u64, heard: &beui::Heard) -> Self {
        Self {
            input: InputForwarder::new(heard.clone(), false),
            request,
            last_seen: pass,
            mounted: 0,
            used: None,
            report: None,
            accessibility: Graft::new(beui::native::accessibility::next_document_id()),
            window: WindowRequests::default(),
            stopped: None,
            children: ChildTable::default(),
            reported_statuses: HashMap::default(),
            revoked: HashSet::default(),
            frame_revoked: HashSet::default(),
            scales: Sent::default(),
            spaces: Sent::default(),
            fresh_space: None,
            serial: 0,
            kept: None,
        }
    }

}

struct AnchoredScreen {
    view: ViewId,
    root: ViewId,
    placement: AnchoredPlacement,
    surface: u32,
    screen: Screen,
}

#[derive(Default, PartialEq)]
struct ChildTable {
    children: Vec<ChildPlacement>,
    occluders: Vec<Occluder>,
}

/// The screens of an app's instances, as a pass over them asks (`Screens`).
struct PassScreens<'a> {
    entries: &'a mut HashMap<EditorInstanceId, Instance>,
    announced: &'a mut HashSet<ScreenId>,
    heard: &'a beui::Heard,
    pass: u64,
    /// The screens the instance the pass is at asks for, until it is told.
    pending: Vec<ScreenRequest>,
    /// The screens of the instances the pass told.
    told: Vec<ScreenRequest>,
}

impl Screens for PassScreens<'_> {
    fn forget_run(&mut self, app_id: &str, instance: EditorInstanceId) {
        let Some(entry) = self.entries.get_mut(&instance) else {
            return;
        };
        for screen in entry.screens.values() {
            self.announced.remove(&screen.request.screen);
        }
        // The new run's editor counts its asks afresh, and an ask the old one made stands no more.
        entry.keyboard_ask = 0;
        entry.asked_child = None;
        super::events::emit(app_id, instance, InstanceEvent::KeyboardAsked(None));
        for screen in entry.screens.values_mut() {
            screen.stopped = None;
            // The new runner hears everything afresh, its views without the keyboard: a screen
            // that had it keeps it, and hears so once it is announced again (`Instances::announce`).
            screen.input = InputForwarder::new(self.heard.clone(), screen.input.focused());
        }
    }

    fn telling(
        &mut self,
        instance: EditorInstanceId,
        role: InstanceRole,
        opened: bool,
    ) -> Option<ScreenTelling> {
        let entry = self.entries.get_mut(&instance)?;
        let pass = self.pass;
        let docked = super::docks::docked(instance);
        let mut regions: Vec<_> = entry
            .screens
            .values()
            .filter_map(|screen| {
                let shown = (screen.mounted > 0 || screen.last_seen >= pass)
                    && screen.request.metrics.pixel_width > 0
                    && screen.request.metrics.pixel_height > 0;
                let frame = screen.request.view.is_main();
                let mut request = screen.request.clone();
                request.docked = frame && docked;
                match (shown, screen.kept) {
                    (true, _) => Some(request),
                    (false, Some(kept)) if request.docked => Some(ScreenRequest {
                        metrics: kept,
                        ..request
                    }),
                    (false, _) => None,
                }
            })
            .collect();
        // A window or dock view the app is no longer asked to draw is gone from the app's
        // views, which forget what they described then and send it again if shown again.
        entry.actions.retain(|view, _| {
            view.is_main()
                || regions.iter().any(|request| request.view == *view)
                || entry.anchored.iter().any(|held| held.view == *view)
        });
        if regions.is_empty() && matches!(role, InstanceRole::Editor(..)) {
            return None;
        }
        regions.sort_by_key(|request| request.screen.0);
        self.pending = regions;
        let screen_statuses: Vec<ChildStatus> = match opened {
            true => Vec::new(),
            false => entry
                .screens
                .values()
                .flat_map(|screen| screen.reported_statuses.values().cloned())
                .collect(),
        };
        Some(ScreenTelling {
            screen_statuses,
            presence: presence_wanted(instance),
        })
    }

    fn told(&mut self, _instance: EditorInstanceId) {
        self.told.append(&mut self.pending);
    }
}

pub(super) struct NextScreens {
    pub(super) opened: Vec<Outbound>,
    pub(super) screens: Vec<ScreenRequest>,
}

impl Drop for Instances {
    /// Answers the renders still asked of instances that go with their app, and says they
    /// closed.
    fn drop(&mut self) {
        self.serving.let_go_all(&self.outside);
    }
}

impl Instances {

    pub(super) fn translate(&self, message: &mut impl BlockIds, inward: bool) {
        self.serving.translate(message, inward);
    }

    pub(super) fn hold_unreported(&mut self, messages: Vec<Outbound>) -> Vec<Outbound> {
        self.serving.hold_unreported(messages)
    }

    pub(super) fn take_reported(&mut self) -> Vec<Outbound> {
        self.serving.take_reported()
    }

    pub(super) fn gate(&mut self, messages: Vec<Outbound>) -> Vec<Outbound> {
        let mut allowed = Vec::with_capacity(messages.len());
        for message in messages {
            if let Some(instance) = message.instance() {
                match self.serving.blocks.get_mut(&instance) {
                    Some(entry) if entry.state.opened => allowed.push(message),
                    Some(entry) => entry.state.deferred.push(message),
                    None if message.closes() => allowed.push(message),
                    None => {}
                }
                continue;
            }
            // Input for a screen the app has not been told of yet is dropped, as for an app that
            // is not running: where the keyboard is reaches the screen once it is announced.
            match &message {
                Outbound::App(AppCall::Input(batch))
                    if !self.announced.contains(&batch.screen)
                        && !self.is_anchored_screen(batch.screen) =>
                {
                    // The replay that made the batch counted its modifiers as heard, and the
                    // app heard none of them: the next input that gets through sends them.
                    self.heard.forget();
                }
                _ => allowed.push(message),
            }
        }
        allowed
    }

    pub(super) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Closes every instance as `remove` closes one, for an app that goes with its instances
    /// open (`Serving::close_all`). Dropping them could not: a drop at the thread's end reaches
    /// the stack's thread locals as they go.
    pub(super) fn close_all(&mut self) {
        self.serving.close_all(&self.outside);
        self.entries.clear();
    }

    pub(super) fn remove(&mut self, instance: EditorInstanceId) -> bool {
        debug_assert_eq!(
            self.serving.blocks.contains_key(&instance),
            self.entries.contains_key(&instance),
            "an instance is in both maps or neither"
        );
        let opened = self.serving.close(&self.outside, instance);
        self.entries.remove(&instance);
        opened
    }

    /// Takes `instance` in as `role`, unless it is in already: what it shows (`Instance`) and
    /// what it is served of its blocks (`InstanceBlocks`).
    fn take_in(&mut self, instance: EditorInstanceId, role: InstanceRole) {
        self.serving.take_in(instance, role);
        self.entries.entry(instance).or_insert_with(Instance::new);
    }

    pub(super) fn awaiting_content(&self) -> bool {
        self.entries.iter().any(|(instance, entry)| {
            entry.screens.values().any(|screen| screen.mounted > 0)
                && self
                    .serving
                    .blocks
                    .get(instance)
                    .is_some_and(InstanceBlocks::awaits_content)
        })
    }

    /// Whether a host component is open: it has no screen to mount, so it asks for no frame,
    /// but runs, and is passed each step, for as long as it is open.
    pub(super) fn has_hosts(&self) -> bool {
        self.serving
            .blocks
            .values()
            .any(|blocks| matches!(blocks.role, InstanceRole::Host(..)))
    }

    /// Whether the host asked this app for a view of any of its instances (`report`).
    pub(super) fn has_views(&self) -> bool {
        self.entries.values().any(|entry| !entry.screens.is_empty())
    }

    pub(super) fn has_mounted(&self) -> bool {
        self.entries.iter().any(|(instance, entry)| {
            entry.screens.values().any(|screen| screen.mounted > 0)
                || entry
                    .screens
                    .get(&ViewId::MAIN)
                    .is_some_and(|screen| screen.kept.is_some() && super::docks::docked(*instance))
        })
    }

    pub(super) fn on_screen(&self, instance: EditorInstanceId) -> bool {
        self.entries
            .get(&instance)
            .is_some_and(|entry| entry.screens.values().any(|screen| screen.mounted > 0))
    }

    pub(super) fn docked_children(
        &self,
    ) -> Vec<(EditorInstanceId, Vec<super::docks::DockedChild>)> {
        self.entries
            .iter()
            .map(|(instance, entry)| {
                let revision = self
                    .serving
                    .role(*instance)
                    .and_then(InstanceRole::block)
                    .is_some_and(|block| be_host_stack::revisions::source(block.id).is_some());
                let children = entry
                    .screens
                    .values()
                    .filter(|screen| screen.mounted > 0 && !revision)
                    .flat_map(|screen| &screen.children.children)
                    .filter_map(|child| match (&child.content, child.docks) {
                        (ChildContent::Block { block_id, .. }, Some(tab)) => {
                            Some(super::docks::DockedChild {
                                child: child.child,
                                tab,
                                block: Uuid::from_bytes(*block_id),
                            })
                        }
                        _ => None,
                    })
                    .collect();
                (*instance, children)
            })
            .collect()
    }

    pub(super) fn refresh_anchoring_views(&mut self) -> bool {
        let hosting: Vec<(EditorInstanceId, ViewId)> = self
            .entries
            .iter()
            .flat_map(|(instance, entry)| {
                entry
                    .anchored
                    .iter()
                    .map(move |anchored| (*instance, anchored.root))
            })
            .collect();
        hosting
            .into_iter()
            .fold(false, |refreshed, (instance, region)| {
                self.refresh_anchor_space(instance, region) || refreshed
            })
    }

    pub(super) fn refresh_anchor_space(
        &mut self,
        instance: EditorInstanceId,
        region: ViewId,
    ) -> bool {
        let Some(screen) = self.screen_mut(instance, region) else {
            return false;
        };
        let fresh = screen.fresh_space;
        let changed = screen.request.anchor_space != fresh;
        screen.request.anchor_space = fresh;
        changed
    }

    pub(super) fn view_request_of(&self, screen: ScreenId) -> Option<&ScreenRequest> {
        self.entries.values().find_map(|entry| {
            entry
                .screens
                .values()
                .map(|held| &held.request)
                .find(|request| request.screen == screen)
        })
    }

    pub(super) fn request_of(&self, screen: ScreenId) -> Option<&ScreenRequest> {
        self.entries.values().find_map(|entry| {
            entry
                .screens
                .values()
                .map(|held| &held.request)
                .chain(entry.anchored.iter().map(|held| &held.screen.request))
                .find(|request| request.screen == screen)
        })
    }

    pub(super) fn screen_id(&self, instance: EditorInstanceId, region: ViewId) -> Option<ScreenId> {
        Some(
            self.entries
                .get(&instance)?
                .screens
                .get(&region)?
                .request
                .screen,
        )
    }

    /// The view of the editor `instance`, or one it anchors, that has the keyboard: of two (in
    /// two windows), the first by screen id, the same every time.
    fn keyboard_screen(&self, instance: EditorInstanceId) -> Option<&Screen> {
        let entry = self.entries.get(&instance)?;
        let anchored = entry.anchored.iter().map(|held| &held.screen);
        entry
            .screens
            .values()
            .chain(anchored)
            .filter(|screen| screen.input.focused())
            .min_by_key(|screen| screen.request.screen)
    }

    /// What a paste read for the editor `instance`'s view `screen` brought, for that view while
    /// it still has the keyboard: a paste never reaches a view that did not ask for it, however
    /// the keyboard moved while it was read.
    pub(super) fn paste_into(
        &self,
        instance: EditorInstanceId,
        screen: ScreenId,
        item: be_sdk_api::ClipItem,
    ) -> Vec<AppCall> {
        if self
            .keyboard_screen(instance)
            .is_none_or(|held| held.request.screen != screen)
        {
            return Vec::new();
        }
        vec![AppCall::Input(be_sdk_api::InputBatch {
            screen,
            every_sample: false,
            events: be_sdk_api::paste_events(item)
                .into_iter()
                .map(Into::into)
                .collect(),
            dismissed: Vec::new(),
        })]
    }

    pub(super) fn mounted(&self, instance: EditorInstanceId, region: ViewId) -> bool {
        self.entries
            .get(&instance)
            .and_then(|entry| entry.screens.get(&region))
            .is_some_and(|screen| screen.mounted > 0)
    }

    fn screen_mut(&mut self, instance: EditorInstanceId, region: ViewId) -> Option<&mut Screen> {
        self.entries
            .get_mut(&instance)
            .and_then(|entry| entry.screens.get_mut(&region))
    }

    pub(super) fn adopt_anchored(&mut self, reports: &[FrameReport], layout: &ScreenLayout) {
        for report in reports {
            let Some(placement) = report.anchored else {
                continue;
            };
            let Some(placed) = layout.placement(report.screen).copied() else {
                continue;
            };
            let Some(entry) = self.entries.get_mut(&placed.instance) else {
                continue;
            };
            if let Some(held) = entry
                .anchored
                .iter_mut()
                .find(|held| held.screen.request.screen == report.screen)
            {
                held.placement = placement;
                held.surface = placed.surface;
                continue;
            }
            let root = match entry
                .anchored
                .iter()
                .find(|held| held.view == placement.parent)
            {
                Some(parent) => parent.root,
                None if entry.screens.contains_key(&placement.parent) => placement.parent,
                None => continue,
            };
            if placed.view == root
                || entry.screens.contains_key(&placed.view)
                || entry.anchored.iter().any(|held| held.view == placed.view)
            {
                continue;
            }
            let size = placement.rect.size();
            entry.anchored.push(AnchoredScreen {
                view: placed.view,
                root,
                placement,
                surface: placed.surface,
                screen: Screen::new(
                    ScreenRequest {
                        screen: report.screen,
                        instance: placed.instance,
                        view: placed.view,
                        placement: ViewPlacement::Anchored,
                        metrics: viewport_metrics(
                            size,
                            Rect::from_min_size(beui::Pos2::ZERO, size),
                            placed.scale_factor(),
                            placed.raster(),
                        ),
                        frame: None,
                        windows: false,
                        host_place: None,
                        origin: None,
                        docked: false,
                        anchor_space: None,
                        fit: false,
                        view_frame: None,
                    },
                    0,
                    &self.heard,
                ),
            });
        }
    }

    pub(super) fn keep_anchored(&mut self, layout: &ScreenLayout) {
        for (instance, entry) in &mut self.entries {
            entry.anchored.retain_mut(|held| {
                let Some(placed) = layout.placement(held.screen.request.screen) else {
                    return false;
                };
                held.surface = placed.surface;
                placed.instance == *instance && placed.view == held.view
            });
            let screens = &entry.screens;
            let mut kept: Vec<ViewId> = Vec::new();
            entry.anchored.retain(|held| {
                let hangs = screens.contains_key(&held.root)
                    && (held.placement.parent == held.root
                        || kept.contains(&held.placement.parent));
                if hangs {
                    kept.push(held.view);
                }
                hangs
            });
        }
    }

    pub(super) fn is_anchored_screen(&self, screen: ScreenId) -> bool {
        self.entries.values().any(|entry| {
            entry
                .anchored
                .iter()
                .any(|held| held.screen.request.screen == screen)
        })
    }

    fn any_screen(&self, instance: EditorInstanceId, view: ViewId) -> Option<&Screen> {
        let entry = self.entries.get(&instance)?;
        entry.screens.get(&view).or_else(|| {
            entry
                .anchored
                .iter()
                .find(|held| held.view == view)
                .map(|held| &held.screen)
        })
    }

    fn any_screen_mut(&mut self, instance: EditorInstanceId, view: ViewId) -> Option<&mut Screen> {
        let entry = self.entries.get_mut(&instance)?;
        match entry.screens.get_mut(&view) {
            Some(screen) => Some(screen),
            None => entry
                .anchored
                .iter_mut()
                .find(|held| held.view == view)
                .map(|held| &mut held.screen),
        }
    }

    pub(super) fn report_creation(
        &mut self,
        instance: EditorInstanceId,
        client_id: Uuid,
        block_types: &Arc<AppCatalog>,
        role: InstanceRole,
    ) -> bool {
        self.serving.connect(client_id, block_types);
        self.take_in(instance, role);
        self.serving
            .blocks
            .get(&instance)
            .is_some_and(|blocks| blocks.state.opened)
    }

    pub(super) fn allow_network(&mut self, hosts: Vec<String>) {
        self.serving.network = hosts;
    }

    pub(super) fn allow_sharing(&mut self, allowed: bool) {
        self.serving.sharing = allowed;
    }

    pub(super) fn allow_block_agents(&mut self, allowed: bool) {
        self.serving.block_agents = allowed;
    }

    pub(super) fn set_app_id(&mut self, app_id: String) {
        self.serving.app_id = app_id;
    }

    pub(super) fn reopen(&mut self) {
        self.heard.forget();
        // The new run is told every screen afresh, anchored views' too, which `forget_run`
        // leaves out.
        self.announced.clear();
        debug_assert!(
            self.entries
                .keys()
                .all(|instance| self.serving.blocks.contains_key(instance)),
            "every instance is served"
        );
        let mut screens = PassScreens {
            entries: &mut self.entries,
            announced: &mut self.announced,
            heard: &self.heard,
            // A reopen tells no instance (`Screens::telling`), so no pass reads it.
            pass: 0,
            pending: Vec::new(),
            told: Vec::new(),
        };
        self.serving.reopen(&self.outside, &mut screens);
    }

    pub(super) fn next_screens(&mut self, pass: u64) -> NextScreens {
        // be-host's frame takes the stack's updates before the runtime's pass; a test that runs
        // passes with no host takes them here as that frame would. Otherwise the test's stack
        // takes them on a thread of its own, which applies what the worker did before it tells
        // the watchers of it, and a pass between the two reads it without hearing of it.
        #[cfg(test)]
        be_host_stack::take_updates_in_frame();
        let mut screens = PassScreens {
            entries: &mut self.entries,
            announced: &mut self.announced,
            heard: &self.heard,
            pass,
            pending: Vec::new(),
            told: Vec::new(),
        };
        let opened = self.serving.pass(&self.outside, &mut screens);
        let mut told = screens.told;
        // The view of the world the host's camera shows each, with its screens, so it lays them
        // out against it.
        for request in &mut told {
            request.view_frame =
                self.serving
                    .view(request.instance)
                    .map(|view| be_sdk_api::ViewFrame {
                        view: view.rect,
                        scale: view.scale,
                    });
        }
        NextScreens {
            opened,
            screens: told,
        }
    }

    pub(super) fn configure(&mut self, messages: &[Outbound]) -> Option<AppCall> {
        let configures = messages
            .iter()
            .any(|message| matches!(message, Outbound::App(AppCall::Screens(_))));
        if !configures {
            return None;
        }
        self.serial += 1;
        let serial = self.serial;
        for message in messages {
            match message {
                Outbound::App(AppCall::Screens(screens)) => {
                    let mut viewed = HashSet::default();
                    for request in screens {
                        if let Some(frame) = &request.view_frame
                            && viewed.insert(request.instance)
                            && let Some(entry) = self.entries.get_mut(&request.instance)
                        {
                            entry.views.push(
                                serial,
                                EditorView {
                                    rect: frame.view,
                                    scale: frame.scale,
                                },
                            );
                        }
                        if let Some(screen) = self.screen_by_id(request.screen) {
                            screen.scales.push(serial, request.metrics.scale_factor);
                            screen.spaces.push(
                                serial,
                                request
                                    .anchor_space
                                    .map(|layers| (layers, request.metrics.raster)),
                            );
                        }
                    }
                }
                _ => {}
            }
        }
        Some(AppCall::Configure(serial))
    }

    fn screen_by_id(&mut self, screen: ScreenId) -> Option<&mut Screen> {
        self.entries
            .values_mut()
            .flat_map(|entry| entry.screens.values_mut())
            .find(|placed| placed.request.screen == screen)
    }

    pub(super) fn confirm(&mut self, serial: u64, held: &HashSet<ScreenId>) -> bool {
        let mut changed = false;
        for entry in self.entries.values_mut() {
            for screen in entry.screens.values_mut() {
                if !held.contains(&screen.request.screen) && screen.serial != serial {
                    changed = true;
                    screen.serial = serial;
                }
            }
        }
        self.forget_confirmed();
        changed
    }

    pub(super) fn laid(&mut self, serial: u64, screens: &HashSet<ScreenId>) {
        for screen in screens {
            if let Some(screen) = self.screen_by_id(*screen) {
                screen.serial = screen.serial.max(serial);
            }
        }
        self.forget_confirmed();
    }

    fn forget_confirmed(&mut self) {
        for entry in self.entries.values_mut() {
            let oldest = entry.screens.values().map(|screen| screen.serial).min();
            for screen in entry.screens.values_mut() {
                screen.scales.confirm(screen.serial);
                screen.spaces.confirm(screen.serial);
            }
            if let Some(oldest) = oldest {
                entry.views.confirm(oldest);
            }
        }
    }

    pub(super) fn set_view_sizes(&mut self, sizes: Vec<ViewSize>) -> bool {
        let mut changed = false;
        for size in sizes {
            let used = size.logical;
            for entry in self.entries.values_mut() {
                let Some(screen) = entry
                    .screens
                    .values_mut()
                    .find(|placed| placed.request.screen == size.screen)
                else {
                    continue;
                };
                changed |= screen.used != Some(used);
                screen.used = Some(used);
                if screen.request.fit {
                    changed |= entry.intrinsic != Some(used);
                    entry.intrinsic = Some(used);
                }
            }
        }
        changed
    }

    pub(super) fn fits(&self, instance: EditorInstanceId, view: ViewId) -> bool {
        self.entries
            .get(&instance)
            .and_then(|entry| entry.screens.get(&view))
            .is_some_and(|screen| screen.request.fit)
    }

    pub(super) fn set_windows(&mut self, windows: Vec<ScreenWindow>) -> bool {
        let mut changed = false;
        for ScreenWindow { screen, window } in windows {
            if let Some(screen) = self.screen_by_id(screen) {
                changed |= screen.window != window;
                screen.window = window;
            }
        }
        changed
    }

    pub(super) fn set_children(&mut self, placements: ChildPlacements) -> bool {
        let ChildPlacements {
            instance,
            view: region,
            children,
            occluders,
        } = placements;
        let Some(screen) = self.any_screen_mut(instance, region) else {
            return false;
        };
        screen.revoked.retain(|child| {
            children
                .iter()
                .any(|placement| placement.child == *child && placement.mode == ChildMode::Active)
        });
        screen.frame_revoked.retain(|child| {
            children.iter().any(|placement| {
                placement.child == *child
                    && matches!(placement.mode, ChildMode::Active | ChildMode::Live)
            })
        });
        let table = ChildTable {
            children,
            occluders,
        };
        let changed = screen.children != table;
        screen.children = table;
        changed
    }

    /// Hears the keyboard asks one layout commit carries (`child-placement.keyboard-ask`), across
    /// all its views: for each editor, the child that carries its highest. One above every ask
    /// acted on for that editor moves the keyboard to its child at once, the compositor moving it
    /// there as the commit is applied, whether the child's app runs yet or not
    /// (decisions/keys_are_never_held.md): one event an editor per commit.
    pub(super) fn hear_keyboard_asks(&mut self, children: &[ChildPlacements]) {
        let mut asked: Vec<(EditorInstanceId, ChildId, u64)> = Vec::new();
        for placements in children {
            for placement in &placements.children {
                match asked
                    .iter_mut()
                    .find(|(editor, ..)| *editor == placements.instance)
                {
                    Some(held) if placement.keyboard_ask > held.2 => {
                        *held = (placements.instance, placement.child, placement.keyboard_ask);
                    }
                    Some(_) => {}
                    None => {
                        asked.push((placements.instance, placement.child, placement.keyboard_ask))
                    }
                }
            }
        }
        for (instance, child, ask) in asked {
            let Some(entry) = self.entries.get_mut(&instance) else {
                continue;
            };
            if ask > entry.keyboard_ask {
                entry.keyboard_ask = ask;
                entry.asked_child = Some(child);
                super::events::emit(
                    &self.serving.app_id,
                    instance,
                    InstanceEvent::KeyboardAsked(Some(child)),
                );
            }
        }
        // An ask whose child its editor no longer places is withdrawn.
        for placements in children {
            let Some(entry) = self.entries.get_mut(&placements.instance) else {
                continue;
            };
            let Some(child) = entry.asked_child else {
                continue;
            };
            let placed = entry
                .screens
                .values()
                .chain(entry.anchored.iter().map(|held| &held.screen))
                .any(|screen| {
                    screen
                        .children
                        .children
                        .iter()
                        .any(|placement| placement.child == child)
                });
            if !placed {
                entry.asked_child = None;
                super::events::emit(
                    &self.serving.app_id,
                    placements.instance,
                    InstanceEvent::KeyboardAsked(None),
                );
            }
        }
    }

    pub(super) fn only_moves(&self, placements: &ChildPlacements) -> bool {
        let Some(screen) = self.any_screen(placements.instance, placements.view) else {
            return false;
        };
        let current = &screen.children.children;
        current.len() == placements.children.len()
            && current
                .iter()
                .zip(&placements.children)
                .all(|(current, next)| {
                    (
                        current.child,
                        current.mode,
                        current.own_frame,
                        current.top_bar,
                        current.layer,
                        current.intrinsic,
                    ) == (
                        next.child,
                        next.mode,
                        next.own_frame,
                        next.top_bar,
                        next.layer,
                        next.intrinsic,
                    )
                })
    }

    pub(super) fn content_view(&self, instance: EditorInstanceId) -> ViewId {
        self.content_view_besides(instance, None)
            .unwrap_or(ViewId::MAIN)
    }

    /// The view holding the instance's content other than `besides`: its main view, or the dock
    /// tab view its content moved to once its dock joined its placer's.
    pub(super) fn content_view_besides(
        &self,
        instance: EditorInstanceId,
        besides: Option<ViewId>,
    ) -> Option<ViewId> {
        let entry = self.entries.get(&instance)?;
        let holds = |view: &ViewId| {
            Some(*view) != besides
                && entry.screens.get(view).is_some_and(|screen| {
                    screen.mounted > 0
                        && screen
                            .report
                            .as_ref()
                            .is_some_and(|report| report.content.is_some())
                })
        };
        if holds(&ViewId::MAIN) {
            return Some(ViewId::MAIN);
        }
        entry
            .screens
            .iter()
            .filter(|(_, screen)| screen.request.placement == ViewPlacement::Dock)
            .map(|(view, _)| *view)
            .find(holds)
    }

    /// The child that takes the frame of `instance`'s content view over, if any: the first
    /// active or live block placed without a frame of its own, not taken back and with a
    /// positive rect, in a content view with a frame. By its view, its id and its block.
    fn framing(&self, instance: EditorInstanceId) -> Option<(ViewId, ChildId, Uuid)> {
        let view = self.content_view(instance);
        let screen = self.entries.get(&instance)?.screens.get(&view)?;
        screen.request.frame?;
        screen
            .children
            .children
            .iter()
            .filter(|child| {
                matches!(child.mode, ChildMode::Active | ChildMode::Live)
                    && !child.own_frame
                    && !screen.frame_revoked.contains(&child.child)
                    && !screen.revoked.contains(&child.child)
                    && child.rect.is_positive()
            })
            .find_map(|child| {
                Some((
                    view,
                    child.child,
                    Uuid::from_bytes(child.content.block_id()?),
                ))
            })
    }

    pub(super) fn frame_children(
        &self,
    ) -> Vec<(EditorInstanceId, Option<super::docks::DockedChild>)> {
        self.entries
            .keys()
            .map(|instance| {
                let framed =
                    self.framing(*instance)
                        .map(|(view, child, block)| super::docks::DockedChild {
                            child,
                            tab: view.0,
                            block,
                        });
                (*instance, framed)
            })
            .collect()
    }

    pub(super) fn adopt_window(&mut self, open: &WindowOpen, layout: &ScreenLayout) {
        let instance = open.opener.instance;
        let Some(placed) = layout
            .placement(open.screen)
            .filter(|placed| placed.instance == instance && placed.view == open.view)
        else {
            return;
        };
        let Some(entry) = self.entries.get_mut(&instance) else {
            return;
        };
        if entry
            .screens
            .get(&open.view)
            .is_some_and(|screen| screen.request.screen == open.screen || screen.mounted > 0)
        {
            return;
        }
        let size = open.size;
        let shown = Rect::from_min_size(beui::Pos2::ZERO, size);
        entry.screens.insert(
            open.view,
            Screen::new(
                ScreenRequest {
                    screen: open.screen,
                    instance,
                    view: open.view,
                    placement: ViewPlacement::Host(HostView::Window),
                    metrics: viewport_metrics(size, shown, placed.scale_factor(), placed.raster()),
                    frame: None,
                    windows: true,
                    host_place: None,
                    origin: None,
                    docked: false,
                    anchor_space: None,
                    fit: false,
                    view_frame: None,
                },
                0,
                &self.heard,
            ),
        );
    }

    /// Takes what the app's frames reported of each screen. An accessibility tree the app
    /// described that AccessKit would reject is refused (`Graft::update`): the reports after it
    /// are dropped, and the error says why, for the app to be stopped.
    pub(super) fn set_frame_reports(
        &mut self,
        reports: Vec<FrameReport>,
    ) -> Result<bool, be_sdk_app_host::accessibility::InvalidTree> {
        for entry in self.serving.blocks.values_mut() {
            entry.state.menu_picked = entry.state.menu_picked.and_then(|left| left.checked_sub(1));
        }
        let mut changed = false;
        for mut report in reports {
            let kept = report
                .description
                .as_mut()
                .map(|description| std::mem::take(&mut description.kept))
                .unwrap_or_default();
            let mut tree = report
                .description
                .as_mut()
                .and_then(|description| description.tree.take())
                .map(beui::accesskit::TreeUpdate::from);
            let actions = report.actions.take();
            for entry in self.entries.values_mut() {
                let anchored = entry
                    .anchored
                    .iter_mut()
                    .map(|held| (held.view, &mut held.screen, true));
                if let Some((view, screen, anchored)) = entry
                    .screens
                    .iter_mut()
                    .map(|(view, screen)| (*view, screen, false))
                    .chain(anchored)
                    .find(|(_, screen, _)| screen.request.screen == report.screen)
                {
                    if let Some(actions) = actions.clone() {
                        entry.actions.insert(view, actions);
                        changed = true;
                    }
                    if let Some(tree) = tree.take() {
                        screen.accessibility.update(tree, &kept)?;
                        changed = true;
                    }
                    if let (Some(backdrop), false) = (&report.backdrop, anchored) {
                        entry.backdrop = Some(*backdrop);
                    }
                    changed |= screen.report.as_ref() != Some(&report);
                    screen.report = Some(report.clone());
                }
            }
        }
        Ok(changed)
    }

    /// The person picked from the instance's frame menu (`editor.menu-pick`).
    pub(super) fn note_menu_pick(&mut self, instance: EditorInstanceId) {
        self.serving.note_menu_pick(instance)
    }

    pub(super) fn drive_web_views(&mut self) -> Vec<Outbound> {
        self.serving.drive_web_views()
    }

    /// Asks the instance to render representation `format` of its copy
    /// `serial`; an `InstanceEvent::Rendered` with the request answers.
    pub(super) fn render_clip(
        &mut self,
        instance: EditorInstanceId,
        serial: u64,
        format: String,
    ) -> (Vec<Outbound>, Option<u64>) {
        self.serving.render_clip(instance, serial, format)
    }

    pub(super) fn grabbing(&self) -> bool {
        self.entries
            .values()
            .flat_map(|entry| entry.screens.values())
            .any(|screen| screen.window.pointer_locked)
    }

    /// Tells the app its screens: the `Screens` call, then `Input::Focus` for each newly
    /// announced screen that has the keyboard, since the app's views start without it. Input
    /// sent before a screen was announced is dropped (`gate`), so the keyboard is state the
    /// screen learns here rather than input it missed.
    pub(super) fn announce(&mut self, screens: Vec<ScreenRequest>) -> Vec<Outbound> {
        let before = std::mem::replace(
            &mut self.announced,
            screens.iter().map(|screen| screen.screen).collect(),
        );
        let mut messages = Vec::new();
        for screen in self
            .entries
            .values_mut()
            .flat_map(|entry| entry.screens.values_mut())
        {
            let id = screen.request.screen;
            if self.announced.contains(&id) && !before.contains(&id) {
                // Presses made before the screen was announced were dropped (`gate`), so the app
                // never saw a Down for them: it must not see an Up without one.
                screen.input.forget_presses();
            }
            if self.announced.contains(&id) && !before.contains(&id) && screen.input.focused() {
                let mut batch = be_sdk_api::InputBatch::new(id, false);
                batch.push(be_sdk_api::TimedInput::from(be_sdk_api::Input::Focus(true)));
                // The keyboard's modifiers are state too, told with it.
                self.heard.forget();
                if let Some(modifiers) = screen.input.modifiers_now() {
                    batch.push(be_sdk_api::TimedInput::from(modifiers));
                }
                messages.push(Outbound::App(AppCall::Input(batch)));
            }
        }
        let mut sent = vec![AppCall::Screens(screens).into()];
        sent.extend(messages);
        sent
    }

    fn instance_of_screen(&self, id: ScreenId) -> Option<EditorInstanceId> {
        self.entries.iter().find_map(|(instance, entry)| {
            entry
                .screens
                .values()
                .any(|screen| screen.request.screen == id)
                .then_some(*instance)
        })
    }

    /// Translates the blocks a paste into a screen names into the ids of the
    /// instance that owns the screen, as `translate` does for messages that
    /// name their instance.
    pub(super) fn translate_pastes(&self, message: &mut Outbound) {
        let Outbound::App(AppCall::Input(batch)) = message else {
            return;
        };
        let pastes = batch
            .events
            .iter_mut()
            .filter_map(|timed| match &mut timed.input {
                beui::Input::Paste(item) | beui::Input::PastePiece(item)
                    if !item.refs.is_empty() =>
                {
                    Some(item)
                }
                _ => None,
            });
        let mut pastes = pastes.peekable();
        if pastes.peek().is_none() {
            return;
        }
        let Some(instance) = self.instance_of_screen(batch.screen) else {
            return;
        };
        let mut pasted = super::calls::Pasted {
            instance,
            items: pastes.collect(),
        };
        self.translate(&mut pasted, false);
    }

    pub(super) fn pending(&mut self) -> Vec<Outbound> {
        self.deliver();
        std::mem::take(&mut self.mailed)
    }

    /// Hands each letter to what hears it: `Instances` its own, `Serving` the serving code's.
    fn deliver(&mut self) {
        let desk = self.mail.desk;
        desk.deliver(self);
        self.serving.deliver();
    }

    fn audio_changed(&mut self, instance: EditorInstanceId) {
        if let Some(player) = self
            .entries
            .get(&instance)
            .and_then(|entry| entry.audio.as_ref())
        {
            self.mailed.retain(|mailed| {
                !matches!(mailed, Outbound::Editor(to, EditorCall::AudioStatus(_)) if *to == instance)
            });
            self.mailed.push(Outbound::Editor(
                instance,
                EditorCall::AudioStatus(player.status()),
            ));
        }
    }

    pub(super) fn watch_published(
        &mut self,
        instance: EditorInstanceId,
        open: be_sdk_api::ops::MethodId,
    ) -> bool {
        self.serving.watch_published(instance, open)
    }

    pub(super) fn unwatch_published(
        &mut self,
        instance: EditorInstanceId,
        open: be_sdk_api::ops::MethodId,
    ) {
        self.serving.unwatch_published(instance, open)
    }

    pub(super) fn published_call(
        &mut self,
        instance: EditorInstanceId,
        started: be_sdk_api::ops::Started,
    ) -> bool {
        self.serving.published_call(instance, started)
    }

    pub(super) fn shell_call(&mut self, call: ShellCall) -> bool {
        if matches!(call, ShellCall::WebViewNew { .. }) {
            return self.serving.web_view_new(call);
        }
        let Some(instance) = calls::instance_of(&call) else {
            self.serving
                .services
                .answers
                .push(call.refuse(OpError::Unsupported));
            return false;
        };
        let Some(role) = self.serving.role(instance) else {
            self.serving
                .services
                .answers
                .push(call.refuse(OpError::Canceled));
            return false;
        };
        match call {
            ShellCall::Tell {
                reply, messages, ..
            } => {
                let preview = role
                    .block()
                    .is_some_and(|block| be_host_stack::revisions::source(block.id).is_some());
                let host = matches!(role, InstanceRole::Host(..));
                self.serving.services.answers.push(reply.answer(&()));
                let mut changed = false;
                for message in messages {
                    if preview && !preview_may_tell(&message) {
                        continue;
                    }
                    // A host component has no frame or view, and no person before it: what it
                    // tells the shell of either is dropped, all but a failure it reports.
                    if host && !matches!(message, ShellMessage::ReportFailure(_)) {
                        continue;
                    }
                    changed |= self.shell_message(instance, message);
                }
                changed
            }
            call => {
                self.serving
                    .services
                    .answers
                    .push(call.refuse(OpError::Unsupported));
                false
            }
        }
    }

    /// Takes what one `tell` carried; whether it changed what the host shows.
    fn shell_message(&mut self, instance: EditorInstanceId, message: ShellMessage) -> bool {
        // A paste asked for by an editor without the keyboard is refused: the platform hands
        // what it reads to the focused view, so it would paste into another editor's, and an
        // editor in the background never has the clipboard read for it.
        if matches!(message, ShellMessage::Paste) && self.keyboard_screen(instance).is_none() {
            return false;
        }
        let message = match self.serving.shell_message(&self.outside, instance, message) {
            Ok(changed) => return changed,
            Err(message) => message,
        };
        let Some(entry) = self.entries.get_mut(&instance) else {
            return false;
        };
        match message {
            ShellMessage::ChildMenuPick(ChildMenuChoice { child, id, anchor }) => {
                let anchored = entry.anchored.iter().map(|held| &held.screen);
                let block = entry
                    .screens
                    .values()
                    .chain(anchored)
                    .flat_map(|screen| &screen.children.children)
                    .find(|placed| placed.child == child)
                    .and_then(|placed| shown_block(&placed.content));
                super::events::emit(
                    &self.serving.app_id,
                    instance,
                    InstanceEvent::ChildMenuPick {
                        child,
                        block,
                        id,
                        anchor,
                    },
                );
            }
            ShellMessage::DragAccepted(accepted) => {
                let changed = entry.drag_accepted != accepted;
                entry.drag_accepted = accepted;
                return changed;
            }
            ShellMessage::IntrinsicSize(size) => {
                if entry.screens.values().any(|screen| screen.request.fit) {
                    return false;
                }
                let intrinsic = size;
                let changed = entry.intrinsic != intrinsic;
                entry.intrinsic = intrinsic;
                return changed;
            }
            ShellMessage::ViewStopped(ViewEnd { view, stopped }) => {
                let Some(screen) = entry.screens.get_mut(&view) else {
                    return false;
                };
                screen.stopped = Some(stopped);
            }
            // The runtime opens the palette before it hands the call here.
            ShellMessage::OpenPalette(_) => {}
            // What it keeps of the instance, `Serving` takes first (`Serving::shell_message`).
            ShellMessage::Details
            | ShellMessage::Menu(_)
            | ShellMessage::Copy(_)
            | ShellMessage::Paste
            | ShellMessage::DragBlock(_)
            | ShellMessage::LeaveFrame
            | ShellMessage::ReportFailure(_)
            | ShellMessage::ChangeView(_)
            | ShellMessage::Focused(_)
            | ShellMessage::DismissChild(_)
            | ShellMessage::CloseChild(_)
            | ShellMessage::CommitChild(_)
            | ShellMessage::Present(_)
            | ShellMessage::HandlesDismiss(_)
            | ShellMessage::CloseDialog(_)
            | ShellMessage::ShowCard(_)
            | ShellMessage::Picked(_)
            | ShellMessage::ArtifactDescribed(_)
            | ShellMessage::ArtifactFailed(_)
            | ShellMessage::ArtifactEdited(_) => return false,
            ShellMessage::PlayAudio(command) => {
                let changes = self.mail.audio_changes.1.clone();
                let player = entry.audio.get_or_insert_with(|| {
                    super::audio::open(Box::new(move || changes.send(instance)))
                });
                match command {
                    AudioCommand::Load(source) => player.load(source),
                    AudioCommand::Toggle => player.toggle(),
                    AudioCommand::Reset => player.reset(),
                }
            }
        }
        true
    }

    pub(super) fn answered(&mut self, instance: EditorInstanceId, answer: EditorAnswer) -> bool {
        self.serving.answered(&self.outside, instance, answer)
    }

    pub(super) fn debug_call(&mut self, instance: EditorInstanceId, call: DebugCall) -> bool {
        self.serving.debug_call(instance, call)
    }

    pub(super) fn publish(&mut self, open: be_sdk_api::ops::MethodId, value: Arc<Vec<u8>>) -> bool {
        self.serving.publish(open, value)
    }

    pub(super) fn watches_published(&self, open: be_sdk_api::ops::MethodId) -> bool {
        self.serving.watches_published(open)
    }

    pub(super) fn take_calls(&mut self, accept: &mut dyn FnMut(&be_sdk_api::ops::Started) -> bool) {
        self.serving.take_calls(accept)
    }

    pub(super) fn set_shell(&mut self, shell: Option<EditorInstanceId>) -> bool {
        self.serving.set_shell(shell)
    }

    pub(super) fn set_focus(&mut self, focus: Focus) -> bool {
        self.serving.set_focus(focus)
    }
}

#[cfg(test)]
mod tests;

/// The origin of the web page the host runs in, empty natively (`OpenBlock::page_origin`).
fn page_origin() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        let global = js_sys::global();
        js_sys::Reflect::get(&global, &"location".into())
            .and_then(|location| js_sys::Reflect::get(&location, &"origin".into()))
            .ok()
            .and_then(|origin| origin.as_string())
            .unwrap_or_default()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        String::new()
    }
}

/// What the app's views described, which a restart forgets (`Run::restart`).
impl Descriptions for Instances {
    fn grafts(&mut self, each: &mut dyn FnMut(&mut Graft)) {
        for entry in self.entries.values_mut() {
            let anchored = entry.anchored.iter_mut().map(|held| &mut held.screen);
            for screen in entry.screens.values_mut().chain(anchored) {
                each(&mut screen.accessibility);
            }
        }
    }

    fn forget_actions(&mut self) {
        for entry in self.entries.values_mut() {
            entry.actions.clear();
        }
    }
}

fn shown_block(content: &ChildContent) -> Option<Uuid> {
    match content {
        ChildContent::Block { block_id, .. } => Some(Uuid::from_bytes(*block_id)),
        _ => None,
    }
}

/// What a revision preview may tell the shell: only what it draws.
fn preview_may_tell(message: &ShellMessage) -> bool {
    matches!(
        message,
        ShellMessage::Menu(_)
            | ShellMessage::Focused(_)
            | ShellMessage::ChangeView(_)
            | ShellMessage::ViewStopped(_)
            | ShellMessage::Copy(_)
            | ShellMessage::ReportFailure(_)
    )
}
