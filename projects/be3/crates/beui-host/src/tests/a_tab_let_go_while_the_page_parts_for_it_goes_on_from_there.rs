use super::*;

#[test]
fn a_tab_let_go_while_the_page_parts_for_it_goes_on_from_there() {
    let _root = crate::reactive::RootScope::new();
    let mut docks = docks(false);
    let page = docks.content(3);
    let at = in_from(page, Side::Left, DEEP);
    docks.carry();
    docks.harness.frame(vec![Input::PointerMoved(at)]);
    for _ in 0..4 {
        docks.harness.frame(Vec::new());
    }
    let mut left = docks.content(3).left();
    let rests = page.center().x;
    assert!(
        left > page.left() + 10.0 && left < rests - 10.0,
        "midway, {left}"
    );
    docks.harness.up(at, PointerButton::Primary);
    for _ in 0..60 {
        docks.harness.frame(Vec::new());
        let next = docks.content(3).left();
        assert!(next > left - 5.0, "from {left} back to {next}");
        left = next;
    }
    assert!((left - rests).abs() < 5.0, "it rests at {left}");
}
