//! Scrolling on a phone in the seconds after an install, while V8 still tiers up, and in the
//! sessions after it: second by second, where the CPU time goes and how long each frame took.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::documents::{NOTES, note_name, notes};
use crate::{Host, LONG, Settings, server};

const SIZE: &str = "390x844";
const FRAME: Duration = Duration::from_nanos(8_333_333);
const FLAGS: &str = "BE3_V8_FLAGS";
/// How far the finger goes in a frame, between `TOP` and `BOTTOM`.
const STEP: f32 = 14.0;
const TOP: f32 = 200.0;
const BOTTOM: f32 = 650.0;

pub fn measure(settings: &Settings, server: &mut server::Server) -> Result<(), String> {
    let seconds =
        |name: &str, default: u64| crate::setting(name, default as usize).map(|s| s as u64);
    let runs = seconds("TIERING_RUNS", 3)?;
    let first = seconds("TIERING_FIRST", 90)?;
    let later = seconds("TIERING_LATER", 15)?;
    let extra = std::env::var("TIERING_FLAGS").unwrap_or_default();
    let what = std::env::var("TIERING_WHAT").unwrap_or_else(|_| "files,note".to_owned());
    let mut host = Host::start(settings, SIZE)?;
    host.signs_in(server)?;
    host.imports("import", settings, NOTES, &notes(50))?;
    let row = |note: usize| format!("TreeItem \"{}\"", note_name(note));
    host.run(&["tap", &format!("TreeItem \"{NOTES}\"")])?;
    host.wait(&row(1))?;
    host.run(&["settle"])?;
    let _slow = std::env::var_os("TIERING_SLOW").map(|_| Slowed::start());
    if std::env::var_os("TIERING_ASKS").is_some() {
        return host.asked();
    }
    println!("what\trun\tsession\tsecond\tframes\tp50\tp95\tmax\tover\tthreads\tlongest");
    // The very session that signed in and imported, which nothing of this one was kept for.
    if what.split(',').any(|what| what == "files") {
        host.scrolls("files", 0, "installed", later)?;
    }
    // The files list first in every run: a note stays open for the sessions after it.
    let mut noted = false;
    for what in what.split(',') {
        for run in 0..runs {
            for (session, flags, seconds) in [
                ("liftoff", "--liftoff-only", later.min(6)),
                ("first", "", first),
                ("second", "", later),
                ("third", "", later),
            ] {
                host.driven().shut()?;
                if session == "first" {
                    forget_code(&data())?;
                }
                // unsafe(env)
                unsafe { std::env::set_var(FLAGS, format!("{extra} {flags}").trim()) };
                host.driven().start_again()?;
                // It opens with the note the last session left open.
                let shown = match what {
                    "note" if noted => "#text.surface".to_owned(),
                    _ => row(1),
                };
                host.within(LONG, &["wait", &shown])?;
                if what == "note" && !noted {
                    host.within(LONG, &["tap", &row(10)])?;
                    host.within(LONG, &["wait", "#text.surface"])?;
                    noted = true;
                }
                host.run(&["settle"])?;
                host.scrolls(what, run, session, seconds)?;
            }
        }
    }
    host.close()
}

fn data() -> PathBuf {
    PathBuf::from(format!("/tmp/be3-{}-0", std::process::id()))
}

/// Removes every code cache under `directory`, as an install has none.
fn forget_code(directory: &Path) -> Result<(), String> {
    let entries = std::fs::read_dir(directory).map_err(|error| error.to_string())?;
    for entry in entries.flatten() {
        if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        match entry.file_name() == "code-cache" {
            true => std::fs::remove_dir_all(entry.path()).map_err(|error| error.to_string())?,
            false => forget_code(&entry.path())?,
        }
    }
    Ok(())
}

impl Host {
    /// Does what each line of standard input asks: `restart [FLAGS]`, `fresh [FLAGS]` (with no
    /// code cache), `scroll NAME SECONDS`, `frames SECONDS` (what each frame of a scroll took),
    /// `slow`, `fast`, `sleep MS`, or a drive command, its words apart by tabs.
    fn asked(mut self) -> Result<(), String> {
        let mut slow = None;
        for line in std::io::stdin().lines() {
            let line = line.map_err(|error| error.to_string())?;
            let words: Vec<&str> = line.split('\t').collect();
            let started = Instant::now();
            let done = match words[..] {
                ["restart" | "fresh", ref flags @ ..] => (|| {
                    self.driven().shut()?;
                    if words[0] == "fresh" {
                        forget_code(&data())?;
                    }
                    // unsafe(env)
                    unsafe { std::env::set_var(FLAGS, flags.join(" ")) };
                    self.driven().start_again()?;
                    Ok(format!("pid {:?}", self.driven().process()))
                })(),
                ["scroll", name, seconds] => {
                    let seconds = seconds.parse().map_err(|_| "seconds")?;
                    self.scrolls(name, 0, "asked", seconds)
                        .map(|()| String::new())
                }
                ["frames", seconds] => {
                    let seconds: f32 = seconds.parse().map_err(|_| "seconds")?;
                    self.each_frame((seconds * 120.0) as usize)
                }
                ["slow"] => {
                    slow = Some(Slowed::start());
                    Ok(String::new())
                }
                ["fast"] => {
                    slow = None;
                    Ok(String::new())
                }
                ["sleep", milliseconds] => {
                    let milliseconds = milliseconds.parse().map_err(|_| "milliseconds")?;
                    std::thread::sleep(Duration::from_millis(milliseconds));
                    Ok(String::new())
                }
                _ => self.within(LONG, &words),
            };
            let took = started.elapsed().as_secs_f64() * 1e3;
            let (Ok(said) | Err(said)) = done;
            println!("> {} [{took:.0} ms]\n{said}", words.join(" "));
        }
        drop(slow);
        self.close()
    }

    fn each_frame(&mut self, count: usize) -> Result<String, String> {
        let (mut y, mut by) = (BOTTOM, -STEP);
        self.touch("down", y)?;
        let mut due = Instant::now();
        let mut took = Vec::new();
        for _ in 0..count {
            y += by;
            if !(TOP..=BOTTOM).contains(&y) {
                by = -by;
                y += 2.0 * by;
            }
            let sent = Instant::now();
            self.touch("move", y)?;
            took.push(format!("{:.1}", sent.elapsed().as_secs_f64() * 1e3));
            due = (due + FRAME).max(Instant::now());
            std::thread::sleep(due.saturating_duration_since(Instant::now()));
        }
        self.touch("up", y)?;
        Ok(took.join(" "))
    }

    /// Drags up and down without letting go for `seconds`, a move a frame.
    fn scrolls(&mut self, what: &str, run: u64, session: &str, seconds: u64) -> Result<(), String> {
        let process = self
            .driven()
            .process()
            .ok_or("the host is no process of its own")?;
        let (mut y, mut by) = (BOTTOM, -STEP);
        self.touch("down", y)?;
        self.run(&["frames"])?;
        let mut due = Instant::now();
        for second in 0..seconds {
            let before = threads(process);
            let mut took = Vec::new();
            while took.len() < 120 && due.elapsed() < Duration::from_secs(4) {
                y += by;
                if !(TOP..=BOTTOM).contains(&y) {
                    by = -by;
                    y += 2.0 * by;
                }
                let sent = Instant::now();
                self.touch("move", y)?;
                took.push(sent.elapsed());
                due = (due + FRAME).max(Instant::now());
                std::thread::sleep(due.saturating_duration_since(Instant::now()));
            }
            let mut cpu: Vec<(String, f64)> = threads(process)
                .into_iter()
                .fold(
                    BTreeMap::<String, f64>::new(),
                    |mut all, (id, (name, time))| {
                        let was = before.get(&id).map_or(0, |(_, time)| *time);
                        *all.entry(name).or_default() += time.saturating_sub(was) as f64 / 1e6;
                        all
                    },
                )
                .into_iter()
                .collect();
            cpu.sort_by(|a, b| b.1.total_cmp(&a.1));
            took.sort();
            let at =
                |part: f64| took[((took.len() - 1) as f64 * part) as usize].as_secs_f64() * 1e3;
            let over = took.iter().filter(|took| **took > FRAME).count();
            let cpu: Vec<String> = cpu
                .into_iter()
                .filter(|(_, spent)| *spent >= 0.5)
                .map(|(name, spent)| format!("{name}={spent:.1}"))
                .collect();
            let frames = self.run(&["frames"])?;
            let longest: Vec<String> = frames
                .lines()
                .filter_map(|line| {
                    let (name, rest) = line.split_once(": ")?;
                    let (count, rest) = rest.split_once(" frames, the longest ")?;
                    Some(format!("{name}={count}/{}", rest.strip_suffix(" ms")?))
                })
                .collect();
            println!(
                "{what}\t{run}\t{session}\t{second}\t{}\t{:.2}\t{:.2}\t{:.2}\t{over}\t{}\t{}",
                took.len(),
                at(0.5),
                at(0.95),
                at(1.0),
                cpu.join(";"),
                longest.join(";")
            );
        }
        self.touch("up", y)?;
        self.run(&["settle"]).map(drop)
    }

    fn touch(&mut self, phase: &str, y: f32) -> Result<(), String> {
        let at = format!("0=195,{y:.0}");
        let finger = if phase == "up" { "0" } else { &at };
        self.run(&["--no-settle", "touch", phase, finger]).map(drop)
    }
}

/// The name and the CPU time, in nanoseconds, of each thread of `process`.
fn threads(process: u32) -> BTreeMap<String, (String, u64)> {
    let tasks = std::fs::read_dir(format!("/proc/{process}/task"))
        .into_iter()
        .flatten();
    tasks
        .flatten()
        .filter_map(|task| {
            let name = std::fs::read_to_string(task.path().join("comm")).ok()?;
            let spent = std::fs::read_to_string(task.path().join("schedstat")).ok()?;
            let spent = spent.split(' ').next()?.parse().ok()?;
            let id = task.file_name().to_string_lossy().into_owned();
            Some((id, (name.trim().to_owned(), spent)))
        })
        .collect()
}

/// Every core four times slower: on each, a thread nothing of the host's goes before keeps it
/// for three quarters of each millisecond.
struct Slowed(Arc<AtomicBool>);

impl Slowed {
    fn start() -> Self {
        let over = Arc::new(AtomicBool::new(false));
        for core in 0..std::thread::available_parallelism().map_or(1, usize::from) {
            let over = Arc::clone(&over);
            std::thread::spawn(move || {
                // unsafe(ffi)
                unsafe {
                    let mut set: libc::cpu_set_t = std::mem::zeroed();
                    libc::CPU_SET(core, &mut set);
                    libc::sched_setaffinity(0, std::mem::size_of_val(&set), &set);
                    let first = libc::sched_param { sched_priority: 50 };
                    if libc::sched_setscheduler(0, libc::SCHED_FIFO, &first) != 0 {
                        panic!("a slower processor takes a real-time thread");
                    }
                }
                let started = Instant::now();
                for millisecond in 0.. {
                    let from = started + Duration::from_millis(millisecond);
                    while from.elapsed() < Duration::from_micros(750) {
                        std::hint::spin_loop();
                    }
                    if over.load(Ordering::Relaxed) {
                        return;
                    }
                    let next = from + Duration::from_millis(1);
                    std::thread::sleep(next.saturating_duration_since(Instant::now()));
                }
            });
        }
        Self(over)
    }
}

impl Drop for Slowed {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}
