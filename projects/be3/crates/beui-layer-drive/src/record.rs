//! `record start DIR` / `record stop`: every frame the platform shows, drawn and kept as it
//! comes, for finding what an e-paper panel would flash (projects/be3/guides/pinenote.md, E-paper).
//!
//! Each frame that changes what shows is written to DIR as `NNNNN.pgm`, grey at half the
//! window's pixels. Every frame, drawn or not, gets a line in `frames.tsv`: the kept frame's
//! number (`-` when nothing changed), its time on the program's clock since the recording
//! started, whether the program was animating (`Frame::animating`), whether a button, finger or
//! the pen tip was held during it, whether one was let go and whether a wheel turned (what the
//! panel's pacing reads),
//! how many cells changed from the frame before (in sixteen greys, as the panel has), the box
//! around them, and where the pen touched in its input.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::time::Instant;

use beui_runner::Incoming;
use beui_runner::Units;
use beui_runner::renderer::Capture;
use beui_types::Input;
use beui_types::{PenPhase, TouchPhase};

/// Pixels are compared, and kept, in cells this many pixels wide and tall.
const SCALE: usize = 2;

pub(crate) struct Recording {
    dir: PathBuf,
    log: BufWriter<File>,
    started: Instant,
    /// What the frame about to be captured was: its time, whether it animated, whether input
    /// was held.
    next: Option<Next>,
    previous: Option<Grey>,
    frames: usize,
    kept: usize,
    /// What is held down, as the panel's pacing counts it: buttons, fingers and the pen tip.
    pressed: Vec<String>,
    /// Whether anything was held at some point during this frame's input, and whether
    /// anything was let go.
    held: bool,
    released: bool,
    turned: bool,
    /// Where the pen touched in this frame's input, in pixels.
    pen: Vec<(f32, f32, bool)>,
    scale: f32,
}

struct Next {
    now: Instant,
    animating: bool,
    held: bool,
    released: bool,
    turned: bool,
    pen: Vec<(f32, f32, bool)>,
}

struct Grey {
    width: usize,
    height: usize,
    pixels: Vec<u8>,
}

impl Recording {
    pub(crate) fn start(dir: PathBuf, now: Instant) -> Result<Self, String> {
        std::fs::create_dir_all(&dir).map_err(|error| format!("record: {error}"))?;
        let log =
            File::create(dir.join("frames.tsv")).map_err(|error| format!("record: {error}"))?;
        let mut log = BufWriter::new(log);
        let _ = writeln!(
            log,
            "frame\tms\tanimating\theld\treleased\tturned\tchanged\tleft\ttop\tright\tbottom\tpen"
        );
        Ok(Self {
            dir,
            log,
            started: now,
            next: None,
            previous: None,
            frames: 0,
            kept: 0,
            pressed: Vec::new(),
            held: false,
            released: false,
            turned: false,
            pen: Vec::new(),
            scale: 1.0,
        })
    }

    /// Whether it wants the picture of a frame that drew the window anew, or did not: only a
    /// drawn one can differ from the last, once there is one to compare it with.
    pub(crate) fn wants(&self, drawn: bool) -> bool {
        drawn || self.previous.is_none()
    }

    /// Follows the input a frame takes in, as the platform's would reach the panel's pacing.
    pub(crate) fn delivered(&mut self, incoming: &[Incoming]) {
        self.held |= !self.pressed.is_empty();
        for event in incoming {
            let Incoming::Input { input, units, .. } = event else {
                continue;
            };
            let (key, pressed) = match input {
                Input::PointerButton {
                    button, pressed, ..
                } => (format!("{button:?}"), *pressed),
                Input::Touch { id, phase, .. } => (
                    format!("touch {id:?}"),
                    matches!(phase, TouchPhase::Start | TouchPhase::Move),
                ),
                Input::Pen { phase, pos, .. } => match phase {
                    PenPhase::Down(_) => {
                        self.pen.push((pos.x, pos.y, *units == Units::Physical));
                        ("pen".to_owned(), true)
                    }
                    PenPhase::Up(_) | PenPhase::Gone => ("pen".to_owned(), false),
                    PenPhase::Move => {
                        if self.pressed.iter().any(|known| known == "pen") {
                            self.pen.push((pos.x, pos.y, *units == Units::Physical));
                        }
                        continue;
                    }
                },
                Input::Scroll(_) => {
                    self.turned = true;
                    continue;
                }
                Input::PointersCancelled => {
                    self.released |= !self.pressed.is_empty();
                    self.pressed.clear();
                    continue;
                }
                _ => continue,
            };
            match pressed {
                true => {
                    if !self.pressed.contains(&key) {
                        self.pressed.push(key);
                    }
                    self.held = true;
                }
                false => {
                    let before = self.pressed.len();
                    self.pressed.retain(|known| *known != key);
                    self.released |= self.pressed.len() != before;
                }
            }
        }
    }

    pub(crate) fn framed(&mut self, now: Instant, animating: bool, scale: f32) {
        let held = std::mem::take(&mut self.held) || !self.pressed.is_empty();
        let released = std::mem::take(&mut self.released);
        let turned = std::mem::take(&mut self.turned);
        let pen = std::mem::take(&mut self.pen);
        self.scale = scale;
        self.frames += 1;
        // A frame not captured (nothing drawn) still counts for when input was held and let go.
        if let Some(missed) = self.next.take() {
            self.line(missed, 0, None, None);
        }
        self.next = Some(Next {
            now,
            animating,
            held,
            released,
            turned,
            pen,
        });
    }

    fn line(
        &mut self,
        next: Next,
        changed: usize,
        bounds: Option<(usize, usize, usize, usize)>,
        kept: Option<usize>,
    ) {
        let (left, top, right, bottom) = bounds.unwrap_or_default();
        let ms = next
            .now
            .saturating_duration_since(self.started)
            .as_secs_f64()
            * 1000.0;
        let pen: Vec<String> = next
            .pen
            .iter()
            .map(|&(x, y, physical)| {
                let scale = if physical { 1.0 } else { self.scale };
                format!("{:.0},{:.0}", x * scale, y * scale)
            })
            .collect();
        let _ = writeln!(
            self.log,
            "{}\t{ms:.1}\t{}\t{}\t{}\t{}\t{changed}\t{}\t{}\t{}\t{}\t{}",
            kept.map_or("-".to_owned(), |kept| kept.to_string()),
            u8::from(next.animating),
            u8::from(next.held),
            u8::from(next.released),
            u8::from(next.turned),
            left * SCALE,
            top * SCALE,
            right * SCALE,
            bottom * SCALE,
            match pen.is_empty() {
                true => "-".to_owned(),
                false => pen.join(" "),
            },
        );
    }

    pub(crate) fn captured(&mut self, capture: &Capture) {
        let Some(next) = self.next.take() else {
            return;
        };
        let grey = Grey::of(capture);
        let (changed, bounds) = match &self.previous {
            Some(previous) if previous.width == grey.width && previous.height == grey.height => {
                grey.changed_from(previous)
            }
            _ => (grey.pixels.len(), Some((0, 0, grey.width, grey.height))),
        };
        if changed == 0 {
            self.line(next, 0, None, None);
            return;
        }
        let index = self.kept;
        self.kept += 1;
        self.line(next, changed, bounds, Some(index));
        let _ = grey.write(&self.dir.join(format!("{index:05}.pgm")));
        self.previous = Some(grey);
    }

    pub(crate) fn stop(mut self) -> String {
        if let Some(next) = self.next.take() {
            self.line(next, 0, None, None);
        }
        let _ = self.log.flush();
        format!(
            "recorded {} frames, {} of them changing what shows, into {}\n",
            self.frames,
            self.kept,
            self.dir.display()
        )
    }
}

impl Grey {
    fn of(capture: &Capture) -> Self {
        let width = capture.width as usize / SCALE;
        let height = capture.height as usize / SCALE;
        let stride = capture.width as usize * 4;
        let mut pixels = Vec::with_capacity(width * height);
        for y in 0..height {
            let row = &capture.rgba[y * SCALE * stride..];
            for x in 0..width {
                let at = x * SCALE * 4;
                let (r, g, b) = (row[at] as u32, row[at + 1] as u32, row[at + 2] as u32);
                pixels.push(((r * 299 + g * 587 + b * 114) / 1000) as u8);
            }
        }
        Self {
            width,
            height,
            pixels,
        }
    }

    /// How many cells changed by a grey of the panel's sixteen, and the box around them.
    fn changed_from(&self, previous: &Self) -> (usize, Option<(usize, usize, usize, usize)>) {
        let mut changed = 0;
        let mut bounds: Option<(usize, usize, usize, usize)> = None;
        for y in 0..self.height {
            for x in 0..self.width {
                let at = y * self.width + x;
                if self.pixels[at] >> 4 == previous.pixels[at] >> 4 {
                    continue;
                }
                changed += 1;
                bounds = Some(match bounds {
                    None => (x, y, x + 1, y + 1),
                    Some((l, t, r, b)) => (l.min(x), t.min(y), r.max(x + 1), b.max(y + 1)),
                });
            }
        }
        (changed, bounds)
    }

    fn write(&self, path: &std::path::Path) -> std::io::Result<()> {
        let mut file = BufWriter::new(File::create(path)?);
        write!(file, "P5\n{} {}\n255\n", self.width, self.height)?;
        file.write_all(&self.pixels)?;
        file.flush()
    }
}
