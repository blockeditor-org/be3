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
        let started = Instant::now();
        self.driven().start_again()?;
        self.wait(shown)?;
        self.measured(name, started, Some(started.elapsed()), Duration::ZERO)
    }
}
