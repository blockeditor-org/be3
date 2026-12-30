//! What a list scrolled in a phone's sheet costs to compose with the sheet of glass, and with it
//! solid: a finger moves it a step, and each step is drawn once (`shot`).

use std::time::{Duration, Instant};

use beui_layer_drive::Reply;

use crate::documents::{NOTES, notes};
use crate::drags::Pointer;
use crate::{Host, LONG, Settings, server};

/// A phone's display at its density.
const SIZE: &str = "390x844@3";
const SETTLE: &[&str] = &["settle"];
const GRIP: &str = "#sheet.handle";
/// How many steps a finger takes, and how far each is, in pixels.
const STEPS: usize = 40;
const STEP: f32 = 24.0;
/// The notes the sheet lists.
const COUNT: usize = 100;
const ACROSS: f32 = 585.0;

pub fn measure(settings: &Settings, server: &mut server::Server) -> Result<(), String> {
    let mut host = Host::start_with(
        settings,
        be_tool_drive::Start {
            size: SIZE.to_owned(),
            render: true,
            ..be_tool_drive::Start::default()
        },
    )?;
    host.signs_in(server)?;
    host.imports("import", settings, NOTES, &notes(COUNT))?;
    for glass in ["Off", "On"] {
        host.sets_glass(glass)?;
        host.run(&["tap", "#dock.pin.child.file-tree.new"])?;
        host.run(&["wait", GRIP])?;
        host.run(&["pause", "1000"])?;
        host.run(SETTLE)?;
        let name = format!("glass-{}", glass.to_lowercase());
        let (x, y, width, height) = host.place(GRIP)?;
        let grip = (x + width / 2.0, y + height / 2.0);
        host.composes(&format!("{name}.sheet-moved"), grip, (0.0, -STEP / 2.0))?;
        if let Some(file) = std::env::var_os("HOST_BENCH_SHOT") {
            host.shot(&format!("{}-{name}.png", file.display()))?;
        }
        host.run(&["tap", &format!("ListBoxOption \"{NOTES}\"")])?;
        host.run(&["pause", "1000"])?;
        host.run(SETTLE)?;
        for time in ["first", "again"] {
            let low = (ACROSS, 2300.0);
            host.composes(&format!("{name}.scroll-{time}"), low, (0.0, -STEP))?;
            if let Some(file) = std::env::var_os("HOST_BENCH_SHOT") {
                host.shot(&format!("{}-{name}-scrolled.png", file.display()))?;
            }
            let high = (ACROSS, 1300.0);
            host.composes(&format!("{name}.scroll-back-{time}"), high, (0.0, STEP))?;
        }
        host.run(&["tap", "585,60"])?;
        host.run(&["wait", "not", "#sheet.handle"])?;
        host.run(SETTLE)?;
    }
    host.close()
}

impl Host {
    fn sets_glass(&mut self, on: &str) -> Result<(), String> {
        self.run(&["tap", "#dock.menu"])?;
        let account = "#dock.menu.child.file-tree.host-menu";
        self.run(&["wait", account])?;
        self.run(&["pause", "1000"])?;
        self.run(&["tap", account])?;
        self.run(&["wait", "#host.menu.settings"])?;
        self.run(&["tap", "#host.menu.settings"])?;
        self.run(&["wait", "#settings.display"])?;
        self.run(&["tap", "#settings.display"])?;
        self.run(&["wait", "#display.theme"])?;
        self.run(&["find", "#display.glass", "reveal"])?;
        self.run(&["tap", "#display.glass"])?;
        let option = format!("ListBoxOption \"{on}\"");
        self.run(&["wait", &option])?;
        self.run(&["tap", &option])?;
        self.run(&["wait", "not", &option])?;
        self.run(&["back"])?;
        self.run(&["back"])?;
        self.run(&["wait", "#dock.pin.child.file-tree.new"])?;
        self.run(&["pause", "10000"])?;
        self.run(SETTLE).map(drop)
    }

    /// Moves a finger from `from` by `step` again and again, each step drawn, and says what a
    /// step costs, but for the first few, which set out: the time of what draws where there is no
    /// GPU to, of all else, and until it was drawn.
    fn composes(&mut self, name: &str, from: (f32, f32), step: (f32, f32)) -> Result<(), String> {
        const SETS_OUT: usize = 5;
        self.within(LONG, SETTLE)?;
        let (mut before, mut started) = (self.power()?, Instant::now());
        for at in 0..STEPS {
            let along = at as f32;
            let point = (from.0 + step.0 * along, from.1 + step.1 * along);
            let does = Pointer::Finger.does(if at == 0 { "down" } else { "move" }, point);
            let words: Vec<&str> = does.iter().map(String::as_str).collect();
            self.run(&words)?;
            self.driven().request(&["shot"])?;
            if at + 1 == SETS_OUT {
                self.run(&["frames"])?;
                (before, started) = (self.power()?, Instant::now());
            }
        }
        let (after, took) = (self.power()?, started.elapsed());
        let frames = self.run(&["frames"])?;
        // Stopped first, or it glides.
        self.run(&["pause", "500"])?;
        self.run(Pointer::Finger.lifts())?;
        self.run(&["pause", "2000"])?;
        let steps = (STEPS - SETS_OUT) as u32;
        let drew = |power: &crate::power::Power| -> Duration {
            let threads = power.threads.iter();
            let drawing = threads.filter(|(name, _)| name.starts_with("llvmpipe"));
            drawing.map(|(_, spent)| *spent).sum()
        };
        be_tool_bench::time(&format!("{name}.drawn"), (drew(&after) - drew(&before)) / steps);
        be_tool_bench::time(&format!("{name}.cpu"), (after.cpu - before.cpu) / steps);
        be_tool_bench::time(&format!("{name}.shown"), took / steps);
        crate::measured::steps(name, &frames);
        Ok(())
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
