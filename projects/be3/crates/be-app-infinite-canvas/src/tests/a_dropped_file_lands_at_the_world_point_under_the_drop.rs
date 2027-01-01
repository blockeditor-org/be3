use super::*;
use be_sdk_beui::Vec2;
use be_sdk_beui::beui::Pos2;

/// A PNG of one red pixel.
const PNG: [u8; 69] = [
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xde, 0x00, 0x00, 0x00, 0x0c, 0x49, 0x44, 0x41, 0x54, 0x08, 0xd7, 0x63, 0xf8, 0xcf, 0xc0, 0x00,
    0x00, 0x03, 0x01, 0x01, 0x00, 0x18, 0xdd, 0x8d, 0xb0, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e,
    0x44, 0xae, 0x42, 0x60, 0x82,
];

/// Where the card an image dropped at `at` makes sits, on a canvas whose view is moved by `pan`
/// and zoomed by `zoom`.
fn landed(zoom: f32, pan: Vec2, at: Pos2) -> CanvasPoint {
    let mut editor = editor(&[]);
    let middle = editor.rect_of("infinite-canvas.canvas").center() + pan;
    look(&mut editor, middle, zoom);
    editor.run();
    editor.drag_files(at, &[("Red.png", &PNG)], true);
    editor.run();
    let [card] = entities(&editor)
        .try_into()
        .expect("the dropped image makes one card");
    card.transform().center
}

#[test]
fn a_dropped_file_lands_at_the_world_point_under_the_drop() {
    // A drop's position is in the view's points, and the card lands at the world point under
    // it, through the camera: drops a hundred points apart land a hundred apart at 1x, fifty at
    // 2x, and moving the view moves where both land alike.
    let gap = |zoom: f32, pan: Vec2| {
        let (left, right) = (
            landed(zoom, pan, Pos2::new(300.0, 300.0)),
            landed(zoom, pan, Pos2::new(400.0, 300.0)),
        );
        ((right.x - left.x), (right.y - left.y), left)
    };
    let (x, y, still) = gap(1.0, Vec2::ZERO);
    assert_eq!((x, y), (100.0, 0.0), "a hundred points apart at 1x");
    let (x, y, _) = gap(2.0, Vec2::ZERO);
    assert_eq!((x, y), (50.0, 0.0), "fifty world units apart at 2x");
    let (x, y, panned) = gap(1.0, Vec2::new(40.0, 0.0));
    assert_eq!((x, y), (100.0, 0.0), "a pan moves both drops alike");
    assert!(
        (panned.x - still.x).abs() > 1.0 && panned.y == still.y,
        "a pan moves where a drop lands: {still:?} then {panned:?}"
    );
}
