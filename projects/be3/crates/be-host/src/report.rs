//! How the host's last frames went, always kept, for the text a person copies from the root's
//! Performance panel (`host.performance-report`) and drive's `performance` prints: which part of a
//! late frame was late, and what the device gave it to run on. It names apps, never what a person
//! works on.
//!
//! A frame's parts come from what measures them already: the runner's times
//! (`Program::framed`), the root's passes and its wait on its apps, the apps' steps as drive's
//! `frames` counts them, and the guests' writes to the disk. The frame's thread alone keeps them,
//! in a ring made once, so keeping them takes no lock and allocates nothing.

use std::{
    fmt::Write as _,
    time::{Duration, Instant},
};

use beui::native::FrameTiming;
use beui::{Input, PenPhase, TouchPhase};

mod device;

/// The frames kept: a minute of them at 120 Hz.
const FRAMES: usize = 60 * 120;
/// The most seconds the report has a line for, the latest ones, and the frames it lists apart.
const SECONDS: usize = 60;
const WORST: usize = 20;
/// The most apps kept of a frame, and those a second's line names: the longest.
const APPS: usize = 5;
const APPS_A_SECOND: usize = 3;
/// The longest report, in bytes, that a chat takes whole: the oldest seconds go first.
const LONGEST: usize = 15_000;

/// What a frame was drawn for, as far as the host can tell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Cause {
    /// Neither below: something to show changed.
    #[default]
    Change,
    /// Something moves by itself: a fling, or another animation.
    Moving,
    /// A finger, a pen or a button is down.
    Held,
}

/// An app's steps that finished in a frame. Times are in microseconds, here as everywhere kept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Stepped {
    /// Which of `Report::apps` it is.
    app: u8,
    core: Option<u8>,
    count: u16,
    wall: u32,
    cpu: u32,
    /// The pixels they painted (`be_wasm_guest_host::Steps::painted`).
    painted: u32,
}

/// The parts of a frame that take time, in the order the report shows them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Parts {
    /// From the display's refresh until the system told the host of it, from there until the
    /// frame's thread took that in, and from there to the frame's start.
    told: u32,
    heard: u32,
    begun: u32,
    /// How old its first input was as it started.
    input: u32,
    /// The root's steps, less their wait on the apps.
    root: u32,
    root_cpu: u32,
    /// The wait on the apps.
    wait: u32,
    /// The rest of making what shows: taking in input, and compositing the layers.
    host: u32,
    /// Encoding it for the GPU.
    draw: u32,
    /// Waiting for the display's next picture, submitting and handing it over.
    present: u32,
    /// From the display's refresh to the end.
    all: u32,
}

const PARTS: [(&str, fn(&Parts) -> u32); 11] = [
    ("told", |parts| parts.told),
    ("heard", |parts| parts.heard),
    ("begun", |parts| parts.begun),
    ("input", |parts| parts.input),
    ("root", |parts| parts.root),
    ("rootcpu", |parts| parts.root_cpu),
    ("wait", |parts| parts.wait),
    ("host", |parts| parts.host),
    ("draw", |parts| parts.draw),
    ("present", |parts| parts.present),
    ("all", |parts| parts.all),
];

/// Writes or syncs of the guests' files since the frame before.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Disk {
    count: u16,
    longest: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Frame {
    /// When it started, from the report's start.
    at: Duration,
    parts: Parts,
    missed: u16,
    /// Whether a picture an app owed did not come for it (`FrameDone::went_without`).
    went_without: bool,
    cause: Cause,
    core: Option<u8>,
    apps: [Stepped; APPS],
    writes: Disk,
    syncs: Disk,
}

impl Frame {
    fn apps(&self) -> impl Iterator<Item = &Stepped> {
        self.apps.iter().filter(|steps| steps.count > 0)
    }

    /// How bad it was: how long it took from its refresh, a picture an app owed that did not come
    /// counting as a refresh missed.
    fn badness(&self, refresh: u32) -> u64 {
        let missed = u64::from(self.missed) + u64::from(self.went_without);
        u64::from(self.parts.all) + missed * u64::from(refresh)
    }
}

pub(crate) struct Report {
    /// What the root and its apps draw on.
    #[cfg(not(target_arch = "wasm32"))]
    display: be_wasm_host::Display,
    started: Instant,
    frames: Vec<Frame>,
    /// Where the next frame goes once `frames` is full.
    next: usize,
    /// The frame being drawn, or drawn last, until the runner tells its times (`framed`), and its
    /// oldest input.
    now: Frame,
    now_input: Option<Instant>,
    /// The oldest input heard since a frame last began.
    input: Option<Instant>,
    /// How many fingers, pens and buttons are down, and whether any was since then.
    held: u32,
    touched: bool,
    /// The names of the apps that stepped, which `Stepped::app` counts into.
    apps: Vec<String>,
    refresh: Option<Duration>,
}

fn micros(time: Duration) -> u32 {
    u32::try_from(time.as_micros()).unwrap_or(u32::MAX)
}

fn short(count: impl TryInto<u16>) -> u16 {
    count.try_into().unwrap_or(u16::MAX)
}

impl Report {
    pub(crate) fn new(started: Instant) -> Self {
        Self {
            #[cfg(not(target_arch = "wasm32"))]
            display: be_wasm_host::Display::default(),
            started,
            frames: Vec::with_capacity(FRAMES),
            next: 0,
            now: Frame::default(),
            now_input: None,
            input: None,
            held: 0,
            touched: false,
            apps: Vec::new(),
            refresh: None,
        }
    }

    /// The host heard `input`, which the platform sampled at `time`.
    pub(crate) fn heard(&mut self, input: &Input, time: Option<Instant>) {
        self.input = match (self.input, time) {
            (Some(held), Some(time)) => Some(held.min(time)),
            (held, time) => held.or(time),
        };
        match input {
            Input::Touch {
                phase: TouchPhase::Start,
                ..
            }
            | Input::Pen {
                phase: PenPhase::Down(_),
                ..
            }
            | Input::PointerButton { pressed: true, .. } => self.held += 1,
            Input::Touch {
                phase: TouchPhase::End | TouchPhase::Cancel,
                ..
            }
            | Input::Pen {
                phase: PenPhase::Up(_),
                ..
            }
            | Input::PointerButton { pressed: false, .. } => {
                self.held = self.held.saturating_sub(1);
            }
            Input::PointersCancelled => self.held = 0,
            _ => return,
        }
        self.touched = true;
    }

    /// The host draws a frame, with the input heard before it.
    pub(crate) fn begins(&mut self) {
        self.now = Frame::default();
        self.now_input = self.input.take();
        if std::mem::replace(&mut self.touched, false) || self.held > 0 {
            self.now.cause = Cause::Held;
        }
    }

    /// The root and its apps draw on `display`.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn draws_on(&mut self, display: be_wasm_host::Display) {
        self.display = display;
    }

    /// A pass of the root's took `took`, of which it waited on its apps for `waited`.
    pub(crate) fn passed(&mut self, took: Duration, waited: Duration) {
        let parts = &mut self.now.parts;
        parts.root += micros(took.saturating_sub(waited));
        parts.wait += micros(waited);
    }

    /// Whether a picture an app owed did not come for the frame, as its last pass so far says.
    pub(crate) fn went_without(&mut self, without: bool) {
        self.now.went_without = without;
    }

    /// The root's passes of the frame took their thread `cpu`, on `core`.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn root_ran(&mut self, cpu: Duration, core: Option<u16>) {
        self.now.parts.root_cpu = micros(cpu);
        self.now.core = core.and_then(|core| core.try_into().ok());
    }

    /// The app `app` finished `steps` since the last frame.
    pub(crate) fn stepped(&mut self, app: &str, steps: &be_wasm_guest_host::Steps) {
        let known = self.apps.iter().position(|known| known == app);
        let at = known.unwrap_or_else(|| {
            self.apps.push(app.to_owned());
            self.apps.len() - 1
        });
        let Ok(app) = u8::try_from(at) else {
            return;
        };
        let steps = Stepped {
            app,
            core: steps.core.and_then(|core| core.try_into().ok()),
            // One it took on its own is a step too.
            count: short(steps.count.max(1)),
            wall: micros(steps.wall),
            cpu: micros(steps.cpu),
            painted: steps.painted.try_into().unwrap_or(u32::MAX),
        };
        let held = &mut self.now.apps;
        if let Some(same) = held
            .iter_mut()
            .find(|held| held.count > 0 && held.app == app)
        {
            // Another instance of the app.
            same.count = same.count.saturating_add(steps.count);
            same.wall = same.wall.saturating_add(steps.wall);
            same.cpu = same.cpu.saturating_add(steps.cpu);
            same.painted = same.painted.saturating_add(steps.painted);
        } else if let Some(least) = held
            .iter_mut()
            .min_by_key(|held| (held.count > 0, held.wall))
            && (least.count == 0 || least.wall < steps.wall)
        {
            *least = steps;
        }
    }

    /// What the guests did to the disk since the last frame.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn disk(&mut self, disk: be_wasm_host::Disk) {
        let kept = |count, longest| Disk {
            count: short(count),
            longest: micros(longest),
        };
        self.now.writes = kept(disk.writes, disk.longest_write);
        self.now.syncs = kept(disk.syncs, disk.longest_sync);
    }

    pub(crate) fn refreshes_every(&mut self, refresh: Option<Duration>) {
        self.refresh = refresh;
    }

    /// The runner's times of the frame the host drew last, which is kept with them.
    pub(crate) fn framed(&mut self, timing: &FrameTiming) {
        let mut frame = self.now;
        let input = self.now_input;
        frame.at = timing.started.saturating_duration_since(self.started);
        frame.missed = short(timing.missed);
        if frame.cause == Cause::Change && timing.moves {
            frame.cause = Cause::Moving;
        }
        let between = |from: Instant, to: Instant| micros(to.saturating_duration_since(from));
        let parts = &mut frame.parts;
        if let Some(refreshed) = timing.refreshed {
            parts.told = between(refreshed.at, refreshed.told);
            parts.heard = between(refreshed.told, refreshed.heard);
            parts.begun = between(refreshed.heard, timing.started);
        }
        parts.input = input.map_or(0, |input| between(input, timing.started));
        let updated = micros(timing.updated);
        parts.host = updated.saturating_sub(parts.root + parts.wait);
        parts.draw = micros(timing.prepared);
        parts.present = micros(timing.presented);
        parts.all = [
            parts.told,
            parts.heard,
            parts.begun,
            updated,
            parts.draw,
            parts.present,
        ]
        .into_iter()
        .fold(0, u32::saturating_add);
        match self.frames.get_mut(self.next) {
            Some(oldest) => *oldest = frame,
            None => self.frames.push(frame),
        }
        self.next = (self.next + 1) % FRAMES;
    }

    /// The report, as asked for at `now`, where `threads` says how those a frame waits on stand
    /// (`FrameThreads::line`).
    pub(crate) fn text(&self, now: Instant, threads: &str) -> String {
        let running = now.saturating_duration_since(self.started);
        let head = device::head(self.refresh, running);
        #[cfg(not(target_arch = "wasm32"))]
        let head = head + &device::pipelines(self.display.draws(), self.display.pipelines());
        self.written(now, &(head + threads))
    }

    fn written(&self, now: Instant, head: &str) -> String {
        let mut text = format!("be-host performance report\n{head}");
        if self.frames.is_empty() {
            text.push_str("No frames kept yet.\n");
            return text;
        }
        let now = now.saturating_duration_since(self.started);
        for (at, app) in self.apps.iter().enumerate() {
            let separator = if at == 0 { "apps: " } else { ", " };
            let _ = write!(text, "{separator}{}={app}", letter(at));
        }
        text.push_str(
            "\nTimes in ms. h: finger, pen or button down, m: moving by itself (fling, animation), \
             c: a change. @N: core N.\n\
             miss: refreshes missed; +N: N frames, or +: this one, that a picture an app owed did not \
             come for.\n\
             told: refresh until the system says so; heard: until the frame's thread hears; begun: \
             until the frame starts; input: age of its first input at the start; root, rootcpu: \
             the root's steps in wall and CPU time; wait: on apps; host: input and compositing; \
             draw: encoding; present: surface and submit; all: refresh to the end.\n\
             appN: N steps of that app since the frame before, wall/CPU; Nk: thousand pixels it \
             painted, but for those a scroll moved. The block stack's files: wN writes, sN syncs, \
             and the longest.\n",
        );
        let seconds = self.seconds(now);
        let mut worst =
            String::from("\nWorst frames, seconds ago, cause, refreshes missed before\nago c miss");
        for (name, _) in PARTS {
            let _ = write!(worst, " {name}");
        }
        worst.push('\n');
        for frame in self.worst(&seconds) {
            self.write_frame(&mut worst, frame, now);
        }
        let mut table =
            String::from("\nEach second with frames, median/longest\nago frames:causes miss");
        for (name, _) in PARTS {
            let _ = write!(table, " {name}");
        }
        table.push('\n');
        let lines: Vec<String> = seconds
            .iter()
            .map(|(ago, frames)| self.second_line(*ago, frames))
            .collect();
        let mut room = LONGEST.saturating_sub(text.len() + table.len() + worst.len());
        let mut first = lines.len();
        for line in lines.iter().rev() {
            let Some(left) = room.checked_sub(line.len()) else {
                break;
            };
            room = left;
            first -= 1;
        }
        text.push_str(&table);
        text.extend(lines.into_iter().skip(first));
        text.push_str(&worst);
        text
    }

    /// The frames kept by how many seconds ago they started, oldest first, of the last
    /// `SECONDS` seconds that had any.
    fn seconds(&self, now: Duration) -> Vec<(u64, Vec<&Frame>)> {
        let (later, earlier) = self.frames.split_at(self.next.min(self.frames.len()));
        let mut seconds: Vec<(u64, Vec<&Frame>)> = Vec::new();
        for frame in earlier.iter().chain(later) {
            let ago = now.saturating_sub(frame.at).as_secs();
            match seconds.last_mut() {
                Some((second, frames)) if *second == ago => frames.push(frame),
                _ => seconds.push((ago, vec![frame])),
            }
        }
        seconds.split_off(seconds.len().saturating_sub(SECONDS))
    }

    fn worst<'a>(&self, seconds: &[(u64, Vec<&'a Frame>)]) -> Vec<&'a Frame> {
        let refresh = self.refresh.map_or(0, micros);
        let mut worst: Vec<&Frame> = seconds
            .iter()
            .flat_map(|(_, frames)| frames.iter().copied())
            .collect();
        worst.sort_by_key(|frame| std::cmp::Reverse(frame.badness(refresh)));
        worst.truncate(WORST);
        worst
    }

    fn second_line(&self, ago: u64, frames: &[&Frame]) -> String {
        let count = |cause| frames.iter().filter(|frame| frame.cause == cause).count();
        let mut line = format!("{ago} {}:", frames.len());
        for (name, cause) in [
            ('h', Cause::Held),
            ('m', Cause::Moving),
            ('c', Cause::Change),
        ] {
            match count(cause) {
                0 => {}
                count => {
                    let _ = write!(line, "{name}{count}");
                }
            }
        }
        let missed: u32 = frames.iter().map(|frame| u32::from(frame.missed)).sum();
        let _ = write!(line, " {missed}");
        let without = frames.iter().filter(|frame| frame.went_without).count();
        if without > 0 {
            let _ = write!(line, "+{without}");
        }
        for (_, part) in PARTS {
            let mut times: Vec<u32> = frames.iter().map(|frame| part(&frame.parts)).collect();
            let _ = write!(line, " {}", median_and_longest(&mut times));
        }
        let mut apps: Vec<(u32, u8, u32, Vec<u32>)> = Vec::new();
        for steps in frames.iter().flat_map(|frame| frame.apps()) {
            let at = apps
                .iter()
                .position(|(_, app, ..)| *app == steps.app)
                .unwrap_or_else(|| {
                    apps.push((0, steps.app, 0, Vec::new()));
                    apps.len() - 1
                });
            let (longest, _, count, times) = &mut apps[at];
            *longest = (*longest).max(steps.wall);
            *count += u32::from(steps.count);
            times.push(steps.wall);
        }
        apps.sort_by_key(|(longest, ..)| std::cmp::Reverse(*longest));
        for (_, app, count, mut times) in apps.into_iter().take(APPS_A_SECOND) {
            let times = median_and_longest(&mut times);
            let _ = write!(line, " {}{count} {times}", letter(app.into()));
        }
        let disk = |of: fn(&Frame) -> Disk| {
            let all = frames.iter().map(|frame| of(frame));
            all.fold((0, 0), |(count, longest), disk| {
                (count + u32::from(disk.count), longest.max(disk.longest))
            })
        };
        write_disk(&mut line, 'w', disk(|frame| frame.writes));
        write_disk(&mut line, 's', disk(|frame| frame.syncs));
        line.push('\n');
        line
    }

    fn write_frame(&self, text: &mut String, frame: &Frame, now: Duration) {
        let ago = now.saturating_sub(frame.at).as_secs_f32();
        let cause = match frame.cause {
            Cause::Held => 'h',
            Cause::Moving => 'm',
            Cause::Change => 'c',
        };
        let _ = write!(text, "{ago:.2} {cause} {}", frame.missed);
        if frame.went_without {
            text.push('+');
        }
        for (name, part) in PARTS {
            let _ = write!(text, " {}", milliseconds(part(&frame.parts)));
            if name == "rootcpu" {
                write_core(text, frame.core);
            }
        }
        for steps in frame.apps() {
            let _ = write!(
                text,
                " {}{} {}/{}",
                letter(steps.app.into()),
                steps.count,
                milliseconds(steps.wall),
                milliseconds(steps.cpu)
            );
            write_core(text, steps.core);
            if steps.painted > 0 {
                let _ = write!(text, " {}k", steps.painted.div_ceil(1000));
            }
        }
        let of = |disk: Disk| (disk.count.into(), disk.longest);
        write_disk(text, 'w', of(frame.writes));
        write_disk(text, 's', of(frame.syncs));
        text.push('\n');
    }
}

fn write_core(text: &mut String, core: Option<u8>) {
    if let Some(core) = core {
        let _ = write!(text, "@{core}");
    }
}

fn write_disk(text: &mut String, name: char, (count, longest): (u32, u32)) {
    if count > 0 {
        let _ = write!(text, " {name}{count} {}", milliseconds(longest));
    }
}

/// What the report calls an app: a capital letter, then two of them.
fn letter(app: usize) -> String {
    let one = |at: usize| char::from(b'A' + (at % 26) as u8);
    match app / 26 {
        0 => one(app).to_string(),
        more => format!("{}{}", one(more - 1), one(app)),
    }
}

/// `micros` in milliseconds: to a tenth below ten, else whole.
fn milliseconds(micros: u32) -> String {
    match micros {
        0..50 => "0".to_owned(),
        50..9_950 => format!("{:.1}", f64::from(micros) / 1000.0),
        _ => format!("{:.0}", f64::from(micros) / 1000.0),
    }
}

fn median_and_longest(times: &mut [u32]) -> String {
    times.sort_unstable();
    let median = times.get(times.len() / 2).copied().unwrap_or_default();
    let longest = times.last().copied().unwrap_or_default();
    match longest {
        0..50 => "0".to_owned(),
        _ => format!("{}/{}", milliseconds(median), milliseconds(longest)),
    }
}

/// How the threads a frame works on stand.
pub(crate) fn threads_line(of: &beui::native::FrameThreads) -> String {
    let nice: Vec<String> = (of.threads.iter())
        .filter_map(|thread| be_wasm_thread_priority::nice(*thread))
        .map(|nice| nice.to_string())
        .collect();
    if nice.is_empty() {
        return String::new();
    }
    let session = match of.told {
        true => "a performance hint session names them",
        false => "no performance hint session",
    };
    format!("frame threads at nice {}, {session}\n", nice.join(" "))
}

#[cfg(test)]
mod tests;
