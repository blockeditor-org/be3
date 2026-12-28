//! What a person does on the desktop they live in, on an ordinary display with a mouse and keys, and
//! at the PineNote's size, on e-paper, by touch.

use crate::drags::{Point, Pointer, middle};
use crate::{Host, LONG, Settings, server};

const APPS: &str = "#desktop.apps";
const PANEL: &str = "#desktop.apps.panel";
const NEW: &str = "#desktop.apps.sessions.new";
const FILES: &str = "SearchInput \"Filter files\"";
const CANVAS: &str = "#infinite-canvas.canvas";
const TEXT: &str = "#text.surface";
const STATUS: &str = "#desktop.status";
const CLOCK: &str = "#desktop.clock";
const CALENDAR: &str = "#desktop.calendar";
const TEXT_TAB: &str = "Tab \"Text\"";
const CANVAS_TAB: &str = "Tab \"Canvas\"";
const ESCAPE: &[&str] = &["key", "Escape"];
/// Each key done twice leaves what it found.
const KEYS: [(&str, &str); 3] = [
    ("switch window by keys", "alt+Tab"),
    ("switch tab by keys", "super+Tab"),
    ("show the desktop", "super+d"),
];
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
            programs.to_string_lossy().into_owned(),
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

    /// The chips of the bar's windows, first to last.
    fn chips(&mut self) -> Result<Vec<String>, String> {
        let ids = self.host.run(&["ids"])?;
        Ok(ids
            .split_whitespace()
            .filter(|id| {
                id.strip_prefix("#desktop.windows.")
                    .is_some_and(|rest| rest.trim_start_matches("block.").parse::<u64>().is_ok())
            })
            .map(str::to_owned)
            .collect())
    }

    /// The panels, two sessions of apps, their windows and their tabs.
    fn sessions(mut self) -> Result<(), String> {
        let press = self.kind.press;
        self.host.left_alone(&self.named("empty"))?;
        self.twice("open the apps", &[press, APPS], Some(&[PANEL]), CLOSED)?;
        self.twice("open the status", &[press, STATUS], None, &[ESCAPE])?;
        self.twice("open the calendar", &[press, CLOCK], Some(&[CALENDAR]), &[ESCAPE])?;

        self.host.run(&[press, APPS])?;
        self.presses("open a session, first", NEW, FILES)?;
        self.host.run(&["hurry", "off"])?;
        for block in ["Text", "Canvas"] {
            self.host.adds(block)?;
        }
        for time in ["first", "again"] {
            self.presses(&format!("switch to a text, {time}"), TEXT_TAB, TEXT)?;
            self.presses(&format!("switch to a canvas, {time}"), CANVAS_TAB, CANVAS)?;
        }
        self.host.run(&[press, APPS])?;
        self.presses("open a session, again", NEW, FILES)?;

        for (name, key) in KEYS {
            self.twice(name, &["key", key], None, &[])?;
        }
        let chips = self.chips()?;
        let [front, behind] = &chips[..] else {
            return Err(format!("the bar lists {chips:?}, not two windows"));
        };
        for time in ["first", "again"] {
            for (does, chip) in [("behind", front), ("in front", behind)] {
                let name = self.named(&format!("switch to the window {does}, {time}"));
                self.host.gesture(&name, &[press, chip], None)?;
            }
        }
        self.host.left_alone(&self.named("two sessions"))?;
        self.host.close()
    }

    fn programs(mut self) -> Result<(), String> {
        self.host.close()
    }
}

const PROGRAMS: [&str; 3] = ["Alpha", "Beta", "Gamma"];
