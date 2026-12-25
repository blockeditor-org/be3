//! How large a picture is, read from how its file starts, before anything decodes it.

/// The longest side believed. A header says any number, and so does a file that only starts as a
/// picture does: a text beginning "BM", or a bitmap stored from its top, whose height is negative.
const LONGEST_SIDE: usize = 65_535;

/// How many pixels wide and high the picture is that `starts` a file, if one does.
pub fn picture_size(starts: &[u8]) -> Option<(u32, u32)> {
    let size = imagesize::blob_size(starts).ok()?;
    let side = |pixels: usize| {
        let believed = (1..=LONGEST_SIDE).contains(&pixels);
        believed.then(|| u32::try_from(pixels).ok()).flatten()
    };
    Some((side(size.width)?, side(size.height)?))
}

#[cfg(test)]
mod tests;
