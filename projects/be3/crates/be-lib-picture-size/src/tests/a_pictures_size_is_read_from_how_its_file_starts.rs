use super::*;

/// A JPEG's segment: its marker, its length and what it holds.
fn segment(marker: u8, holds: &[u8]) -> Vec<u8> {
    let length = u16::try_from(holds.len() + 2).expect("a segment is short");
    [&[0xff, marker][..], &length.to_be_bytes(), holds].concat()
}

/// A photo's EXIF, which holds a thumbnail with a size of its own, comes before its size.
#[test]
fn a_pictures_size_is_read_from_how_its_file_starts() {
    let frame = |width: u16, height: u16| {
        let [w, h] = [width.to_be_bytes(), height.to_be_bytes()];
        segment(0xc0, &[8, h[0], h[1], w[0], w[1], 1, 1, 0x11, 0])
    };
    let thumbnail = [&[0xff, 0xd8][..], &frame(160, 120), &[0xff, 0xd9]].concat();
    let exif = segment(0xe1, &[b"Exif\0\0", &thumbnail[..]].concat());
    let photo = [&[0xff, 0xd8][..], &exif, &frame(4032, 3024)].concat();
    assert_eq!(picture_size("photo", &photo), Some((4032, 3024)));
    assert_eq!(
        picture_size("photo", &photo[..exif.len()]),
        None,
        "cut off before its size"
    );

    let png = [
        b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR",
        &300_u32.to_be_bytes()[..],
        &200_u32.to_be_bytes(),
    ]
    .concat();
    assert_eq!(picture_size("photo", &png), Some((300, 200)));
}
