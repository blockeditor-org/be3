//! What a host that can record (`be_host_root::keeper`) shows beside its root
//! (projects/be3/guides/apps/runtime.md, Reports): be-reports, on a thread of its own
//! (`be_host_root::aside`), so a root that is held in a step or stopped keeps nobody from the
//! list. While it records, be-reports has the strip along the window's top, and the root a window
//! that much shorter (`RootShell::area_under`); while the list is open it has the whole window, and all
//! its input.
//!
//! A moment is marked between two steps of the root, at the time of the press that asks it, and
//! what the window shows as that frame ends is its picture. A guest that stops by itself marks one
//! too, and as the root is the one that did, the list opens once that is kept.

use std::{
    cell::RefCell,
    collections::VecDeque,
    mem::take,
    rc::Rc,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use be_host_root::{
    aside::{Aside, Ask, Handed, Pace, Serves, Start},
    keeper::{self, AppShot, Fault, Keeper, Moment, Shot, Told, Zip},
};
use be_lib_layers::Surface;
use be_lib_ui_types::{ClipItem, window::WindowId};
use be_sdk_api::{FileSave, SavedFile};
use be_wasm_root_api::{
    AskedOfWindow, ImeShown, KeptReports, ReportPicture, Reporting, SafeArea, SavedReports,
    ShownWindow, Shows, WindowSize,
};
use be_wasm_root_host::{AskedOfRecording, AskedOfReports, Root};
use beui::{Input, PenPhase, TouchPhase};

use super::{Requests, RootShell, Run, Taken, platform::Clipped, window};

mod routes;
use routes::{Routes, To};

/// How high the strip is, in points, under what the platform keeps clear.
const STRIP: f32 = 20.0;

/// How long the window is kept unseen at most for be-reports to draw first.
const WAITED: Duration = Duration::from_secs(3);

/// Where it ends, in points, under the `clear` the platform keeps clear.
fn strip(clear: f32, scale: f32) -> f32 {
    ((clear + STRIP) * scale).round() / scale
}

pub(super) struct Reports {
    keeper: Arc<dyn Keeper>,
    aside: Option<Aside<Served>>,
    display: be_wasm_host::Display,
    /// Whether be-reports failed: the host then goes on as one that cannot record.
    failed: bool,
    /// Whether the host is behind other apps, or closing, where its system may end it.
    behind: bool,
    /// Whether the session is locked: a moment can be marked, and the list does not open.
    locked: bool,
    /// What the keeper's thread and the file dialogs left for the frame thread.
    left: Arc<Left>,
    input: Vec<Taken>,
    routes: Routes,
    /// What be-reports was last told to show, and whether it is to be told again.
    reporting: Reporting,
    tells: bool,
    /// When the strip was last pressed, until the mark that press asks.
    pressed: Option<Instant>,
    /// The moments marked by key since the last frame.
    marks: Vec<Instant>,
    /// The reports that wait for what the window shows.
    shots: Vec<u64>,
    /// What be-reports last asked of the window.
    asked: AskedOfWindow,
    /// What its last picture has to see, once it drew one.
    to_see: Option<Shows>,
    /// When it started, or was yet to, by the frame clock.
    since: Option<Instant>,
    ime: Option<Vec<u8>>,
    pasted: Rc<RefCell<Vec<(u64, Option<ClipItem>)>>>,
    tree: be_sdk_app_host::accessibility::Graft,
    pub(super) painting: bool,
    /// When the frame made last was, until it is presented, and when those presented last were made
    /// and then presented.
    made: Option<Instant>,
    presented: VecDeque<(Instant, Instant)>,
    /// When the display last showed one (`Pacing::last_shown`).
    shown: Option<Instant>,
}

/// How many frames may be presented and not shown yet.
const UNDER_WAY: usize = 4;

/// What is left for the frame thread, which it is woken for.
#[derive(Default)]
struct Left {
    /// Whether what the keeper has changed.
    changed: AtomicBool,
    answers: Mutex<Vec<Answer>>,
}

enum Answer {
    /// Of these reports.
    Zipped(Vec<u64>, Result<Zip, String>),
    Saved(Result<Option<SavedReports>, String>),
    Picture(u64, Option<ReportPicture>),
}

impl Left {
    fn answer(&self, answer: Answer) {
        let mut answers = self.answers.lock().unwrap_or_else(PoisonError::into_inner);
        answers.push(answer);
        drop(answers);
        be_host_base::host::wake();
    }

    fn take(&self) -> Vec<Answer> {
        take(&mut *self.answers.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn owes(&self) -> bool {
        let answers = self.answers.lock().unwrap_or_else(PoisonError::into_inner);
        self.changed.load(Ordering::SeqCst) || !answers.is_empty()
    }
}

/// Serves be-reports `be3:root/reports`.
struct Served;

enum Asked {
    Reports(AskedOfReports),
    Clipboard(Clipped),
}

impl Serves for Served {
    type Asked = Asked;

    fn serve(root: Root) -> Root {
        root.showing_reports()
    }

    fn take_asked(root: &mut Root) -> Vec<Asked> {
        let clipped = Clipped::take(root);
        root.take_asked_of_reports()
            .into_iter()
            .map(Asked::Reports)
            .chain((!clipped.is_empty()).then_some(Asked::Clipboard(clipped)))
            .collect()
    }
}

impl Reports {
    /// Those `keeper` keeps, shown in the settings of `kept`, which the root had the host keep.
    pub(super) fn new(keeper: Arc<dyn Keeper>, kept: Vec<u8>) -> Self {
        let recording = keeper.recording().now;
        Self {
            keeper,
            aside: None,
            display: be_wasm_host::Display::default(),
            failed: false,
            behind: false,
            locked: false,
            left: Arc::default(),
            input: Vec::new(),
            routes: Routes::default(),
            reporting: Reporting {
                recording,
                kept,
                ..Reporting::default()
            },
            tells: true,
            pressed: None,
            marks: Vec::new(),
            shots: Vec::new(),
            asked: AskedOfWindow::nothing(None),
            to_see: None,
            since: None,
            ime: None,
            pasted: Rc::default(),
            tree: be_sdk_app_host::accessibility::Graft::new(
                beui::native::accessibility::next_document_id(),
            ),
            painting: false,
            made: None,
            presented: VecDeque::new(),
            shown: None,
        }
    }

    /// The root had the host keep `kept`.
    pub(super) fn root_keeps(&mut self, kept: &[u8]) {
        self.reporting.kept = kept.to_vec();
        self.tells = true;
    }

    pub(super) fn recorder(&self) -> Option<Arc<dyn be_wasm_host::tape::Recorder>> {
        self.keeper.recorder()
    }

    /// The frame made last was presented.
    pub(super) fn presented(&mut self) {
        if let Some(made) = self.made.take() {
            self.presented.push_back((made, Instant::now()));
            if self.presented.len() > UNDER_WAY {
                self.presented.pop_front();
            }
        }
    }

    /// The display showed one presented before `at`, if it did since this was last called.
    fn shows(&mut self, at: Option<Instant>) {
        let Some(shown) = at.filter(|_| at != self.shown) else {
            return;
        };
        self.shown = at;
        let mut before = self.presented.iter().rev();
        if let Some((made, _)) = before.find(|(_, presented)| *presented <= shown) {
            self.keeper.shown(*made, shown);
        }
    }

    /// Has `root` hear how the host records.
    pub(super) fn tell(&self, root: &mut Root) {
        root.can_record(self.keeper.recording());
    }

    /// Starts be-reports, while there is anything for it to show.
    pub(super) fn start(&mut self, device: be_wasm_root_api::Device, sim: Option<&super::Sim>) {
        if self.failed || !(self.strip() || self.covers()) {
            return;
        }
        self.keeper.read();
        self.to_see = None;
        self.since = None;
        let started = Aside::start(Start {
            app: be_host_root::BE_REPORTS.to_owned(),
            device,
            display: self.display.clone(),
            clock: sim.map_or_else(Default::default, |sim| sim.clock.clone()),
            pacer: sim.map(|sim| sim.pacer.clone()),
        });
        match started {
            Ok(aside) => self.aside = Some(aside),
            Err(why) => return self.fail(&why),
        }
        self.tells = true;
        self.tree = be_sdk_app_host::accessibility::Graft::new(
            beui::native::accessibility::next_document_id(),
        );
    }

    /// Lets go of be-reports, whose device is gone.
    pub(super) fn let_go(&mut self, simulated: bool) {
        self.aside = None;
        self.asked = AskedOfWindow::nothing(None);
        self.ime = None;
        self.display = window::display(simulated);
    }

    /// Connects it to the window's `setup`, sharing the device `root` draws on if it has one.
    pub(super) fn connect(
        &mut self,
        setup: &be_lib_window_system::app::Setup,
        root: &be_wasm_host::Display,
        simulated: bool,
    ) {
        if !self.display.connect_beside(root) {
            window::connect_display(&self.display, setup, simulated);
        }
        let (waker, left) = (setup.waker.clone(), Arc::clone(&self.left));
        self.keeper.watch(Arc::new(move |told| {
            if let Told::Changed = told {
                left.changed.store(true, Ordering::SeqCst);
            }
            waker.wake();
        }));
        self.wakes(&setup.waker);
    }

    fn wakes(&self, waker: &be_lib_window_system::app::Waker) {
        if let Some(aside) = &self.aside {
            let waker = waker.clone();
            aside.on_wake(move || waker.wake());
        }
    }

    fn fail(&mut self, why: &str) {
        eprintln!("be-host: be-reports stopped, so nothing marks a moment any more: {why}");
        self.failed = true;
        self.aside = None;
        self.painting = false;
        self.marks.clear();
        self.shots.clear();
    }

    /// Whether the strip shows.
    fn strip(&self) -> bool {
        self.reporting.recording && !self.failed
    }

    /// Whether the list has the window.
    pub(super) fn covers(&self) -> bool {
        self.reporting.open
    }

    /// Whether it has the keyboard, over the host's `focused` window.
    pub(super) fn has_keyboard(&self) -> bool {
        self.reporting.open && self.routes.focused.is_none_or(WindowId::is_main)
    }

    /// Whether be-reports shows that the root stopped, or is about to, and the person closes the
    /// host.
    pub(super) fn outlives(&self) -> bool {
        self.strip() && !self.locked
    }

    /// How far down the root's window starts in the host's, in points: whole pixels, `scale` to the
    /// point, as what shows there is as sharp only so.
    pub(super) fn top(&self, safe_area: beui::Sides, scale: f32) -> f32 {
        if self.strip() {
            strip(safe_area.top, scale)
        } else {
            0.0
        }
    }

    pub(super) fn stopped(&mut self, app: &str, why: &str) {
        if !self.strip() {
            return;
        }
        self.keeper.fault(Fault {
            guest: app.to_owned(),
            why: why.to_owned(),
        });
        self.reporting.stopped = Some(why.to_owned());
        self.tells = true;
    }

    /// Hears `input`, in the window's pixels at `scale` to the point, and answers what the root
    /// hears of it. `top` is where the root's window starts, in points.
    pub(super) fn hear(
        &mut self,
        window: WindowId,
        input: &Input,
        (scale, top): (f32, f32),
        time: Option<Instant>,
        locked: bool,
    ) -> Option<Input> {
        if !self.strip() && !self.reporting.open {
            return Some(input.clone());
        }
        let at = time.unwrap_or_else(beui::reactive::now);
        if self.strip()
            && let Some(marks) = self.routes.marks(input)
        {
            if marks {
                self.marks.push(at);
                be_host_base::host::wake();
            }
            return None;
        }
        let to = self.routes.route(window, input, top * scale, locked);
        if let Input::Key(key) = input
            && key.pressed
        {
            self.pressed = None;
        }
        let mut hears = |input| {
            let taken = Taken::Input(WindowId::MAIN, input, scale, time);
            self.input.push(taken);
        };
        if let To::Reports | To::Both | To::Crossed { reports: true } = to {
            hears(input.clone());
            if let Input::PointerButton { pressed: true, .. }
            | Input::Touch {
                phase: TouchPhase::Start,
                ..
            }
            | Input::Pen {
                phase: PenPhase::Down(_),
                ..
            } = input
            {
                self.pressed = Some(at);
            }
        } else if let To::Crossed { reports: false } = to {
            hears(Input::PointerLeft);
        }
        match to {
            To::Root | To::Both | To::Crossed { reports: false } => Some(input.clone()),
            To::Crossed { reports: true } => Some(Input::PointerLeft),
            To::Reports => None,
        }
    }

    /// What the window is asked for be-reports in the root's place, while its input is.
    pub(super) fn requests(&self, root: Requests) -> Option<Requests> {
        let open = self.reporting.open;
        if open && !self.routes.pointed.is_main() {
            return Some(Requests {
                handles_back: self.asked.handles_back,
                ..root
            });
        }
        (open || self.routes.pointer).then(|| Requests {
            cursor: beui::CursorIcon::from_name(&self.asked.cursor).unwrap_or_default(),
            cursor_window: None,
            pointer_locked: false,
            every_sample: self.asked.every_sample,
            handles_back: match open {
                true => self.asked.handles_back,
                false => root.handles_back,
            },
            fullscreen: root.fullscreen,
        })
    }

    /// What there is to see of it, none while the window waits for it: no longer than `WAITED`, so
    /// one that never draws keeps nobody from the root.
    fn to_see(&mut self, context: &beui::native::Context) -> Option<Shows> {
        if self.to_see.is_none() {
            let now = context.clock().now();
            let waited = now.saturating_duration_since(*self.since.get_or_insert(now));
            match WAITED.checked_sub(waited).filter(|left| !left.is_zero()) {
                Some(left) => context.request_repaint_after(left),
                None => return Some(Shows::Nothing),
            }
        }
        self.to_see
    }

    pub(super) fn ask_painting(&mut self) {
        self.painting = self.aside.is_some();
    }

    pub(super) fn wants_shot(&self) -> bool {
        !self.shots.is_empty()
    }

    /// What the window showed as the last marks were made, and the `apps` in it: nothing without a
    /// renderer.
    pub(super) fn shot(
        &mut self,
        capture: Option<beui::native::Capture>,
        apps: impl Fn() -> Vec<AppShot>,
    ) {
        for report in take(&mut self.shots) {
            if let Some(capture) = &capture {
                self.keeper.shot(
                    report,
                    Shot {
                        width: capture.width,
                        height: capture.height,
                        pixels: capture.rgba.clone(),
                    },
                    &apps,
                );
            }
        }
        if self.reporting.stopped.is_some() {
            be_host_base::host::wake();
        }
    }

    pub(super) fn busy(&self) -> Option<&'static str> {
        if self.keeper.busy() {
            return Some("the reports are read or written");
        }
        let owes = self.tells || self.wants_shot() || !self.marks.is_empty() || self.left.owes();
        let draws = self.aside.as_ref().is_some_and(Aside::busy);
        (owes || draws || self.painting).then_some("be-reports has a frame to draw")
    }

    /// When be-reports wants its next frame, if the host asks for each.
    pub(super) fn next(&self) -> Option<Duration> {
        self.aside.as_ref()?.next()
    }

    /// The host is in front on `device`, or, with none, closes or may be ended by its system.
    pub(super) fn in_front(&mut self, device: Option<&be_wasm_root_api::Device>) {
        self.behind = device.is_none();
        self.keeper.in_front(device);
    }

    /// The root starts, where the host is.
    pub(super) fn root_starts(&self, device: &be_wasm_root_api::Device) {
        if !self.behind {
            self.keeper.in_front(Some(device));
        }
    }

    /// What recording costs, for the performance report.
    pub(super) fn cost(&self) -> String {
        self.keeper.cost()
    }

    /// The system may end the host from here on: what was recorded is on the disk, and what was
    /// deleted off it, or `finish` waited long enough.
    pub(super) fn leave(&mut self) {
        self.in_front(None);
        self.keeper.forget_deleted();
        self.keeper.finish();
    }

    /// The host ends as it panicked: by itself.
    pub(super) fn finish(&self) {
        self.keeper.finish();
    }

    /// Asks the person where to put the file of `reports`, or says why there is none.
    fn zipped(&self, reports: Vec<u64>, zipped: Result<Zip, String>) {
        let left = Arc::clone(&self.left);
        let Zip {
            bytes,
            without,
            small,
        } = match zipped {
            Ok(zip) => zip,
            Err(why) => return left.answer(Answer::Saved(Err(why))),
        };
        let keeper = Arc::clone(&self.keeper);
        let file = SavedFile {
            name: keeper::ZIP.to_owned(),
            mime_type: "application/zip".to_owned(),
            data: bytes,
        };
        be_host_base::host::save_file(file, move |saved| {
            let with = |kept| SavedReports {
                kept,
                without,
                small,
            };
            match saved {
                FileSave::Saved => left.answer(Answer::Saved(Ok(Some(with(None))))),
                FileSave::Cancelled => left.answer(Answer::Saved(Ok(None))),
                FileSave::Failed(why) => {
                    let kept = move |path: Result<std::path::PathBuf, String>| {
                        left.answer(Answer::Saved(path.map(|path| {
                            let path = path.display().to_string();
                            Some(with(Some(KeptReports { path, why })))
                        })));
                    };
                    keeper.keep(reports, Box::new(kept));
                }
            }
        });
    }
}

impl RootShell {
    /// Has the keeper hear what the windows show in this frame, which is seen.
    pub(super) fn record_frame(&mut self, context: &beui::native::Context) {
        let (Some(reports), Some(root)) = (&mut self.reports, &self.root) else {
            return;
        };
        // In space the root's windows are pictures in those of another.
        if !reports.keeper.recording().now || self.over.is_some() || !context.pacing().seen() {
            return;
        }
        let pacing = context.pacing();
        reports.shows(pacing.last_shown());
        let made = Instant::now();
        reports.made = Some(made);
        let windows = self.surfaces.framed(root);
        reports.keeper.framed(made, pacing.next_present(), windows);
    }

    /// The part of the window, all of it `rect`, that the root has: under the strip.
    pub(super) fn area_under(
        &mut self,
        context: &beui::native::Context,
        mut rect: beui::Rect,
    ) -> beui::Rect {
        let (safe_area, scale) = (context.windows().safe_area(), context.pixels_per_point());
        let reports = self.reports.as_ref();
        let top = reports.map(|reports| reports.top(safe_area, scale));
        self.surfaces.top = top.unwrap_or_default();
        rect.min.y += self.surfaces.top;
        rect
    }

    /// Serves be-reports, asks it for its frame and shows the last it drew, over the window, all of
    /// it `rect`.
    pub(super) fn frame_reports(
        &mut self,
        context: &beui::native::Context,
        time: Duration,
        rect: beui::Rect,
    ) {
        let Some(mut reports) = self.reports.take() else {
            return;
        };
        let locked = super::platform::locked(&self.core);
        if std::mem::replace(&mut reports.locked, locked) != locked && locked {
            self.open_reports(&mut reports, false);
        }
        self.serve_reports(&mut reports, context);
        if reports.failed {
            // The app has its window back, and the host is one that cannot record.
            self.open_reports(&mut reports, false);
        }
        if !reports.strip() && !reports.covers() {
            reports.tells = false;
            reports.painting = false;
            if reports.aside.take().is_some() {
                self.surfaces.show_reports(None, &mut self.document);
            }
        } else if reports.aside.is_none() {
            // The list opened in a host that does not record.
            reports.start(self.device(), self.sim.as_ref());
            if let Some(waker) = &self.waker {
                reports.wakes(waker);
            }
            if reports.failed {
                self.open_reports(&mut reports, false);
            }
        }
        if reports.aside.is_some()
            && let Err(why) = self.show_reports(&mut reports, context, time, rect)
        {
            reports.fail(&why);
            self.surfaces.show_reports(None, &mut self.document);
            self.open_reports(&mut reports, false);
            context.request_repaint();
        }
        let to_see = match reports.aside {
            Some(_) => reports.to_see(context),
            None => Some(Shows::Nothing),
        };
        self.surfaces.set_over(to_see, &mut self.document);
        self.reports = Some(reports);
    }

    /// Does what was asked of the reports since the last frame.
    fn serve_reports(&mut self, reports: &mut Reports, context: &beui::native::Context) {
        for asked in self
            .root
            .as_mut()
            .map(Root::take_asked_of_recording)
            .unwrap_or_default()
        {
            match asked {
                AskedOfRecording::Record(on) => {
                    reports.keeper.record(on);
                    reports.reporting.recording = reports.keeper.recording().now;
                    reports.tells = true;
                    context.request_repaint();
                }
                AskedOfRecording::ShowReports => self.open_reports(reports, true),
            }
            if let Some(root) = &mut self.root {
                reports.tell(root);
            }
        }
        for answer in reports.left.take() {
            // Whoever asked may be gone: the file the person asked for is saved all the same.
            let tell = |answer: Box<dyn FnOnce(&mut Root) + Send>| {
                if let Some(aside) = &reports.aside {
                    aside.before(move |root| {
                        answer(root);
                        Ok(())
                    });
                }
            };
            match answer {
                Answer::Zipped(ids, zipped) => reports.zipped(ids, zipped),
                Answer::Picture(report, picture) => {
                    tell(Box::new(move |root| root.answer_picture(report, &picture)));
                }
                Answer::Saved(saved) => tell(Box::new(move |root| root.answer_saved(&saved))),
            }
        }
        if reports.failed {
            return;
        }
        if reports.left.changed.swap(false, Ordering::SeqCst) {
            reports.tells = true;
        }
        for at in take(&mut reports.marks) {
            self.mark(reports, context, at, None);
        }
        for fault in reports.keeper.take_faults() {
            self.mark(reports, context, context.clock().now(), Some(fault));
        }
        // Once what the window showed of it is kept.
        if reports.reporting.stopped.is_some() && !reports.reporting.open && !reports.wants_shot() {
            self.open_reports(reports, true);
        }
    }

    /// Marks the moment `at` on the frame clock.
    fn mark(
        &mut self,
        reports: &mut Reports,
        context: &beui::native::Context,
        at: Instant,
        fault: Option<Fault>,
    ) {
        let since = context.clock().now().saturating_duration_since(at);
        let at = beui::reactive::wall_clock().saturating_sub(since);
        let report = reports.keeper.mark(Moment {
            at,
            fault,
            performance: self.report.text(
                Instant::now(),
                &(crate::report::threads_line(&self.threads) + &reports.keeper.cost()),
            ),
            device: self.device(),
        });
        reports.shots.push(report);
        reports.reporting.marked = Some(super::nanos(at));
        reports.tells = true;
        context.request_repaint();
    }

    /// Closes the list, if it is open.
    pub(super) fn close_reports(&mut self) {
        if let Some(mut reports) = self.reports.take() {
            self.open_reports(&mut reports, false);
            self.reports = Some(reports);
        }
    }

    /// Opens the list over the window, unless the session is locked, or closes it: the root hears
    /// that its window lost the pointers and the keyboard, or has the keyboard again.
    fn open_reports(&mut self, reports: &mut Reports, open: bool) {
        let open = open && !reports.locked;
        if std::mem::replace(&mut reports.reporting.open, open) == open {
            return;
        }
        if !open {
            reports.keeper.forget_deleted();
        }
        reports.tells = true;
        reports.pressed = None;
        reports.routes.open(open);
        self.surfaces.cover(open, &mut self.document);
        // Neither has a place.
        let gives = |window, input| Taken::Input(window, input, 1.0, None);
        let focused = reports.routes.focused.is_some_and(WindowId::is_main);
        reports.input.extend([
            gives(WindowId::MAIN, Input::PointersCancelled),
            gives(WindowId::MAIN, Input::Focus(open && focused)),
        ]);
        let window = self.surfaces.focused();
        let input = self.window_input();
        input.push(gives(window, Input::PointersCancelled));
        if focused {
            input.push(gives(window, Input::Focus(!open)));
        }
        be_host_base::host::wake();
    }

    /// Tells be-reports what is new, asks it for its frame, and shows the last it drew.
    fn show_reports(
        &mut self,
        reports: &mut Reports,
        context: &beui::native::Context,
        time: Duration,
        rect: beui::Rect,
    ) -> Result<(), String> {
        let origin = self.time_origin.unwrap_or_else(|| context.clock().now());
        let safe_area = context.windows().safe_area();
        // The whole window but the room the on-screen keyboard takes, or the strip.
        let mut keeps_clear = super::safe_area(safe_area, 0.0);
        let bottom = match reports.reporting.open {
            true => {
                let clear = safe_area.inside(rect);
                let keyboard = context.software_keyboard();
                let room = keyboard.room(&self.document, WindowId::MAIN, clear);
                if room == clear {
                    rect.bottom()
                } else {
                    keeps_clear.bottom = 0.0;
                    room.bottom()
                }
            }
            false => {
                keeps_clear = SafeArea {
                    bottom: 0.0,
                    ..keeps_clear
                };
                rect.top() + reports.top(safe_area, context.pixels_per_point())
            }
        };
        let area = beui::Rect::from_min_max(rect.min, beui::pos2(rect.right(), bottom));
        let request = self.request_in(
            context,
            time,
            vec![ShownWindow {
                window: None,
                size: WindowSize {
                    width: area.width(),
                    height: area.height(),
                    pixels_per_point: context.pixels_per_point(),
                },
                safe_area: keeps_clear,
            }],
        );
        let Some(aside) = &reports.aside else {
            return Ok(());
        };
        if take(&mut reports.tells) {
            let reporting = Reporting {
                left_out: reports.keeper.left_out(),
                reports: reports.keeper.reports(),
                ..reports.reporting.clone()
            };
            aside.before(move |root| {
                root.show_reports(reporting);
                Ok(())
            });
        }
        for (id, item) in reports.pasted.take() {
            let item = item.as_ref().map(be_sdk_api::ops::encode);
            aside.before(move |root| {
                root.answer_paste(id, item);
                Ok(())
            });
        }
        let handed = super::runs(take(&mut reports.input), origin).map(|(_, run)| match run {
            Run::Input { scale, events } => Handed::Input { scale, events },
            Run::Files(drag) => Handed::Files(drag),
            Run::Act(request) => Handed::Act(be_sdk_api::ops::encode(&request)),
        });
        aside.hand(handed.collect());
        if reports.painting {
            aside.ask_paintings();
        }
        let held = context.clock().stopped() || self.sim.is_some();
        aside.ask(Ask {
            request,
            pace: match held {
                true => Pace::Turns(context.clock().now()),
                false => Pace::Own(context.pacing().refresh_interval()),
            },
            wall: super::pinned_wall_clock(),
        });
        let taken = aside.take()?;
        if let Some(painted) = taken.painted {
            reports.painting = false;
            let painted = beui_root_painting::decode(be_host_root::BE_REPORTS, &painted);
            self.surfaces.painted_reports(painted);
        }
        for tree in &taken.trees {
            super::take_tree(&mut reports.tree, Some(tree))?;
        }
        if let Some(drawn) = taken.drawn {
            let texture = |surface| match surface {
                Surface::Root(surface) => {
                    window::texture(drawn.surfaces.get(&surface), drawn.draws)
                }
                _ => None,
            };
            let mut shown = window::resolve(false, texture, drawn.layers, |_| None);
            let shown: Option<window::Resolved> = shown.remove(&WindowId::MAIN);
            self.surfaces.show_reports(shown, &mut self.document);
            reports.ime = match &drawn.asked.ime {
                ImeShown::At(area) => Some(area.clone()),
                ImeShown::Hidden | ImeShown::Unchanged => None,
            };
            reports.asked = drawn.asked;
            reports.to_see = Some(drawn.to_see);
        }
        let acts = super::publish_tree(&mut reports.tree, context, area, super::whole(area));
        if !acts.is_empty() {
            reports.pressed = None;
        }
        super::take_acts(&mut reports.input, WindowId::MAIN, context, acts);
        if reports.reporting.open {
            // Another window that has the keyboard keeps it.
            if reports.routes.focused.is_none_or(WindowId::is_main) {
                let ime = reports.ime.as_deref().map(beui::ImeArea::decode);
                context.text_input().set_ime_area(ime.transpose()?);
                context.software_keyboard().follow();
            }
        }
        for asked in taken.asked {
            self.serve_asked(reports, context, asked);
        }
        if reports.tells {
            context.request_repaint();
        }
        Ok(())
    }

    fn serve_asked(
        &mut self,
        reports: &mut Reports,
        context: &beui::native::Context,
        asked: Asked,
    ) {
        let asked = match asked {
            Asked::Reports(asked) => asked,
            Asked::Clipboard(clipped) => return clipped.serve(context, &reports.pasted),
        };
        match asked {
            AskedOfReports::Mark => {
                let now = context.clock().now();
                let at = reports.pressed.take().unwrap_or(now);
                self.mark(reports, context, at, None);
            }
            AskedOfReports::Open(open) => self.open_reports(reports, open),
            AskedOfReports::Write { report, text } => reports.keeper.write(report, text),
            AskedOfReports::Delete(ids) => reports.keeper.delete(ids),
            AskedOfReports::Restore(report) => reports.keeper.restore(report),
            AskedOfReports::Save(ids) => {
                let left = Arc::clone(&reports.left);
                let of = ids.clone();
                let answer = Box::new(move |zipped| left.answer(Answer::Zipped(of, zipped)));
                reports.keeper.zip(ids, answer);
            }
            AskedOfReports::Picture(report) => {
                let left = Arc::clone(&reports.left);
                let answer = Box::new(move |picture| left.answer(Answer::Picture(report, picture)));
                reports.keeper.picture(report, answer);
            }
            AskedOfReports::Close => context.windows().close(),
        }
    }
}

#[cfg(test)]
mod tests;
