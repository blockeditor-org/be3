use super::*;

/// The debug view of a block this account may edit opens behind a warning that hand edits can
/// corrupt the block: until it is dismissed, a value does not open for editing.
#[test]
fn values_can_only_be_changed_after_the_warning_is_dismissed() {
    let mut test = editor();
    assert!(test.shown("block-debug.warning"));
    test.snapshot("editing_the_data_starts_behind_a_warning");
    test.double_click(row(COUNT).as_str());
    test.run();
    assert!(
        !test.shown(&format!("{COUNT}.rename")),
        "behind the warning, a value does not open for editing"
    );
    test.click("block-debug.warning.dismiss");
    test.run();
    assert!(!test.shown("block-debug.warning"), "the warning is dismissed");
    assert!(says(&test, "Double-click a value"), "and the view says how to edit");
}
