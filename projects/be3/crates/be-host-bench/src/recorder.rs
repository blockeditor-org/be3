//! What recording for bug reports costs: the same gestures in the large blocks of `documents`, a
//! minute left alone and what be-host says of it, by one host that records and that does not (`PASSES`),
//! and how much of what its window showed each frame of a drag writes, by one that draws (`drawn`).

use std::path::Path;

use crate::documents::{Author, FOLDER, large_and_small};
use crate::drags::{Pointer, middle};
use crate::gestures::KINDS;
use crate::{Host, LONG, SHAPE, SIZE, Settings, server};

/// What the large folder holds: these gestures show none of it.
const ITEMS: usize = 100;
const CLOSE: &str = "Button \"Close tab\"";
const INSIDE: &str = "600,500";
/// How far a scroll of many steps goes, and in how many.
const SCROLLS: usize = 120;
const RUNS: usize = 3;
/// What it does all of again, by name, and whether it records meanwhile. The first is not measured:
/// it compiles what the others find compiled. Both ways go early and late, so that what still gets
/// faster is not taken for the recorder.
const PASSES: [(Option<&str>, bool); 5] = [
    (None, false),
    (Some("off-1"), false),
    (Some("on-1"), true),
    (Some("on-2"), true),
    (Some("off-2"), false),
];

pub fn measure(settings: &Settings, server: &mut server::Server) -> Result<(), String> {
    let mut host = Host::start(settings, SIZE)?;
    let phrase = host.signs_in(server)?;
    let author = Author::of(server.account, &phrase)?;
    host.imports("import", settings, FOLDER, &large_and_small(ITEMS, &author))?;
    host.unfolds(FOLDER)?;
    let mut records = false;
    for (pass, recording) in PASSES {
        if records != recording {
            records = recording;
            host.switches_recording()?;
        }
        host.starts_again()?;
        for (kind, shows) in KINDS {
            let row = host.row_button(&format!("Large {kind}"), "row")?;
            host.click(&row)?;
            host.within(LONG, &["wait", shows])?;
            if let Some(pass) = pass {
                host.inside(&format!("a large {kind}, {pass}"), kind)?;
            }
            for run in 1..=RUNS {
                host.within(LONG, &["settle"])?;
                let before = host.power()?;
                for step in 0..SCROLLS {
                    let by = if step < SCROLLS / 2 { "20" } else { "-20" };
                    host.run(&["--no-settle", "scroll", INSIDE, by])?;
                }
                host.within(LONG, &["settle"])?;
                let spent = host.power()?.cpu.saturating_sub(before.cpu);
                if let Some(pass) = pass {
                    let name = format!("scroll-far.large-{kind}.{pass}.run-{run}.cpu");
                    be_tool_bench::time(&name, spent);
                }
            }
            host.click(CLOSE)?;
            host.run(&["wait", "not", shows])?;
        }
        let Some(pass) = pass else { continue };
        host.left_alone(pass)?;
        let report = host.run(&["performance"])?;
        let said = report.lines().filter(|line| line.contains("recorder: "));
        said.for_each(|line| eprintln!("{pass}: {line}"));
    }
    host.close()?;
    drawn(settings, server)
}

/// A shape dragged in its canvas, and the canvas' window over the rest, by a host that draws and
/// is filmed: only a window that is seen has frames to record. Its times are of drawing without a GPU.
fn drawn(settings: &Settings, server: &mut server::Server) -> Result<(), String> {
    let start = be_tool_drive::Start {
        size: SIZE.to_owned(),
        render: true,
        ..be_tool_drive::Start::default()
    };
    let mut host = Host::start_with(settings, start)?;
    let phrase = host.signs_in(server)?;
    let author = Author::of(server.account, &phrase)?;
    host.imports(
        "import, drawn",
        settings,
        FOLDER,
        &large_and_small(ITEMS, &author),
    )?;
    host.unfolds(FOLDER)?;
    host.switches_recording()?;
    host.starts_again()?;
    for (block, shows) in [
        ("Large text", "Label value=\"The quick brown"),
        ("Large canvas", SHAPE),
    ] {
        let row = host.row_button(block, "row")?;
        host.click(&row)?;
        host.within(LONG, &["wait", shows])?;
    }
    let canvas = "Tab \"Large canvas\"";
    host.unlock(canvas)?;
    let shape = host.shown_id(SHAPE)?;
    let (x, y, _, _) = host.place(&shape)?;
    let around = [(x, y + 20.0), (x + 90.0, y + 80.0), (x, y + 20.0)];
    host.drawn(&settings.out, "shape", &around)?;
    let tab = middle(host.place(canvas)?);
    host.run(&["keydown", "Alt"])?;
    let out = [tab, (tab.0, tab.1 + 60.0), (900.0, 500.0), (130.0, 550.0)];
    host.drawn(&settings.out, "out", &out)?;
    host.run(&["keyup", "Alt"])?;
    let grip = host.pane_grip(canvas)?;
    let grip = middle(host.place(&grip)?);
    let around = [grip, (500.0, 200.0), (700.0, 450.0), (300.0, 250.0)];
    host.drawn(&settings.out, "window", &around)?;
    host.close()
}

impl Host {
    /// Has it record from its next start on, or no more.
    fn switches_recording(&mut self) -> Result<(), String> {
        self.files_does("host-menu")?;
        self.click("#host.menu.panel.Performance")?;
        self.click("#performance.record")?;
        self.click(CLOSE)
    }

    /// It records from its next start on, and so does a root that held the keys it signed in with.
    fn starts_again(&mut self) -> Result<(), String> {
        self.driven().shut()?;
        self.driven().start_again()?;
        self.within(LONG, &["wait", "TreeItem \"Large text\""])?;
        self.within(LONG, &["settle"])?;
        Ok(())
    }

    /// Drags through `corners`, and says how many of its window's frames that wrote, and in how much.
    fn drawn(&mut self, out: &Path, name: &str, corners: &[(f32, f32)]) -> Result<(), String> {
        self.within(LONG, &["settle"])?;
        let before = self.framed()?;
        let film = out.join(format!("film-{name}"));
        self.run(&["record", "start", &film.to_string_lossy()])?;
        self.drags(
            &format!("drawn.{name}"),
            Pointer::Mouse,
            corners,
            Pointer::Mouse.lifts(),
        )?;
        self.run(&["record", "stop"])?;
        let after = self.framed()?;
        let (frames, bytes) = (after.0 - before.0, after.1 - before.1);
        let name = format!("drawn.{name}.recorded");
        be_tool_bench::count(&format!("{name}-frames"), frames);
        let each = bytes as f64 / frames.max(1) as f64;
        be_tool_bench::record(&format!("{name}-a-frame"), each, "B");
        eprintln!("{name}: {frames} frames, {each:.0} B each");
        Ok(())
    }

    /// How many frames of its windows are recorded, and in how many bytes.
    fn framed(&mut self) -> Result<(u64, u64), String> {
        let report = self.run(&["performance"])?;
        let said = report.split_once(" frames of its windows in ");
        let numbers = said.and_then(|(frames, bytes)| {
            let frames = frames.rsplit(' ').next()?.parse().ok()?;
            Some((frames, bytes.split(' ').next()?.parse().ok()?))
        });
        numbers.ok_or_else(|| format!("no frames of its windows in {report}"))
    }
}
