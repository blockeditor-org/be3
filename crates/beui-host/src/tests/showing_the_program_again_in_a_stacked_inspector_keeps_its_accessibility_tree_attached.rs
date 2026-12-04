use super::*;

#[test]
fn showing_the_program_again_in_a_stacked_inspector_keeps_its_accessibility_tree_attached() {
    let _root = crate::reactive::RootScope::new();
    let HelloColumn { document, .. } = hello_column();
    let mut harness = Harness::sized(document, WIDE_VIEWPORT);

    harness.toggle_inspector();
    harness.settle();
    harness.resize(VIEWPORT);
    harness.settle();
    assert!(harness.inspector().tools_stacked());
    harness.show_inspector_tab(crate::inspector::InspectorTab::Program);
    harness.show_inspector_tab(crate::inspector::InspectorTab::Beui);
    harness.show_inspector_tab(crate::inspector::InspectorTab::Program);

    assert!(harness.inspector().program_visible());
    let lines = harness
        .context()
        .accessibility()
        .kept()
        .expect("the harness keeps the accessibility tree")
        .rendered()
        .lines()
        .len();
    assert!(lines > 1, "the accessibility tree was published");
}
