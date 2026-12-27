//! What recording for bug reports costs: the same gestures in the large blocks of `documents`, a
//! minute left alone and what be-host says of it, by one host that does not record and then does.

use crate::documents::{FOLDER, large_and_small};
use crate::gestures::KINDS;
use crate::{Host, LONG, SIZE, Settings, server};

/// What the large folder holds: these gestures show none of it.
const ITEMS: usize = 100;
const CLOSE: &str = "Button \"Close tab\"";
const INSIDE: &str = "600,500";
/// How far a scroll of many steps goes, and in how many.
const SCROLLS: usize = 120;
const RUNS: usize = 3;

pub fn measure(settings: &Settings, server: &mut server::Server) -> Result<(), String> {
    let mut host = Host::start(settings, SIZE)?;
    let author = host.signs_in(server)?;
    host.imports("import", settings, FOLDER, &large_and_small(ITEMS, &author))?;
    // It records from its next start, and one that signed in holds its keys until then.
    for name in ["off", "on"] {
        if name == "on" {
            host.click("#file-tree.host-menu")?;
            host.click("#host.menu.panel.Performance")?;
            host.click("#performance.record")?;
            host.click(CLOSE)?;
        }
        host.driven().shut()?;
        host.driven().start_again()?;
        host.within(LONG, &["wait", "TreeItem \"Large text\""])?;
        host.within(LONG, &["settle"])?;
        for (kind, shows) in KINDS {
            host.click(&format!("TreeItem \"Large {kind}\""))?;
            host.within(LONG, &["wait", shows])?;
            host.inside(&format!("a large {kind}, recording {name}"), kind)?;
            for run in 1..=RUNS {
                host.within(LONG, &["settle"])?;
                let before = host.power()?;
                for step in 0..SCROLLS {
                    let by = if step < SCROLLS / 2 { "20" } else { "-20" };
                    host.run(&["--no-settle", "scroll", INSIDE, by])?;
                }
                host.within(LONG, &["settle"])?;
                let spent = host.power()?.cpu.saturating_sub(before.cpu);
                be_tool_bench::time(
                    &format!("scroll-far.large-{kind}.recording-{name}.run-{run}.cpu"),
                    spent,
                );
            }
            host.click(CLOSE)?;
            host.run(&["wait", "not", shows])?;
        }
        host.left_alone(&format!("recording {name}"))?;
        let report = host.run(&["performance"])?;
        let said = report.lines().filter(|line| line.contains("recorder: "));
        said.for_each(|line| eprintln!("{line}"));
    }
    host.close()
}
