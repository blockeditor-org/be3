//! Replays what the guests of a report were given (projects/be3/guides/running/replay.md): `modules`
//! finds the modules it was recorded of, be-host-recorder's `Replay` steps one through its
//! recording, `frames` names what came and went, `painting` asks the guest what it paints where it
//! stopped, and `window` puts together what all of them did.

mod drawing;
mod frames;
mod modules;
mod painting;
#[cfg(test)]
mod tests;
mod window;

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use be_host_recorder::{Archive, End, Header, Marked, Recorded, Replay, Step};
use be_wasm_ops::MethodId;
use beui_paint_format::{Painting, ScreenPaintings};
use beui_paint_snapshot::Snapshot;

pub use frames::Names;
use frames::libraries;
pub use modules::Modules;
pub use window::{Window, window};

/// Where the paintings go.
const PAINTED: &str = "target/replays";
const ROOT: &str = "root";
const WINDOW: &str = "window";
const USAGE: &str = "usage: be-tool-replay REPORTS.zip [REPORT [GUEST|window [--to SECONDS]]]
    [--build APK|FOLDER]... [--module FILE] [--check-drawing]

lists the reports, the guests of one by their numbers, or each step of one guest and what it paints
at the end, or with --check-drawing each of its frames that differs from the same drawn whole;
`window` is what the window showed, of all of them; projects/be3/guides/running/replay.md";

#[derive(Default)]
struct Options {
    zip: PathBuf,
    report: Option<usize>,
    guest: Option<String>,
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
    options.zip = named.first().ok_or(USAGE)?.into();
    let report = named
        .get(1)
        .map(|number| number.parse().map_err(|_| USAGE.to_owned()));
    options.report = report.transpose()?;
    options.guest = named.get(2).map(|guest| guest.to_string());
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
    let Some(guest) = options.guest else {
        println!("{}", said(report));
        println!("{}, of the tree {}", about.on.system, about.on.build);
        for (number, guest) in (1..).zip(guests) {
            println!("{number}  {}", held(guest, about.marked));
        }
        return Ok(());
    };
    let modules = Modules::of(&about.on.build, options.build);
    std::fs::create_dir_all(PAINTED).map_err(|why| format!("{PAINTED}: {why}"))?;
    if guest == WINDOW {
        if options.module.is_some() || options.check_drawing {
            return Err(USAGE.to_owned());
        }
        let shown = window(&mut archive, guests, &modules, options.to);
        let shown = shown.map_err(|why| why + &other_build(&about.on.build))?;
        for missing in shown.missing {
            println!("a box where it showed: {missing}");
        }
        let named = format!("{}-{WINDOW}", report.id);
        let tree = Path::new(PAINTED).join(format!("{named}.tree"));
        std::fs::write(&tree, shown.tree).map_err(|why| format!("{}: {why}", tree.display()))?;
        println!("{}", tree.display());
        return kept_as(&named, shown.painting);
    }
    let number = guest.parse().map_err(|_| USAGE.to_owned())?;
    let guest = numbered(guests, number, "guest")?;
    if guest.guest.contains(['/', '\\']) {
        return Err(format!("the guest's name is a path: {}", guest.guest));
    }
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
        let module = module(&recording, changed, &modules)?;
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
    for (screen, painting) in painted.screens {
        kept_as(&format!("{}-{}-{screen}", report.id, guest.guest), painting)?;
    }
    Ok(())
}

/// Writes `painting` as a picture and as a paint snapshot.
fn kept_as(named: &str, painting: Painting) -> Result<(), String> {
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
    say: impl FnMut(&str),
) -> Result<Replayed, String> {
    let mut played = play(recording, changed, modules, to, say)?;
    // None of the instances the root spawned is there to answer it.
    let painted = painting::painted(&mut played, |_| None);
    let steps = played.steps;
    Ok(Replayed { steps, painted })
}

/// A guest where its replay stands.
struct Played {
    replay: Replay,
    root: bool,
    steps: Vec<Step>,
    instances: painting::Instances,
}

fn play(
    recording: Vec<u8>,
    changed: Option<Vec<u8>>,
    modules: &Modules,
    to: Option<Duration>,
    mut say: impl FnMut(&str),
) -> Result<Played, String> {
    let header = Header::read(&recording)?;
    let module = module(&recording, changed, modules)?;
    let load = || {
        Replay::load(recording.clone(), &module, |identity| {
            modules.find(identity)
        })
    };
    if let (Some(from), Some(to)) = (header.from, to)
        && to < from
    {
        return Err(format!(
            "what is kept of it begins {:.1} s after it did, past the {:.1} s asked for",
            from.as_secs_f64(),
            to.as_secs_f64()
        ));
    }
    let mut replay = load()?;
    let libraries = libraries(&module)?;
    let libraries = libraries.iter().map(|identity| modules.find(identity));
    let libraries = libraries.collect::<Result<Vec<_>, _>>()?;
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
    for call in replay.open() {
        instances.sent(call);
    }
    for step in steps.iter().filter(whole) {
        instances.went(step);
    }
    Ok(Played {
        replay,
        root: header.name == ROOT,
        steps,
        instances,
    })
}

/// The module to play `recording` to: `changed`, or the one it is of.
fn module(
    recording: &[u8],
    changed: Option<Vec<u8>>,
    modules: &Modules,
) -> Result<Vec<u8>, String> {
    if let Some(changed) = changed {
        return Ok(changed);
    }
    let recorded = Header::read(recording)?.module;
    let recorded: String = recorded.iter().map(|byte| format!("{byte:02x}")).collect();
    modules.find(&recorded)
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
