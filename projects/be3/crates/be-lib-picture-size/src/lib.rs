//! How large a picture is, read from how its file starts, before anything decodes it.

/// The longest side believed. A header says any number, and so does a file that only starts as a
/// picture does: a text beginning "BM", or a bitmap stored from its top, whose height is negative.
const LONGEST_SIDE: usize = 65_535;

/// How many pixels wide and high the picture is that `starts` the file `name`, if one does. A
/// camera's raw starts as a TIFF does, and a text may start as a PNM: those are pictures by name too.
pub fn picture_size(name: &str, starts: &[u8]) -> Option<(u32, u32)> {
    let named: &[&str] = match starts {
        [b'I', b'I', ..] | [b'M', b'M', ..] => &["tif", "tiff"],
        [b'P', ..] => &["pnm"],
        _ => &[],
    };
    let extension = name.rsplit_once('.').map_or("", |(_, extension)| extension);
    if !named.is_empty() && !named.iter().any(|it| extension.eq_ignore_ascii_case(it)) {
        return None;
    }
    let size = imagesize::blob_size(starts).ok()?;
    let side = |pixels: usize| {
        let believed = (1..=LONGEST_SIDE).contains(&pixels);
        believed.then(|| u32::try_from(pixels).ok()).flatten()
    };
    Some((side(size.width)?, side(size.height)?))
}

#[cfg(test)]
mod tests;
