//! `pictures`: what a task changed, before and after, for people to look at on the factory's page.

use std::{
    io::Cursor,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use be_lib_sha256::sha256;
use be_tool_storage::{Body, Storage};
use image::{ImageFormat, RgbaImage};

use crate::{
    Result,
    git::Git,
    state::{Image, Picture},
};

const USAGE: &str = "a picture is \"PAINTING: WHAT TO LOOK AT\", with #FRAME after the painting for another frame than the first that changed, or \"[BEFORE.png] AFTER.png: WHAT TO LOOK AT\"";

/// Where pictures are kept, for anyone to see.
pub trait Gallery {
    /// Keeps a WebP image and gives its address.
    fn keep(&self, image: &[u8]) -> Result<String>;
}

/// The be-previews storage zone on Bunny, and the CDN in front of it. An image is named by its
/// content's hash, so none ever replaces another.
pub struct Previews;

impl Gallery for Previews {
    fn keep(&self, image: &[u8]) -> Result<String> {
        let hash = sha256(image);
        // The proxy of an agent's machine puts the zone's password in this one's place.
        Storage::new(Some("proxy-injected".to_owned()))
            .put_content_addressed(
                &format!("https://ny.storage.bunnycdn.com/be-previews/{hash}.webp"),
                Body::Bytes(image),
                &hash,
                "image/webp",
            )
            .map_err(|error| {
                format!("{error}\nThis machine needs the password of the storage zone be-previews, which its environment's network secrets give it")
            })?;
        Ok(format!("https://be-previews.b-cdn.net/{hash}.webp"))
    }
}

/// What to draw a picture from.
#[derive(Debug, PartialEq)]
pub enum Source<'a> {
    /// A painting by its path, as it was at the merge base and as it is on the branch.
    Painting { path: &'a str, frame: Option<u32> },
    Files {
        before: Option<&'a str>,
        after: &'a str,
    },
}

/// What to draw, and what to look at in it.
pub fn parse(picture: &str) -> Result<(Source<'_>, &str)> {
    let wrong = || format!("{picture:?}: {USAGE}");
    let (files, says) = picture.split_once(": ").ok_or_else(wrong)?;
    let says = says.trim();
    if says.is_empty() || says.contains('\n') {
        return Err(wrong());
    }
    let (path, frame) = match files.split_once('#') {
        Some((path, frame)) => (path, Some(frame.parse().map_err(|_| wrong())?)),
        None => (files, None),
    };
    let source = match files.split_whitespace().collect::<Vec<_>>()[..] {
        [_] if path.ends_with(".paint") => Source::Painting { path, frame },
        [after] => Source::Files {
            before: None,
            after,
        },
        [before, after] => Source::Files {
            before: Some(before),
            after,
        },
        _ => return Err(wrong()),
    };
    Ok((source, says))
}

/// Draws the paintings among `pictures` in `checkout`, as they were at `base` and as they are
/// there, and has `gallery` keep every picture.
pub fn take(
    checkout: &Git,
    base: &str,
    pictures: &[&str],
    gallery: &dyn Gallery,
) -> Result<Vec<Picture>> {
    let pictures: Vec<(Source, &str)> = pictures
        .iter()
        .map(|picture| parse(picture))
        .collect::<Result<_>>()?;
    let images = checkout.root.join("target/factory-pictures");
    draw(checkout, base, &pictures, &images)?;
    let keep = |path: &Path| {
        let image = image::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
        keep(&image.to_rgba8(), gallery)
    };
    let taken = pictures.iter().map(|(source, says)| {
        let (before, after) = match source {
            Source::Painting { path, frame } => {
                drawn(&images.join(project_of(path)?).join(path), *frame)
                    .ok_or_else(|| format!("{path} is gone: show what took its place"))?
            }
            Source::Files { before, after } => (before.map(PathBuf::from), PathBuf::from(after)),
        };
        Ok(Picture {
            says: (*says).to_owned(),
            before: before.as_deref().map(keep).transpose()?,
            after: keep(&after)?,
        })
    });
    taken.collect()
}

fn project_of(path: &str) -> Result<&str> {
    path.strip_prefix("projects/")
        .and_then(|rest| rest.split('/').next())
        .ok_or_else(|| format!("{path} is not a path from the root"))
}

/// Has each project draw its own paintings, with its `changed` command, into a directory of its
/// own, which the command empties first.
fn draw(checkout: &Git, base: &str, pictures: &[(Source, &str)], images: &Path) -> Result<()> {
    let mut projects: Vec<(&str, Vec<String>)> = Vec::new();
    for (source, _) in pictures {
        let Source::Painting { path, frame } = source else {
            continue;
        };
        let project = project_of(path)?;
        let painting = match frame {
            Some(frame) => format!("{path}#{frame}"),
            None => (*path).to_owned(),
        };
        match projects.iter_mut().find(|(each, _)| *each == project) {
            Some((_, paintings)) => paintings.push(painting),
            None => projects.push((project, vec![painting])),
        }
    }
    for (project, paintings) in projects {
        let output = Command::new("sh")
            .args([
                "scripts/buck",
                "run",
                &format!("//projects/{project}:changed"),
            ])
            .args(["--", "--base", base, "--images"])
            .arg(images.join(project))
            .args(paintings)
            .current_dir(&checkout.root)
            .stdin(Stdio::null())
            .output()
            .map_err(|error| format!("scripts/buck: {error}"))?;
        if !output.status.success() {
            let said = String::from_utf8_lossy(&output.stderr);
            let lines: Vec<&str> = said.trim_end().lines().collect();
            let last = lines.len().saturating_sub(20);
            return Err(format!(
                "the paintings could not be drawn:\n{}",
                lines[last..].join("\n")
            ));
        }
    }
    Ok(())
}

/// The images of a painting's frame, or of the first one drawn: what it was, if it was there, and
/// what it is.
fn drawn(directory: &Path, frame: Option<u32>) -> Option<(Option<PathBuf>, PathBuf)> {
    let frame = frame.or_else(|| {
        let names = std::fs::read_dir(directory).ok()?.flatten();
        let names = names.filter_map(|entry| entry.file_name().into_string().ok());
        names
            .filter_map(|name| name.strip_suffix(".after.png")?.parse().ok())
            .min()
    })?;
    let image = |what: &str| {
        let path = directory.join(format!("{frame}.{what}.png"));
        path.is_file().then_some(path)
    };
    Some((image("before"), image("after")?))
}

/// Encoded anew, which also leaves behind what a screenshot's file says of who made it.
fn keep(image: &RgbaImage, gallery: &dyn Gallery) -> Result<Image> {
    let mut webp = Cursor::new(Vec::new());
    image
        .write_to(&mut webp, ImageFormat::WebP)
        .map_err(|error| error.to_string())?;
    Ok(Image {
        url: gallery.keep(webp.get_ref())?,
        width: image.width(),
        height: image.height(),
    })
}
