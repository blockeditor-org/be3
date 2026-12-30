//! A canvas of embeds: fifty blocks of a kind, each large in view, on a desktop's dense display and
//! on a phone, as a zoom of the canvas makes them small and large again.

use std::time::{Duration, Instant};

use beui_layer_drive::Reply;

use crate::documents::{EMBEDS, Embeds, FOLDER, embeds};
use crate::{Host, LONG, SHAPE, Settings, server};

const BOARD: &str = "TreeItem \"Board\"";
/// Until a zoom that ended counts as resting, and what waits for that has begun.
const RESTS: Duration = Duration::from_millis(300);

struct Screen {
    name: &'static str,
    size: &'static str,
    press: &'static str,
    /// Of the canvas, in pixels.
    middle: &'static str,
    /// Between one embed and the next, across and down: they overlap on a phone, or fifty would
    /// not be in view large.
    apart: (f32, f32),
    embed: (f32, f32),
    columns: usize,
}

const SCREENS: [Screen; 2] = [
    Screen {
        name: "desktop",
        size: "2560x1440@2",
        press: "click",
        middle: "2820,1440",
        apart: (210.0, 270.0),
        embed: (200.0, 260.0),
        columns: 10,
    },
    Screen {
        name: "phone",
        size: "390x844@3",
        press: "tap",
        middle: "585,1266",
        apart: (60.0, 62.0),
        embed: (150.0, 200.0),
        columns: 5,
    },
];

/// Measures the canvas of one kind and screen on a server of its own.
pub fn measure(latency: &str) -> Result<(), String> {
    for screen in &SCREENS {
        for kind in Embeds::ALL {
            crate::run(latency, |settings, server| {
                measure_one(settings, server, screen, kind)
            })?;
        }
    }
    Ok(())
}

fn measure_one(
    settings: &Settings,
    server: &server::Server,
    screen: &Screen,
    kind: Embeds,
) -> Result<(), String> {
    let mut host = Host::start_with(
        settings,
        be_tool_drive::Start {
            size: screen.size.to_owned(),
            // What an embed shows is a picture, which nothing draws without a renderer.
            render: true,
            ..be_tool_drive::Start::default()
        },
    )?;
    let named = |does: &str| format!("{}, {EMBEDS} {}, {does}", screen.name, kind.name());
    host.signs_in(server)?;
    let file = embeds(kind, screen.columns, screen.apart, screen.embed);
    host.imports(&named("import"), settings, FOLDER, &file)?;
    if !host.shown(BOARD)? {
        host.run(&[screen.press, &format!("TreeItem \"{FOLDER}\"")])?;
        host.wait(BOARD)?;
    }
    host.memory(&named("before it is open"))?;
    host.gesture(&named("open"), &[screen.press, BOARD], Some(&[SHAPE]))?;
    host.within(LONG, &["pause", "3000"])?;
    host.memory(&named("open"))?;
    for time in ["first", "again"] {
        host.zooms(&named(&format!("a little larger {time}")), screen.middle, "1.15")?;
        host.zooms(&named(&format!("small {time}")), screen.middle, "0.4")?;
        host.memory(&named(&format!("small {time}")))?;
        host.zooms(&named(&format!("large {time}")), screen.middle, "2.1739")?;
        host.memory(&named(&format!("large {time}")))?;
    }
    if let Some(file) = std::env::var_os("HOST_BENCH_SHOT") {
        let file = format!("{}-{}-{}.png", file.display(), screen.name, kind.name());
        host.shot(&file)?;
    }
    host.gesture(&named("pan"), &["scroll", screen.middle, "40"], None)?;
    host.left_alone(&named("open"))?;
    host.close()
}

impl Host {
    /// Zooms by `factor` as the gesture `name`, which ends once what follows its rest is done.
    fn zooms(&mut self, name: &str, middle: &str, factor: &str) -> Result<(), String> {
        let before = self.begins()?;
        let started = Instant::now();
        self.within(LONG, &["--no-settle", "zoom", middle, factor])?;
        std::thread::sleep(RESTS);
        self.measured(name, started, None, before)
    }

    /// Writes what the window shows to `file`, a PNG.
    fn shot(&mut self, file: &str) -> Result<(), String> {
        let Reply::Image {
            width,
            height,
            rgba,
        } = self.driven().request(&["shot"])?
        else {
            return Err("shot answered with something other than an image".to_owned());
        };
        let written = std::fs::File::create(file).map_err(|error| error.to_string())?;
        let mut encoder = png::Encoder::new(written, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder
            .write_header()
            .and_then(|mut writer| writer.write_image_data(&rgba))
            .map_err(|error| format!("could not write {file}: {error}"))
    }
}
