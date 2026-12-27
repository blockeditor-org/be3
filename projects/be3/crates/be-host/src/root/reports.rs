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
    collections::BTreeSet,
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
    keeper::{Fault, Keeper, Kept, Moment, Shot, Zip},
};
use be_lib_layers::Surface;
use be_lib_ui_types::{ClipItem, Key, window::WindowId};
use be_sdk_api::{FileSave, SavedFile};
use be_wasm_root_api::{
    AskedOfWindow, ImeShown, KeptReports, ReportPicture, Reporting, SafeArea, SavedReports,
    ShownWindow, WindowSize,
};
use be_wasm_root_host::{AskedOfRecording, AskedOfReports, Root};
use beui::{Input, PenPhase, PointerButton, TouchPhase};

use super::{Requests, RootShell, Run, Taken, platform::Clipped, window};

/// How high the strip is, in points, under what the platform keeps clear.
const STRIP: f32 = 20.0;
const ZIP: &str = "reports.zip";

pub(super) struct Reports {
    keeper: Arc<dyn Keeper>,
    aside: Option<Aside<Served>>,
    display: be_wasm_host::Display,
    /// Whether be-reports failed: the host then goes on as one that cannot record.
    failed: bool,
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
    ime: Option<Vec<u8>>,
    pasted: Rc<RefCell<Vec<(u64, Option<ClipItem>)>>>,
    tree: be_sdk_app_host::accessibility::Graft,
    pub(super) painting: bool,
}

/// What is left for the frame thread, which it is woken for.
#[derive(Default)]
struct Left {
    /// Whether what the keeper has changed.
    changed: AtomicBool,
    answers: Mutex<Vec<Answer>>,
}

enum Answer {
    Zipped(Result<Zip, String>),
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

/// Which of the two hears the window's input.
#[derive(Default)]
struct Routes {
    open: bool,
    /// Whether the window lost the keyboard, which it starts with.
    away: bool,
    modifiers: be_lib_ui_types::Modifiers,
    /// Whether the key that marks is held, so its repeats and release are nobody's.
    marking: bool,
    /// Whether the pointer is the strip's: over it, or pressed there and held.
    pointer: bool,
    /// The pointer's buttons that are held.
    buttons: BTreeSet<PointerButton>,
    /// The touches that began in the strip.
    touches: BTreeSet<be_lib_ui_types::TouchId>,
}

/// Who hears an input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum To {
    Root,
    Reports,
    Both,
    Nobody,
    /// The one named hears it, and the other that the pointer left.
    Crossed {
        reports: bool,
    },
}

impl Routes {
    /// Who hears `input` in `window`, whose top `strip` pixels are be-reports'. `locked` as the
    /// root holds the pointer.
    fn route(&mut self, window: WindowId, input: &Input, strip: f32, locked: bool) -> To {
        match input {
            Input::Focus(focused) => {
                self.away = !focused;
                return if self.open { To::Reports } else { To::Root };
            }
            Input::Modifiers(modifiers) => {
                self.modifiers = *modifiers;
                return To::Both;
            }
            Input::PointersCancelled => {
                self.buttons.clear();
                self.touches.clear();
                return To::Both;
            }
            Input::PointerLeft => return To::Both,
            _ => {}
        }
        if self.open {
            return if window.is_main() {
                To::Reports
            } else {
                To::Nobody
            };
        }
        if !window.is_main() || locked {
            return To::Root;
        }
        let to = |reports| if reports { To::Reports } else { To::Root };
        match input {
            Input::Touch { id, phase, pos, .. } => {
                if let TouchPhase::Start = phase
                    && pos.y < strip
                {
                    self.touches.insert(*id);
                }
                to(match phase {
                    TouchPhase::End | TouchPhase::Cancel => self.touches.remove(id),
                    _ => self.touches.contains(id),
                })
            }
            Input::PointerButton {
                pos,
                button,
                pressed,
            } => {
                let crossed = self.point(pos.y < strip);
                match pressed {
                    true => self.buttons.insert(*button),
                    false => self.buttons.remove(button),
                };
                crossed
            }
            Input::Pen { pos, phase, .. } => {
                let crossed = self.point(pos.y < strip);
                match phase {
                    PenPhase::Down(button) => self.buttons.insert(*button),
                    PenPhase::Up(button) => self.buttons.remove(button),
                    PenPhase::Move | PenPhase::Gone => false,
                };
                crossed
            }
            Input::PointerMoved(pos) | Input::PointerRested(pos) => self.point(pos.y < strip),
            Input::Predicted(_) => to(self.pointer || !self.touches.is_empty()),
            Input::ScrollStarted
            | Input::Scroll { .. }
            | Input::ScrollEnded
            | Input::Zoom(_)
            | Input::Touchpad { .. } => to(self.pointer),
            _ => To::Root,
        }
    }

    /// The pointer is over the strip, or not: nothing changes while a button is held.
    fn point(&mut self, over: bool) -> To {
        if self.buttons.is_empty() && over != self.pointer {
            self.pointer = over;
            return To::Crossed { reports: over };
        }
        match self.pointer {
            true => To::Reports,
            false => To::Root,
        }
    }

    /// Whether `input` is of the key that marks, and whether it marks.
    fn marks(&mut self, input: &Input) -> Option<bool> {
        let Input::Key(key) = input else {
            return None;
        };
        if key.key != Some(Key::F12) {
            return None;
        }
        if key.pressed && !key.repeat {
            self.marking = self.modifiers.ctrl && self.modifiers.shift;
            return self.marking.then_some(true);
        }
        let marking = self.marking;
        self.marking &= key.pressed;
        marking.then_some(false)
    }
}

impl Reports {
    pub(super) fn new(keeper: Arc<dyn Keeper>) -> Self {
        let recording = keeper.recording().now;
        Self {
            keeper,
            aside: None,
            display: be_wasm_host::Display::default(),
            failed: false,
            left: Arc::default(),
            input: Vec::new(),
            routes: Routes::default(),
            reporting: Reporting {
                recording,
                ..Reporting::default()
            },
            tells: true,
            pressed: None,
            marks: Vec::new(),
            shots: Vec::new(),
            asked: AskedOfWindow::nothing(None),
            ime: None,
            pasted: Rc::default(),
            tree: be_sdk_app_host::accessibility::Graft::new(
                beui::native::accessibility::next_document_id(),
            ),
            painting: false,
        }
    }

    pub(super) fn recorder(&self) -> Option<Arc<dyn be_wasm_host::tape::Recorder>> {
        self.keeper.recorder()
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
        self.keeper.watch(Arc::new(move || {
            left.changed.store(true, Ordering::SeqCst);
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
        self.routes.open = false;
        self.reporting.open = false;
        self.painting = false;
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

    /// Whether be-reports shows that the root stopped, or is about to, and the person closes the
    /// host.
    pub(super) fn outlives(&self) -> bool {
        self.strip()
    }

    /// How far down the root's window starts in the host's, in points.
    pub(super) fn top(&self, safe_area: beui::Sides) -> f32 {
        if self.strip() {
            safe_area.top + STRIP
        } else {
            0.0
        }
    }

    pub(super) fn stopped(&mut self, app: &str, why: &str) {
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
            self.marks.extend(marks.then_some(at));
            be_host_base::host::wake();
            return None;
        }
        let to = self.routes.route(window, input, top * scale, locked);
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
            To::Reports | To::Nobody => None,
        }
    }

    /// What the window is asked for be-reports in the root's place, while its input is.
    pub(super) fn requests(&self, root: Requests) -> Option<Requests> {
        (self.reporting.open || self.routes.pointer).then(|| Requests {
            cursor: beui::CursorIcon::from_name(&self.asked.cursor).unwrap_or_default(),
            cursor_window: None,
            pointer_locked: false,
            every_sample: self.asked.every_sample,
            handles_back: match self.reporting.open {
                true => self.asked.handles_back,
                false => root.handles_back,
            },
            fullscreen: root.fullscreen,
        })
    }

    pub(super) fn ask_painting(&mut self) {
        self.painting = self.aside.is_some();
    }

    pub(super) fn wants_shot(&self) -> bool {
        !self.shots.is_empty()
    }

    /// What the window showed as the last marks were made: nothing without a renderer.
    pub(super) fn shot(&mut self, capture: Option<beui::native::Capture>) {
        for report in take(&mut self.shots) {
            if let Some(capture) = &capture {
                self.keeper.shot(
                    report,
                    Shot {
                        width: capture.width,
                        height: capture.height,
                        pixels: capture.rgba.clone(),
                    },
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
    pub(super) fn in_front(&self, device: Option<&be_wasm_root_api::Device>) {
        self.keeper.in_front(device);
    }

    /// What recording costs, for the performance report.
    pub(super) fn cost(&self) -> String {
        self.keeper.cost()
    }

    pub(super) fn finish(&self) {
        self.keeper.finish();
    }

    /// Asks the person where to put the file of reports, or says why there is none.
    fn zipped(&self, zipped: Result<Zip, String>) {
        let left = Arc::clone(&self.left);
        let Zip { bytes, without } = match zipped {
            Ok(zip) => zip,
            Err(why) => return left.answer(Answer::Saved(Err(why))),
        };
        let keeper = Arc::clone(&self.keeper);
        let file = SavedFile {
            name: ZIP.to_owned(),
            mime_type: "application/zip".to_owned(),
            data: bytes.clone(),
        };
        be_host_base::host::save_file(file, move |saved| {
            left.answer(Answer::Saved(match saved {
                FileSave::Saved => Ok(Some(SavedReports {
                    kept: None,
                    without,
                })),
                FileSave::Cancelled => Ok(None),
                FileSave::Failed(why) => keeper.keep(bytes).map(|path| {
                    Some(SavedReports {
                        kept: Some(KeptReports {
                            path: path.display().to_string(),
                            why,
                        }),
                        without,
                    })
                }),
            }));
        });
    }
}

impl RootShell {
    /// The part of the window, all of it `rect`, that the root has: under the strip.
    pub(super) fn area_under(
        &mut self,
        context: &beui::native::Context,
        mut rect: beui::Rect,
    ) -> beui::Rect {
        let safe_area = context.windows().safe_area();
        let top = self.reports.as_ref().map(|reports| reports.top(safe_area));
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
        self.serve_reports(&mut reports, context);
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
        }
        if reports.aside.is_some()
            && let Err(why) = self.show_reports(&mut reports, context, time, rect)
        {
            reports.fail(&why);
            self.surfaces.show_reports(None, &mut self.document);
            context.request_repaint();
        }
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
                AskedOfRecording::ShowReports => self.open_reports(reports, context, true),
            }
            if let Some(root) = &mut self.root {
                reports.tell(root);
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
            self.open_reports(reports, context, true);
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
        let memory = self.root.as_ref().map(|root| {
            let started = Instant::now();
            let memory = root.copy_memory();
            (memory, started.elapsed())
        });
        let report = reports.keeper.mark(Moment {
            at,
            fault,
            performance: self.report.text(
                Instant::now(),
                &(self.threads.line() + &reports.keeper.cost()),
            ),
            device: self.device(),
            memory,
        });
        reports.shots.push(report);
        reports.reporting.marked = Some(super::nanos(at));
        reports.tells = true;
        context.request_repaint();
    }

    /// Opens the list over the window, or closes it: the root hears that its window lost the
    /// pointers and the keyboard, or has the keyboard again.
    fn open_reports(&mut self, reports: &mut Reports, context: &beui::native::Context, open: bool) {
        if std::mem::replace(&mut reports.reporting.open, open) == open {
            return;
        }
        reports.tells = true;
        reports.routes = Routes {
            open,
            away: reports.routes.away,
            modifiers: reports.routes.modifiers,
            ..Routes::default()
        };
        self.surfaces.cover(open, &mut self.document);
        let scale = context.pixels_per_point();
        let focused = !reports.routes.away;
        let gives = |window, input| Taken::Input(window, input, scale, None);
        reports.input.extend([
            gives(WindowId::MAIN, Input::PointersCancelled),
            gives(WindowId::MAIN, Input::Focus(open && focused)),
        ]);
        let window = self.surfaces.focused();
        self.window_input().extend([
            gives(window, Input::PointersCancelled),
            gives(window, Input::Focus(!open && focused)),
        ]);
        context.request_repaint();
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
        let mut keeps_clear = super::safe_area(safe_area);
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
                rect.top() + reports.top(safe_area)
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
            let Kept { since, left_out } = reports.keeper.kept();
            let reporting = Reporting {
                since,
                left_out,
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
        for answer in reports.left.take() {
            match answer {
                Answer::Zipped(zipped) => reports.zipped(zipped),
                Answer::Picture(report, picture) => {
                    aside.before(move |root| {
                        root.answer_picture(report, &picture);
                        Ok(())
                    });
                }
                Answer::Saved(saved) => {
                    aside.before(move |root| {
                        root.answer_saved(&saved);
                        Ok(())
                    });
                }
            }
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
        }
        let acts = super::publish_tree(&mut reports.tree, context, area, super::whole(area));
        super::take_acts(&mut reports.input, WindowId::MAIN, context, acts);
        if reports.reporting.open {
            let ime = reports.ime.as_deref().map(beui::ImeArea::decode);
            context.text_input().set_ime_area(ime.transpose()?);
            context.software_keyboard().follow();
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
            AskedOfReports::Open(open) => self.open_reports(reports, context, open),
            AskedOfReports::Write { report, text } => reports.keeper.write(report, text),
            AskedOfReports::Delete(ids) => reports.keeper.delete(ids),
            AskedOfReports::Save(ids) => {
                let left = Arc::clone(&reports.left);
                let answer = Box::new(move |zipped| left.answer(Answer::Zipped(zipped)));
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
