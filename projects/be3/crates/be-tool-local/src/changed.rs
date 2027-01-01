use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use be_lib_git::{git, git_bytes};
use beui_paint_snapshot::Painting;

const USAGE: &str =
    "usage: be-tool-local changed [--base REVISION] [--images FOLDER] [PAINTING[#FRAME]]...";

const PAINTINGS: &str = ":(glob)**/crates/**/snapshots/*.paint";

/// `be-tool-local changed`: for each `PAINTING`, a path from the root, or every one that differs
/// from HEAD (or `--base`), untracked ones included, says what moved, and writes each frame that
/// changed, or the `FRAME` asked for, into `target/changed-paintings` (or `--images`) as
/// `PAINTING/FRAME.before.png`, `.after.png` and `.changes.png`. Frames are numbered from 0, as
/// `rasterize` has them. `./scripts/factory pictures` draws a task's paintings with it.
pub fn main(arguments: Vec<String>) -> ExitCode {
    match run(arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: Vec<String>) -> Result<(), String> {
    let root = git(&["rev-parse", "--show-toplevel"]).ok_or("not inside a git checkout")?;
    std::env::set_current_dir(root.trim()).map_err(|error| error.to_string())?;
    let mut base = "HEAD".to_owned();
    let mut images = PathBuf::from("target/changed-paintings");
    let mut wanted = Vec::new();
    let mut arguments = arguments.into_iter();
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--base" => base = arguments.next().ok_or(USAGE)?,
            "--images" => images = arguments.next().ok_or(USAGE)?.into(),
            option if option.starts_with("--") => return Err(USAGE.to_owned()),
            painting => wanted.push(match painting.split_once('#') {
                Some((path, frame)) => {
                    let frame = frame.parse().map_err(|_| USAGE)?;
                    (path.to_owned(), Some(frame))
                }
                None => (painting.to_owned(), None),
            }),
        }
    }
    let _ = fs::remove_dir_all(&images);
    let every = wanted.is_empty();
    if every {
        wanted = differing(&base)?
            .into_iter()
            .map(|path| (path, None))
            .collect();
    }
    for (path, frame) in &wanted {
        if draw(&base, path, *frame, &images)? == 0 && !every {
            return Err(format!("{path} is as it was at {base}"));
        }
    }
    println!("the images are in {}", images.display());
    Ok(())
}

/// The paintings that are not what they were at `base`.
fn differing(base: &str) -> Result<BTreeSet<String>, String> {
    let tracked = git(&["diff", "--no-renames", "--name-only", base, "--", PAINTINGS])
        .ok_or_else(|| format!("could not compare the paintings with {base}"))?;
    let untracked = git(&[
        "ls-files",
        "--others",
        "--exclude-standard",
        "--",
        PAINTINGS,
    ])
    .ok_or("could not list the new paintings")?;
    let paths = tracked.lines().chain(untracked.lines());
    Ok(paths.map(str::to_owned).collect())
}

/// Draws the frame `only`, or those that changed, of the painting at `path`, and says how many.
fn draw(base: &str, path: &str, only: Option<usize>, images: &Path) -> Result<usize, String> {
    let directory = images.join(path);
    fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let was = directory.join("before.paint");
    if let Some(bytes) = git_bytes(&["show", &format!("{base}:{path}")]) {
        fs::write(&was, bytes).map_err(|error| error.to_string())?;
    }
    let browser = || Some(crate::browser::renderer());
    draw_files(path, &was, Path::new(path), only, &directory, browser)
}

fn draw_files(
    name: &str,
    was: &Path,
    is: &Path,
    only: Option<usize>,
    directory: &Path,
    browser: fn() -> Option<Command>,
) -> Result<usize, String> {
    let read = |file: &Path| {
        let painting = Painting::decode(&fs::read(file).ok()?);
        Some(painting.map_err(|error| format!("{} is unreadable: {error}", file.display())))
    };
    // What it was may be of a format, or drawn with fonts, that are gone.
    let gone = |error: &String| println!("  what it was can no longer be drawn: {error}");
    let old = read(was).and_then(|old| old.inspect_err(gone).ok());
    let new = read(is).transpose()?;
    let said = match (&old, &new) {
        (None, None) => return Err(format!("there is no painting {name}")),
        (None, Some(_)) => "is new".to_owned(),
        (Some(_), None) => "is gone".to_owned(),
        (Some(old), Some(new)) => match old.difference(new) {
            Some(difference) => format!("changed: {}", difference.description),
            None => "is as it was".to_owned(),
        },
    };
    println!("{name} {said}");

    let count = |painting: &Option<Painting>| painting.as_ref().map_or(0, Painting::frames);
    let frames = count(&old).max(count(&new));
    if only.is_some_and(|only| only >= frames) {
        return Err(format!("{name} has {frames} frames, numbered from 0"));
    }
    let image = |painting: &Option<Painting>, file: &Path, frame: usize| {
        let painting = painting.as_ref().filter(|each| frame < each.frames())?;
        let browser = &mut browser();
        let drawn =
            beui_paint_raster::render_painting(painting, frame, Some(file), browser.as_mut());
        Some(drawn)
    };
    let save = |image: &image::RgbaImage, frame: usize, what: &str| {
        let path = directory.join(format!("{frame}.{what}.png"));
        let saved = image.save(&path);
        saved.map_err(|error| format!("could not write {}: {error}", path.display()))
    };
    let mut drawn = 0;
    for frame in only.map_or(0..frames, |only| only..only + 1) {
        if let (None, Some(old), Some(new)) = (only, &old, &new)
            && old.same_frame(new, frame)
        {
            continue;
        }
        drawn += 1;
        let before = image(&old, was, frame).and_then(|old| old.inspect_err(gone).ok());
        let after = image(&new, is, frame).transpose()?;
        if let Some(before) = &before {
            save(before, frame, "before")?;
        }
        if let Some(after) = &after {
            save(after, frame, "after")?;
        }
        if let (Some(before), Some(after)) = (&before, &after) {
            let changes = beui_paint_snapshot::highlight(before, after);
            save(&changes.image, frame, "changes")?;
            println!("  frame {frame}: {} pixels differ", changes.changed);
        }
    }
    Ok(drawn)
}

#[cfg(test)]
mod tests;
