use be_sdk_beui::beui::Vec2;

use super::*;

#[test]
fn a_long_checklist_scrolls_under_its_add_bar_on_a_phone() {
    let names: Vec<String> = (1..=40).map(|index| format!("Task {index}")).collect();
    let items: Vec<(&str, bool)> = names.iter().map(|name| (name.as_str(), false)).collect();
    let mut checklist = Harness::new(&items);
    checklist.place(Vec2::new(390.0, 720.0), 1.0);
    checklist.snapshot("a_checklist_on_a_phone");
    let before = checklist.editor.rect_of("checklist.add");
    checklist.editor.scroll(
        before.center() + Vec2::new(0.0, 300.0),
        Vec2::new(0.0, 600.0),
    );
    checklist.editor.settle();

    let bar = checklist.editor.rect_of("checklist.add");
    assert!(
        bar.min.y >= 0.0 && bar.min.y < before.min.y,
        "the add bar rises to the top and stays: {bar:?}"
    );
    checklist.snapshot("a_long_checklist_scrolls_under_its_add_bar_on_a_phone");
}
