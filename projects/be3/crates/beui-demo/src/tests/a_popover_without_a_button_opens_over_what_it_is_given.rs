use super::*;
use beui::accesskit::Role;

fn dialogs(test: &DocumentTest) -> Vec<String> {
    let document = test.document();
    let view = document
        .accessibility_view()
        .expect("an accessibility tree");
    view.nodes()
        .filter(|node| node.role() == Role::Dialog)
        .filter_map(|node| Some(node.label()?.to_owned()))
        .collect()
}

#[test]
fn a_popover_without_a_button_opens_over_what_it_is_given() {
    let mut test = alone(Vec2::new(900.0, 700.0), Page::Overlays);
    reveal(&mut test, "demo.held-popover");
    test.click(test.rect_of("demo.held-popover").center());
    test.settle();
    assert_eq!(
        dialogs(&test),
        ["Held popover"],
        "it is a dialog with a name"
    );
    test.snapshot("a_popover_without_a_button");
    press_key(&mut test, beui::Key::Escape);
    test.settle();
    assert!(dialogs(&test).is_empty(), "Escape closed it");
}
