use super::*;
use be_sdk_beui::beui::pos2;

/// A tool bar of the canvas may be a window over it, as on a phone: the card passes beneath it,
/// rather than going home for as long as the pointer is over the bar.
#[test]
fn a_card_dragged_over_a_bar_in_a_window_of_its_own_stays_under_the_pointer() {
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
    let shown = |editor: &BeuiTest<CanvasRoot>| {
        editor.desk_rects_of(&format!("infinite-canvas.entity.{}", card.id))[0]
    };

    let home = shown(&editor);
    let from = home.center();
    assert!(!bar.contains(from), "{bar:?} leaves {home:?} to the press");
    editor.desk_press(from);
    let way = [
        from + Vec2::new(0.0, 20.0),
        bar.center() - Vec2::new(20.0, 0.0),
        bar.center(),
        pos2(bar.center().x, from.y),
        bar.center(),
    ];
    for at in way {
        editor.desk_move(at);
        let off = shown(&editor).center() - at;
        assert!(
            off.length() <= 1.0,
            "the card is {off:?} from the pointer at {at:?}"
        );
    }
    editor.desk_release(bar.center());
    editor.settle();
    let off = shown(&editor).center() - bar.center();
    assert!(off.length() <= 1.0, "let go of, it is {off:?} from there");
}
