use be_lib_stable_hash::HashMap;
use std::{
    cell::RefCell,
    collections::BTreeMap,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use be_sdk_api::{
    ChildPreview, EditorInstanceId, LayoutCommit, OpeningKind, PresentCommit,
    ScreenId, ScreenLayout, ScreenPlacement, SurfaceFormat, SurfaceSpec, ViewId,
    WindowRequest,
};
use be_sdk_app_host::{
    holds::{Held, Laid},
    pacing::{self, FrameClock},
    run::{Run, Telling},
};
use be_sdk_manifest::AppManifest;

use uuid::Uuid;

use be_host_base::host;
use be_host_blocks::serving::Focus;
use be_sdk_api::app::{EditorEvent, MenuChoice};

use super::{
    CreationSlot, CreationState, InstanceRole,
    backend::{Availability, Backend, Deadline, Frame, ShownFrame},
    calls::{AppCall, EditorAnswer, EditorCall, Heard, Outbound},
    instances::{Instances},
    presenter::{self, Shared}, previews,
    session::{Session, SessionFailure, SessionState},
};

const HOST_NAME: &str = "BE3";
use be_host_base::performance::PACING;
const IDLE_TIMEOUT: Duration = Duration::from_secs(30);

thread_local! {
    static HOST: RefCell<Host> = RefCell::new(Host::new());
    static STEPS: RefCell<BTreeMap<String, beui::native::FrameTimes>> = const { RefCell::new(BTreeMap::new()) };
}

pub fn take_steps() -> Vec<(String, beui::native::FrameTimes)> {
    STEPS.with(|steps| {
        std::mem::take(&mut *steps.borrow_mut())
            .into_iter()
            .collect()
    })
}

struct Host {
    availability: Availability,
    clock: FrameClock,
    /// What the frame clock's real times count from.
    origin: Instant,
    runtimes: HashMap<String, Runtime>,
    warming: Option<Vec<AppManifest>>,
    focus: Focus,
    shell: Option<(String, EditorInstanceId)>,
    grabbed: bool,
}

impl Host {
    fn new() -> Self {
        be_host_base::watches::serve(&Watches);
        Self {
            availability: Availability::missing(),
            clock: FrameClock::default(),
            origin: Instant::now(),
            runtimes: HashMap::default(),
            warming: Some(Vec::new()),
            focus: Focus::default(),
            shell: None,
            grabbed: false,
        }
    }

    fn runtime(&mut self, app: &AppManifest) -> Result<&mut Runtime, String> {
        if let Err(error) = &self.availability.0 {
            return Err(error.clone());
        }
        let surface = self.surface_for(&app.identity.id);
        let focus = self.focus.clone();
        let shell = self
            .shell
            .as_ref()
            .filter(|(shell, _)| *shell == app.identity.id)
            .map(|(_, instance)| *instance);
        let runtime = self
            .runtimes
            .entry(app.identity.id.clone())
            .or_insert_with(|| {
                let mut runtime = Runtime::new(app, surface);
                for (open, value) in be_host_base::watches::published() {
                    runtime.instances.publish(open, value);
                }
                runtime.instances.set_shell(shell);
                runtime
            });
        runtime.instances.set_focus(focus);
        let pass = host::pass();
        runtime.contain(|runtime| runtime.begin_pass(pass));
        Ok(runtime)
    }

    fn surface_for(&self, app_id: &str) -> u32 {
        if let Some(runtime) = self.runtimes.get(app_id) {
            return runtime.surface;
        }
        (0..)
            .find(|surface| {
                !self
                    .runtimes
                    .values()
                    .any(|runtime| runtime.surface == *surface)
            })
            .expect("fewer runtimes than surface ids")
    }

    fn stop_idle(&mut self, now: Duration) -> Option<Duration> {
        let mut wake: Option<Duration> = None;
        let mut idle = Vec::new();
        for (app_id, runtime) in &mut self.runtimes {
            if !runtime.instances.is_empty() {
                runtime.idle_since = None;
                continue;
            }
            let since = *runtime.idle_since.get_or_insert(now);
            match (since + IDLE_TIMEOUT).checked_sub(now) {
                Some(left) if !left.is_zero() => {
                    wake = Some(wake.map_or(left, |wake| wake.min(left)));
                }
                _ => idle.push(app_id.clone()),
            }
        }
        for app_id in idle {
            self.shutdown(&app_id);
        }
        wake
    }

    fn shutdown(&mut self, app_id: &str) {
        let Some(mut runtime) = self.runtimes.remove(app_id) else {
            return;
        };
        runtime.stop();
        presenter::release(runtime.surface);
        host::request_repaint();
    }
}

/// Asks the `asked` runtimes for the frames now due, holding a child whose placer draws in this
/// frame until the placer's layout commit lands, so it is asked once, at its new place.
fn request_frames(runtimes: &mut HashMap<String, Runtime>, asked: &[String]) {
    let active: be_lib_stable_hash::HashSet<String> = runtimes
        .iter()
        .filter(|(id, runtime)| {
            runtime.run.pacing.laying_out(host::pass())
                || (asked.contains(*id) && runtime.will_draw())
        })
        .map(|(id, _)| id.clone())
        .collect();
    let held = held_behind(runtimes, &active);
    for id in asked {
        let held = held.contains(id.as_str());
        if let Some(runtime) = runtimes.get_mut(id) {
            runtime.contain(|runtime| runtime.request_frame(held));
        }
    }
}

fn held_behind(
    runtimes: &HashMap<String, Runtime>,
    active: &be_lib_stable_hash::HashSet<String>,
) -> be_lib_stable_hash::HashSet<String> {
    let held = pacing::held_behind(
        runtimes
            .iter()
            .filter(|(id, _)| active.contains(*id))
            .flat_map(|(id, runtime)| {
                runtime
                    .placers
                    .iter()
                    .filter(|(_, placer)| {
                        placer.app != *id
                            && active.contains(&placer.app)
                            && runtimes.get(&placer.app).is_some_and(|runtime| {
                                runtime.instances.mounted(placer.instance, placer.view)
                            })
                    })
                    .map(move |((instance, view), placer)| {
                        match runtime.instances.fits(*instance, *view) {
                            true => (*instance, id.as_str(), placer.app.as_str()),
                            false => (*instance, placer.app.as_str(), id.as_str()),
                        }
                    })
            })
            .collect(),
    );
    held.into_iter().map(str::to_owned).collect()
}

/// The runtimes a settle asked, as the library's settling steps and waits on them.
struct Asked<'a> {
    runtimes: &'a mut HashMap<String, Runtime>,
    asked: &'a [String],
    origin: Instant,
}

impl pacing::Settling for Asked<'_> {
    fn pump(&mut self) -> bool {
        let mut relaid = false;
        for id in self.asked {
            if let Some(runtime) = self.runtimes.get_mut(id) {
                runtime.contain(Runtime::pump);
                relaid |= runtime.take_relaid();
            }
        }
        relaid
    }

    fn request_frames(&mut self) {
        request_frames(self.runtimes, self.asked);
    }

    fn outstanding(&self) -> bool {
        self.asked.iter().any(|id| {
            self.runtimes
                .get(id)
                .is_some_and(|runtime| runtime.outstanding())
        })
    }

    fn wait(&mut self, rung: u64, deadline: Duration) -> bool {
        be_wasm_guest_host::bell::wait(rung, Deadline::at(self.origin + deadline))
    }

    fn rung(&self) -> u64 {
        be_wasm_guest_host::bell::rung()
    }

    fn now(&self) -> Duration {
        self.origin.elapsed()
    }
}

pub(super) struct Runtime {
    app: AppManifest,
    pub(super) backend: Backend,
    /// What the app's module said and was told since it last started.
    run: Run<Answer>,
    /// The person asked to restart the app; the next `poll` does.
    restart_asked: bool,
    taking_in: bool,
    /// A frame held until the poll applies the children and docks its layout brought
    /// (`Runtime::received`), so both show in the same host frame.
    held_frame: Option<Frame>,
    /// What the app sent from its first present on, held while a driven host takes presents in
    /// late (`host::presents_late`, `drive present late`) until the next poll hears it first,
    /// so a host frame is drawn between the app's layout and its present.
    late: Vec<Heard>,
    /// What the app sent while a driven host holds it back (`host::holds`, `drive hold`), heard
    /// in order, after `late`, once the hold ends.
    withheld: Vec<Heard>,
    pub(super) instances: Instances,
    pub(super) pass: u64,
    since: u64,
    surface: u32,
    shared: Rc<RefCell<Shared>>,
    presented: bool,
    error: Option<String>,
    fallbacks: super::fonts::Fallbacks,
    frames: u64,
    steps: u64,
    relaid: bool,
    awaiting_input: bool,
    drawn: HashMap<ScreenId, (u32, u32)>,
    placers: HashMap<(EditorInstanceId, ViewId), Placer>,
    idle_since: Option<Duration>,
}

enum Answer {
    Layout(ScreenLayout),
    FrameNeeded,
    MissingCharacters(Vec<char>),
    Shell(be_sdk_api::shell::embed::Call),
    Editor(EditorInstanceId, EditorAnswer),
    Paintings(Vec<u8>),
    Blocks(EditorInstanceId, be_sdk_api::blocks::embed::Call),
    Watch(EditorInstanceId, be_sdk_api::ops::MethodId),
    Unwatch(EditorInstanceId, be_sdk_api::ops::MethodId),
    Published(EditorInstanceId, be_sdk_api::ops::Started),
    Debug(EditorInstanceId, be_sdk_api::debug::debug::embed::Call),
    Ended(be_sdk_api::ops::OpId),
    Service(super::wire::Service),
    Network(EditorInstanceId, be_sdk_api::network::embed::Call),
    Withdrawn(be_sdk_api::ops::OpId),
    LaidOut(LayoutCommit),
    Presented(PresentCommit),
    Laid(Laid),
}

impl From<Heard> for Answer {
    fn from(heard: Heard) -> Self {
        match heard {
            Heard::Layout(layout) => Self::Layout(layout),
            Heard::FrameNeeded => Self::FrameNeeded,
            Heard::MissingCharacters(missing) => Self::MissingCharacters(missing),
            Heard::LaidOut(commit) => Self::LaidOut(*commit),
            Heard::Presented(presented) => Self::Presented(presented),
            Heard::Hello(_) | Heard::ShutDown | Heard::Unanswered(_) => {
                unreachable!("the session takes what it hears of its own")
            }
            Heard::Shell(call) => Self::Shell(call),
            Heard::Answer(instance, answer) => Self::Editor(instance, answer),
            Heard::Paintings(payload) => Self::Paintings(payload),
            Heard::Blocks(instance, call) => Self::Blocks(instance, call),
            Heard::Watch(instance, open, _) => Self::Watch(instance, open),
            Heard::Unwatch(instance, open) => Self::Unwatch(instance, open),
            Heard::Published(instance, started) => Self::Published(instance, started),
            Heard::Debug(instance, call) => Self::Debug(instance, call),
            Heard::Ended(op) => Self::Ended(op),
            Heard::Service(service) => Self::Service(service),
            Heard::Network(instance, call) => Self::Network(instance, call),
            Heard::Withdrawn(op) => Self::Withdrawn(op),
        }
    }
}

/// Whether a present's pixels show only once the host draws a frame (natively, where it holds the
/// app's textures), so a kept or closing frame waits for that frame (`Shown`). On the web the app's
/// worker shows each present on its canvases as it makes it, and the page keeps a hidden view's
/// canvas (`web::canvases`).
const DRAWS_PRESENTS: bool = cfg!(not(target_arch = "wasm32"));

/// Readies `messages` for `app`'s wire: offers the previews they carry, holds what waits for a
/// report, and translates their ids and pastes.
fn ready(
    app: &str,
    instances: &mut Instances,
    backend: &mut Backend,
    messages: Vec<Outbound>,
) -> Vec<Outbound> {
    offer_previews(app, backend, &messages);
    let mut messages = instances.hold_unreported(messages);
    for message in &mut messages {
        instances.translate_pastes(message);
        instances.translate(message, false);
    }
    instances.gate(messages)
}

fn offer_previews(app: &str, backend: &mut Backend, messages: &[Outbound]) {
    for message in messages {
        let Outbound::Editor(_, EditorCall::ChildStatuses(statuses)) = message else {
            continue;
        };
        for status in statuses {
            let ChildPreview::Image(image) = status.preview else {
                continue;
            };
            if let Some(picture) = previews::offer(app, image.image) {
                backend.offer(image.image, &picture);
            }
        }
    }
}

impl Runtime {
    fn new(app: &AppManifest, surface: u32) -> Self {
        let mut backend = Backend::new(app);
        backend.start(app);
        let mut instances = Instances::default();
        instances.allow_network(app.network.clone());
        instances.allow_block_agents(app.block_agents);
        instances.allow_sharing(app.sharing);
        instances.set_app_id(app.identity.id.clone());
        Self {
            app: app.clone(),
            backend,
            run: Run::new(session(), DRAWS_PRESENTS, host::preferences()),
            taking_in: false,
            held_frame: None,
            late: Vec::new(),
            withheld: Vec::new(),
            instances,
            pass: 0,
            since: 0,
            surface,
            shared: Rc::new(RefCell::new(Shared::default())),
            presented: false,
            error: None,
            restart_asked: false,
            fallbacks: super::fonts::Fallbacks::new(),
            frames: 0,
            steps: 0,
            relaid: false,
            awaiting_input: false,
            drawn: HashMap::default(),
            placers: HashMap::default(),
            idle_since: None,
        }
    }

    fn stop(&mut self) {
        if self.run.session.shutdown(self.milliseconds()) {
            self.backend.ask_to_shut_down();
        }
        self.backend.shutdown();
        self.instances.forget_fetches(None);
        previews::forget(&self.app.identity.id);
    }

    fn restart(&mut self) {
        let app = self.app.clone();
        self.stop();
        presenter::release(self.surface);
        self.shared.borrow_mut().frames.clear();
        self.held_frame = None;
        self.late.clear();
        self.error = None;
        self.fallbacks = super::fonts::Fallbacks::new();
        self.drawn.clear();
        let (run, instances) = (&mut self.run, &mut self.instances);
        super::docks::with(|docks| {
            run.restart(
                session(),
                host::preferences(),
                &app.identity.id,
                docks,
                instances,
            );
        });
        self.instances.reopen();
        self.backend.start(&app);
    }

    fn begin_pass(&mut self, pass: u64) {
        self.detect_error();
        if self.pass == pass || self.error.is_some() {
            return;
        }
        self.since = self.pass;
        self.pass = pass;
        let messages = self.run.tell(Telling {
            fonts: super::fonts::bundled,
            describing: false,
            preferences: host::preferences(),
            utc_offset: be_host_base::platform::utc_offset(),
        });
        self.update(messages.into_iter().map(Outbound::App).collect());
    }

    fn update(&mut self, mut messages: Vec<Outbound>) {
        let drawing = self.run.session.granted_surface().is_some();
        let next = self.instances.next_screens(self.since);
        messages.extend(next.opened);
        if drawing && self.run.screens != next.screens {
            self.run.screens.clone_from(&next.screens);
            messages.extend(self.instances.announce(next.screens));
        }
        messages.extend(self.instances.pending());
        messages.extend(
            super::docks::take(&self.app.identity.id)
                .into_iter()
                .map(|(instance, update)| Outbound::Editor(instance, EditorCall::Dock(update))),
        );
        messages.extend(
            super::docks::take_picks(&self.app.identity.id)
                .into_iter()
                .map(|(owner, view, id, anchor)| {
                    self.instances.note_menu_pick(owner);
                    Outbound::Event(
                        owner,
                        EditorEvent::MenuPick(MenuChoice { view, id, anchor }),
                    )
                }),
        );
        messages.extend(
            super::docks::take_details(&self.app.identity.id)
                .into_iter()
                .map(|(placer, child)| Outbound::Event(placer, EditorEvent::ChildDetails(child))),
        );
        self.serve();
        messages.extend(self.instances.configure(&messages).map(Outbound::from));
        let awaited = messages.iter().any(|message| {
            matches!(
                message,
                Outbound::Open(opening)
                    if matches!(opening.kind, OpeningKind::Block(_) | OpeningKind::Artifact(_))
            )
        });
        self.send_for_frame(messages);
        self.answer();
        if awaited {
            host::request_repaint();
        }
        self.pump();
    }

    fn begin_frame(&mut self, pass: u64) {
        if self.error.is_some() || self.pass + 1 < pass {
            return;
        }
        let messages = self.instances.drive_web_views();
        self.send_for_frame(messages);
    }

    fn ask(&mut self, pass: u64) -> bool {
        if self.instances.has_mounted() || self.instances.has_hosts() {
            self.begin_pass(pass);
        }
        self.detect_error();
        if self.error.is_some() || self.pass + 1 < pass {
            return false;
        }
        match self.pass == pass {
            true => self.update(Vec::new()),
            false => self.pump(),
        }
        true
    }

    fn start(&mut self, pass: u64) -> bool {
        self.detect_error();
        if self.error.is_some() || !(self.instances.has_mounted() || self.pass + 1 >= pass) {
            return false;
        }
        self.pump();
        true
    }

    fn will_draw(&self) -> bool {
        let pass = host::pass();
        self.error.is_none()
            && self.run.session.granted_surface().is_some()
            && self.run.pacing.will_draw(host::seen(), self.now(), pass)
    }

    fn outstanding(&self) -> bool {
        self.error.is_none()
            && (!self.backend.settled()
                || (self.run.pacing.painting() && self.late.is_empty())
                || self.awaiting_input)
    }

    fn take_relaid(&mut self) -> bool {
        std::mem::take(&mut self.relaid)
    }

    pub(super) fn name(&self) -> &str {
        &self.app.identity.name
    }

    /// An app a driven host holds back counts as settled: the test holds it on purpose.
    fn busy(&mut self) -> Vec<String> {
        if self.error.is_some() || host::holds(&self.app.identity.id) {
            return Vec::new();
        }
        let starting = matches!(
            self.run.session.state(),
            SessionState::Idle | SessionState::Starting
        );
        // An app with nothing mounted is settled, unless it is starting for a view the host
        // asked of it (a new block's tab, say): that view mounts once the app has started, which
        // a stopped clock must not be taken for having settled before.
        if !self.instances.has_mounted() {
            return match starting && self.instances.has_views() {
                true => vec!["is starting for a view the host asked of it".to_owned()],
                false => Vec::new(),
            };
        }
        let mut reasons: Vec<String> = [
            (starting, "is starting"),
            (self.drawing(), "is drawing a frame"),
            (
                self.shows_undrawn_size(),
                "shows a view at a size it has yet to draw",
            ),
            (!self.backend.settled(), "has input or a step in flight"),
            (
                !self.run.holds.is_empty(),
                "has answers it sent mid-frame for the next frame to take in",
            ),
            (
                !self.late.is_empty(),
                "has a present held for the next frame to take in",
            ),
            (
                self.instances.awaiting_content(),
                "has an editor waiting for a block's content",
            ),
        ]
        .into_iter()
        .filter_map(|(busy, reason)| busy.then_some(reason.to_owned()))
        .collect();
        // What either side asked of the other and has had no answer to, a paint drive asked for
        // among them (`app.paintings`).
        reasons.extend(
            self.backend
                .awaited()
                .into_iter()
                .map(|(by, method)| match by {
                    be_sdk_api::ops::Side::Guest => format!("awaits the host's answer to {method}"),
                    be_sdk_api::ops::Side::Host => format!("owes the host its answer to {method}"),
                }),
        );
        reasons
    }

    fn shows_undrawn_size(&self) -> bool {
        self.run
            .layout()
            .screens
            .iter()
            .filter(|placement| placement.view != ViewId::PREVIEW)
            .filter(|placement| self.instances.view_request_of(placement.screen).is_some())
            .any(|placement| {
                self.requested_size(placement.screen)
                    .is_some_and(|requested| {
                        requested.0 > 0
                            && requested.1 > 0
                            && self
                                .drawn
                                .get(&placement.screen)
                                .is_some_and(|drawn| *drawn != requested)
                    })
            })
    }

    fn requested_size(&self, screen: ScreenId) -> Option<(u32, u32)> {
        let request = self.instances.request_of(screen)?;
        if request.fit {
            return self
                .run
                .layout()
                .placement(screen)
                .map(|placement| (placement.width, placement.height));
        }
        let metrics = &request.metrics;
        Some(match self.run.layout().placement(screen) {
            Some(placement) => super::input::requested_at(metrics, super::input::finer(placement)),
            None => (metrics.pixel_width, metrics.pixel_height),
        })
    }

    fn painted(&mut self, payload: &[u8]) {
        let mut shared = self.shared.borrow_mut();
        // A kept frame's painting stays with it: the app no longer paints a view it left out.
        let kept = &self.run.shown;
        shared.paintings.retain(|screen, _| kept.keeps(*screen));
        shared.overflows.clear();
        let Ok(paintings) = beui::native::painting::ScreenPaintings::decode(payload) else {
            return;
        };
        for (screen, painting) in paintings.screens {
            shared.paintings.insert(ScreenId(screen), painting);
        }
        for (screen, overflows) in paintings.overflows {
            shared.overflows.insert(ScreenId(screen), overflows);
        }
    }

    fn drawing(&mut self) -> bool {
        if self.error.is_some() || !self.instances.has_mounted() {
            return false;
        }
        let drawing = self.run.session.granted_surface().is_some();
        drawing && self.run.pacing.drawing()
    }

    fn request_frame(&mut self, held: bool) {
        if self.error.is_some() {
            return;
        }
        let drawing = self.run.session.granted_surface().is_some();
        let seen = host::seen();
        let pass = host::pass();
        let ask = self.run.pacing.ask(pacing::Asking {
            drawing,
            seen,
            now: self.now(),
            pass,
            held,
            holds_input: self.backend.holds_input(),
        });
        self.awaiting_input = ask == pacing::Ask::AfterInput;
        match ask {
            pacing::Ask::Nothing | pacing::Ask::AfterInput => {}
            pacing::Ask::Later => host::request_repaint(),
            pacing::Ask::Draw => self.send(vec![AppCall::Draw {
                now_micros: self.now().as_micros() as u64,
                wall_micros: host::wall_clock().as_micros() as u64,
                seen,
            }]),
        }
        if let Some(delay) = self.run.pacing.wake_after(self.now(), drawing) {
            host::request_repaint_after(delay);
        }
        if drawing && self.run.pacing.animating() {
            host::note_animating();
        }
    }

    fn now(&self) -> Duration {
        host::now()
    }

    fn milliseconds(&self) -> u64 {
        host::milliseconds()
    }

    fn contain<R: Default>(&mut self, act: impl FnOnce(&mut Self) -> R) -> R {
        match be_wasm_panic::contain(|| act(self)) {
            Ok(done) => done,
            Err(panic) => {
                self.crashed(format!("be-host failed while running it: {panic}"));
                R::default()
            }
        }
    }

    fn crashed(&mut self, error: String) {
        if self.error.is_some() {
            return;
        }
        let first = error.lines().next().unwrap_or_default();
        be_host_base::notices::report_with(
            format!("{} stopped: {first}", self.name()),
            error.clone(),
        );
        self.stopped(error);
    }

    fn stopped(&mut self, error: String) {
        if self.error.is_some() {
            return;
        }
        self.error = Some(error);
        self.held_frame = None;
        self.late.clear();
        let _ = be_wasm_panic::contain(|| self.backend.shutdown());
        self.instances.forget_fetches(None);
        previews::forget(&self.app.identity.id);
        host::request_repaint();
    }

    fn detect_error(&mut self) {
        if self.error.is_some() {
            return;
        }
        if let Some(error) = self.backend.take_error() {
            self.crashed(error);
            return;
        }
    }

    fn serve(&mut self) {
        let answers = self.instances.take_answers();
        if !answers.is_empty() {
            self.backend.answer(answers);
        }
    }

    fn pump(&mut self) {
        if self.error.is_some() {
            return;
        }
        let now = self.milliseconds();
        let before = self.run.session.state().clone();
        let received = self.backend.receive();
        if *self.run.session.state() == SessionState::Idle && self.backend.ready() {
            self.run.session.start(now);
        }
        // A load that never finishes stops the app rather than leave it starting for ever.
        if *self.run.session.state() == SessionState::Idle
            && let Some(loading) = self.backend.loading_for()
        {
            let timeout = be_sdk_app_host::session::LOAD_TIMEOUT;
            if loading >= timeout {
                return self.stopped(format!("its module did not load within {timeout:?}"));
            }
            host::request_repaint_after(timeout - loading);
        }
        let mut forwarded = Vec::with_capacity(received.len());
        for heard in received {
            match heard {
                Heard::Hello(hello) => {
                    let accepted = self.run.session.connect(&hello, self.run.preferences());
                    self.backend.accept(&accepted);
                }
                Heard::ShutDown => self.run.session.shut_down(),
                Heard::Unanswered(error) => self.run.session.fail(SessionFailure::Protocol(error)),
                heard => forwarded.push(heard),
            }
        }
        self.deliver();
        self.run.session.tick(now);
        if *self.run.session.state() != before {
            host::request_repaint();
        }
        if let Some(deadline) = self.run.session.next_deadline() {
            host::request_repaint_after(Duration::from_millis(deadline.saturating_sub(now)));
        }
        match self.run.session.state() {
            SessionState::Idle | SessionState::Starting | SessionState::Running => {}
            SessionState::Failed(failure) => {
                let error = format!("The app session stopped: {failure:?}");
                self.crashed(error);
                return;
            }
            state => {
                let error = format!("The app session stopped: {state:?}");
                self.stopped(error);
                return;
            }
        }
        self.take_in(forwarded, host::presents_late() && !self.taking_in);
        let (count, longest) = self.backend.stepped();
        self.steps += count;
        if count > 0 {
            STEPS.with(|steps| {
                steps
                    .borrow_mut()
                    .entry(self.app.identity.id.clone())
                    .or_default()
                    .merge(beui::native::FrameTimes { count, longest });
            });
        }
        if let Some(took) = self.backend.took() {
            let id = &self.app.identity.id;
            for (name, duration) in [
                ("step", took.step),
                ("GPU calls", took.gpu),
                ("submit", took.submit),
            ] {
                be_host_base::performance::record_group_duration(
                    PACING,
                    &format!("{id} {name}"),
                    duration,
                );
            }
        }
        for image in previews::take_withdrawn(&self.app.identity.id) {
            self.backend.withdraw(image);
        }
        self.show_presented(|runtime| runtime.backend.received_frame());
    }

    /// Hears what the app sent after what a late present held back, in the order it came.
    /// Taken in `late` (`host::presents_late`, outside a poll), everything from the first
    /// present on is held again, for the next poll to hear.
    /// While a driven host holds the app back, nothing it sends is heard (`withheld`).
    fn take_in(&mut self, received: Vec<Heard>, late: bool) {
        if host::holds(&self.app.identity.id) {
            self.withheld.extend(received);
            return;
        }
        let mut forwarded = std::mem::take(&mut self.late);
        forwarded.append(&mut self.withheld);
        forwarded.extend(received);
        if late
            && let Some(first) = forwarded
                .iter()
                .position(|heard| matches!(heard, Heard::Presented(_)))
        {
            self.late = forwarded.split_off(first);
            host::request_repaint();
        }
        self.hear(forwarded);
    }

    /// Shows the frame `take` gives (the worker's last presented), unless a late present is
    /// held: its frame stays with the worker until the present is heard.
    fn show_presented(&mut self, take: impl FnOnce(&mut Self) -> Option<Frame>) {
        if self.late.is_empty()
            && self.withheld.is_empty()
            && !host::holds(&self.app.identity.id)
            && let Some(frame) = take(self)
        {
            self.received(frame);
        }
    }

    /// Shows a frame the app presented, unless it may paint what held children or docks go
    /// with: shown before the poll applies them, its painting (a dock's bar showing the tab it
    /// switched to) would sit a frame over the children it replaces. It is shown once they are
    /// applied, in `hear`.
    fn received(&mut self, frame: Frame) {
        if self.waits_for_children(frame.presents()) {
            self.held_frame = Some(frame);
            host::request_repaint();
            return;
        }
        self.held_frame = None;
        self.show_frame(frame);
    }

    /// Whether the frame of present `sequence` comes after the layout of children still held.
    fn waits_for_children(&self, sequence: u64) -> bool {
        self.run.holds.waits_for_children(sequence)
    }

    fn show_frame(&mut self, mut frame: Frame) {
        self.export_previews(&frame);
        if frame.composited() {
            let (damage, painted) = self.run.presents.damage_through(frame.presents());
            frame.set_damage(damage);
            self.shared.borrow_mut().paint(&painted);
            let release = self.run.shown.frame_shown(self.run.presents.shown());
            if release.kept {
                self.release_kept();
            }
            self.shared.borrow_mut().publish(
                self.run.layout(),
                self.run.shown.kept_placements(),
                Some(frame),
            );
            self.close_anchored(release.closed);
            self.frames += 1;
            be_host_base::performance::record_group_count(
                PACING,
                &format!("{} frames", self.app.identity.id),
                self.frames,
            );
        }
    }

    fn hear(&mut self, forwarded: Vec<Heard>) {
        let presents = forwarded
            .iter()
            .filter(|heard| matches!(heard, Heard::Presented(_)))
            .count() as u64;
        self.run.holds.heard_presents(presents);
        let mut answers = Vec::with_capacity(forwarded.len());
        if self.taking_in {
            self.release_presented(&mut answers);
        }
        let mut held = false;
        for heard in forwarded {
            match heard {
                Heard::LaidOut(commit) => {
                    let mut commit = *commit;
                    self.instances.translate(&mut commit, true);
                    let instances = &self.instances;
                    held |= self
                        .run
                        .holds
                        .heard_layout(&mut commit, |placements| instances.only_moves(placements));
                    answers.push(Answer::LaidOut(commit));
                }
                Heard::Presented(commit) => {
                    if let Some(presented) = &commit.presented {
                        self.run.holds.heard_painted(presented.sequence);
                    }
                    answers.push(Answer::Presented(commit));
                }
                heard @ (Heard::Paintings(_) | Heard::Layout(_) | Heard::FrameNeeded) => {
                    answers.push(Answer::from(heard));
                }
                heard if self.taking_in && self.run.holds.is_empty() => {
                    answers.push(Answer::from(heard));
                }
                heard => {
                    held = true;
                    self.run.holds.hold(Answer::from(heard));
                }
            }
        }
        if self.taking_in {
            self.release_presented(&mut answers);
        }
        if (held || presents > 0) && !self.run.holds.is_empty() {
            host::request_repaint();
        }
        self.apply(answers);
        if let Some(frame) = &self.held_frame
            && !self.waits_for_children(frame.presents())
            && let Some(frame) = self.held_frame.take()
        {
            self.show_frame(frame);
        }
        self.answer();
    }

    /// Moves the held answers into `answers` in order, up to the first children still waiting on
    /// the frame they came with.
    fn release_presented(&mut self, answers: &mut Vec<Answer>) {
        answers.extend(
            self.run
                .holds
                .release_presented()
                .into_iter()
                .map(|held| match held {
                    Held::Laid(laid) => Answer::Laid(laid),
                    Held::Answer(answer) => answer,
                }),
        );
    }

    fn export_previews(&mut self, frame: &Frame) -> bool {
        let shown: Vec<ScreenPlacement> = self
            .run
            .layout()
            .screens
            .iter()
            .filter(|placement| placement.view == ViewId::PREVIEW)
            .copied()
            .collect();
        if shown.is_empty() {
            return false;
        }
        let surfaces: Vec<u32> = shown.iter().map(|placement| placement.surface).collect();
        let painted = Backend::pictures(frame, &surfaces)
            .into_iter()
            .filter_map(|(surface, picture)| {
                let placement = shown
                    .iter()
                    .find(|placement| placement.surface == surface)?;
                Some(previews::Painted {
                    instance: placement.instance,
                    screen: placement.screen,
                    picture,
                    size: [placement.width, placement.height],
                })
            })
            .collect::<Vec<_>>();
        let exported = !painted.is_empty();
        previews::exported(&self.app.identity.id, painted);
        exported
    }

    /// Takes the app's screens. An anchored view they leave out stays, showing its last frame,
    /// until the frame that closed it is drawn (`Shown::place`): what the view showed may have moved
    /// into another of the app's surfaces (a dragged dock bar settling back into its band), which
    /// shows only with that frame, so it is never missing in between, as children come and go
    /// with the frame that fills their space. The app sends a layout ahead of the frame's commits.
    fn place(&mut self, layout: ScreenLayout) {
        let instances = &self.instances;
        let shown = self
            .run
            .place(layout, |screen| instances.is_anchored_screen(screen));
        self.laid_out(shown);
    }

    /// Lets the anchored views a layout closed go (`Release::closed`), once the frame that
    /// follows it has been presented and, where the host composites the app's surfaces, its
    /// pixels have arrived.
    fn close_anchored(&mut self, closed: Option<ScreenLayout>) {
        if let Some(layout) = closed {
            self.laid_out(layout);
        }
    }

    fn laid_out(&mut self, layout: ScreenLayout) {
        let shown: Vec<ScreenPlacement> = layout
            .screens
            .iter()
            .filter(|placement| placement.view == ViewId::PREVIEW)
            .copied()
            .collect();
        previews::keep(&self.app.identity.id, |instance, screen| {
            shown
                .iter()
                .any(|placement| placement.instance == instance && placement.screen == screen)
        });
        self.backend
            .export(shown.iter().map(|placement| placement.surface).collect());
        self.instances.keep_anchored(&layout);
        let instances = &self.instances;
        self.run.lay_out(layout, |placement| {
            (placement.view != ViewId::PREVIEW
                && instances.view_request_of(placement.screen).is_some())
            .then_some(*placement)
        });
        self.release_kept();
    }

    /// Lets go of each kept frame whose view is gone or whose new frame has been drawn, and of
    /// every texture neither the app's layout nor a kept frame holds.
    fn release_kept(&mut self) {
        let instances = &self.instances;
        self.run
            .shown
            .release_kept(self.run.presents.shown(), |screen| {
                instances.view_request_of(screen).is_some()
            });
        self.shared.borrow_mut().kept = self.run.shown.kept_placements();
        presenter::keep(self.surface, &self.run.retained_surfaces());
    }

    fn held_screens(&self) -> be_lib_stable_hash::HashSet<ScreenId> {
        self.run
            .holds
            .laid()
            .flat_map(|laid| self.laid_screens(laid))
            .collect()
    }

    fn laid_screens(&self, laid: &Laid) -> be_lib_stable_hash::HashSet<ScreenId> {
        laid.screens(|instance, view| self.instances.screen_id(instance, view))
    }

    fn lay(&mut self, laid: Laid) -> bool {
        let screens = self.laid_screens(&laid);
        let mut changed = self.instances.set_view_sizes(laid.sizes);
        changed |= self.instances.set_windows(laid.windows);
        let asking = laid.children.clone();
        for placements in laid.children {
            changed |= self.instances.set_children(placements);
        }
        self.instances.hear_keyboard_asks(&asking);
        self.instances.laid(laid.serial, &screens);
        changed |= self.report_docked();
        changed |= super::docks::heard(&self.app.identity.id, laid.docks);
        changed
    }

    fn report_docked(&self) -> bool {
        let mut framed: be_lib_stable_hash::HashMap<_, _> =
            self.instances.frame_children().into_iter().collect();
        let mut changed = false;
        for (placer, children) in self.instances.docked_children() {
            let frame = framed.remove(&placer).flatten();
            changed |= match self.instances.on_screen(placer) {
                true => super::docks::placed(placer, &children, frame),
                false => super::docks::offscreen(placer),
            };
        }
        for (placer, frame) in framed {
            changed |= match self.instances.on_screen(placer) {
                true => super::docks::placed(placer, &[], frame),
                false => super::docks::offscreen(placer),
            };
        }
        changed
    }

    fn apply(&mut self, answers: Vec<Answer>) {
        if answers.is_empty() {
            return;
        }
        let mut replies = Vec::new();
        let mut changed = false;
        for answer in answers {
            changed |= match answer {
                Answer::Layout(layout) => {
                    self.place(layout);
                    true
                }
                Answer::FrameNeeded => {
                    self.run.pacing.need();
                    true
                }
                Answer::MissingCharacters(missing) => {
                    replies.extend(self.fallbacks.answer(&missing).map(AppCall::Fonts));
                    false
                }
                Answer::Shell(mut call) => {
                    self.instances.translate(&mut call, true);
                    self.instances.shell_call(call)
                }
                Answer::Paintings(payload) => {
                    self.painted(&payload);
                    true
                }
                Answer::Editor(instance, answer) => {
                    let mut answered = (instance, answer);
                    self.instances.translate(&mut answered, true);
                    self.instances.answered(answered.0, answered.1)
                }
                Answer::Presented(presented) => self.present(presented),
                Answer::LaidOut(commit) => {
                    let changed = self.commit(commit);
                    self.relaid |= changed;
                    changed
                }
                Answer::Laid(laid) => {
                    let changed = self.lay(laid);
                    self.relaid |= changed;
                    changed
                }
                Answer::Blocks(instance, call) => self.instances.blocks_call(instance, call),
                Answer::Watch(instance, open) => self.instances.watch_published(instance, open),
                Answer::Unwatch(instance, open) => {
                    self.instances.unwatch_published(instance, open);
                    false
                }
                Answer::Published(instance, started) => {
                    self.instances.published_call(instance, started)
                }
                Answer::Debug(instance, call) => {
                    let mut asked = (instance, call);
                    self.instances.translate(&mut asked, true);
                    self.instances.debug_call(asked.0, asked.1)
                }
                Answer::Ended(op) => {
                    self.instances.ended(op);
                    false
                }
                Answer::Service(service) => {
                    self.instances.serve(service);
                    false
                }
                Answer::Network(instance, call) => {
                    self.instances.network(instance, call);
                    false
                }
                Answer::Withdrawn(op) => {
                    self.instances.withdraw(op);
                    false
                }
            };
        }
        self.send(replies);
        self.serve();
        self.answer();
        if changed {
            host::request_repaint();
        }
    }

    fn answer(&mut self) {
        let waiting = self.backend.waiting();
        let answers = self.instances.answers(&waiting);
        let accepted = self.instances.take_accepted();
        let backend = &mut self.backend;
        self.instances
            .relay(|replica, frame| backend.relay(replica, frame));
        let finished = self
            .instances
            .stream_fetches(|body, item| backend.stream_item(body, item));
        if !finished.is_empty() {
            self.backend.answer(finished);
        }
        self.backend.answer_watches(answers, accepted);
    }

    fn present(&mut self, presented: PresentCommit) -> bool {
        let PresentCommit {
            serial: _,
            repaint_after_micros,
            animating,
            presented,
            input_waiting,
        } = presented;
        let delay = repaint_after_micros.map(Duration::from_micros);
        self.run
            .pacing
            .presented(self.now(), animating, delay, input_waiting);
        if let Some(delay) = delay {
            host::request_repaint_after(delay);
        }
        let release = self.run.shown.presented(
            presented.as_ref().map(|presented| presented.sequence),
            self.run.presents.shown(),
        );
        if let Some(presented) = presented {
            // The browser's worker shows a present on its canvases as it makes it, so what each
            // surface holds changes now; natively it changes as the frame is shown (`show_frame`).
            #[cfg(target_arch = "wasm32")]
            self.shared.borrow_mut().paint(&presented.painted);
            self.run.presents.report(presented);
        }
        self.close_anchored(release.closed);
        if release.kept {
            self.release_kept();
        }
        self.drawn = self
            .run
            .layout()
            .screens
            .iter()
            .map(|placement| (placement.screen, (placement.width, placement.height)))
            .collect();
        false
    }

    fn commit(&mut self, commit: LayoutCommit) -> bool {
        let LayoutCommit {
            serial,
            sizes,
            reports,
            windows,
            children,
            window_requests,
            docks,
        } = commit;
        self.run.pacing.laid_out();
        for request in &window_requests {
            if let WindowRequest::Open(open) = request {
                self.instances.adopt_window(open, self.run.layout());
            }
        }
        self.instances.adopt_anchored(&reports, self.run.layout());
        let held = self.held_screens();
        let mut changed = self.instances.confirm(serial, &held);
        match self.instances.set_frame_reports(reports) {
            Ok(reported) => changed |= reported,
            Err(invalid) => {
                self.crashed(format!(
                    "it described its screen in an accessibility tree that is not one: {invalid}"
                ));
                return true;
            }
        }
        changed |= self.lay(Laid::now(serial, sizes, windows, children));
        changed |= self.instances.refresh_anchoring_views();
        changed |= super::docks::heard(&self.app.identity.id, docks);
        changed
    }

    /// Sends the app `messages`, asking it for a frame only for those that come with one
    /// (`Run::queue`, `Outbound::comes_with_frame`); `send_for_frame` asks for one for any.
    fn send<T: Into<Outbound>>(&mut self, messages: Vec<T>) {
        if messages.is_empty() || self.error.is_some() {
            return;
        }
        let messages = ready(
            &self.app.identity.id,
            &mut self.instances,
            &mut self.backend,
            messages.into_iter().map(Into::into).collect(),
        );
        let sending = self.run.queue(messages);
        self.backend_send(sending);
    }

    /// Sends the app `messages` it answers with a frame, asking it for one if there are any
    /// (`Run::send_for_frame`).
    fn send_for_frame<T: Into<Outbound>>(&mut self, messages: Vec<T>) {
        let Self {
            app,
            instances,
            backend,
            run,
            error,
            ..
        } = self;
        let messages = messages.into_iter().map(Into::into).collect();
        let sending = run.send_for_frame(messages, |messages| {
            error
                .is_none()
                .then(|| ready(&app.identity.id, instances, backend, messages))
        });
        self.backend_send(sending);
    }

    fn release_reported(&mut self) {
        let messages = self.instances.take_reported();
        self.send(messages);
    }

    fn deliver(&mut self) {
        let sending = self.run.deliverable();
        self.backend_send(sending);
    }

    fn backend_send(&mut self, sending: Vec<Outbound>) {
        if !sending.is_empty() {
            self.backend.send(sending);
        }
    }

    fn flush(&mut self) {
        self.pump();
        let presented = std::mem::take(&mut self.presented) || self.instances.has_mounted();
        if !presented {
            return;
        }
        self.shared
            .borrow_mut()
            .publish(self.run.layout(), self.run.shown.kept_placements(), None);
    }

}

pub fn install(setup: &beui::native::Setup, audio: super::AudioOutput) {
    super::audio::set_output(audio);
    install_with(presenter::install(setup));
}

/// Installs the runtime with no beui setup: no presenter and no gpu, so an app that asks for
/// the device is told there is none (guides/apps/runtime.md, "Headless"; `Headless`), and no
/// audio output, so an app that plays is told there is none.
pub fn install_headless() {
    HEADLESS.with(|headless| headless.set(true));
    install_with(Availability(Ok(())));
}

thread_local! {
    /// Whether this thread's runtime was installed headless, as its runtime's state is the
    /// thread's (`HOST`).
    static HEADLESS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether the runtime was installed headless (`install_headless`), where it runs only host
/// components, so only the apps that have one are ever staged to run.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn headless() -> bool {
    HEADLESS.with(std::cell::Cell::get)
}

fn install_with(availability: Availability) {
    super::backend::hand_over_device();
    HOST.with(|host| {
        let mut host = host.borrow_mut();
        host.availability = availability;
        for app in host.warming.take().unwrap_or_default() {
            let _ = host.runtime(&app);
        }
    });
    super::backend::discard_prepared();
}

pub fn exiting() {
    let runtimes = HOST.with(|host| {
        let mut host = host.borrow_mut();
        host.availability = Availability::missing();
        host.warming = None;
        std::mem::take(&mut host.runtimes)
    });
    super::backend::discard_prepared();
    for (_, mut runtime) in runtimes {
        runtime.instances.close_all();
        runtime.stop();
    }
    presenter::stop();
}

pub fn replace_gpu(setup: &beui::native::Setup) {
    install_with(presenter::install(setup));
    HOST.with(|host| {
        for runtime in host.borrow_mut().runtimes.values_mut() {
            runtime.restart();
        }
    });
}

pub fn creation(slot: CreationSlot<'_>) -> CreationState {
    let CreationSlot {
        app,
        block_types,
        client_id,
        instance,
        role,
    } = slot;
    HOST.with(|host| {
        let mut host = host.borrow_mut();
        let runtime = match host.runtime(app) {
            Ok(runtime) => runtime,
            Err(error) => return CreationState::Failed(error),
        };
        let ready = runtime.contain(|runtime| {
            runtime.error.is_none().then(|| {
                let ready =
                    runtime
                        .instances
                        .report_creation(instance, client_id, block_types, role);
                runtime.release_reported();
                ready
            })
        });
        match (ready, runtime.error.clone()) {
            (_, Some(error)) => CreationState::Failed(error),
            (Some(true), None) => CreationState::Ready,
            (Some(false) | None, None) => CreationState::Starting,
        }
    })
}

/// Starts a host component (the manifest's `hosts`, guides/apps/host_services.md, "Host
/// components") on `block`: an instance with no view, which opens once its app is up and runs
/// until `close`.
pub fn host(
    app: &AppManifest,
    block_types: &Arc<crate::AppCatalog>,
    client_id: Uuid,
    instance: EditorInstanceId,
    host: Uuid,
    block: crate::EditorBlock,
) -> CreationState {
    creation(CreationSlot {
        app,
        block_types,
        client_id,
        instance,
        role: InstanceRole::Host(host, block),
    })
}

/// With a driven host's clock stopped, waits until every app's steps on what the host sent
/// it have finished, up to `STOPPED_CLOCK_FRAME_BUDGET`, so what the poll takes in, and so
/// which frame shows it, does not depend on how fast an app's thread ran (guides/apps/runtime.md,
/// Frames and pacing). Logs the apps it waited on when it gives up.
fn finish_steps(runtimes: &mut HashMap<String, Runtime>) {
    let deadline = Deadline::at(Instant::now() + pacing::STOPPED_CLOCK_FRAME_BUDGET);
    loop {
        let rung = be_wasm_guest_host::bell::rung();
        let mut stepping = Vec::new();
        for (app_id, runtime) in runtimes.iter_mut() {
            if runtime.error.is_none() && !runtime.backend.steps_finished() {
                stepping.push(app_id.as_str());
            }
        }
        if stepping.is_empty() {
            return;
        }
        if !be_wasm_guest_host::bell::wait(rung, deadline) {
            eprintln!(
                "be-host: a stopped clock's poll went on after {} s with apps still stepping: {}",
                pacing::STOPPED_CLOCK_FRAME_BUDGET.as_secs(),
                stepping.join(", ")
            );
            return;
        }
    }
}

pub fn poll() {
    let pass = host::pass();
    HOST.with(|host| {
        let mut host = host.borrow_mut();
        if host::clock_stopped() {
            finish_steps(&mut host.runtimes);
        }
        for runtime in host.runtimes.values_mut() {
            runtime.contain(|runtime| {
                if std::mem::take(&mut runtime.restart_asked) {
                    runtime.restart();
                }
                runtime.detect_error();
                runtime.taking_in = true;
                runtime.pump();
                runtime.taking_in = false;
                runtime.begin_frame(pass);
            });
        }
        let grabbed = host
            .runtimes
            .values()
            .any(|runtime| runtime.instances.grabbing());
        if host.grabbed != grabbed {
            host.grabbed = grabbed;
            be_host_base::host::set_grab(grabbed);
        }
        if let Some(wake) = host.stop_idle(host::now()) {
            host::request_repaint_after(wake);
        }
    });
}

pub fn settle() -> bool {
    let pass = host::pass();
    HOST.with(|host| {
        let mut host = host.borrow_mut();
        let host = &mut *host;
        let origin = host.origin;
        let deadline = host
            .clock
            .deadline(pass, host::clock_stopped(), origin.elapsed());
        let asked: Vec<String> = host
            .runtimes
            .iter_mut()
            .filter_map(|(id, runtime)| {
                runtime.take_relaid();
                runtime
                    .contain(|runtime| runtime.ask(pass))
                    .then(|| id.clone())
            })
            .collect();
        request_frames(&mut host.runtimes, &asked);
        let mut asked = Asked {
            runtimes: &mut host.runtimes,
            asked: &asked,
            origin,
        };
        host.clock.settle(&mut asked, deadline)
    })
}

pub fn begin_frame(
    next_present: Option<Instant>,
    refresh: Option<Duration>,
    prepared: Option<Instant>,
) {
    HOST.with(|host| {
        let mut host = host.borrow_mut();
        let origin = host.origin;
        let since = |at: Instant| at.saturating_duration_since(origin);
        host.clock
            .begin_frame(next_present.map(since), refresh, prepared.map(since));
    });
}

pub fn busy() -> Vec<String> {
    HOST.with(|host| {
        let mut host = host.borrow_mut();
        let mut reasons: Vec<String> = host
            .runtimes
            .iter_mut()
            .flat_map(|(id, runtime)| {
                runtime
                    .contain(Runtime::busy)
                    .into_iter()
                    .map(move |reason| format!("the app {id} {reason}"))
            })
            .collect();
        reasons.sort();
        reasons
    })
}

pub fn start_frames(laying_out: bool) {
    let pass = host::pass();
    HOST.with(|host| {
        let mut host = host.borrow_mut();
        let started: Vec<String> = host
            .runtimes
            .iter_mut()
            .filter_map(|(id, runtime)| {
                runtime
                    .contain(|runtime| runtime.start(pass))
                    .then(|| id.clone())
            })
            .collect();
        if !laying_out {
            request_frames(&mut host.runtimes, &started);
        }
    });
}

pub fn flush() {
    HOST.with(|host| {
        for runtime in host.borrow_mut().runtimes.values_mut() {
            runtime.contain(Runtime::flush);
        }
    });
}

/// The block the session's shell says has the focus (`set_focus`), which every editor's
/// focused-block watch answers.
pub(crate) fn focus() -> Focus {
    HOST.with(|host| host.borrow().focus.clone())
}

pub fn set_focus(block: Option<(Uuid, Uuid)>, editor: Option<Uuid>, via: Vec<Uuid>) {
    HOST.with(|host| {
        let mut host = host.borrow_mut();
        let focus = Focus { block, editor, via };
        if host.focus == focus {
            return;
        }
        host.focus = focus.clone();
        for runtime in host.runtimes.values_mut() {
            if runtime.instances.set_focus(focus.clone()) {
                runtime.run.pacing.need();
            }
        }
    });
}

struct Watches;

impl be_host_base::watches::WatchHost for Watches {
    fn published(&self, open: be_sdk_api::ops::MethodId, value: Arc<Vec<u8>>) {
        HOST.with(|host| {
            let mut host = host.borrow_mut();
            for runtime in host.runtimes.values_mut() {
                if runtime.instances.publish(open, Arc::clone(&value)) {
                    runtime.run.pacing.need();
                    host::request_repaint();
                }
            }
        });
    }

    fn watched(&self, open: be_sdk_api::ops::MethodId) -> bool {
        HOST.with(|host| {
            host.borrow()
                .runtimes
                .values()
                .any(|runtime| runtime.instances.watches_published(open))
        })
    }

    fn take_calls(&self, accept: &mut dyn FnMut(&be_sdk_api::ops::Started) -> bool) {
        HOST.with(|host| {
            let mut host = host.borrow_mut();
            let mut runtimes: Vec<_> = host.runtimes.iter_mut().collect();
            runtimes.sort_by_key(|(left, _)| *left);
            for (_, runtime) in runtimes {
                runtime.instances.take_calls(accept);
            }
        });
    }
}

pub fn close(app_id: &str, instance: EditorInstanceId) {
    super::instances::want_presence(instance, false);
    super::docks::forget(instance);
    with(app_id, |runtime| {
        let messages = runtime
            .instances
            .remove(instance)
            .then(|| vec![Outbound::Close(instance)]);
        if let Some(messages) = messages {
            runtime.send(messages);
        }
        runtime.release_kept();
    });
}

/// Asks an instance to render a representation of its copy `serial`; an
/// `InstanceEvent::Rendered` with the request it answers answers it. `None` when
/// the instance is gone.
pub fn render_clip(
    app_id: &str,
    instance: EditorInstanceId,
    serial: u64,
    format: String,
) -> Option<u64> {
    with(app_id, |runtime| {
        let (messages, request) = runtime.instances.render_clip(instance, serial, format);
        runtime.send(messages);
        request
    })
    .flatten()
}

/// The ids of the running apps, sorted: `running` without a status built for each.
pub fn app_ids() -> Vec<String> {
    HOST.with(|host| {
        let mut ids: Vec<_> = host.borrow().runtimes.keys().cloned().collect();
        ids.sort();
        ids
    })
}

fn session() -> Session {
    let surface = SurfaceSpec {
        format: SurfaceFormat::Rgba8Unorm,
        render: presenter::rendered(),
    };
    Session::new(HOST_NAME, Some(surface))
}

#[derive(Clone, Debug, PartialEq)]
struct Placer {
    app: String,
    instance: EditorInstanceId,
    view: ViewId,
}

/// Hands the editor `instance`'s view `screen` what a paste read for it brought, while that view
/// still has the keyboard (`Instances::paste_into`).
pub fn paste_into(
    app_id: &str,
    instance: EditorInstanceId,
    screen: ScreenId,
    item: be_sdk_api::ClipItem,
) {
    with(app_id, |runtime| {
        let messages = runtime.instances.paste_into(instance, screen, item);
        runtime.send_for_frame(messages);
    });
    host::request_repaint();
}

pub(super) fn with<R>(app_id: &str, act: impl FnOnce(&mut Runtime) -> R) -> Option<R> {
    HOST.with(|host| {
        host.borrow_mut()
            .runtimes
            .get_mut(app_id)?
            .contain(|runtime| Some(act(runtime)))
    })
}

#[cfg(test)]
mod tests;
