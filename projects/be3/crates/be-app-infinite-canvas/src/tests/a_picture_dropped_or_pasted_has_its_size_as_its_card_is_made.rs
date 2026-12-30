use super::*;
use be_sdk_beui::beui::Input;
use be_sdk_beui::beui::Pos2;
use be_sdk_beui::beui::clipboard::{ClipItem, formats};

/// A picture's card is made as large as the picture, as its file says, before the picture's own
/// editor told anything: it doesn't show at another size first. A camera's raw starts as a picture
/// does, but is a file, whose card is as large as any other's.
#[test]
fn a_picture_dropped_or_pasted_has_its_size_as_its_card_is_made() {
    let mut png = Vec::new();
    image::RgbaImage::new(300, 200)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .expect("a picture is encoded");
    let size = |editor: &BeuiTest<CanvasRoot>| {
        let [card] = entities(editor)
            .try_into()
            .expect("what lands makes one card");
        crate::geometry::direct_editor_layout(&card)
            .expect("a direct editor has a layout")
            .content
            .size()
    };
    let picture = CanvasPoint::new(300.0, 200.0);
    let mut editor = super::editor(&[]);
    editor.drag_files(Pos2::new(300.0, 300.0), &[("Red.png", &png)], true);
    editor.run();
    assert_eq!(size(&editor), picture);

    let mut editor = super::editor(&[]);
    editor.step(vec![Input::Paste(ClipItem {
        format: formats::PNG.to_owned(),
        data: png.clone(),
        refs: Vec::new(),
    })]);
    editor.run();
    assert_eq!(size(&editor), picture);

    let mut tiff = Vec::new();
    image::RgbImage::new(300, 200)
        .write_to(
            &mut std::io::Cursor::new(&mut tiff),
            image::ImageFormat::Tiff,
        )
        .expect("a picture is encoded");
    let raw = |data: &[u8]| {
        let mut editor = super::editor(&[]);
        editor.drag_files(Pos2::new(300.0, 300.0), &[("Red.nef", data)], true);
        editor.run();
        size(&editor)
    };
    assert_eq!(raw(&tiff), raw(b"no picture"));
}
