use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use be_tool_paint_review_manifest::{Frame, IMAGE_EXTENSION, Manifest, Painting, Picture, Status};
use beui_html::{render_fragment, view};
use beui_paint_snapshot::Painting as Paint;

use be_lib_git::git_bytes;
use be_lib_sha256::{Digest as _, Sha256, finish, sha256};

/// Wherever the crates are, so that a painting whose crate moved is compared with itself.
pub const PAINTINGS: &str = ":(glob)**/crates/**/snapshots/*.paint";
const ROOT: &str = "PREVIEW_ROOT";
const MAX_FRAMES: usize = 500;
const MAX_LISTED: usize = 100;
const MAX_INLINE_FRAMES: usize = 30;
const THUMBNAIL_WIDTH: u32 = 320;
const THUMBNAIL_HEIGHT: u32 = 240;

pub fn stage<'a>(
    paths: impl IntoIterator<Item = &'a str>,
    base: &str,
    head: Option<&str>,
) -> Result<(PathBuf, PathBuf), String> {
    let previews = Path::new("target/previews");
    let (before, after) = (previews.join("before"), previews.join("after"));
    for directory in [&before, &after] {
        let _ = fs::remove_dir_all(directory);
        fs::create_dir_all(directory).map_err(|error| error.to_string())?;
    }
    for path in paths.into_iter().filter(|line| !line.is_empty()) {
        let name = flat_name(path).ok_or("a painting with no name")?;
        let show = |commit: &str| git_bytes(&["show", &format!("{commit}:{path}")]);
        let new = match head {
            Some(head) => show(head),
            None => fs::read(path).ok(),
        };
        for (contents, directory) in [(show(base), &before), (new, &after)] {
            if let Some(contents) = contents {
                fs::write(directory.join(&name), contents).map_err(|error| error.to_string())?;
            }
        }
    }
    Ok((before, after))
}

fn flat_name(path: &str) -> Option<String> {
    let mut parts = path.rsplit('/');
    let name = parts.next()?;
    let krate = parts.nth(1)?;
    Some(format!("{krate}.{name}"))
}

pub fn generate(
    before: &Path,
    after: &Path,
    output: &Path,
    browser_renderer: Option<&Path>,
    site: Option<&Path>,
) -> Result<String, String> {
    let mut comment = "## Paintings\n\n".to_owned();

    fs::create_dir_all(output).map_err(|error| error.to_string())?;

    let names: BTreeSet<String> = [before, after].into_iter().flat_map(paintings).collect();

    let mut manifest = Manifest::default();
    let mut frames = 0;
    let mut omitted = 0;
    for name in &names {
        let old_file = before.join(format!("{name}.paint"));
        let new_file = after.join(format!("{name}.paint"));
        let old = read(&old_file);
        let new = read(&new_file);
        let (status, detail) = match (&old, &new) {
            (None, None) => continue,
            (Some(Err(error)), _) | (_, Some(Err(error))) => (Status::Unreadable, error.clone()),
            (None, Some(Ok(_))) => (Status::Added, String::new()),
            (Some(Ok(_)), None) => (Status::Removed, String::new()),
            (Some(Ok(old)), Some(Ok(new))) => match old.difference(new) {
                None => continue,
                Some(difference) => (Status::Changed, difference.description),
            },
        };
        let shown = match detail.as_str() {
            "" => String::new(),
            detail => format!(": {}", detail.replace('\n', " ")),
        };
        println!("{name} {}{shown}", described(status));
        let old = old.and_then(Result::ok);
        let new = new.and_then(Result::ok);
        let rendered = differing_frames(
            old.as_ref().map(|old| (old, old_file.as_path())),
            new.as_ref().map(|new| (new, new_file.as_path())),
            output,
            &mut frames,
            &mut omitted,
            browser_renderer,
        )?;
        let changed_pixels = rendered.iter().map(changed_pixels).sum();
        manifest.paintings.push(Painting {
            name: name.clone(),
            status,
            detail,
            changed_pixels,
            frames: rendered,
        });
    }
    Painting::sort(&mut manifest.paintings);

    if manifest.paintings.is_empty() {
        comment.push_str("No paintings changed.\n");
        println!("0 paintings differ");
        return Ok(comment);
    }

    let json = serde_json::to_vec(&manifest).map_err(|error| error.to_string())?;
    let manifest_hash = write_hashed(output, "json", &json)?;
    let page = site
        .map(|site| copy_site(site, output))
        .transpose()?
        .map(|site| format!("{ROOT}/site/{site}/index.html?changes={manifest_hash}"));

    if let Some(page) = &page {
        let _ = writeln!(comment, "**[Review them]({page})**\n");
    }
    comment.push_str("<details><summary>Painting previews</summary>\n\n");
    let count = |status: Status| {
        manifest
            .paintings
            .iter()
            .filter(|painting| painting.status == status)
            .count()
    };
    let total = manifest.paintings.len();
    let _ = write!(
        comment,
        "{} in this pull request: {} changed, {} added, {} removed",
        match total {
            1 => "One painting differs".to_owned(),
            count => format!("{count} paintings differ"),
        },
        count(Status::Changed),
        count(Status::Added),
        count(Status::Removed),
    );
    match count(Status::Unreadable) {
        0 => comment.push_str(".\n\n"),
        unreadable => {
            let _ = write!(comment, ", {unreadable} unreadable.\n\n");
        }
    }
    if omitted > 0 {
        let _ = writeln!(
            comment,
            "{omitted} frames past the first {MAX_FRAMES} were not drawn.\n"
        );
    }
    let mut inline_frames = 0;
    for painting in manifest.paintings.iter().take(MAX_LISTED) {
        let name = match &page {
            Some(page) => format!("[`{0}`]({page}&painting={0})", painting.name),
            None => format!("`{}`", painting.name),
        };
        let status = described(painting.status);
        let detail = match painting.detail.as_str() {
            "" => String::new(),
            detail => format!(": {}", escaped(&detail.replace('\n', " "))),
        };
        let pixels = match painting.changed_pixels {
            0 => String::new(),
            1 => " (1 pixel)".to_owned(),
            count => format!(" ({count} pixels)"),
        };
        let _ = writeln!(comment, "- {name} {status}{pixels}{detail}");
        if !painting.frames.is_empty() && inline_frames < MAX_INLINE_FRAMES {
            comment.push_str(
                "\n<table><tr><th>Frame</th><th>Before</th><th>After</th><th>Changes</th></tr>\n",
            );
            for frame in &painting.frames {
                if inline_frames >= MAX_INLINE_FRAMES {
                    break;
                }
                inline_frames += 1;
                let _ = write!(comment, "<tr><td>{}</td>", frame.number);
                for (label, picture) in [
                    ("Before", &frame.before),
                    ("After", &frame.after),
                    ("Changes", &frame.changes),
                ] {
                    match picture {
                        Some(picture) => {
                            let _ = write!(
                                comment,
                                "<td><a href=\"{ROOT}/{}.{IMAGE_EXTENSION}\"><img alt=\"{label}\" src=\"{ROOT}/{}.{IMAGE_EXTENSION}\"></a></td>",
                                picture.image, picture.thumbnail
                            );
                        }
                        None => comment.push_str("<td></td>"),
                    }
                }
                comment.push_str("</tr>\n");
            }
            comment.push_str("</table>\n\nMagenta marks every pixel that differs.\n\n");
        }
    }
    if total > MAX_LISTED {
        let _ = writeln!(comment, "- and {} more", total - MAX_LISTED);
    }
    let available_frames: usize = manifest
        .paintings
        .iter()
        .map(|painting| painting.frames.len())
        .sum();
    if available_frames > inline_frames {
        let _ = writeln!(
            comment,
            "\n{} more frames are available on the review page; inline previews stop at {MAX_INLINE_FRAMES} frames.",
            available_frames - inline_frames
        );
    }
    comment.push_str("\n</details>\n");
    println!("{total} paintings differ");
    Ok(comment)
}

fn described(status: Status) -> &'static str {
    match status {
        Status::Changed => "changed",
        Status::Added => "was added",
        Status::Removed => "was removed",
        Status::Unreadable => "is unreadable",
    }
}

/// `old` and `new` are each a painting and the file it was read from.
fn differing_frames(
    old: Option<(&Paint, &Path)>,
    new: Option<(&Paint, &Path)>,
    output: &Path,
    drawn: &mut usize,
    omitted: &mut usize,
    browser_renderer: Option<&Path>,
) -> Result<Vec<Frame>, String> {
    let count =
        |snapshot: Option<(&Paint, &Path)>| snapshot.map_or(0, |(snapshot, _)| snapshot.frames());
    let frames = count(old).max(count(new));
    let renderer = || browser_renderer.map(|built| crate::browser::renderer(Some(built)));
    let mut listed = Vec::new();
    for index in 0..frames {
        let old_frame = old.filter(|(snapshot, _)| index < snapshot.frames());
        let new_frame = new.filter(|(snapshot, _)| index < snapshot.frames());
        if matches!((old_frame, new_frame), (Some((old, _)), Some((new, _))) if old.same_frame(new, index))
        {
            continue;
        }
        if *drawn >= MAX_FRAMES {
            *omitted += 1;
            continue;
        }
        *drawn += 1;
        // Drawn with today's fonts, which a painting made before they changed may not find.
        let old_image = old_frame.and_then(|(snapshot, file)| {
            beui_paint_raster::render_painting(snapshot, index, Some(file), renderer().as_mut())
                .inspect_err(|error| println!("  what it was can no longer be drawn: {error}"))
                .ok()
        });
        let new_image = new_frame
            .map(|(snapshot, file)| {
                beui_paint_raster::render_painting(snapshot, index, Some(file), renderer().as_mut())
            })
            .transpose()?;
        let (changes, changed_pixels) = match (&old_image, &new_image) {
            (Some(old), Some(new)) => {
                let highlight = beui_paint_snapshot::highlight(old, new);
                (
                    Some(image(&highlight.image, output)?),
                    Some(highlight.changed as u64),
                )
            }
            _ => (None, None),
        };
        let frame = Frame {
            number: index + 1,
            before: old_image
                .as_ref()
                .map(|old| image(old, output))
                .transpose()?,
            after: new_image
                .as_ref()
                .map(|new| image(new, output))
                .transpose()?,
            changes,
            changed_pixels,
        };
        let mut line = format!("  frame {}:", frame.number);
        if let (Some((Paint::Native(old), _)), Some((Paint::Native(new), _))) =
            (old_frame, new_frame)
            && old.frames.len() > 1
        {
            let what =
                beui_paint_snapshot::frame_difference(&old.frames[index], &new.frames[index]);
            let _ = write!(line, " {what};");
        }
        for (label, picture) in [
            ("before", &frame.before),
            ("after", &frame.after),
            ("changes", &frame.changes),
        ] {
            if let Some(picture) = picture {
                let _ = write!(line, " {label} {}.{IMAGE_EXTENSION}", picture.image);
            }
        }
        if let Some(pixels) = frame.changed_pixels {
            let _ = write!(line, " ({pixels} pixels differ)");
        }
        println!("{line}");
        listed.push(frame);
    }
    Ok(listed)
}

fn copy_site(site: &Path, output: &Path) -> Result<String, String> {
    let mut files = Vec::new();
    let mut pending = vec![PathBuf::new()];
    while let Some(relative) = pending.pop() {
        let entries = fs::read_dir(site.join(&relative))
            .map_err(|error| format!("could not read {}: {error}", site.display()))?;
        for entry in entries.flatten() {
            let path = relative.join(entry.file_name());
            if site.join(&path).is_dir() {
                pending.push(path);
            } else {
                files.push(path);
            }
        }
    }
    files.sort();
    let mut hasher = Sha256::new();
    let mut contents = Vec::new();
    for file in files {
        let bytes = fs::read(site.join(&file))
            .map_err(|error| format!("could not read {}: {error}", file.display()))?;
        let name = file.to_string_lossy().replace('\\', "/");
        hasher.update((name.len() as u64).to_le_bytes());
        hasher.update(name.as_bytes());
        hasher.update(Sha256::digest(&bytes));
        contents.push((file, bytes));
    }
    let hash = finish(hasher);
    let root = output.join("site").join(&hash);
    for (file, bytes) in contents {
        let path = root.join(file);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        fs::write(&path, bytes)
            .map_err(|error| format!("could not write {}: {error}", path.display()))?;
    }
    Ok(hash)
}

fn changed_pixels(frame: &Frame) -> u64 {
    frame.changed_pixels.unwrap_or_else(|| {
        [&frame.before, &frame.after]
            .into_iter()
            .flatten()
            .map(Picture::area)
            .max()
            .unwrap_or(0)
    })
}

fn image(image: &image::RgbaImage, output: &Path) -> Result<Picture, String> {
    let (width, height) = image.dimensions();
    let hash = write_hashed(output, IMAGE_EXTENSION, &webp(image)?)?;
    let thumbnail = match width <= THUMBNAIL_WIDTH && height <= THUMBNAIL_HEIGHT {
        true => hash.clone(),
        false => {
            let scale = (THUMBNAIL_WIDTH as f32 / width as f32)
                .min(THUMBNAIL_HEIGHT as f32 / height as f32);
            let small = image::imageops::resize(
                image,
                ((width as f32 * scale).round() as u32).max(1),
                ((height as f32 * scale).round() as u32).max(1),
                image::imageops::FilterType::Triangle,
            );
            write_hashed(output, IMAGE_EXTENSION, &webp(&small)?)?
        }
    };
    Ok(Picture {
        image: hash,
        thumbnail,
        width,
        height,
    })
}

fn webp(image: &image::RgbaImage) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    image::codecs::webp::WebPEncoder::new_lossless(&mut bytes)
        .encode(
            image.as_raw(),
            image.width(),
            image.height(),
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|error| format!("could not encode an image: {error}"))?;
    Ok(bytes)
}

fn write_hashed(output: &Path, extension: &str, bytes: &[u8]) -> Result<String, String> {
    let hash = sha256(bytes);
    let path = output.join(format!("{hash}.{extension}"));
    fs::write(&path, bytes)
        .map_err(|error| format!("could not write {}: {error}", path.display()))?;
    Ok(hash)
}

fn paintings(directory: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            Some(name.strip_suffix(".paint")?.to_owned())
        })
        .filter(|name| {
            name.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
        })
        .collect()
}

fn read(path: &Path) -> Option<Result<Paint, String>> {
    Some(Paint::decode(&std::fs::read(path).ok()?))
}

fn escaped(text: &str) -> String {
    render_fragment(|| {
        view! {
            {text}
        }
    })
}

#[cfg(test)]
mod tests;
