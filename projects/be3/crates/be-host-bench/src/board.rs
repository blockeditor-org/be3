//! A canvas that only grows: what a person does on a board of a hundred, ten thousand and a
//! hundred thousand things (`documents::board`), and a game played in it.

use crate::documents::{FOLDER, board};
use crate::{Host, LONG, SHAPE, SIZE, Settings, server, setting};

const COUNTS: [usize; 3] = [100, 10_000, 100_000];
const GAME_RULES: &[u8] = include_bytes!(env!("GAME_WASM"));
const CANVAS: &str = "#infinite-canvas.canvas";
const CLOSE: &str = "Button \"Close tab\"";
const BOARD: &str = "TreeItem \"Board\"";
/// The first of its things.
const MIDDLE: &str = "#infinite-canvas.entity.00000000-0000-0000-0000-000000000001";
const TILE: &str = "#game.tile.4.6";

/// Measures each board on a server of its own, where the account that signs in is new.
pub fn measure(latency: &str) -> Result<(), String> {
    let counts = match setting("HOST_BENCH_THINGS", 0)? {
        0 => COUNTS.to_vec(),
        only => vec![only],
    };
    for count in counts {
        crate::run(latency, |settings, server| {
            measure_one(settings, server, count)
        })?;
    }
    Ok(())
}

fn measure_one(settings: &Settings, server: &server::Server, count: usize) -> Result<(), String> {
    let mut host = Host::start(settings, SIZE)?;
    let named = |does: &str| format!("board of {count}, {does}");
    host.signs_in(server)?;
    let folder = format!("TreeItem \"{FOLDER}\"");
    host.imports(
        &named("import"),
        settings,
        FOLDER,
        &board(count, GAME_RULES)?,
    )?;
    if !host.shown(BOARD)? {
        host.click(&folder)?;
        host.wait(BOARD)?;
    }
    host.memory(&named("before it is open"))?;
    host.gesture(&named("open first"), &["click", BOARD], Some(&[SHAPE]))?;
    host.memory(&named("open"))?;
    host.gesture(&named("close first"), &["click", CLOSE], None)?;
    host.gesture(&named("open again"), &["click", BOARD], Some(&[SHAPE]))?;
    let (x, y, width, height) = host.place(CANVAS)?;
    let at = |across: f32, down: f32| crate::target((x + width * across, y + height * down));
    let middle = at(0.5, 0.5);

    host.gesture(&named("pan"), &["scroll", &middle, "300"], None)?;
    host.gesture(&named("pan back"), &["scroll", &middle, "-300"], None)?;
    host.gesture(&named("zoom out"), &["zoom", &middle, "0.25"], None)?;
    host.gesture(&named("pan far"), &["scroll", &middle, "300"], None)?;
    host.gesture(&named("pan far back"), &["scroll", &middle, "-300"], None)?;
    host.gesture(&named("zoom out more"), &["zoom", &middle, "0.25"], None)?;
    host.gesture(&named("zoom in"), &["zoom", &middle, "16"], None)?;

    host.click("#infinite-canvas.dock.tool.Pen")?;
    let line = ["pen", "draw", &at(0.3, 0.3), &at(0.6, 0.35), "120", "2"];
    host.gesture(&named("draw"), &line, None)?;
    host.run(&["pen", "leave"])?;
    host.click("#infinite-canvas.dock.tool.Rectangle")?;
    let add = ["drag", &at(0.35, 0.4), &at(0.45, 0.5), "20"];
    host.gesture(&named("add"), &add, None)?;
    host.run(&["key", "ctrl+z"])?;
    host.run(&["key", "ctrl+z"])?;
    host.click("#infinite-canvas.dock.tool.Cursor")?;
    host.gesture(&named("select all"), &["key", "ctrl+a"], None)?;
    // By the left edge of the shape in the middle, which is 200 wide.
    let (x, y, width, height) = host.place(MIDDLE)?;
    let (edge, half) = (x + width / 2.0 - 100.0, y + height / 2.0);
    let by_edge = [
        "drag",
        &crate::target((edge, half)),
        &crate::target((edge + 60.0, half + 40.0)),
        "30",
    ];
    host.gesture(&named("move all"), &by_edge, None)?;
    host.gesture(&named("undo the move"), &["key", "ctrl+z"], None)?;
    host.run(&["key", "Escape"])?;

    host.left_alone(&named("open"))?;
    host.plays(&named("game"))?;
    host.left_alone(&named("game waiting"))?;
    host.memory(&named("used"))?;
    host.gesture(&named("close"), &["click", CLOSE], None)?;
    host.memory(&named("closed"))?;
    host.close()
}

impl Host {
    /// Says what be-host holds, and what its canvas and stack do, as `name`.
    pub fn memory(&mut self, name: &str) -> Result<(), String> {
        self.within(LONG, &["settle"])?;
        for line in self.run(&["memory"])?.lines() {
            eprintln!("{name}: {line}");
        }
        Ok(())
    }

    /// Plays a move of the game on the board, and says who took a step for it.
    fn plays(&mut self, name: &str) -> Result<(), String> {
        if !self.shown(TILE)? {
            eprintln!("{name}: its game is out of view");
            return Ok(());
        }
        let (from, to) = (self.place(TILE)?, self.place("#game.tile.4.4")?);
        let middle = |(x, y, width, height)| crate::target((x + width / 2.0, y + height / 2.0));
        let drag = ["drag", &middle(from), &middle(to), "60"];
        self.gesture(&format!("{name} move"), &drag, None)?;
        Ok(())
    }
}
