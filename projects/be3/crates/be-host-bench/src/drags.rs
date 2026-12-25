//! How smoothly tabs, windows and splitters are dragged: each drag moved once a frame at 60 a second,
//! with a mouse and with a finger, over an open canvas and a large text, and what each of its moves
//! and its drop cost.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use be_block_keys::RecoveryPhrase;

use crate::documents::{Author, FOLDER, large_and_small};
use crate::{Host, LONG, SHAPE, SIZE, Settings, server};

/// What the large folder holds: these drags show none of it.
const ITEMS: usize = 100;
const MOVES: usize = 90;
const FRAME: Duration = Duration::from_micros(16_667);
const TEXT: &str = "Tab \"Large text\"";
const CANVAS: &str = "Tab \"Large canvas\"";
const SMALL: &str = "Tab \"Small text\"";

type Point = (f32, f32);

#[derive(Clone, Copy, PartialEq)]
enum Pointer {
    Mouse,
    Finger,
}

impl Pointer {
    fn name(self) -> &'static str {
        match self {
            Self::Mouse => "mouse",
            Self::Finger => "finger",
        }
    }

    fn does(self, does: &str, (x, y): Point) -> Vec<String> {
        let at = format!("{x:.1},{y:.1}");
        match self {
            Self::Mouse => vec![does.to_owned(), at],
            Self::Finger => vec!["touch".to_owned(), does.to_owned(), format!("0={at}")],
        }
    }

    fn lifts(self) -> &'static [&'static str] {
        match self {
            Self::Mouse => &["up"],
            Self::Finger => &["touch", "up"],
        }
    }
}

/// What `drive frames` says of the frames since it was last asked: how many of each there were,
/// and the longest of them.
struct Frames(BTreeMap<String, (u64, f64)>);

impl Frames {
    fn read(frames: &str) -> Self {
        let line = |line: &str| {
            let (name, rest) = line.split_once(": ")?;
            let (count, longest) = rest.split_once(" frames, the longest ")?;
            let longest = longest.strip_suffix(" ms")?.parse().ok()?;
            Some((name.to_owned(), (count.parse().ok()?, longest)))
        };
        Self(frames.lines().filter_map(line).collect())
    }

    fn of(&self, name: &str) -> (u64, f64) {
        self.0.get(name).copied().unwrap_or_default()
    }

    fn apps(&self) -> impl Iterator<Item = (&str, (u64, f64))> {
        let all = self.0.iter().map(|(name, said)| (name.as_str(), *said));
        all.filter(|(name, _)| !matches!(*name, "window" | "root passes"))
    }
}

/// `moves` points along the way through `corners`, evenly apart.
fn along(corners: &[Point], moves: usize) -> Vec<Point> {
    let far = |(from, to): (&Point, &Point)| (to.0 - from.0).hypot(to.1 - from.1);
    let legs: Vec<f32> = corners.iter().zip(&corners[1..]).map(far).collect();
    let whole: f32 = legs.iter().sum();
    let at = |step: usize| {
        let mut left = whole * step as f32 / moves as f32;
        for (leg, ends) in legs.iter().zip(corners.windows(2)) {
            if left <= *leg {
                let share = left / leg.max(f32::EPSILON);
                let across = |from: f32, to: f32| from + (to - from) * share;
                return (across(ends[0].0, ends[1].0), across(ends[0].1, ends[1].1));
            }
            left -= leg;
        }
        corners[corners.len() - 1]
    };
    (1..=moves).map(at).collect()
}

fn middle((x, y, width, height): (f32, f32, f32, f32)) -> Point {
    (x + width / 2.0, y + height / 2.0)
}

pub fn measure(settings: &Settings, server: &server::Server) -> Result<(), String> {
    let mut host = Host::start(settings)?;
    host.add_account(server, &server.url)?;
    let phrase = host.save_phrase()?.join(" ");
    let phrase = RecoveryPhrase::parse(&phrase).map_err(|error| error.to_string())?;
    let author = Author {
        account: server.account,
        secret: phrase.secret(),
    };
    host.click("Button \"Personal\"")?;
    host.wait("Pane \"Files\"")?;
    let file = settings.out.join("documents.block");
    std::fs::write(&file, large_and_small(ITEMS, &author)).map_err(|error| error.to_string())?;
    host.click("#file-tree.new")?;
    host.click("MenuItem \"New in My files…\"")?;
    host.wait("#picker.import")?;
    host.within(LONG, &["upload", &file.to_string_lossy(), "#picker.import"])?;
    host.within(LONG, &["wait", &format!("TreeItem \"{FOLDER}\"")])?;
    host.within(LONG, &["hurry", "on"])?;
    host.within(LONG, &["settle"])?;
    for (block, shows) in [
        ("Small text", "Label value=\"The quick brown"),
        ("Large text", "Label value=\"The quick brown"),
        ("Large canvas", SHAPE),
    ] {
        host.run(&["click", &format!("TreeItem \"{block}\"")])?;
        host.within(LONG, &["wait", &format!("Tab \"{block}\"")])?;
        host.within(LONG, &["wait", shows])?;
    }
    host.within(LONG, &["settle"])?;
    // It says it could not open the browser to sign in with, over the panes.
    host.run(&["click", "Button \"Dismiss\""])?;
    host.unlock(CANVAS)?;
    // As for a person: what a drag saves of the layout is sealed once it has been still a while.
    host.run(&["hurry", "off"])?;
    for pointer in [Pointer::Mouse, Pointer::Finger] {
        host.tabs(pointer)?;
    }
    host.close()?;
    displays(settings)
}

/// A window, and a tab out of it, dragged from one of the desktop's displays to the other.
fn displays(settings: &Settings) -> Result<(), String> {
    let displays = format!("{SIZE},{SIZE}");
    let environment = vec![("BEUI_HEADLESS_DISPLAYS".to_owned(), displays)];
    let mut host = Host::start_on(settings, &["--dev-workspace", "--desktop"], environment)?;
    let windows = host.run(&["windows"])?;
    let second = windows
        .lines()
        .find(|window| !window.contains(" main "))
        .and_then(|window| window.split(' ').nth(1))
        .ok_or_else(|| format!("no window on the second display: {windows}"))?;
    let onto = Onto {
        from: 1100.0,
        window: second.to_owned(),
    };
    host.within(LONG, &["wait", "#desktop.apps"])?;
    // The first display's Apps button, both displays' bars having one.
    host.run(&["click", "52,700"])?;
    host.click("#desktop.apps.sessions.new")?;
    host.within(LONG, &["wait", "Pane \"Files\""])?;
    for block in ["Text", "Canvas"] {
        host.click("#file-tree.new")?;
        host.click("MenuItem \"New in My files…\"")?;
        host.click("#picker.more")?;
        host.run(&["type", block])?;
        host.click(&format!("ListBoxOption \"{block}\""))?;
        host.wait(&format!("TextInput \"Name\" value=\"{block}\" focused"))?;
        host.run(&["key", "Enter"])?;
        host.within(LONG, &["wait", &format!("Tab \"{block}\"")])?;
    }
    host.within(LONG, &["settle"])?;
    let ids = host.run(&["ids"])?;
    let grip = ids
        .split_whitespace()
        .rfind(|id| id.starts_with("#dock.window.grip"))
        .ok_or_else(|| format!("the session's window has no grip in {ids}"))?;
    let up = ["up", "in", second];
    host.unlock("Tab \"Canvas\"")?;
    let tab = middle(host.place("Tab \"Text\"")?);
    let out = [tab, (tab.0, tab.1 + 60.0), (1500.0, 500.0)];
    host.drags_between("tab-across", Pointer::Mouse, &out, &up, Some(&onto))?;
    host.look("tab-across")?;
    let grip = middle(host.place(grip)?);
    host.drags_between(
        "window-across",
        Pointer::Mouse,
        &[grip, (1500.0, 200.0)],
        &up,
        Some(&onto),
    )?;
    host.look("window-across")?;
    host.close()
}

/// A display beside the first, whose points go on from the first's `from`.
struct Onto {
    from: f32,
    window: String,
}

impl Onto {
    fn within(&self) -> [String; 2] {
        ["in".to_owned(), self.window.clone()]
    }
}

impl Host {
    /// Lets the tabs of the pane blocks open in, `tab` one of them, leave it.
    fn unlock(&mut self, tab: &str) -> Result<(), String> {
        let grip = self.pane_grip(tab)?;
        self.run(&["click", &grip, "right"])?;
        self.click("MenuItemCheckBox \"Locked\"")?;
        self.run(&["settle"]).map(drop)
    }

    /// The grip of the pane whose bar `tab` is in.
    fn pane_grip(&mut self, tab: &str) -> Result<String, String> {
        let tab = self.place(tab)?;
        let ids = self.run(&["ids"])?;
        let mut best: Option<(f32, String)> = None;
        let grips = ["#dock.grip.", "#dock.window.grip"];
        let grip = |id: &&str| grips.iter().any(|grip| id.starts_with(grip));
        for id in ids.split_whitespace().filter(grip) {
            let at = self.place(id)?;
            let before = tab.0 - at.0;
            if (at.1 - tab.1).abs() < 20.0
                && before > 0.0
                && best.as_ref().is_none_or(|(held, _)| before < *held)
            {
                best = Some((before, id.to_owned()));
            }
        }
        let grip = best.ok_or_else(|| format!("no grip before {tab:?} in {ids}"))?;
        Ok(grip.1)
    }

    /// The CPU the host has taken so far.
    fn cpu(&mut self) -> Result<Duration, String> {
        let process = self.driven().process().ok_or("the host is no process")?;
        let stat = std::fs::read_to_string(format!("/proc/{process}/stat"))
            .map_err(|error| format!("could not read what the host took: {error}"))?;
        // Past the name, which may hold spaces, the 12th and 13th are its time and the system's.
        let after = stat.rsplit_once(") ").map_or("", |(_, after)| after);
        let ticks = after.split(' ').skip(11).take(2);
        let ticks: u64 = ticks.filter_map(|ticks| ticks.parse::<u64>().ok()).sum();
        // unsafe(ffi)
        let second = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
        Ok(Duration::from_secs_f64(ticks as f64 / second as f64))
    }

    /// Drags through `corners`, the first a press, and ends with `ends`: what each move cost, what
    /// the drop did, and the CPU of all of it.
    fn drags(
        &mut self,
        name: &str,
        pointer: Pointer,
        corners: &[Point],
        ends: &[&str],
    ) -> Result<(), String> {
        self.drags_between(name, pointer, corners, ends, None)
    }

    /// `drags`, from the display it starts on to the one `Onto` says.
    fn drags_between(
        &mut self,
        name: &str,
        pointer: Pointer,
        corners: &[Point],
        ends: &[&str],
        onto: Option<&Onto>,
    ) -> Result<(), String> {
        let name = format!("{}.{name}", pointer.name());
        self.within(LONG, &["settle"])?;
        self.run(&["frames"])?;
        let cpu = self.cpu()?;
        let quick = |words: Vec<String>| -> Vec<String> {
            std::iter::once("--no-settle".to_owned())
                .chain(words)
                .collect()
        };
        let mut moves: Vec<Frames> = Vec::new();
        let mut next = Instant::now();
        let points = std::iter::once(corners[0]).chain(along(corners, MOVES));
        for (at, point) in points.enumerate() {
            let does = if at == 0 { "down" } else { "move" };
            let words = match onto {
                Some(onto) if point.0 >= onto.from => {
                    let there = (point.0 - onto.from, point.1);
                    quick(
                        pointer
                            .does(does, there)
                            .into_iter()
                            .chain(onto.within())
                            .collect(),
                    )
                }
                _ => quick(pointer.does(does, point)),
            };
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            self.run(&words)?;
            next += FRAME;
            std::thread::sleep(next.saturating_duration_since(Instant::now()));
            let frames = Frames::read(&self.run(&["--no-settle", "frames"])?);
            moves.push(frames);
        }
        let ended = Instant::now();
        let words: Vec<&str> = std::iter::once("--no-settle")
            .chain(ends.iter().copied())
            .collect();
        self.run(&words)?;
        self.within(LONG, &["settle"])?;
        let whole = ended.elapsed();
        let drop = Frames::read(&self.run(&["frames"])?);
        let cpu = self.cpu()?.saturating_sub(cpu);

        let time = |metric: &str, milliseconds: f64| {
            be_tool_bench::time(
                &format!("{name}.{metric}"),
                Duration::from_secs_f64(milliseconds / 1000.0),
            );
        };
        let mut longest: Vec<f64> = moves.iter().map(|frames| frames.of("window").1).collect();
        longest.sort_by(f64::total_cmp);
        time("move.median-frame", longest[longest.len() / 2]);
        time("move.longest-frame", longest[longest.len() - 1]);
        time("drop.longest-frame", drop.of("window").1);
        time("drop.whole", whole.as_secs_f64() * 1000.0);
        time("cpu", cpu.as_secs_f64() * 1000.0);
        let hundredths = |count: u64| count * 100 / moves.len() as u64;
        let all = |of: &str| moves.iter().map(|frames| frames.of(of).0).sum::<u64>();
        be_tool_bench::count(
            &format!("{name}.move.frames-x100"),
            hundredths(all("window")),
        );
        be_tool_bench::count(
            &format!("{name}.move.passes-x100"),
            hundredths(all("root passes")),
        );
        be_tool_bench::count(&format!("{name}.drop.frames"), drop.of("window").0);
        let mut apps: BTreeMap<String, (u64, f64)> = BTreeMap::new();
        for (app, (count, longest)) in moves.iter().flat_map(Frames::apps) {
            let held = apps.entry(app.to_owned()).or_default();
            *held = (held.0 + count, held.1.max(longest));
        }
        for (app, (steps, longest)) in apps {
            be_tool_bench::count(&format!("{name}.move.{app}.steps"), steps);
            time(&format!("move.{app}.longest-step"), longest);
        }
        for (app, (steps, longest)) in drop.apps() {
            be_tool_bench::count(&format!("{name}.drop.{app}.steps"), steps);
            time(&format!("drop.{app}.longest-step"), longest);
        }
        if std::env::var_os("HOST_BENCH_MOVES").is_some() {
            for (at, frames) in moves.iter().enumerate() {
                eprintln!("{name} {at}: {:?}", frames.0);
            }
        }
        Ok(())
    }

    /// Tabs of the pane blocks open in, a canvas shown in it: along its strip, over panes, into a
    /// split and back, and into a window.
    fn tabs(&mut self, pointer: Pointer) -> Result<(), String> {
        let lifts = pointer.lifts();
        let from = |host: &mut Self, tab: &str| host.place(tab).map(middle);
        let text = from(self, TEXT)?;
        let small = from(self, SMALL)?;
        let canvas = from(self, CANVAS)?;
        // A finger along a strip scrolls it: it takes a tab out downwards first.
        let out = |at: Point| (at.0, at.1 + 60.0);
        let strip: Vec<Point> = match pointer {
            Pointer::Mouse => vec![small, canvas, small, text],
            Pointer::Finger => vec![small, out(small), canvas, small, text],
        };
        self.drags("strip", pointer, &strip, lifts)?;
        self.look("strip")?;

        // Beside the canvas, over the right edge of its pane, by way of everything.
        let text = from(self, TEXT)?;
        let right = (1085.0, 400.0);
        let over = [text, out(text), (400.0, 650.0), (800.0, 300.0), right];
        self.drags("split", pointer, &over, lifts)?;
        self.look("split")?;

        // Across the canvas and the text it is now beside, and nowhere.
        let small = from(self, SMALL)?;
        let across = [
            small,
            out(small),
            (400.0, 500.0),
            (950.0, 300.0),
            (600.0, 600.0),
        ];
        self.drags("escape", pointer, &across, &["key", "Escape"])?;
        self.look("escape-held")?;
        self.run(lifts)?;
        self.look("escape")?;

        // Between the two.
        let y = 400.0;
        let x = middle(self.place("#dock.splitter")?).0;
        self.drags(
            "splitter",
            pointer,
            &[(x, y), (x - 150.0, y), (x + 50.0, y), (x, y)],
            lifts,
        )?;
        self.look("splitter")?;

        let (text, small) = (from(self, TEXT)?, from(self, SMALL)?);
        self.drags(
            "home",
            pointer,
            &[text, out(text), (600.0, 300.0), small],
            lifts,
        )?;
        self.look("home")?;

        // Alt floats what a mouse drops, wherever it is.
        let text = from(self, TEXT)?;
        let floats = [text, out(text), (900.0, 500.0), (130.0, 550.0)];
        self.run(&["keydown", "Alt"])?;
        match pointer {
            Pointer::Mouse => self.drags("window", pointer, &floats, lifts)?,
            Pointer::Finger => {
                self.run(&["down", &format!("{},{}", text.0, text.1)])?;
                for (x, y) in &floats[1..] {
                    self.run(&["move", &format!("{x},{y}")])?;
                }
                self.run(&["up"])?;
            }
        }
        self.run(&["keyup", "Alt"])?;
        self.look("window")?;
        let grip = self.pane_grip(TEXT)?;
        let grip = from(self, &grip)?;
        let around = [grip, (500.0, 200.0), (700.0, 450.0), (300.0, 250.0)];
        self.drags("window-moved", pointer, &around, lifts)?;
        self.look("window-moved")?;
        let (text, small) = (from(self, TEXT)?, from(self, SMALL)?);
        self.drags(
            "window-home",
            pointer,
            &[text, out(text), (600.0, 300.0), small],
            lifts,
        )?;
        self.look("window-home")
    }

    /// What shows now, where `HOST_BENCH_LOOK` asks for it.
    fn look(&mut self, name: &str) -> Result<(), String> {
        if std::env::var_os("HOST_BENCH_LOOK").is_some() {
            let tree = self.run(&["tree"])?;
            let panes = tree.lines().filter(|line| {
                line.contains("Pane \"") || line.contains(" Tab \"") || line.contains("Dialog")
            });
            eprintln!("{name}:\n{}", panes.collect::<Vec<_>>().join("\n"));
        }
        Ok(())
    }
}
