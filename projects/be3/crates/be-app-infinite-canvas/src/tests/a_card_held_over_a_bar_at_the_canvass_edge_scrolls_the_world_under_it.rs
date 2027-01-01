use super::*;
use be_sdk_beui::beui::pos2;

/// The bar is a window over the canvas's foot, where what is carried pans the camera: it does so also
/// over the bar.
#[test]
fn a_card_held_over_a_bar_at_the_canvass_edge_scrolls_the_world_under_it() {
    let card = card();
    let mut editor = editor(std::slice::from_ref(&card));
    let display = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0));
    editor.show_on_displays(&[(display, 1.0)]);
    editor.click("infinite-canvas.dock.tool.Cursor");
    editor.click("infinite-canvas.dock.grip");
    editor.click("grip.dock.bar.window");
    editor.settle();
    let [bar] = editor.desk_windows()[..] else {
        panic!("the bar is a window of its own");
    };
    let from = editor.desk_rects_of(&format!("infinite-canvas.entity.{}", card.id))[0].center();
    let edge = pos2(bar.center().x, bar.max.y - 2.0);

    editor.desk_press(from);
    editor.desk_move(from + Vec2::new(0.0, 20.0));
    editor.desk_move(edge);
    let reached = entities(&editor)[0].transform().center.y;
    for _ in 0..10 {
        editor.desk_move(edge);
    }
    let scrolled = entities(&editor)[0].transform().center.y;
    assert!(
        scrolled > reached + 10.0,
        "the camera pans on: {reached} then {scrolled}"
    );
    editor.desk_release(edge);
}
