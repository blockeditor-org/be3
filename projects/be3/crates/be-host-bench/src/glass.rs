//! What a list scrolled in a phone's sheet, the sheet itself and a page that slides back under the
//! phone's bar cost to compose with glass, and with it solid: a finger moves each a step, and each
//! step is drawn once (`shot`).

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
    host.run(&["tap", "TreeItem \"My files\""])?;
    host.wait("#dock.back")?;
    host.imports("import", settings, NOTES, &notes(COUNT))?;
    host.run(&["back"])?;
    host.wait("#file-tree.host-menu")?;
    for glass in ["Off", "On"] {
        host.sets_glass(glass)?;
        let name = format!("glass-{}", glass.to_lowercase());
        host.slides_a_page(&name)?;
        host.run(&["tap", "#file-tree.new"])?;
        host.run(&["wait", GRIP])?;
        host.run(&["pause", "1000"])?;
        host.run(SETTLE)?;
        let (x, y, width, height) = host.place(GRIP)?;
        let grip = (x + width / 2.0, y + height / 2.0);
        host.moves_a_finger(&format!("{name}.sheet-moved"), grip, (0.0, -STEP / 2.0))?;
        if let Some(file) = std::env::var_os("HOST_BENCH_SHOT") {
            host.shot(&format!("{}-{name}.png", file.display()))?;
        }
        host.run(&["tap", "#picker.every"])?;
        host.run(&["pause", "1000"])?;
        host.run(SETTLE)?;
        for time in ["first", "again"] {
            let low = (ACROSS, 2300.0);
            host.moves_a_finger(&format!("{name}.scroll-{time}"), low, (0.0, -STEP))?;
            if let Some(file) = std::env::var_os("HOST_BENCH_SHOT") {
                host.shot(&format!("{}-{name}-scrolled.png", file.display()))?;
            }
            let high = (ACROSS, 1300.0);
            host.moves_a_finger(&format!("{name}.scroll-back-{time}"), high, (0.0, STEP))?;
        }
        host.run(&["tap", "585,60"])?;
        host.run(&["wait", "not", "#sheet.handle"])?;
        host.run(SETTLE)?;
    }
    host.close()
}

impl Host {
    fn opens_display_settings(&mut self) -> Result<(), String> {
        self.files_does("host-menu")?;
        self.run(&["wait", "#host.menu.settings"])?;
        self.run(&["tap", "#host.menu.settings"])?;
        self.run(&["wait", "#settings.display"])?;
        self.run(&["tap", "#settings.display"])?;
        self.run(&["wait", "#display.theme"]).map(drop)
    }

    fn closes_display_settings(&mut self) -> Result<(), String> {
        self.run(&["back"])?;
        self.run(&["back"])?;
        self.run(&["wait", "#file-tree.search"])?;
        self.run(&["pause", "10000"])?;
        self.run(SETTLE).map(drop)
    }

    /// The page of the display's settings goes back from the edge step by step, its own edge of glass
    /// passing under the bar's, and stays.
    fn slides_a_page(&mut self, name: &str) -> Result<(), String> {
        self.opens_display_settings()?;
        self.run(&["pause", "2000"])?;
        self.composes(&format!("{name}.page-slid"), &["back", "cancel"], |at| {
            let words = match at {
                0 => ["back".to_owned(), "left".to_owned()],
                _ => ["back".to_owned(), (at as f32 / STEPS as f32).to_string()],
            };
            words.to_vec()
        })?;
        self.closes_display_settings()
    }

    fn sets_glass(&mut self, on: &str) -> Result<(), String> {
        self.opens_display_settings()?;
        self.run(&["find", "#display.glass", "reveal"])?;
        self.run(&["tap", "#display.glass"])?;
        let option = format!("ListBoxOption \"{on}\"");
        self.run(&["wait", &option])?;
        self.run(&["tap", &option])?;
        self.run(&["wait", "not", &option])?;
        self.closes_display_settings()
    }

    /// Moves a finger from `from` by `step` again and again.
    fn moves_a_finger(
        &mut self,
        name: &str,
        from: (f32, f32),
        step: (f32, f32),
    ) -> Result<(), String> {
        self.composes(name, Pointer::Finger.lifts(), |at| {
            let along = at as f32;
            let point = (from.0 + step.0 * along, from.1 + step.1 * along);
            Pointer::Finger.does(if at == 0 { "down" } else { "move" }, point)
        })
    }

    /// Does each `step` of a gesture that `ends`, each drawn, and says what a step costs, but for the
    /// first few, which set out: the time of what draws where there is no GPU to, of all else, and
    /// until it was drawn.
    fn composes(
        &mut self,
        name: &str,
        ends: &[&str],
        step: impl Fn(usize) -> Vec<String>,
    ) -> Result<(), String> {
        const SETS_OUT: usize = 5;
        self.within(LONG, SETTLE)?;
        let (mut before, mut started) = (self.power()?, Instant::now());
        for at in 0..STEPS {
            let does = step(at);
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
        self.run(ends)?;
        self.run(&["pause", "2000"])?;
        let steps = (STEPS - SETS_OUT) as u32;
        let drew = |power: &crate::power::Power| -> Duration {
            let threads = power.threads.iter();
            let drawing = threads.filter(|(name, _)| name.starts_with("llvmpipe"));
            drawing.map(|(_, spent)| *spent).sum()
        };
        be_tool_bench::time(
            &format!("{name}.drawn"),
            (drew(&after) - drew(&before)) / steps,
        );
        be_tool_bench::time(&format!("{name}.cpu"), (after.cpu - before.cpu) / steps);
        be_tool_bench::time(&format!("{name}.shown"), took / steps);
        crate::measured::steps(name, &frames);
        Ok(())
    }

    /// Writes what the window shows to `file`, a PNG.
    pub(crate) fn shot(&mut self, file: &str) -> Result<(), String> {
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
