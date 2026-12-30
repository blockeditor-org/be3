//! What a person does on the desktop they live in, on an ordinary display with a mouse and keys, and
//! at the PineNote's size, on e-paper, by touch.

use crate::drags::{Point, Pointer, middle};
use crate::{Host, Settings, server};

const APPS: &str = "#desktop.apps";
const PANEL: &str = "#desktop.apps.panel";
const NEW: &str = "#desktop.apps.sessions.new";
const FILES: &str = "SearchInput \"Search files\"";
const CANVAS: &str = "#infinite-canvas.canvas";
const TEXT: &str = "#text.surface";
const STATUS: &str = "#desktop.status";
const CLOCK: &str = "#desktop.clock";
const CALENDAR: &str = "#desktop.calendar";
const TEXT_TAB: &str = "Tab \"Text\"";
const CANVAS_TAB: &str = "Tab \"Canvas\"";
const ESCAPE: &[&str] = &["key", "Escape"];
const CLOSED: &[&[&str]] = &[&["key", "Escape"], &["wait", "not", PANEL]];

/// A desktop to measure: its metrics' name, its display, and what it is used with.
struct Kind {
    name: &'static str,
    size: &'static str,
    epaper: bool,
    pointer: Pointer,
    press: &'static str,
}

const KINDS: [Kind; 2] = [
    Kind {
        name: "ordinary",
        size: "1920x1080",
        epaper: false,
        pointer: Pointer::Mouse,
        press: "click",
    },
    Kind {
        name: "pinenote",
        size: "936x1248@1.5",
        epaper: true,
        pointer: Pointer::Finger,
        press: "tap",
    },
];

pub fn measure(settings: &Settings, _: &mut server::Server) -> Result<(), String> {
    for kind in &KINDS {
        Desktop::start(settings, kind, false)?.sessions()?;
        Desktop::start(settings, kind, true)?.programs()?;
    }
    Ok(())
}

struct Desktop<'a> {
    host: Host,
    kind: &'a Kind,
}

impl<'a> Desktop<'a> {
    /// Only one that draws (`render`) is a compositor programs open windows in.
    fn start(settings: &Settings, kind: &'a Kind, render: bool) -> Result<Self, String> {
        let programs = settings.out.join("programs");
        let entries = programs.join("applications");
        std::fs::create_dir_all(&entries).map_err(|error| error.to_string())?;
        let window = std::env::var("WAYLAND_TEST_WINDOW")
            .map_err(|_| "WAYLAND_TEST_WINDOW names the program the desktop opens".to_owned())?;
        for program in PROGRAMS {
            let entry = format!(
                "[Desktop Entry]\nType=Application\nName={program}\nExec=\"{window}\" {program}\n"
            );
            std::fs::write(entries.join(format!("{program}.desktop")), entry)
                .map_err(|error| error.to_string())?;
        }
        let mut environment = vec![(
            "XDG_DATA_DIRS".to_owned(),
            // The system's own are where Vulkan finds its drivers.
            format!("{}:/usr/local/share:/usr/share", programs.display()),
        )];
        if kind.epaper {
            environment.push(("BEUI_HEADLESS_EPAPER".to_owned(), "1".to_owned()));
        }
        let host = Host::start_desktop(
            settings,
            be_tool_drive::Start {
                size: kind.size.to_owned(),
                render,
                environment,
                ..be_tool_drive::Start::default()
            },
        )?;
        Ok(Self { host, kind })
    }

    fn named(&self, name: &str) -> String {
        format!("{}, {name}", self.kind.name)
    }

    fn twice(
        &mut self,
        name: &str,
        words: &[&str],
        shows: Option<&[&str]>,
        back: &[&[&str]],
    ) -> Result<(), String> {
        let name = self.named(name);
        self.host.twice(&name, words, shows, back)
    }

    /// Presses `target` as the gesture `name`, until it shows `shows`.
    fn presses(&mut self, name: &str, target: &str, shows: &str) -> Result<(), String> {
        let name = self.named(name);
        self.host
            .gesture(&name, &[self.kind.press, target], Some(&[shows]))
    }

    fn drags(&mut self, name: &str, corners: &[Point]) -> Result<(), String> {
        let name = format!("{}.{name}", self.kind.name);
        let pointer = self.kind.pointer;
        self.host.drags(&name, pointer, corners, pointer.lifts())
    }

    /// What `ids` tells of the shown ids starting with `prefix`, in its order.
    fn ids(&mut self, prefix: &str) -> Result<Vec<String>, String> {
        let ids = self.host.run(&["ids"])?;
        let named = ids.lines().filter(|line| line.starts_with(prefix));
        Ok(named.map(str::to_owned).collect())
    }

    /// Brings each of the two windows opened first to the front, by its chip on the bar.
    fn switches_windows(&mut self) -> Result<(), String> {
        let chips = self.ids("#desktop.windows.")?;
        let [first, second, ..] = &chips[..] else {
            return Err(format!("the bar lists {chips:?}, not two windows"));
        };
        for (time, chip) in [("first", first), ("again", second)] {
            let chip = chip.split(' ').next().unwrap_or_default();
            let name = self.named(&format!("switch window, {time}"));
            self.host.gesture(&name, &[self.kind.press, chip], None)?;
        }
        Ok(())
    }

    fn opens_session(&mut self, time: &str) -> Result<(), String> {
        self.host.run(&[self.kind.press, APPS])?;
        self.host.wait(NEW)?;
        self.presses(&format!("open a session, {time}"), NEW, FILES)
    }

    /// The panels, two sessions of apps, their windows and their tabs.
    fn sessions(mut self) -> Result<(), String> {
        let press = self.kind.press;
        self.host.run(&["hurry", "off"])?;
        self.host.left_alone(&self.named("empty"))?;
        self.twice("open the apps", &[press, APPS], Some(&[PANEL]), CLOSED)?;
        self.twice("open the status", &[press, STATUS], None, &[ESCAPE])?;
        let calendar = Some(&[CALENDAR][..]);
        self.twice("open the calendar", &[press, CLOCK], calendar, &[ESCAPE])?;

        self.opens_session("first")?;
        for block in ["Text", "Canvas"] {
            self.host.adds(block)?;
        }
        for time in ["first", "again"] {
            self.presses(&format!("switch to a text, {time}"), TEXT_TAB, TEXT)?;
            self.presses(&format!("switch to a canvas, {time}"), CANVAS_TAB, CANVAS)?;
        }
        self.tabs()?;
        self.opens_session("again")?;
        self.twice("switch window by keys", &["key", "alt+Tab"], None, &[])?;
        self.switches_windows()?;
        self.windows("session", "#workspace.block ")?;
        self.host.left_alone(&self.named("two sessions"))?;
        self.host.close()
    }

    /// A tab carried beside the other and back, and the bar between the files and them.
    fn tabs(&mut self) -> Result<(), String> {
        self.host.unlock(CANVAS_TAB)?;
        let (left, top, width, height) = self.host.place(CANVAS)?;
        let within = |x: f32, y: f32| (left + width * x, top + height * y);
        // A finger along a strip scrolls it: it takes a tab out downwards first.
        let out = |at: Point| (at.0, at.1 + 80.0);
        let text = middle(self.host.place(TEXT_TAB)?);
        let beside = [text, out(text), within(0.3, 0.6), within(0.97, 0.5)];
        self.drags("tab-beside", &beside)?;
        let text = middle(self.host.place(TEXT_TAB)?);
        let canvas = middle(self.host.place(CANVAS_TAB)?);
        self.drags("tab-back", &[text, out(text), within(0.3, 0.5), canvas])?;
        let splitters = self.ids("#dock.splitter.")?;
        let splitter = splitters.first().ok_or("nothing is beside the files")?;
        let splitter = splitter.split(' ').next().unwrap_or_default();
        let (x, y) = middle(self.host.place(splitter)?);
        let far = width / 4.0;
        self.drags("splitter", &[(x, y), (x + far, y), (x, y)])
    }

    /// The window in front, a `kind` showing `content`: snapped, moved by its grip, made smaller and
    /// larger again by its corner, and hidden with the others.
    fn windows(&mut self, kind: &str, content: &str) -> Result<(), String> {
        for time in ["first", "again"] {
            for (does, key) in [
                ("snap", "super+Left"),
                ("maximize", "super+Up"),
                ("restore", "super+Down"),
                ("show the desktop", "super+d"),
                ("show the windows", "super+d"),
            ] {
                let name = self.named(&format!("{does} a {kind}, {time}"));
                self.host.gesture(&name, &["key", key], None)?;
            }
        }
        let grips = self.ids("#dock.window.grip")?;
        let (x, y) = middle(placed(grips.last().ok_or("no window has a grip")?)?);
        let around = [
            (x, y),
            (x + 300.0, y + 200.0),
            (x + 20.0, y + 100.0),
            (x, y),
        ];
        self.drags(&format!("{kind}-moved"), &around)?;
        let contents = self.ids(content)?;
        let content = contents.last().ok_or("no window shows anything")?;
        let (left, top, width, height) = placed(content)?;
        // Just past the edge drawn around it.
        let corner = (left + width + 5.0, top + height + 5.0);
        let smaller = (corner.0 - width / 3.0, corner.1 - height / 3.0);
        self.drags(&format!("{kind}-resized"), &[corner, smaller, corner])
    }

    /// Windows of programs, and a session beside them.
    fn programs(mut self) -> Result<(), String> {
        let press = self.kind.press;
        self.host.run(&["hurry", "off"])?;
        for (time, program) in ["first", "again"].into_iter().zip(PROGRAMS) {
            self.host.run(&[press, APPS])?;
            let item = format!("#desktop.apps.item.{program}.desktop");
            self.host.wait(&item)?;
            let opens = format!("open a program, {time}");
            self.presses(&opens, &item, &format!("Tab \"{program}\""))?;
        }
        self.twice("switch program by keys", &["key", "alt+Tab"], None, &[])?;
        self.windows("program", "#workspace.window ")?;
        self.opens_session("beside programs")?;
        self.switches_windows()?;
        self.host
            .left_alone(&self.named("programs beside a session"))?;
        for time in ["first", "again"] {
            let name = self.named(&format!("close a program, {time}"));
            self.host.gesture(&name, &["key", "alt+F4"], None)?;
        }
        self.host.close()
    }
}

/// Where the line `ids` said of an id has it.
fn placed(line: &str) -> Result<(f32, f32, f32, f32), String> {
    let numbers = || {
        let (at, size) = line.split_once(" at ")?.1.split_once(" size ")?;
        let (x, y) = at.split_once(',')?;
        let (width, height) = size.split_once('x')?;
        let number = |text: &str| text.trim().parse::<f32>().ok();
        Some((number(x)?, number(y)?, number(width)?, number(height)?))
    };
    numbers().ok_or_else(|| format!("{line:?} says no place"))
}

const PROGRAMS: [&str; 2] = ["Alpha", "Beta"];
