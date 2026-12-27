use super::*;
use beui::PointerButton;

fn button(pos: Pos2, pressed: bool) -> Input {
    Input::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
    }
}

#[test]
fn a_page_dropped_on_the_middle_of_a_pane_is_grouped_with_the_page_it_shows() {
    let mut test = demo(WIDE);
    open_beside(&mut test, Page::Buttons);
    open_beside(&mut test, Page::Text);
    let close = format!("dock.tab.{}.close", tab(Page::Docking));
    let from = test.rect_of(&close).center() - Vec2::new(50.0, 0.0);
    let catalog = WIDE.x * (1.0 - PAGE_SHARE);
    let to = pos2((catalog + WIDE.x) / 2.0, WIDE.y * 0.65);
    test.frame(vec![Input::PointerMoved(from)]);
    test.frame(vec![button(from, true)]);
    test.frame(vec![Input::PointerMoved(from + (to - from) / 2.0)]);
    let alone = pos2(catalog / 2.0, WIDE.y / 2.0);
    test.frame(vec![Input::PointerMoved(alone)]);
    test.frame(Vec::new());
    assert!(
        test.shown("dock.preview") && !test.shown("dock.drop"),
        "over the locked catalog the page is still carried but has no drop"
    );
    test.frame(vec![Input::PointerMoved(to)]);
    test.frame(Vec::new());

    let root = test.document().root().expect("the demo built a root");
    assert!(
        test.shown("dock.drop"),
        "the pane that would show it opens over the page"
    );
    assert_eq!(
        showing(test.document(), root, "Docking +1"),
        1,
        "and the tab there is shown as it would be, holding both"
    );

    test.frame(vec![button(to, false)]);
    test.frame(Vec::new());

    let root = test.document().root().expect("the demo built a root");
    assert_eq!(
        showing(test.document(), root, "Docking +1"),
        1,
        "the two pages share one tab of a group"
    );
}
