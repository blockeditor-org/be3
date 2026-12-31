use super::*;

#[test]
fn an_image_is_read_as_a_png_up_to_a_limit() {
    let png = [PNG_START, b"rest"].concat();
    assert_eq!(read_png(&png[..], png.len()), Ok(png.clone()));
    assert_eq!(
        read_png(&png[..], png.len() - 1),
        Err(ImageUnpasted::TooLarge)
    );
    assert_eq!(read_png(&b"GIF89a"[..], 64), Err(ImageUnpasted::Unreadable));

    let endless = std::io::Read::chain(&png[..], std::io::repeat(0));
    assert_eq!(read_png(endless, 64), Err(ImageUnpasted::TooLarge));
}
