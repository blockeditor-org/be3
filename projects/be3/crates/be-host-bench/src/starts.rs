//! How long a restart takes a person who used be-host before, so that its code cache holds what
//! the earlier run compiled: until the workspace shows, with the board closed, and until the
//! board does, with it open.

use std::time::{Duration, Instant};

use crate::documents::{FOLDER, board};
use crate::{Host, LONG, SHAPE, SIZE, Settings, server};

const RUNS: usize = 5;
const THINGS: usize = 100;
const CLOSE: &str = "Button \"Close tab\"";
const BOARD: &str = "TreeItem \"Board\"";

pub fn measure(settings: &Settings, server: &mut server::Server) -> Result<(), String> {
    let mut host = Host::start(settings, SIZE)?;
    host.signs_in(server)?;
    let rules = include_bytes!(env!("GAME_WASM"));
    host.imports("starts, import", settings, FOLDER, &board(THINGS, rules)?)?;
    if !host.shown(BOARD)? {
        host.click(&format!("TreeItem \"{FOLDER}\""))?;
        host.wait(BOARD)?;
    }
    host.opens_board()?;
    for run in 1..=RUNS {
        host.click(CLOSE)?;
        host.within(LONG, &["settle"])?;
        host.restarts(&format!("starts, run {run}, closed"), BOARD)?;
        host.opens_board()?;
        host.restarts(&format!("starts, run {run}, open"), SHAPE)?;
    }
    host.close()
}

impl Host {
    fn opens_board(&mut self) -> Result<(), String> {
        self.click(BOARD)?;
        self.wait(SHAPE)?;
        self.within(LONG, &["settle"]).map(drop)
    }

    /// Restarts be-host and says how long until `shown` is there and until all is still.
    fn restarts(&mut self, name: &str, shown: &str) -> Result<(), String> {
        self.driven().shut()?;
        forget(&std::env::temp_dir());
        let started = Instant::now();
        self.driven().start_again()?;
        self.wait(shown)?;
        self.measured(name, started, Some(started.elapsed()), Duration::ZERO)
    }
}

/// Moves every code cache under `directory` aside, where HOST_BENCH_FORGET says to.
fn forget(directory: &std::path::Path) {
    let Ok(kept) = std::env::var("HOST_BENCH_FORGET") else {
        return;
    };
    for entry in std::fs::read_dir(directory).into_iter().flatten().flatten() {
        if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        if entry.file_name() == "code-cache" {
            let _ = std::fs::remove_dir_all(&kept);
            eprintln!("forgot {:?} {:?}", entry.path(), std::fs::rename(entry.path(), &kept));
        } else {
            forget(&entry.path());
        }
    }
}
