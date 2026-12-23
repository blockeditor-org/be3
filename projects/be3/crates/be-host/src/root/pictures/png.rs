//! The pictures the root keeps: PNG, which every platform decodes, from and to the RGBA a surface
//! is read back as.

use std::io::Cursor;

/// `rgba`, `width` by `height` pixels in rows of RGBA, as PNG. None for pixels that do not
/// make a picture of that size.
pub(super) fn png_of(rgba: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    let picture = image::RgbaImage::from_raw(width, height, rgba.to_vec())?;
    let mut png = Vec::new();
    picture
        .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
        .ok()?;
    Some(png)
}

/// The pixels of a PNG `png`, in rows of RGBA, with its width and height. None for bytes that are
/// no PNG, or a picture more than a picture passes along a side (`MAX_PICTURE_SIDE`): the root may
/// have it from anyone, so its size is read from its header before anything is decoded or
/// allocated for it.
pub(in crate::root) fn pixels_of(png: &[u8]) -> Option<be_wasm_gpu_host::Pixels> {
    let side = be_wasm_sandbox_host::MAX_PICTURE_SIDE;
    let mut reader = image::ImageReader::with_format(Cursor::new(png), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(side);
    limits.max_image_height = Some(side);
    // Room for the decoder's own buffers beside the picture.
    limits.max_alloc = Some(u64::from(side) * u64::from(side) * 8 * 10);
    reader.limits(limits);
    let picture = reader.decode().ok()?.into_rgba8();
    let (width, height) = picture.dimensions();
    Some((picture.into_raw(), width, height))
}

#[cfg(test)]
mod tests;
