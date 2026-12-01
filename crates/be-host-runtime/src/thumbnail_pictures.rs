//! A thumbnail's picture as it is kept (plans/file_tree_thumbnails.md): PNG, which every
//! platform decodes, from and to the RGBA a preview's surface is read back as.

use std::io::Cursor;

/// `rgba`, `width` by `height` pixels in rows of RGBA, as PNG. None for pixels that do not
/// make a picture of that size.
pub fn png_of(rgba: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    let picture = image::RgbaImage::from_raw(width, height, rgba.to_vec())?;
    let mut png = Vec::new();
    picture
        .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
        .ok()?;
    Some(png)
}

/// The pixels of a PNG `png`, in rows of RGBA, with its width and height. None for bytes that
/// are no PNG.
pub fn pixels_of(png: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let picture = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .ok()?
        .into_rgba8();
    let (width, height) = picture.dimensions();
    Some((picture.into_raw(), width, height))
}
