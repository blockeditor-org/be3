use super::*;
use be_sdk_beui::beui::Input;
use be_sdk_beui::beui::Pos2;
use be_sdk_beui::beui::clipboard::{ClipItem, formats};

/// A picture's card is made as large as the picture, as its file says, before the picture's own
/// editor told anything: it doesn't show at another size first.
#[test]
fn a_picture_dropped_or_pasted_has_its_size_as_its_card_is_made() {
    let mut png = Vec::new();
    image::RgbaImage::new(300, 200)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .expect("a picture is encoded");
    let sized = |editor: &BeuiTest<CanvasRoot>| {
        let [card] = entities(editor)
            .try_into()
            .expect("the picture makes one card");
        let content = crate::geometry::direct_editor_layout(&card)
            .expect("a direct editor has a layout")
            .content
            .size();
        assert_eq!(content, CanvasPoint::new(300.0, 200.0));
    };
    let mut editor = super::editor(&[]);
    editor.drag_files(Pos2::new(300.0, 300.0), &[("Red.png", &png)], true);
    editor.run();
    sized(&editor);

    let mut editor = super::editor(&[]);
    editor.step(vec![Input::Paste(ClipItem {
        format: formats::PNG.to_owned(),
        data: png,
        refs: Vec::new(),
    })]);
    editor.run();
    sized(&editor);
}
