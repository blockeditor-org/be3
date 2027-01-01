use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::{METRICS, Metric};

pub struct Benchmark {
    pub name: &'static str,
    pub program: &'static str,
    pub arguments: &'static [&'static str],
    pub about: &'static str,
}

/// Every benchmark the suite runs. Adding one is an entry here and its program in the suite's
/// `programs` (projects/be3/crates/be-tool-bench/BUCK); the program reports through `be_tool_bench::time`,
/// `count` and `record`, which append to the file `BENCH_METRICS` names and do nothing without
/// it, so each benchmark also runs alone with `./scripts/buck run -m release`.
pub const BENCHMARKS: &[Benchmark] = &[
    Benchmark {
        name: "app-canvas-and-text",
        program: "host-bench",
        arguments: &[],
        about: "be-host end to end against a server 30 ms away: canvas and text blocks made, saved, painted, closed, exported and reopened on a new device",
    },
    Benchmark {
        name: "app-gestures",
        program: "host-bench",
        arguments: &["gestures"],
        about: "be-host answering what a person does in small and large blocks, the first time and again, a server 30 ms away: opening, typing, scrolling, dragging, undo, menus, resizing",
    },
    Benchmark {
        name: "app-board",
        program: "host-bench",
        arguments: &["board"],
        about: "be-host on one canvas of 100, 10,000 and 100,000 things, pictures, notes and games among them: opening, panning, zooming, drawing, adding, moving everything, a move in a game, idle",
    },
    Benchmark {
        name: "app-embeds",
        program: "host-bench",
        arguments: &["embeds"],
        about: "be-host on a canvas of 50 texts, databases or canvases, large in view on a desktop and a phone: opening, zooming out and in again, panning, idle, and what is held",
    },
    Benchmark {
        name: "app-starts",
        program: "host-bench",
        arguments: &["starts"],
        about: "be-host started again over what its earlier runs left, code cache included: until the workspace shows, and until the canvas that was open does",
    },
    Benchmark {
        name: "app-on-a-new-device",
        program: "host-bench",
        arguments: &["fresh"],
        about: "be-host at a phone's size on a device new to a workspace of 3,000 notes: until the files show, and the longest step it takes them in with",
    },
    Benchmark {
        name: "app-letters",
        program: "host-bench",
        arguments: &["letters"],
        about: "a sentence typed at a person's speed in a note of 1 KB, 100 KB and 1 MB: the CPU time of each app and of the host a letter",
    },
    Benchmark {
        name: "app-notes-on-a-phone",
        program: "host-bench",
        arguments: &["phone"],
        about: "be-host at a phone's size, by touch, a server 30 ms away: starting, opening, typing, scrolling and finding notes, put away and brought back, offline and on, and what each costs in CPU and frames",
    },
    Benchmark {
        name: "app-desktop",
        program: "host-bench",
        arguments: &["desktop"],
        about: "be-host as the desktop, on an ordinary display and at the PineNote's size and e-paper: the Apps panel, sessions and programs' windows opened, switched, hidden, snapped, dragged and resized, a tab carried, and left alone",
    },
    Benchmark {
        name: "app-recorder",
        program: "host-bench",
        arguments: &["recorder"],
        about: "what recording for bug reports costs be-host: gestures and scrolling in large blocks and a minute left alone, with it off and on",
    },
    Benchmark {
        name: "app-drags",
        program: "host-bench",
        arguments: &["drags"],
        about: "be-host dragging tabs, a window and a splitter with a mouse and a finger over a large canvas and text: each move's frame, what stepped for it, and the drop",
    },
    Benchmark {
        name: "app-glass",
        program: "host-bench",
        arguments: &["glass"],
        about: "what a phone's sheet of glass costs to compose, by the time a software GPU takes, and a page sliding back under its bar, and the same solid: the sheet's list scrolled, itself moved, and the page",
    },
    Benchmark {
        name: "app-sheets",
        program: "host-bench",
        arguments: &["sheets"],
        about: "be-host at a phone's size opening a sheet of the root's and one of an app's, moving each with a finger and closing it: the frames of each and what stepped for them",
    },
    Benchmark {
        name: "canvas",
        program: "canvas-bench",
        arguments: &[],
        about: "the canvas editor opening, panning, zooming, dragging and inking 100 and 10,000 shapes",
    },
    Benchmark {
        name: "sheet",
        program: "sheet-bench",
        arguments: &[],
        about: "a table of 5,000 rows opening, scrolling, stepping from cell to cell and being typed in",
    },
    Benchmark {
        name: "document",
        program: "document-bench",
        arguments: &[],
        about: "encoding and decoding realistic documents",
    },
    Benchmark {
        name: "open",
        program: "open-bench",
        arguments: &[],
        about: "opening each beui-demo page, cold and warm",
    },
    Benchmark {
        name: "space",
        program: "space-bench",
        arguments: &[],
        about: "the beui demo in the VR simulator: switching the cursor's icon and resizing panels",
    },
    Benchmark {
        name: "text",
        program: "text-bench",
        arguments: &[],
        about: "resizing and editing beui text",
    },
    Benchmark {
        name: "text-snapshot",
        program: "text-snapshot-bench",
        arguments: &[],
        about: "an editor decoding and adopting the snapshot of a 1 MB text",
    },
    Benchmark {
        name: "renderer",
        program: "render-bench",
        arguments: &[],
        about: "beui's wgpu renderer drawing text, a 10,000-shape canvas, blurs, opacity groups and a damaged rect offscreen; nothing on a software adapter",
    },
    Benchmark {
        name: "access",
        program: "access-bench",
        arguments: &[],
        about: "the server's access queries on an organization of 100,000 blocks",
    },
];

pub struct Suite {
    pub dir: PathBuf,
}

impl Suite {
    pub fn at(dir: &Path) -> Result<Self, String> {
        let programs = dir.join("programs");
        if !programs.is_dir() {
            return Err(format!(
                "{} is not a benchmark suite: it has no programs/; build one with ./scripts/buck build //projects/be3/crates/be-tool-bench:suite --out DIR",
                dir.display()
            ));
        }
        Ok(Self {
            dir: dir.to_path_buf(),
        })
    }

    pub fn run(
        &self,
        benchmark: &Benchmark,
        log: &Path,
        verbose: bool,
    ) -> Result<Vec<Metric>, String> {
        let programs = self.dir.join("programs");
        let metrics = log.with_extension("metrics");
        let _ = std::fs::remove_file(&metrics);
        let mut command = Command::new(programs.join(benchmark.program));
        command
            .args(benchmark.arguments)
            .env(METRICS, &metrics)
            .env("BE_HOST", self.dir.join("be-host").join("be-host"))
            .env("HOST_LIBRARIES", self.dir.join("lib"))
            .env("WAYLAND_TEST_WINDOW", programs.join("wayland-window"))
            .stdin(Stdio::null());
        if !verbose {
            let file = std::fs::File::create(log)
                .map_err(|error| format!("could not create {}: {error}", log.display()))?;
            let copy = file.try_clone().map_err(|error| error.to_string())?;
            command.stdout(file).stderr(copy);
        }
        let status = command
            .status()
            .map_err(|error| format!("could not start {}: {error}", benchmark.program))?;
        if !status.success() {
            let output = std::fs::read_to_string(log).unwrap_or_default();
            let tail: Vec<&str> = output.lines().rev().take(60).collect();
            let tail: Vec<&str> = tail.into_iter().rev().collect();
            return Err(format!(
                "{} failed ({status}); the end of its output, all of it in {}:\n{}",
                benchmark.name,
                log.display(),
                tail.join("\n")
            ));
        }
        let text = std::fs::read_to_string(&metrics).map_err(|error| {
            format!(
                "{} reported no metrics in {}: {error}",
                benchmark.name,
                metrics.display()
            )
        })?;
        if text.is_empty() {
            match verbose {
                true => eprintln!("{} reported nothing; its output says why", benchmark.name),
                false => eprintln!(
                    "{} reported nothing; its output, in {}, says why",
                    benchmark.name,
                    log.display()
                ),
            }
        }
        crate::parse(&text)
    }
}

#[derive(Default)]
pub struct Samples {
    pub order: Vec<String>,
    pub units: BTreeMap<String, String>,
    pub values: BTreeMap<String, Vec<f64>>,
}

impl Samples {
    pub fn add(&mut self, prefix: &str, metrics: Vec<Metric>) {
        for metric in metrics {
            let name = format!("{prefix}/{}", metric.name);
            if !self.values.contains_key(&name) {
                self.order.push(name.clone());
            }
            self.units.insert(name.clone(), metric.unit);
            self.values.entry(name).or_default().push(metric.value);
        }
    }
}

pub fn fastest(values: &[f64]) -> f64 {
    values.iter().copied().fold(f64::INFINITY, f64::min)
}

pub fn median(values: &[f64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    match sorted.len() {
        0 => f64::NAN,
        length if length % 2 == 1 => sorted[length / 2],
        length => (sorted[length / 2 - 1] + sorted[length / 2]) / 2.0,
    }
}

pub fn table(rows: &[Vec<String>]) -> String {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let widths: Vec<usize> = (0..columns)
        .map(|column| {
            rows.iter()
                .filter_map(|row| row.get(column))
                .map(|cell| cell.chars().count())
                .max()
                .unwrap_or(0)
        })
        .collect();
    rows.iter()
        .map(|row| {
            row.iter()
                .enumerate()
                .map(|(column, cell)| match column {
                    0 => format!("{cell:<width$}", width = widths[column]),
                    _ => format!("{cell:>width$}", width = widths[column]),
                })
                .collect::<Vec<_>>()
                .join("  ")
                .trim_end()
                .to_owned()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn number(value: f64, unit: &str) -> String {
    let digits = match value.abs() {
        size if size >= 100.0 => 0,
        size if size >= 10.0 => 1,
        _ => 2,
    };
    match unit {
        "" => format!("{value:.digits$}"),
        unit => format!("{value:.digits$} {unit}"),
    }
}
