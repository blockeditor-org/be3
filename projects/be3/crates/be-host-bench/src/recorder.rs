//! What recording for bug reports costs: the same gestures in the large blocks of `documents`, a
//! minute left alone and what be-host says of it, by one host that records and that does not (`PASSES`).

use crate::documents::{Author, FOLDER, large_and_small};
use crate::gestures::KINDS;
use crate::{Host, LONG, SIZE, Settings, server};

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
            host.files_does("host-menu")?;
            host.click("#host.menu.panel.Performance")?;
            host.click("#performance.record")?;
            host.click(CLOSE)?;
        }
        // It records from its next start on, and so does a root that held the keys it signed in with.
        host.driven().shut()?;
        host.driven().start_again()?;
        host.within(LONG, &["wait", "TreeItem \"Large text\""])?;
        host.within(LONG, &["settle"])?;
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
    host.close()
}
