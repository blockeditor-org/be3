//! The book's pictures: how large one is, and its pixels.

use std::io::Cursor;

use be_lib_picture_size::picture_size;
use be_worker_book::Picture;
use image::{DynamicImage, ImageFormat, ImageReader, Limits, guess_format, imageops::FilterType};

use crate::epub::Epub;

/// The most bytes read of a picture's file.
const FILE: u64 = 64 << 20;
/// The most pixels one has.
const PIXELS: u64 = 50_000_000;
/// The bytes its size is read from, and how many where a profile or a thumbnail comes before it.
const STARTS: [u64; 2] = [64 << 10, 2 << 20];

const UNREADABLE: &str = "This picture can't be read.";

/// How wide and high the picture at `path` is, in pixels, if it is one that `decode` reads.
pub(crate) fn size(epub: &mut Epub, path: &str) -> Option<(u32, u32)> {
    for most in STARTS {
        let starts = epub.file(path, most)?;
        readable(&starts)?;
        if let Some((width, height)) = picture_size(path, &starts) {
            return fits(width, height).then_some((width, height));
        }
    }
    None
}

/// The picture at `path`, made smaller to fit within `largest`.
pub(crate) fn decode(epub: &mut Epub, path: &str, largest: (u32, u32)) -> Result<Picture, String> {
    let bytes = epub.file(path, FILE).ok_or(UNREADABLE)?;
    let picture = pixels(bytes, largest).ok_or(UNREADABLE)?;
    let rgba = picture.into_rgba8();
    Ok(Picture {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}

fn pixels(bytes: Vec<u8>, largest: (u32, u32)) -> Option<DynamicImage> {
    let format = readable(&bytes)?;
    let mut reader = ImageReader::with_format(Cursor::new(&bytes), format);
    let mut limits = Limits::default();
    limits.max_alloc = Some(PIXELS * 8);
    reader.limits(limits);
    let (width, height) = ImageReader::with_format(Cursor::new(&bytes), format)
        .into_dimensions()
        .ok()?;
    if !fits(width, height) {
        return None;
    }
    let picture = reader.decode().ok()?;
    let largest = (largest.0.max(1), largest.1.max(1));
    Some(match width > largest.0 || height > largest.1 {
        true => picture.resize(largest.0, largest.1, FilterType::Triangle),
        false => picture,
    })
}

fn readable(bytes: &[u8]) -> Option<ImageFormat> {
    guess_format(bytes).ok().filter(|format| {
        matches!(
            format,
            ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::Gif | ImageFormat::WebP
        )
    })
}

fn fits(width: u32, height: u32) -> bool {
    width > 0 && height > 0 && u64::from(width) * u64::from(height) <= PIXELS
}
