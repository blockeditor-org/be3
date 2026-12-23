//! `drive epaper DIR [--strips]`: what an e-paper panel paced as beui-platform-drm's
//! `epaper.rs` paces it would draw of a `drive record` (projects/be3/guides/running/drive.md).
//!
//! The panel draws a frame fast (dithered black and white) while anything animates or a button,
//! finger or the pen tip is held, for `QUIET` after the last such frame or release, and for
//! `TURNING` after a wheel turns; any other frame is heavy (four greys, the slow waveform that flashes). Settling back to grey
//! redraws everything drawn fast in one heavy update. Reported:
//!
//! - every heavy update, so the noisy places stand out;
//! - twice: two heavy updates change the same pixels less than `BUSY` apart, so the panel
//!   flashes one place twice in a row;
//! - short-lived: what a heavy frame drew is drawn over again within `SOON`, a state that
//!   should not have been shown at all;
//! - for a pen stroke, how many frames and milliseconds pass before ink covers each sample, and
//!   late ink: a sample its own frame did not ink, or none did. A pen that only
//!   lightens what it touches is an eraser, whose samples over nothing are no problem.
//!
//! Frames of one moment were recorded under a stopped clock (`drive clock stop`), where what a
//! frame waited for took no time. It may take any, so such a frame counts as come once the panel
//! settled after the frame before it: a gesture whose work lands in more than one frame is
//! reported however fast the machine is, and the same run gives the same report.
//!
//! `--strips` writes `problem-N.png` beside the recording for each problem: the area before,
//! in the frame, and after.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// beui-platform-drm's `epaper::QUIET`: how long after the last fast frame or release the panel
/// settles back to grey.
const QUIET: f64 = 100.0;
/// Its `epaper::TURNING`: how long after a scroll's last turn it does.
const TURNING: f64 = 250.0;
/// How long a four-grey transition keeps its pixels busy, with room for a recording's frames
/// coming slower than a person's would.
const BUSY: f64 = 600.0;
/// How soon redrawing what a heavy frame drew makes that frame one that should not have been.
const SOON: f64 = 300.0;
/// Changes smaller than this many pixels are left out.
const SMALLEST: usize = 64;
/// The recording keeps cells this many pixels on a side (beui-layer-drive's `record.rs`).
const CELL: usize = 2;

pub fn run(arguments: &[String]) -> Result<(), String> {
    let (dir, strips) = match arguments {
        [dir] => (dir, false),
        [dir, flag] | [flag, dir] if flag == "--strips" => (dir, true),
        _ => return Err("usage: drive epaper DIR [--strips], DIR from `drive record`".to_owned()),
    };
    print!("{}", report(Path::new(dir), strips)?.text);
    Ok(())
}

/// What an e-paper panel would draw of a recording.
pub struct Report {
    /// As `drive epaper` prints it.
    pub text: String,
    /// How many problems it lists.
    pub problems: usize,
    /// How many frames after the first changed what shows.
    pub changes: usize,
}

/// Reads the recording in `dir`, writing a picture of each problem beside it when `strips`.
pub fn report(dir: &Path, strips: bool) -> Result<Report, String> {
    Recording::read(dir)?.report(strips.then_some(dir))
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Tick {
    pub(crate) ms: f64,
    pub(crate) animating: bool,
    pub(crate) held: bool,
    pub(crate) released: bool,
    pub(crate) turned: bool,
    pub(crate) pen: Vec<(f32, f32)>,
    /// The kept frame this tick drew, when it changed what shows.
    pub(crate) frame: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Grey {
    pub(crate) width: usize,
    pub(crate) height: usize,
    /// In the panel's sixteen greys.
    pub(crate) pixels: Vec<u8>,
}

pub(crate) struct Recording {
    pub(crate) ticks: Vec<Tick>,
    pub(crate) frames: Vec<Grey>,
}

#[derive(Clone)]
struct Mask {
    width: usize,
    cells: Vec<bool>,
}

impl Mask {
    fn between(before: &Grey, after: &Grey) -> Self {
        Self {
            width: after.width,
            cells: before
                .pixels
                .iter()
                .zip(&after.pixels)
                .map(|(a, b)| a != b)
                .collect(),
        }
    }

    /// The cell at `x`, `y` alone, in a picture as large as `of`.
    fn at(of: &Grey, x: usize, y: usize) -> Self {
        let at = y.min(of.height - 1) * of.width + x.min(of.width - 1);
        Self {
            width: of.width,
            cells: (0..of.pixels.len()).map(|cell| cell == at).collect(),
        }
    }

    fn and(&self, other: &Self) -> Self {
        Self {
            width: self.width,
            cells: self
                .cells
                .iter()
                .zip(&other.cells)
                .map(|(a, b)| *a && *b)
                .collect(),
        }
    }

    fn or(&self, other: &Self) -> Self {
        Self {
            width: self.width,
            cells: self
                .cells
                .iter()
                .zip(&other.cells)
                .map(|(a, b)| *a || *b)
                .collect(),
        }
    }

    fn pixels(&self) -> usize {
        self.cells.iter().filter(|cell| **cell).count() * CELL * CELL
    }

    /// The box around what is set, in pixels: left, top, width, height.
    fn bounds(&self) -> Option<(usize, usize, usize, usize)> {
        let mut bounds: Option<(usize, usize, usize, usize)> = None;
        for (at, _) in self.cells.iter().enumerate().filter(|(_, cell)| **cell) {
            let (x, y) = (at % self.width, at / self.width);
            bounds = Some(match bounds {
                None => (x, y, x + 1, y + 1),
                Some((l, t, r, b)) => (l.min(x), t.min(y), r.max(x + 1), b.max(y + 1)),
            });
        }
        bounds.map(|(l, t, r, b)| (l * CELL, t * CELL, (r - l) * CELL, (b - t) * CELL))
    }

    fn describe(&self) -> String {
        match self.bounds() {
            Some((x, y, w, h)) => format!("{x},{y} {w}x{h}"),
            None => "-".to_owned(),
        }
    }
}

/// A pen sample its own frame did not ink: where, and the frames that show it, before the stroke,
/// as the sample came and once it was inked, or the last.
struct Missed {
    mask: Mask,
    frames: Vec<usize>,
}

struct Update {
    ms: f64,
    mask: Mask,
    /// The kept frame, or none for the redraw that settles what was drawn fast.
    frame: Option<usize>,
}

impl Recording {
    pub(crate) fn read(dir: &Path) -> Result<Self, String> {
        let log = dir.join("frames.tsv");
        let text =
            std::fs::read_to_string(&log).map_err(|error| format!("{}: {error}", log.display()))?;
        let mut ticks = Vec::new();
        let mut frames = Vec::new();
        for line in text.lines().skip(1) {
            let tick =
                tick(line).ok_or_else(|| format!("{}: cannot read {line:?}", log.display()))?;
            if let Some(frame) = tick.frame {
                if frame != frames.len() {
                    return Err(format!("{}: frame {frame} is out of order", log.display()));
                }
                frames.push(pgm(&dir.join(format!("{frame:05}.pgm")))?);
            }
            ticks.push(tick);
        }
        Ok(Self { ticks, frames })
    }

    pub(crate) fn report(&self, strips: Option<&Path>) -> Result<Report, String> {
        let mut out = String::new();
        if self.frames.len() < 2 {
            out.push_str("nothing changed after the first frame\n");
            return Ok(Report {
                text: out,
                problems: 0,
                changes: 0,
            });
        }
        let masks: Vec<Option<Mask>> = (0..self.frames.len())
            .map(|frame| {
                (frame > 0).then(|| Mask::between(&self.frames[frame - 1], &self.frames[frame]))
            })
            .collect();
        let (updates, fast) = self.pace(&masks);
        let (latency, late, never) = self.latency();
        out.push_str(&latency);
        let heavy = self.frames.len() - 1 - fast.len();
        let settles = updates
            .iter()
            .filter(|update| update.frame.is_none())
            .count();
        let _ = writeln!(
            out,
            "{} changing frames: {} fast, {heavy} heavy; {settles} settles\n\nHeavy updates (ms, frame, pixels, box):",
            self.frames.len() - 1,
            fast.len(),
        );
        for update in &updates {
            let _ = writeln!(
                out,
                "  {:8.0}  {:>6}  {:8}  {}",
                update.ms,
                update
                    .frame
                    .map_or("settle".to_owned(), |frame| frame.to_string()),
                update.mask.pixels(),
                update.mask.describe()
            );
        }
        out.push_str("\nProblems:\n");
        let mut problems = 0;
        let late_ink = [
            (late, "are inked only in a later frame than theirs"),
            (never, "are never inked"),
        ];
        for (missed, what) in late_ink {
            let Some(first) = missed.first() else {
                continue;
            };
            problems += 1;
            let _ = writeln!(
                out,
                "  #{problems} late ink: {} samples {what}, the first at {}",
                missed.len(),
                first.mask.describe()
            );
            if let Some(dir) = strips {
                self.strip(dir, problems, &first.mask, &first.frames)?;
            }
        }
        let name = |update: &Update| {
            update
                .frame
                .map_or("the settle".to_owned(), |frame| format!("frame {frame}"))
        };
        for (index, first) in updates.iter().enumerate() {
            for second in &updates[index + 1..] {
                if second.ms - first.ms > BUSY {
                    break;
                }
                let both = first.mask.and(&second.mask);
                if both.pixels() < SMALLEST {
                    continue;
                }
                problems += 1;
                let _ = writeln!(
                    out,
                    "  #{problems} twice: {} at {:.0} ms and {} at {:.0} ms ({:.0} ms apart) both change {} px at {}",
                    name(first),
                    first.ms,
                    name(second),
                    second.ms,
                    second.ms - first.ms,
                    both.pixels(),
                    both.describe()
                );
                if let (Some(dir), Some(frame)) = (strips, second.frame) {
                    self.strip(
                        dir,
                        problems,
                        &both,
                        &[frame.saturating_sub(2), frame - 1, frame],
                    )?;
                }
            }
        }
        let time = self.frame_times();
        for (frame, mask) in masks.iter().enumerate() {
            let Some(mask) = mask else {
                continue;
            };
            if fast.contains(&frame) {
                continue;
            }
            for later in frame + 1..self.frames.len() {
                if time[later] - time[frame] > SOON {
                    break;
                }
                let Some(again) = masks[later].as_ref().map(|next| mask.and(next)) else {
                    continue;
                };
                if again.pixels() < SMALLEST {
                    continue;
                }
                let back = again
                    .cells
                    .iter()
                    .enumerate()
                    .filter(|(at, cell)| {
                        **cell
                            && self.frames[later].pixels[*at] == self.frames[frame - 1].pixels[*at]
                    })
                    .count()
                    * CELL
                    * CELL;
                problems += 1;
                let _ = writeln!(
                    out,
                    "  #{problems} short-lived: heavy frame {frame} at {:.0} ms is drawn over by {} frame {later} {:.0} ms later in {} px, {back} of them back as before, at {}",
                    time[frame],
                    if fast.contains(&later) {
                        "fast"
                    } else {
                        "heavy"
                    },
                    time[later] - time[frame],
                    again.pixels(),
                    again.describe()
                );
                if let Some(dir) = strips {
                    self.strip(dir, problems, &again, &[frame - 1, frame, later])?;
                }
                break;
            }
        }
        if problems == 0 {
            out.push_str("  none\n");
        }
        Ok(Report {
            text: out,
            problems,
            changes: self.frames.len() - 1,
        })
    }

    fn frame_times(&self) -> Vec<f64> {
        let mut times = vec![0.0; self.frames.len()];
        for tick in &self.ticks {
            if let Some(frame) = tick.frame {
                times[frame] = tick.ms;
            }
        }
        times
    }

    /// The panel's pacing over the recording: each heavy update, and which frames were fast.
    fn pace(&self, masks: &[Option<Mask>]) -> (Vec<Update>, Vec<usize>) {
        let mut updates = Vec::new();
        let mut fast_frames = Vec::new();
        let mut hurried = false;
        // When the panel settles, if nothing else happens.
        let mut quiet: f64 = 0.0;
        let mut drawn_fast: Option<Mask> = None;
        let start = self.ticks.iter().position(|tick| tick.frame == Some(0));
        let mut before = f64::NEG_INFINITY;
        for tick in self.ticks.iter().skip(start.map_or(0, |start| start + 1)) {
            // A stopped clock's: what it waited for may have taken past the quiet. A further turn
            // of a wheel waited for nothing.
            if tick.ms == before && !tick.turned {
                quiet = quiet.min(tick.ms);
            }
            before = tick.ms;
            if tick.released {
                quiet = quiet.max(tick.ms + QUIET);
            }
            let busy = tick.animating || tick.held;
            if hurried && !busy && tick.ms >= quiet {
                if let Some(mask) = drawn_fast.take() {
                    updates.push(Update {
                        ms: quiet,
                        mask,
                        frame: None,
                    });
                }
                hurried = false;
            }
            if tick.turned {
                quiet = quiet.max(tick.ms + TURNING);
            }
            hurried |= busy || tick.turned;
            let Some(frame) = tick.frame else {
                continue;
            };
            let Some(mask) = &masks[frame] else {
                continue;
            };
            match hurried {
                true => {
                    quiet = quiet.max(tick.ms + QUIET);
                    fast_frames.push(frame);
                    drawn_fast = Some(match drawn_fast {
                        Some(drawn) => drawn.or(mask),
                        None => mask.clone(),
                    });
                }
                false => updates.push(Update {
                    ms: tick.ms,
                    mask: mask.clone(),
                    frame: Some(frame),
                }),
            }
        }
        if let Some(mask) = drawn_fast {
            updates.push(Update {
                ms: quiet,
                mask,
                frame: None,
            });
        }
        (updates, fast_frames)
    }

    /// For each pen sample, how many frames until the pixels under it differ from the last
    /// frame before the stroke, with the samples a frame after their own inked and, of a pen that
    /// inks, those none did.
    fn latency(&self) -> (String, Vec<Missed>, Vec<Missed>) {
        let Some(first) = self.ticks.iter().position(|tick| !tick.pen.is_empty()) else {
            return (String::new(), Vec::new(), Vec::new());
        };
        let Some(before) = self.ticks[..first].iter().rev().find_map(|tick| tick.frame) else {
            return (String::new(), Vec::new(), Vec::new());
        };
        let base = &self.frames[before];
        let mut frames: BTreeMap<usize, usize> = BTreeMap::new();
        let mut waits = Vec::new();
        let mut late = Vec::new();
        let mut never = Vec::new();
        let mut samples = 0;
        let mut darkened = false;
        let mut shown = before;
        for (index, tick) in self.ticks.iter().enumerate().skip(first) {
            shown = tick.frame.unwrap_or(shown);
            for &(x, y) in &tick.pen {
                samples += 1;
                let (cx, cy) = ((x.max(0.0) as usize) / CELL, (y.max(0.0) as usize) / CELL);
                let inked = self.ticks[index..].iter().enumerate().find(|(_, later)| {
                    later
                        .frame
                        .is_some_and(|frame| differs_near(base, &self.frames[frame], cx, cy))
                });
                match inked {
                    Some((after, later)) => {
                        *frames.entry(after).or_default() += 1;
                        waits.push(later.ms - tick.ms);
                        let inked = later.frame.unwrap_or(shown);
                        darkened |= darker_near(base, &self.frames[inked], cx, cy);
                        if after > 0 {
                            late.push(Missed {
                                mask: Mask::at(base, cx, cy),
                                frames: vec![before, shown, inked],
                            });
                        }
                    }
                    None => never.push(Missed {
                        mask: Mask::at(base, cx, cy),
                        frames: vec![before, shown, self.frames.len() - 1],
                    }),
                }
            }
        }
        waits.sort_by(f64::total_cmp);
        let counts: Vec<String> = frames
            .iter()
            .map(|(after, count)| format!("{count} after {after}"))
            .collect();
        let text = format!(
            "Pen: {samples} samples; frames until inked: {}; median {:.0} ms, longest {:.0} ms; never inked: {}\n\n",
            counts.join(", "),
            waits.get(waits.len() / 2).copied().unwrap_or_default(),
            waits.last().copied().unwrap_or_default(),
            never.len(),
        );
        // An eraser: everything it changed where it touched got lighter.
        if !waits.is_empty() && !darkened {
            never.clear();
        }
        (text, late, never)
    }

    fn strip(
        &self,
        dir: &Path,
        problem: usize,
        mask: &Mask,
        frames: &[usize],
    ) -> Result<(), String> {
        let Some((x, y, w, h)) = mask.bounds() else {
            return Ok(());
        };
        let pad = 40;
        let grey = &self.frames[0];
        let (left, top) = (
            (x / CELL).saturating_sub(pad),
            (y / CELL).saturating_sub(pad),
        );
        let right = ((x + w) / CELL + pad).min(grey.width);
        let bottom = ((y + h) / CELL + pad).min(grey.height);
        let (width, height) = (right - left, bottom - top);
        let gap = 8;
        let total = width * frames.len() + gap * (frames.len() - 1);
        let mut image =
            image::GrayImage::from_pixel(total as u32, height as u32, image::Luma([128]));
        for (slot, &frame) in frames.iter().enumerate() {
            let source = &self.frames[frame];
            for row in 0..height {
                for column in 0..width {
                    let value = source.pixels[(top + row) * source.width + left + column] * 17;
                    image.put_pixel(
                        (slot * (width + gap) + column) as u32,
                        row as u32,
                        image::Luma([value]),
                    );
                }
            }
        }
        let path: PathBuf = dir.join(format!("problem-{problem}.png"));
        image
            .save(&path)
            .map_err(|error| format!("{}: {error}", path.display()))
    }
}

fn differs_near(base: &Grey, frame: &Grey, cx: usize, cy: usize) -> bool {
    near(base, frame, cx, cy).any(|(before, after)| before != after)
}

fn darker_near(base: &Grey, frame: &Grey, cx: usize, cy: usize) -> bool {
    near(base, frame, cx, cy).any(|(before, after)| after < before)
}

/// The cells around `cx`, `cy`, in `base` and in `frame`.
fn near<'a>(
    base: &'a Grey,
    frame: &'a Grey,
    cx: usize,
    cy: usize,
) -> impl Iterator<Item = (u8, u8)> + 'a {
    (cy.saturating_sub(1)..(cy + 2).min(frame.height)).flat_map(move |y| {
        (cx.saturating_sub(1)..(cx + 2).min(frame.width)).map(move |x| {
            (
                base.pixels[y * base.width + x],
                frame.pixels[y * frame.width + x],
            )
        })
    })
}

fn tick(line: &str) -> Option<Tick> {
    let fields: Vec<&str> = line.split('\t').collect();
    let [
        frame,
        ms,
        animating,
        held,
        released,
        turned,
        _changed,
        _left,
        _top,
        _right,
        _bottom,
        pen,
    ] = fields[..]
    else {
        return None;
    };
    let pen = match pen {
        "-" => Vec::new(),
        samples => samples
            .split(' ')
            .map(|sample| {
                let (x, y) = sample.split_once(',')?;
                Some((x.parse().ok()?, y.parse().ok()?))
            })
            .collect::<Option<_>>()?,
    };
    Some(Tick {
        ms: ms.parse().ok()?,
        animating: animating == "1",
        held: held == "1",
        released: released == "1",
        turned: turned == "1",
        pen,
        frame: match frame {
            "-" => None,
            kept => Some(kept.parse().ok()?),
        },
    })
}

fn pgm(path: &Path) -> Result<Grey, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let bad = || format!("{}: not a PGM that `drive record` wrote", path.display());
    let mut fields = Vec::new();
    let mut at = 0;
    while fields.len() < 4 {
        while bytes.get(at).is_some_and(u8::is_ascii_whitespace) {
            at += 1;
        }
        let start = at;
        while bytes
            .get(at)
            .is_some_and(|byte| !byte.is_ascii_whitespace())
        {
            at += 1;
        }
        fields.push(std::str::from_utf8(&bytes[start..at]).map_err(|_| bad())?);
    }
    let (width, height): (usize, usize) = match fields[..] {
        ["P5", width, height, "255"] => (
            width.parse().map_err(|_| bad())?,
            height.parse().map_err(|_| bad())?,
        ),
        _ => return Err(bad()),
    };
    let pixels = bytes.get(at + 1..at + 1 + width * height).ok_or_else(bad)?;
    Ok(Grey {
        width,
        height,
        pixels: pixels.iter().map(|value| value >> 4).collect(),
    })
}

#[cfg(test)]
mod tests;
