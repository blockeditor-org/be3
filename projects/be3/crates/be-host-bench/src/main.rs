use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use be_block_content::BlockContent;
use be_block_keys::RecoveryPhrase;
use be_tool_drive::Driven;
use be_type_infinite_canvas::{Canvas, CanvasContent, CanvasEntity, CanvasShape};
use beui_layer_drive::Reply;
use beui_paint_format::Painting;
use beui_paint_snapshot::Snapshot;

mod board;
mod cores;
mod desktop;
mod documents;
mod drags;
mod embeds;
mod fresh;
mod gestures;
mod glass;
mod letters;
mod measured;
mod phone;
mod power;
mod recorder;
mod server;
mod sheets;
mod starts;

const SIZE: &str = "1100x720";
const LATENCY: &str = "30";
const POINTS: usize = 10_000;
const STRETCH: usize = 400;
const STYLUS_PER_FRAME: usize = 4;
const BULK_PER_FRAME: usize = 1_000;
const CANVAS_APP: &str = "be3.infinite-canvas";
const TEXT_BYTES: usize = 50 * 1024 * 1024;
const LONG: Duration = Duration::from_secs(600);
/// The server takes `be_server::log::MAX_ENTRIES_PER_MINUTE` messages a minute of an import.
const SENDING: Duration = Duration::from_secs(1_800);
/// Back from a folder's page over the files.
const FILES_BACK: &str = "#dock.editors.back";
const BLOCK: &str = "#workspace.block";
const SHAPE: &str = "infinite-canvas.entity.";
/// Puts the text's caret at its start, which scrolls it to the top (select all, then Left), and
/// takes focus from the window, so the painting has no blinking caret in it.
const TEXT_START: &[&[&str]] = &[
    &["click", "#text.surface"],
    &["key", "ctrl+a"],
    &["key", "Left"],
    &["blur"],
];

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let ran = match arguments.as_slice() {
        [serve, build_info, data] if serve == server::SERVE => {
            server::serve(Path::new(build_info), Path::new(data))
        }
        [documents, file, items] if documents == "documents" => items
            .parse()
            .map_err(|_| format!("{items} is no count of items"))
            .and_then(|items| {
                let author = documents::Author {
                    account: uuid::Uuid::now_v7(),
                    secret: RecoveryPhrase::generate().secret(),
                };
                std::fs::write(file, documents::large_and_small(items, &author))
                    .map_err(|error| error.to_string())
            }),
        [] => run(LATENCY, documents_and_devices),
        [drags] if drags == "drags" => run(LATENCY, drags::measure),
        [gestures] if gestures == "gestures" => run(LATENCY, gestures::measure),
        [gestures, latency] if gestures == "gestures" => run(latency, gestures::measure),
        [board] if board == "board" => board::measure(LATENCY),
        [board, latency] if board == "board" => board::measure(latency),
        [embeds] if embeds == "embeds" => embeds::measure(LATENCY),
        [starts] if starts == "starts" => run(LATENCY, starts::measure),
        [fresh] if fresh == "fresh" => run(LATENCY, fresh::measure),
        [letters] if letters == "letters" => run(LATENCY, letters::measure),
        [recorder] if recorder == "recorder" => {
            run(LATENCY, recorder::measure).and_then(|()| run(LATENCY, recorder::drawn))
        }
        [desktop] if desktop == "desktop" => run(LATENCY, desktop::measure),
        [glass] if glass == "glass" => run(LATENCY, glass::measure),
        [sheets] if sheets == "sheets" => run(LATENCY, sheets::measure),
        [phone] if phone == "phone" => run(LATENCY, phone::measure),
        _ => Err(format!("{arguments:?} names nothing to measure")),
    };
    match ran {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

struct Settings {
    program: String,
    libraries: Option<String>,
    points: usize,
    text_bytes: usize,
    out: PathBuf,
}

fn setting(name: &str, default: usize) -> Result<usize, String> {
    match std::env::var(name) {
        Ok(value) => value
            .parse()
            .map_err(|_| format!("{name} takes a count, not {value}")),
        Err(_) => Ok(default),
    }
}

/// Runs `measures` against a server `latency` milliseconds away and back.
fn run(
    latency: &str,
    measures: impl FnOnce(&Settings, &mut server::Server) -> Result<(), String>,
) -> Result<(), String> {
    // unsafe(env)
    unsafe { std::env::set_var("BE_LATENCY", latency) };
    let program = std::env::var("BE_HOST")
        .map_err(|_| "BE_HOST names the be-host to run; run this through //projects/be3/crates/be-tool-bench:suite (projects/be3/guides/performance.md)".to_owned())?;
    let out = std::env::temp_dir().join(format!("host-bench-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out)
        .map_err(|error| format!("could not create {}: {error}", out.display()))?;
    let settings = Settings {
        program,
        libraries: std::env::var("HOST_LIBRARIES").ok(),
        points: setting("HOST_BENCH_POINTS", POINTS)?,
        text_bytes: setting("HOST_BENCH_TEXT_BYTES", TEXT_BYTES)?,
        out,
    };
    let measured = measure(&settings, measures);
    match &measured {
        Ok(()) => {
            let _ = std::fs::remove_dir_all(&settings.out);
        }
        Err(_) => eprintln!(
            "kept the server, exports and paintings in {}",
            settings.out.display()
        ),
    }
    measured
}

fn measure(
    settings: &Settings,
    measures: impl FnOnce(&Settings, &mut server::Server) -> Result<(), String>,
) -> Result<(), String> {
    let build_info = Path::new(&settings.program).with_file_name(be_lib_build_id::FILE);
    let cores = cores::Cores::split()?;
    eprintln!("{}", cores.describe());
    let mut server = server::Server::start(&build_info, &settings.out.join("server"), &cores)?;
    cores.keep_to_app()?;
    measures(settings, &mut server)
}

fn documents_and_devices(settings: &Settings, server: &mut server::Server) -> Result<(), String> {
    let url = server.url.clone();
    let (first, stroke) = first_device(settings, server, &url)?;
    let second = second_device(settings, server, &url, &first.phrase)?;
    validate(&first, &second)?;
    stroke.check(&first.export)
}

struct Device {
    phrase: Vec<String>,
    export: Vec<u8>,
    canvas: Snapshot,
    text: Snapshot,
}

fn first_device(
    settings: &Settings,
    server: &server::Server,
    url: &str,
) -> Result<(Device, Stroke), String> {
    let started = Instant::now();
    let mut host = Host::start(settings, SIZE)?;
    be_tool_bench::time("first.start", started.elapsed());
    host.add_account(server, url)?;
    let phrase = host.save_phrase()?;
    host.wait("Pane \"Files\"")?;
    host.run(&["settle"])?;
    // That no browser opened to sign in with, which covers the page's New.
    host.click("Button \"Dismiss\"")?;
    host.files_does("new")?;
    host.click("Button \"Folder\"")?;
    host.wait("TextInput \"Name\" value=\"Folder\" focused")?;
    host.run(&["key", "Enter"])?;
    host.run(&["wait", "not", "TextInput \"Name\""])?;
    let folder = host.row_button("Folder", "more")?;
    host.click(&folder)?;
    host.click("#file-tree.more")?;
    host.click("#file-tree.open-page")?;
    host.wait(FILES_BACK)?;
    host.run(&["hurry", "off"])?;

    host.add("Canvas", "canvas", "1 item")?;
    let canvas = host.place("#infinite-canvas.canvas")?;
    let at = |x: f32, y: f32| (canvas.0 + canvas.2 * x, canvas.1 + canvas.3 * y);
    host.click("#infinite-canvas.dock.tool.Rectangle")?;
    host.run(&[
        "--no-settle",
        "drag",
        &target(at(0.2, 0.2)),
        &target(at(0.4, 0.4)),
    ])?;
    host.wait(SHAPE)?;
    host.save("canvas.rectangle-save")?;
    host.click("#infinite-canvas.dock.tool.Pen")?;
    let stroke = draw_stroke(&mut host, settings.points, at(0.1, 0.6), at(0.9, 0.7))?;
    host.run(&["pen", "leave"])?;
    host.click("#infinite-canvas.dock.tool.Cursor")?;
    host.paint("canvas.paint", &settings.out.join("first-canvas.paint"))?;
    host.close_tab("Canvas", "canvas.close")?;

    host.add("Text", "text", "2 items")?;
    host.click("#text.surface")?;
    host.within(LONG, &["clipboard", &text(settings.text_bytes)])?;
    let pasting = Instant::now();
    host.within(LONG, &["--no-settle", "key", "ctrl+v"])?;
    host.within(LONG, &["wait", "The quick brown fox"])?;
    be_tool_bench::time("text.paste", pasting.elapsed());
    host.save("text.paste-save")?;
    host.paint("text.paint", &settings.out.join("first-text.paint"))?;
    host.close_tab("Text", "text.close")?;

    let export = host.export("first.export", &settings.out.join("first.block"))?;
    let canvas = host.reopen(
        "#file-tree.page > TreeItem \"Canvas\"",
        "Canvas",
        "#infinite-canvas.canvas",
        "first.reopened.canvas",
        &settings.out.join("first-reopened-canvas.paint"),
        &[],
    )?;
    let text = host.reopen(
        "#file-tree.page > TreeItem \"The quick brown fox",
        "Text",
        "#text.surface",
        "first.reopened.text",
        &settings.out.join("first-reopened-text.paint"),
        TEXT_START,
    )?;
    let closing = Instant::now();
    host.close()?;
    be_tool_bench::time("first.close", closing.elapsed());
    Ok((
        Device {
            phrase,
            export,
            canvas,
            text,
        },
        stroke,
    ))
}

fn draw_stroke(
    host: &mut Host,
    points: usize,
    from: (f32, f32),
    to: (f32, f32),
) -> Result<Stroke, String> {
    let stretch = STRETCH.min(points / 3).max(1);
    let along = |sample: usize| {
        let fraction = sample as f32 / points as f32;
        (
            from.0 + (to.0 - from.0) * fraction,
            from.1 + (to.1 - from.1) * fraction,
        )
    };
    let stretches = [
        (
            Some("canvas.stroke-start"),
            along(stretch),
            stretch,
            STYLUS_PER_FRAME,
        ),
        (
            None,
            along(points - stretch),
            points - 2 * stretch,
            BULK_PER_FRAME,
        ),
        (Some("canvas.stroke-end"), to, stretch, STYLUS_PER_FRAME),
    ];
    let from = target(from);
    let stretches =
        stretches.map(|(metric, to, steps, per_frame)| (metric, target(to), steps, per_frame));
    let stroke = Stroke::sent(
        &from,
        &stretches
            .each_ref()
            .map(|(_, to, steps, _)| (to.as_str(), *steps)),
        host.scale()?,
    )?;
    host.run(&["--no-settle", "pen", "down", &from])?;
    for (metric, to, steps, per_frame) in &stretches {
        host.stretch(*metric, to, *steps, *per_frame)?;
    }
    host.run(&["frames"])?;
    host.run(&["--no-settle", "pen", "up"])?;
    host.save("canvas.stroke-save")?;
    let frames = host.run(&["frames"])?;
    be_tool_bench::time(
        "canvas.stroke-lift-longest-app-frame",
        longest(&frames, CANVAS_APP)?,
    );
    Ok(stroke)
}

fn target((x, y): (f32, f32)) -> String {
    format!("{x:.2},{y:.2}")
}

fn second_device(
    settings: &Settings,
    server: &server::Server,
    url: &str,
    phrase: &[String],
) -> Result<Device, String> {
    let started = Instant::now();
    let mut host = Host::start(settings, SIZE)?;
    be_tool_bench::time("second.start", started.elapsed());
    let signing_in = Instant::now();
    host.add_account(server, url)?;
    be_tool_bench::time("second.sign-in", signing_in.elapsed());
    let opening = Instant::now();
    host.recover(phrase)?;
    host.within(LONG, &["wait", "Pane \"Files\""])?;
    host.run(&["settle"])?;
    be_tool_bench::time("second.open-organization", opening.elapsed());
    be_tool_bench::time("second.total", started.elapsed());
    host.run(&["hurry", "off"])?;
    if !host.shown(FILES_BACK)? {
        let folder = host.row_button("Folder", "more")?;
        host.click(&folder)?;
        host.click("#file-tree.more")?;
        host.click("#file-tree.open-page")?;
        host.wait(FILES_BACK)?;
    }
    let canvas = host.reopen(
        "#file-tree.page > TreeItem \"Canvas\"",
        "Canvas",
        "#infinite-canvas.canvas",
        "second.reopened.canvas",
        &settings.out.join("second-reopened-canvas.paint"),
        &[],
    )?;
    let text = host.reopen(
        "#file-tree.page > TreeItem \"The quick brown fox",
        "Text",
        "#text.surface",
        "second.reopened.text",
        &settings.out.join("second-reopened-text.paint"),
        TEXT_START,
    )?;
    let export = host.export("second.export", &settings.out.join("second.block"))?;
    host.close()?;
    Ok(Device {
        phrase: phrase.to_vec(),
        export,
        canvas,
        text,
    })
}

fn validate(first: &Device, second: &Device) -> Result<(), String> {
    if first.export.is_empty() {
        return Err("the first export is empty".to_owned());
    }
    if first.export != second.export {
        return Err(format!(
            "the folder exported on the second device ({} bytes) differs from the one exported on the first ({} bytes)",
            second.export.len(),
            first.export.len()
        ));
    }
    if first.canvas != second.canvas {
        return Err("the canvas painted differently on the second device".to_owned());
    }
    if first.text != second.text {
        return Err("the text painted differently on the second device".to_owned());
    }
    Ok(())
}

fn text(bytes: usize) -> String {
    let line = "The quick brown fox jumps over the lazy dog, again and again and again.\n";
    line.repeat(bytes / line.len() + 1)[..bytes].to_owned()
}

struct Host {
    driven: Option<Driven>,
    /// What each thread had spent as the gesture measured now began.
    threads: std::collections::BTreeMap<String, Duration>,
}

impl Host {
    fn start(settings: &Settings, size: &str) -> Result<Self, String> {
        Self::start_with(
            settings,
            be_tool_drive::Start {
                size: size.to_owned(),
                ..be_tool_drive::Start::default()
            },
        )
    }

    /// Starts it as the desktop (`--desktop`) with the dev workspace open.
    fn start_desktop(settings: &Settings, start: be_tool_drive::Start) -> Result<Self, String> {
        let arguments = ["--dev-workspace", "--desktop"];
        let mut host = Self::start_with(
            settings,
            be_tool_drive::Start {
                arguments: arguments.map(str::to_owned).to_vec(),
                ..start
            },
        )?;
        host.within(LONG, &["wait", "#desktop.apps"])?;
        Ok(host)
    }

    fn start_with(settings: &Settings, start: be_tool_drive::Start) -> Result<Self, String> {
        let driven = Driven::start(be_tool_drive::Start {
            program: settings.program.clone(),
            libraries: settings.libraries.clone(),
            ..start
        })?;
        Ok(Self {
            driven: Some(driven),
            threads: Default::default(),
        })
    }

    /// Signs in to a new account on `server` and opens its files, sending nothing till asked.
    /// Answers the words that recover the account.
    fn signs_in(&mut self, server: &server::Server) -> Result<Vec<String>, String> {
        self.add_account(server, &server.url)?;
        let phrase = self.save_phrase()?;
        self.wait("Pane \"Files\"")?;
        self.run(&["settle"])?;
        self.run(&["hurry", "off"])?;
        // That no browser opened to sign in with, which covers a small window's toolbar.
        self.click("Button \"Dismiss\"")?;
        self.run(&["wait", "not", "Button \"Dismiss\""])?;
        Ok(phrase)
    }

    /// Goes into the folder `folder`, whose page lists what it holds.
    fn goes_into(&mut self, folder: &str) -> Result<(), String> {
        let row = self.row_button(folder, "row")?;
        self.click(&row)?;
        self.wait(&format!("SearchInput \"Search {folder}\""))
    }

    /// Has the files list what the folder `folder` among My files holds under its row.
    fn unfolds(&mut self, folder: &str) -> Result<(), String> {
        let chevron = self.row_button(folder, "chevron")?;
        self.click(&chevron)
    }

    /// The button that does `action` for the files: on them, pinned in the bar of the page on show or
    /// else the sidebar's, or in More, which this opens.
    fn files_button(&mut self, action: &str) -> Result<String, String> {
        self.wait("#file-tree.filter")?;
        let on_page = format!("#file-tree.{action}");
        if self.shown(&format!("{on_page} "))? {
            return Ok(on_page);
        }
        let (bar, within) = if self.shown("#dock.switch")? {
            ("#dock", "child.")
        } else if self.shown("#dock.editors.pin.child.file-tree.new")? {
            ("#dock.editors", "child.")
        } else {
            ("#file-tree.tools", "")
        };
        let pinned = format!("{bar}.pin.{within}file-tree.{action}");
        if self.shown(&format!("{pinned} "))? {
            return Ok(pinned);
        }
        self.click(&format!("{bar}.menu"))?;
        Ok(format!("{bar}.menu.{within}file-tree.{action}"))
    }

    fn files_does(&mut self, action: &str) -> Result<(), String> {
        let button = self.files_button(action)?;
        self.click(&button)
    }

    /// Adds a block of the type `label` to My files, open in a tab.
    fn adds(&mut self, label: &str) -> Result<(), String> {
        self.files_does("new")?;
        self.click(&format!("Button \"{label}"))?;
        self.wait(&format!("TextInput \"Name\" value=\"{label}\" focused"))?;
        self.run(&["key", "Enter"])?;
        self.within(LONG, &["wait", &format!("Tab \"{label}\"")])
            .map(drop)
    }

    /// Imports the block file `file` as the gesture `name`, then waits until its folder `folder`
    /// shows and all of it is sent.
    fn imports(
        &mut self,
        name: &str,
        settings: &Settings,
        folder: &str,
        file: &[u8],
    ) -> Result<(), String> {
        let path = settings.out.join("documents.block");
        std::fs::write(&path, file).map_err(|error| error.to_string())?;
        self.files_does("new")?;
        self.wait("#picker.new.import")?;
        self.gesture(
            name,
            &["upload", &path.to_string_lossy(), "#picker.new.import"],
            Some(&[&format!("TreeItem \"{folder}\"")]),
        )?;
        // Sealed at once and sent, so nothing of it is counted in what follows.
        let started = Instant::now();
        self.within(LONG, &["hurry", "on"])?;
        self.within(SENDING, &["synced"])?;
        be_tool_bench::time(
            &measured::metric(&format!("{name}, sent")),
            started.elapsed(),
        );
        self.run(&["hurry", "off"]).map(drop)
    }

    fn driven(&mut self) -> &mut Driven {
        self.driven.as_mut().expect("the host is still open")
    }

    fn within(&mut self, timeout: Duration, words: &[&str]) -> Result<String, String> {
        let driven = self.driven();
        driven.set_timeout(timeout);
        let unread: Vec<&str> = std::iter::once("--changes=0")
            .chain(words.iter().copied())
            .collect();
        let reply = driven.request(&unread);
        driven.set_timeout(Duration::from_secs(30));
        match reply {
            Ok(Reply::Text(text)) => Ok(text),
            Ok(Reply::Error(error)) => Err(self.failed(words, &error)),
            Ok(_) => Err(self.failed(words, "answered with something other than text")),
            Err(error) => Err(self.failed(words, &error)),
        }
    }

    fn run(&mut self, words: &[&str]) -> Result<String, String> {
        self.within(Duration::from_secs(30), words)
    }

    fn failed(&mut self, words: &[&str], error: &str) -> String {
        let driven = self.driven();
        let ask = |words: &[&str]| match driven.request(words) {
            Ok(Reply::Text(text)) => text,
            _ => "(the host did not answer)".to_owned(),
        };
        let (state, frames, tree) = (ask(&["state"]), ask(&["frames"]), ask(&["tree"]));
        format!(
            "{} failed: {error}\n\nThe host's state:\n{state}\n\nIts frames since the last asked:\n{frames}\n\nWhat the host shows:\n{tree}\n\n{}",
            words.join(" "),
            driven.log_report()
        )
    }

    fn wait(&mut self, target: &str) -> Result<(), String> {
        self.run(&["wait", target]).map(drop)
    }

    fn click(&mut self, target: &str) -> Result<(), String> {
        self.wait(target)?;
        self.run(&["click", target]).map(drop)
    }

    fn stretch(
        &mut self,
        metric: Option<&str>,
        to: &str,
        steps: usize,
        per_frame: usize,
    ) -> Result<(), String> {
        let (x, y) = to
            .split_once(',')
            .and_then(|(x, y)| Some((x.parse::<f32>().ok()?, y.parse::<f32>().ok()?)))
            .ok_or_else(|| format!("{to} is not a point"))?;
        let inked = target((x - 2.0, y));
        self.run(&["frames"])?;
        self.within(
            LONG,
            &[
                "--no-settle",
                "pen",
                "move",
                to,
                "0.5",
                &steps.to_string(),
                &per_frame.to_string(),
            ],
        )?;
        let moved = Instant::now();
        self.within(LONG, &["wait", SHAPE, "over", &inked])?;
        let Some(metric) = metric else {
            return Ok(());
        };
        be_tool_bench::time(&format!("{metric}-catch-up"), moved.elapsed());
        let frames = self.run(&["frames"])?;
        be_tool_bench::time(
            &format!("{metric}-longest-frame"),
            longest(&frames, "window")?,
        );
        be_tool_bench::time(
            &format!("{metric}-longest-app-frame"),
            longest(&frames, CANVAS_APP)?,
        );
        Ok(())
    }

    fn scale(&mut self) -> Result<f32, String> {
        let state = self.run(&["state"])?;
        state
            .split_once(" at scale ")
            .and_then(|(_, rest)| rest.split(',').next()?.parse().ok())
            .ok_or_else(|| format!("the state names no scale:\n{state}"))
    }

    fn shown(&mut self, text: &str) -> Result<bool, String> {
        Ok(self.run(&["tree"])?.contains(text))
    }

    fn place(&mut self, target: &str) -> Result<(f32, f32, f32, f32), String> {
        let found = self.run(&["find", target])?;
        let numbers: Vec<f32> = found
            .split(|character: char| {
                !character.is_ascii_digit() && character != '-' && character != '.'
            })
            .filter_map(|number| number.parse().ok())
            .collect();
        match numbers[..] {
            [x, y, width, height, ..] => Ok((x, y, width, height)),
            _ => Err(format!("find answered {found:?}, not a place")),
        }
    }

    fn row_button(&mut self, name: &str, part: &str) -> Result<String, String> {
        let tree = self.run(&["tree"])?;
        let row = format!("TreeItem \"{name}\"");
        let (mut among, mut within) = (false, "");
        for line in tree.lines() {
            if line.contains("TreeItem ") {
                among = line.contains(&row);
            }
            let ids = line
                .split_whitespace()
                .filter(|word| word.starts_with("#file-tree."));
            for id in ids {
                if matches!(id, "#file-tree.files" | "#file-tree.page") {
                    within = id;
                }
                let recent = id.starts_with("#file-tree.recent.");
                if among && !recent && id.ends_with(&format!(".{part}")) {
                    return Ok(format!("{within} > {id}"));
                }
            }
        }
        Err(format!("the row {name} has no {part} in\n{tree}"))
    }

    fn add_account(&mut self, server: &server::Server, url: &str) -> Result<(), String> {
        self.click("#welcome.sign-in")?;
        self.click("#account.server")?;
        self.run(&["type", url])?;
        self.click("#account.continue")?;
        self.wait("#account.browser-code")?;
        let tree = self.run(&["tree"])?;
        let code = tree
            .lines()
            .skip_while(|line| !line.contains("#account.browser-code"))
            .filter_map(value)
            .find(|value| value.contains('-'))
            .ok_or_else(|| format!("the sign-in shows no code:\n{tree}"))?;
        server.approve(&code)?;
        self.run(&["wait", "not", "#account.browser-code"])?;
        Ok(())
    }

    fn save_phrase(&mut self) -> Result<Vec<String>, String> {
        self.wait("#recovery.copy")?;
        let tree = self.run(&["tree"])?;
        let shown = tree.lines().filter_map(value);
        let shown = shown.filter(|value| value.starts_with("1. ") || value.starts_with("7. "));
        let phrase: Vec<String> = shown
            .flat_map(|column| {
                let column = column.replace("\\n", " ");
                let words = column
                    .split_whitespace()
                    .filter(|word| !word.ends_with('.'));
                words.map(str::to_owned).collect::<Vec<_>>()
            })
            .collect();
        if phrase.len() != 12 {
            return Err(format!("the recovery words are not shown:\n{tree}"));
        }
        self.click("#recovery.written")?;
        self.wait("#recovery.done")?;
        let tree = self.run(&["tree"])?;
        let asked: Vec<usize> = tree
            .lines()
            .filter_map(|line| {
                let (_, rest) = line.split_once("TextInput \"Word ")?;
                rest.split('"').next()?.parse().ok()
            })
            .collect();
        for position in asked {
            self.click(&format!("TextInput \"Word {position}\""))?;
            self.run(&["type", &phrase[position - 1]])?;
        }
        self.click("#recovery.done")?;
        Ok(phrase)
    }

    fn recover(&mut self, phrase: &[String]) -> Result<(), String> {
        self.click("#unlock.words")?;
        self.run(&["type", &phrase.join(" ")])?;
        self.click("#unlock.unlock")
    }

    /// Makes a `label` in the folder whose page is open, in which the sidebar then counts `items`.
    fn add(&mut self, label: &str, metric: &str, items: &str) -> Result<(), String> {
        self.files_does("new")?;
        let item = format!("Button \"{label}");
        self.wait(&item)?;
        let started = Instant::now();
        self.run(&["--no-settle", "click", &item])?;
        self.wait(&format!("Pane \"{label}\""))?;
        be_tool_bench::time(&format!("{metric}.tab-open"), started.elapsed());
        self.wait(&format!("TreeItem \"Folder\" description=\"{items}\""))?;
        be_tool_bench::time(&format!("{metric}.in-files"), started.elapsed());
        self.run(&["wait", "not", "#editor.loading"])?;
        be_tool_bench::time(&format!("{metric}.loaded"), started.elapsed());
        self.run(&["key", "Enter"])?;
        self.run(&["hurry", "on"])?;
        self.run(&["hurry", "off"]).map(drop)
    }

    fn save(&mut self, metric: &str) -> Result<(), String> {
        let started = Instant::now();
        self.within(LONG, &["hurry", "on"])?;
        be_tool_bench::time(metric, started.elapsed());
        self.run(&["hurry", "off"]).map(drop)
    }

    fn paint(&mut self, metric: &str, path: &Path) -> Result<Snapshot, String> {
        self.run(&["wait", "not", "#editor.loading"])?;
        self.run(&["settle"])?;
        let started = Instant::now();
        let reply = self.driven().request(&["paint", BLOCK]);
        be_tool_bench::time(metric, started.elapsed());
        let bytes = match reply {
            Ok(Reply::Painting(bytes)) => bytes,
            Ok(_) => return Err("paint answered with something other than a painting".to_owned()),
            Err(error) => return Err(self.failed(&["paint", BLOCK], &error)),
        };
        let snapshot = Painting::decode(&bytes).and_then(Snapshot::of_painting)?;
        std::fs::write(path, snapshot.encode()?)
            .map_err(|error| format!("could not write {}: {error}", path.display()))?;
        Ok(snapshot)
    }

    fn close_tab(&mut self, label: &str, metric: &str) -> Result<(), String> {
        self.wait("Button \"Close tab\"")?;
        let started = Instant::now();
        self.run(&["--no-settle", "click", "Button \"Close tab\""])?;
        self.run(&["wait", "not", &format!("Pane \"{label}\"")])?;
        be_tool_bench::time(metric, started.elapsed());
        Ok(())
    }

    /// Reopens the block at `row` and paints it. `to_start` is what puts its view at the start
    /// first: the scroll and caret are the device's own view state (a session per device,
    /// projects/be3/guides/blocks/workspaces.md), so the first device reopens where it left off and a new
    /// device at the top, and the two paint the same only from the same place.
    fn reopen(
        &mut self,
        row: &str,
        label: &str,
        shown: &str,
        metric: &str,
        painting: &Path,
        to_start: &[&[&str]],
    ) -> Result<Snapshot, String> {
        self.wait(row)?;
        let started = Instant::now();
        self.run(&["--no-settle", "click", row])?;
        self.wait(&format!("Pane \"{label}\""))?;
        // The editor shows `shown` once its block's content reached it: `#editor.loading` may
        // not have shown yet when the pane opens, so its absence says nothing.
        self.within(LONG, &["wait", shown])?;
        self.run(&["wait", "not", "#editor.loading"])?;
        be_tool_bench::time(&format!("{metric}-open"), started.elapsed());
        for words in to_start {
            self.run(words)?;
        }
        let painted = self.paint(&format!("{metric}-paint"), painting)?;
        if !to_start.is_empty() {
            self.run(&["focus"])?;
        }
        self.close_tab(label, &format!("{metric}-close"))?;
        Ok(painted)
    }

    fn export(&mut self, metric: &str, path: &Path) -> Result<Vec<u8>, String> {
        self.click(FILES_BACK)?;
        let folder = self.row_button("Folder", "more")?;
        self.click(&folder)?;
        self.click("#file-tree.more")?;
        self.click("#file-tree.export")?;
        self.wait("#file-tree.export.block")?;
        let started = Instant::now();
        self.within(
            LONG,
            &["save", &path.to_string_lossy(), "#file-tree.export.block"],
        )?;
        be_tool_bench::time(metric, started.elapsed());
        let bytes = std::fs::read(path)
            .map_err(|error| format!("could not read the export {}: {error}", path.display()))?;
        be_tool_bench::count(&format!("{metric}-bytes"), bytes.len() as u64);
        self.click(&folder)?;
        self.click("#file-tree.more")?;
        self.click("#file-tree.open-page")?;
        self.wait(FILES_BACK)?;
        Ok(bytes)
    }

    fn close(&mut self) -> Result<(), String> {
        let driven = self.driven.take().expect("the host is still open");
        driven.close()
    }
}

fn longest(frames: &str, name: &str) -> Result<Duration, String> {
    frames
        .lines()
        .find_map(|line| {
            let rest = line.strip_prefix(name)?.strip_prefix(": ")?;
            let (_, longest) = rest.split_once(", the longest ")?;
            longest.strip_suffix(" ms")?.parse::<f64>().ok()
        })
        .map(|milliseconds| Duration::from_secs_f64(milliseconds / 1000.0))
        .ok_or_else(|| format!("frames names no frames of {name}:\n{frames}"))
}

/// The longest step of any app `frames` names.
fn longest_app(frames: &str) -> Duration {
    frames
        .lines()
        .filter_map(|line| line.split_once(": "))
        .filter(|(name, _)| !matches!(*name, "window" | "root passes" | "app rounds" | "input"))
        .filter_map(|(name, _)| longest(frames, name).ok())
        .max()
        .unwrap_or_default()
}

struct Stroke {
    kept: Vec<(f32, f32)>,
    sent: usize,
    spacing: f32,
}

impl Stroke {
    fn sent(from: &str, stretches: &[(&str, usize)], scale: f32) -> Result<Self, String> {
        let place = |target: &str| -> Result<(f32, f32), String> {
            let (x, y) = target
                .split_once(',')
                .ok_or_else(|| format!("{target} is not a point"))?;
            let number = |text: &str| {
                text.parse::<f32>()
                    .map(|pixels| pixels / scale)
                    .map_err(|_| format!("{target} is not a point"))
            };
            Ok((number(x)?, number(y)?))
        };
        let first = place(from)?;
        let mut kept = vec![first];
        let mut at = first;
        let mut sent = 1;
        for (to, steps) in stretches {
            let (start, end) = (at, place(to)?);
            for step in 1..=*steps {
                let fraction = step as f32 / *steps as f32;
                let next = (
                    start.0 + (end.0 - start.0) * fraction,
                    start.1 + (end.1 - start.1) * fraction,
                );
                let last = kept[kept.len() - 1];
                if (next.0 - last.0).hypot(next.1 - last.1) > 1.0 {
                    kept.push(next);
                }
            }
            sent += steps;
            at = end;
        }
        Ok(Self {
            kept,
            sent,
            spacing: (at.0 - first.0).hypot(at.1 - first.1) / (sent - 1).max(1) as f32,
        })
    }

    fn check(&self, export: &[u8]) -> Result<(), String> {
        let drawn = drawn_stroke(export)?;
        let (Some(&start), Some(&end)) = (drawn.first(), drawn.last()) else {
            return Err("the exported stroke holds no points".to_owned());
        };
        let (first, last) = (self.kept[0], self.kept[self.kept.len() - 1]);
        let span = last.0 - first.0;
        let scale = if span == 0.0 {
            1.0
        } else {
            (end.0 - start.0) / span
        };
        let reach = scale * self.spacing / 2.0;
        let mismatch = |found: &str| {
            format!(
                "the stroke holds {} points, but the canvas keeps {} of the {} samples drawn, each one more than a point from the last it kept; {found}",
                drawn.len(),
                self.kept.len(),
                self.sent
            )
        };
        for (index, (kept, drawn)) in self.kept.iter().zip(&drawn).enumerate() {
            let expected = (
                start.0 + (kept.0 - first.0) * scale,
                start.1 + (kept.1 - first.1) * scale,
            );
            if (drawn.0 - expected.0).hypot(drawn.1 - expected.1) > reach {
                return Err(mismatch(&format!(
                    "point {index} is at {drawn:?}, not at {expected:?} where the sample the canvas should have kept was"
                )));
            }
        }
        let both = drawn.len().min(self.kept.len());
        if drawn.len() > both {
            return Err(mismatch(&format!(
                "the points from {both} on are extra: {:?}",
                &drawn[both..]
            )));
        }
        if self.kept.len() > both {
            return Err(mismatch(&format!(
                "the points from {both} on are missing, the samples drawn at {:?}",
                &self.kept[both..]
            )));
        }
        be_tool_bench::count("canvas.line-points", drawn.len() as u64);
        Ok(())
    }
}

fn drawn_stroke(export: &[u8]) -> Result<Vec<(f32, f32)>, String> {
    let blocks = be_block_client::transfer::decode(export)?;
    let content = blocks
        .iter()
        .filter(|block| block.block_type == <CanvasContent as BlockContent>::CONTENT_TYPE)
        .find_map(|block| block.content.as_deref())
        .ok_or("the export holds no canvas")?;
    let canvas = CanvasContent::decode(content)
        .map_err(|error| format!("the exported canvas does not decode: {error:?}"))?;
    let strokes: Vec<CanvasEntity> = Canvas::entities(&canvas)
        .into_iter()
        .filter(|entity| entity.shape == CanvasShape::Freehand)
        .collect();
    let [stroke] = &strokes[..] else {
        return Err(format!(
            "the exported canvas holds {} strokes, not one",
            strokes.len()
        ));
    };
    Ok(stroke
        .world_stroke()
        .iter()
        .map(|point| (point.x, point.y))
        .collect())
}

fn value(line: &str) -> Option<String> {
    let (_, value) = line.split_once("value=\"")?;
    Some(value.split('"').next()?.to_owned())
}
