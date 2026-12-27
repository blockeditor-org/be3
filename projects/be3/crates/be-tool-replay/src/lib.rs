//! Replays what the guests of a report were given (projects/be3/guides/running/replay.md): `modules`
//! finds the modules it was recorded of, be-host-recorder's `Replay` steps one through its
//! recording, `frames` names what came and went, and `painting` asks the guest what it paints where
//! it stopped.

mod drawing;
mod frames;
mod modules;
mod painting;
#[cfg(test)]
mod tests;

use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    time::Duration,
};

use be_host_recorder::{Archive, End, Header, Marked, Recorded, Replay, Step};
use be_wasm_ops::MethodId;
use beui_paint_format::ScreenPaintings;
use beui_paint_snapshot::Snapshot;

pub use frames::Names;
pub use modules::Modules;

/// Where the paintings go.
const PAINTED: &str = "target/replays";
const ROOT: &str = "root";
const USAGE: &str =
    "usage: be-tool-replay REPORTS.zip [REPORT [GUEST [--to SECONDS] [--check-drawing]]]
    [--build APK|FOLDER]... [--module FILE]

lists the reports, the guests of one by their numbers, or each step of one guest and what it paints
at the end, or with --check-drawing each frame that differs from the same one drawn whole;
projects/be3/guides/running/replay.md";

#[derive(Default)]
struct Options {
    zip: PathBuf,
    report: Option<usize>,
    guest: Option<usize>,
    to: Option<Duration>,
    build: Vec<PathBuf>,
    module: Option<PathBuf>,
    check_drawing: bool,
}

fn parsed(arguments: &[String]) -> Result<Options, String> {
    let mut options = Options::default();
    let (mut named, mut arguments) = (Vec::new(), arguments.iter());
    while let Some(argument) = arguments.next() {
        let mut value = || arguments.next().ok_or_else(|| USAGE.to_owned());
        match argument.as_str() {
            "--to" => {
                let seconds: f64 = value()?.parse().map_err(|_| USAGE.to_owned())?;
                let to = Duration::try_from_secs_f64(seconds).map_err(|_| USAGE.to_owned())?;
                options.to = Some(to);
            }
            "--build" => options.build.push(value()?.into()),
            "--module" => options.module = Some(value()?.into()),
            "--check-drawing" => options.check_drawing = true,
            option if option.starts_with("--") => return Err(USAGE.to_owned()),
            _ => named.push(argument),
        }
    }
    let number = |at: usize| {
        let number: Option<&&String> = named.get(at);
        let number = number.map(|number| number.parse().map_err(|_| USAGE.to_owned()));
        number.transpose()
    };
    options.zip = named.first().ok_or(USAGE)?.into();
    options.report = number(1)?;
    options.guest = number(2)?;
    let plays = options.check_drawing
        || options.to.is_some()
        || options.module.is_some()
        || !options.build.is_empty();
    if named.len() > 3 || plays && options.guest.is_none() {
        return Err(USAGE.to_owned());
    }
    Ok(options)
}

pub fn run(arguments: &[String]) -> Result<(), String> {
    let options = parsed(arguments)?;
    let zip =
        std::fs::read(&options.zip).map_err(|why| format!("{}: {why}", options.zip.display()))?;
    let mut archive = Archive::open(zip)?;
    let reports = archive.reports()?;
    let Some(number) = options.report else {
        for (number, report) in (1..).zip(&reports) {
            println!("{number}  {}", said(report));
        }
        return Ok(());
    };
    let report = numbered(&reports, number, "report")?;
    let about = report.about.as_ref().map_err(Clone::clone)?;
    let guests = &about.recordings;
    let Some(number) = options.guest else {
        println!("{}", said(report));
        println!("{}, of the tree {}", about.on.system, about.on.build);
        for (number, guest) in (1..).zip(guests) {
            println!("{number}  {}", held(guest, about.marked));
        }
        return Ok(());
    };
    let guest = numbered(guests, number, "guest")?;
    if guest.guest.contains(['/', '\\']) {
        return Err(format!("the guest's name is a path: {}", guest.guest));
    }
    let modules = Modules::of(&about.on.build, options.build);
    let recorded = archive.recording(guest)?;
    if let Some(file) = &recorded.cut {
        println!("the recording is cut short: {file} is not whole");
    }
    let recording = recorded.recording;
    let changed = options
        .module
        .map(|path| std::fs::read(&path).map_err(|why| format!("{}: {why}", path.display())));
    let changed = changed.transpose()?;
    if options.check_drawing {
        let named = Path::new(PAINTED).join(format!("{}-{}", report.id, guest.guest));
        std::fs::create_dir_all(PAINTED).map_err(|why| format!("{PAINTED}: {why}"))?;
        let module = match changed {
            Some(module) => module,
            None => modules.find(&recorded_module(&recording)?)?,
        };
        let load = |drawn| {
            let library = |identity: &str| modules.find(identity);
            Replay::drawn(recording.clone(), &module, library, drawn)
        };
        let checked = drawing::checked(load, options.to, &named, |line| println!("{line}"));
        let (differ, frames) = checked.map_err(|why| why + &other_build(&about.on.build))?;
        println!("{differ} of {frames} frames differ from the same drawn whole");
        return Ok(());
    }
    let replayed = replay(recording, changed, &modules, options.to, |line| {
        println!("{line}")
    });
    let replayed = replayed.map_err(|why| why + &other_build(&about.on.build))?;
    let painted = replayed.painted?;
    std::fs::create_dir_all(PAINTED).map_err(|why| format!("{PAINTED}: {why}"))?;
    for (screen, painting) in painted.screens {
        let named = format!("{}-{}-{screen}", report.id, guest.guest);
        let path = Path::new(PAINTED).join(named);
        let snapshot = Snapshot::of_painting(painting)?;
        let told = |why: &dyn std::fmt::Display| format!("{}: {why}", path.display());
        std::fs::write(path.with_added_extension("paint"), snapshot.encode()?)
            .map_err(|why| told(&why))?;
        let picture = path.with_added_extension("png");
        beui_paint_raster::render(&snapshot, 0)?
            .save(&picture)
            .map_err(|why| told(&why))?;
        println!("{}, and as a .paint", picture.display());
    }
    Ok(())
}

/// What to add to why a replay failed, where this is built of another tree than `build`, the
/// report's: how a guest and its host talk changes from build to build.
fn other_build(build: &str) -> String {
    match be_lib_git::git(&["rev-parse", "HEAD^{tree}"]) {
        Some(tree) if tree.trim() == build => String::new(),
        _ => {
            format!("\nthis tool is of another build than the report: run it from the tree {build}")
        }
    }
}

fn numbered<'a, T>(all: &'a [T], number: usize, what: &str) -> Result<&'a T, String> {
    let at = number.checked_sub(1).and_then(|at| all.get(at));
    at.ok_or_else(|| format!("there is no {what} {number}: there are {}", all.len()))
}

fn said(report: &Marked) -> String {
    let fault = match &report.about {
        Ok(about) => about.fault.as_deref().unwrap_or_default(),
        Err(why) => why,
    };
    let words = [fault, report.text.trim()];
    let words: Vec<&str> = words.into_iter().filter(|said| !said.is_empty()).collect();
    match words.is_empty() {
        true => format!("{}: marked, with no word of what went wrong", report.id),
        false => format!("{}: {}", report.id, words.join("\n    ")),
    }
}

/// What is held of `guest`, of a report marked at `marked`.
fn held(guest: &Recorded, marked: u64) -> String {
    let mut said = format!(
        "{}, from {:.3} s before the mark",
        guest.guest,
        Duration::from_nanos(marked.saturating_sub(guest.began)).as_secs_f64()
    );
    if let Some(steps) = guest.steps {
        said.push_str(&format!(", {steps} steps"));
    }
    if let Some(why) = &guest.left_out {
        said.push_str(&format!(", not all of it: {why}"));
    }
    if guest.files.is_empty() {
        said.push_str(", nothing kept");
    }
    said
}

/// A guest played again.
pub struct Replayed {
    pub steps: Vec<Step>,
    /// What it painted at the end, or why nobody can say.
    pub painted: Result<ScreenPaintings, String>,
}

/// Plays `recording` with the module it is of, or with `changed` in its place, up to `to` since it
/// began, says each step to `say`, and asks the guest what it painted. A step under way there,
/// which the recording cuts off, runs as far as it goes.
pub fn replay(
    recording: Vec<u8>,
    changed: Option<Vec<u8>>,
    modules: &Modules,
    to: Option<Duration>,
    mut say: impl FnMut(&str),
) -> Result<Replayed, String> {
    let header = Header::read(&recording)?;
    let module = match changed {
        Some(module) => module,
        None => modules.find(&recorded_module(&recording)?)?,
    };
    let libraries = RefCell::new(Vec::new());
    let load = || {
        Replay::load(recording.clone(), &module, |identity| {
            let library = modules.find(identity)?;
            libraries.borrow_mut().push(library.clone());
            Ok(library)
        })
    };
    let mut replay = load()?;
    let libraries = libraries.take();
    let mut names = Names::of(libraries.iter().chain([&module]).map(Vec::as_slice));
    let (mut steps, mut instances) = (Vec::new(), painting::Instances::default());
    while !(replay.next_at()?).is_none_or(|at| to.is_some_and(|to| at > to)) {
        let number = steps.len() + 1;
        let step = replay.step().map_err(|why| {
            let called = calls(&replay.differing(), &names);
            format!("step {number} differs: {why}; until then it did{called}")
        })?;
        let Some(step) = step else { break };
        say(&told(number, &step, &mut names));
        steps.push(step);
    }
    let whole = |step: &&Step| !matches!(step.end, End::Unfinished | End::Hangs);
    if !steps.last().is_none_or(|last| whole(&last)) {
        replay = load()?;
        for _ in 1..steps.len() {
            replay.step()?;
        }
    }
    for step in steps.iter().filter(whole) {
        instances.went(step);
    }
    let painted = painting::painted(&mut replay, header.name == ROOT, &mut instances);
    Ok(Replayed { steps, painted })
}

/// The SHA-256 of the module `recording` is of.
fn recorded_module(recording: &[u8]) -> Result<String, String> {
    let module = Header::read(recording)?.module;
    Ok(module.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// A step, its frames and its calls, a line each.
fn told(number: usize, step: &Step, names: &mut Names) -> String {
    let mut told = format!(
        "{:9.3} s  #{number} {:?}, {:.2} ms",
        step.at.as_secs_f64(),
        step.call,
        step.took.as_secs_f64() * 1000.0
    );
    match &step.end {
        End::Returned => {}
        End::Failed(why) => told.push_str(&format!(", failed: {why}")),
        End::Unfinished => told.push_str(", under way as the recording ends"),
        End::Hangs => told.push_str(", hangs, as it did when it was recorded"),
    }
    for (way, frames) in [("in", &step.delivered), ("out", &step.sent)] {
        for frame in frames {
            told.push_str(&format!("\n    {way:4} {}", names.frame(frame)));
        }
    }
    told + &calls(&step.called, names)
}

/// The calls of a step, a line each.
fn calls(imports: &[MethodId], names: &Names) -> String {
    let mut told = String::new();
    let mut called: Vec<(MethodId, usize)> = Vec::new();
    for import in imports {
        match called.last_mut() {
            Some((last, times)) if last == import => *times += 1,
            _ => called.push((*import, 1)),
        }
    }
    for (import, times) in called {
        told.push_str(&format!("\n    call {}", names.import(import)));
        if times > 1 {
            told.push_str(&format!(", {times} times"));
        }
    }
    told
}
