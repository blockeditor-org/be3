use super::*;
use be_sdk_beui::beui::Pos2;

/// A PNG of one red pixel.
const PNG: [u8; 69] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xde, 0x00, 0x00, 0x00, 0x0c, 0x49, 0x44, 0x41, 0x54, 0x08, 0xd7, 0x63, 0xf8, 0xcf, 0xc0, 0x00,
    0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xdd, 0x8d, 0xb0, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e,
    0x44, 0xae, 0x42, 0x60, 0x82,
];

/// Where the card a dropped image makes sits, once `drag` drags it over a canvas and drops it.
fn landed(drag: impl FnOnce(&mut BeuiTest<CanvasRoot>)) -> CanvasPoint {
    let mut editor = editor(&[]);
    drag(&mut editor);
    editor.run();
    let [card] = entities(&editor)
        .try_into()
        .expect("the dropped image makes one card");
    card.transform().center
}

#[test]
fn a_file_lands_where_it_is_dropped_not_where_it_was_last_dragged_over() {
    // A drag can end somewhere the canvas last heard it over before: a host that moves the
    // pointer straight to where it lets go (drive's `drop`, or a drop whose last motions were
    // taken together with it) tells the canvas of the drop alone. The drop says where it is.
    let files: &[(&str, &[u8])] = &[("Red.png", &PNG)];
    let dropped = landed(|editor| editor.drag_files(Pos2::new(300.0, 300.0), files, true));
    let dragged_away = landed(|editor| {
        editor.drag_files(Pos2::new(40.0, 60.0), files, false);
        editor.run();
        editor.drag_files(Pos2::new(300.0, 300.0), files, true);
    });
    assert_eq!(
        dragged_away, dropped,
        "the card lands where the file is dropped, wherever it was dragged over before"
    );
}
