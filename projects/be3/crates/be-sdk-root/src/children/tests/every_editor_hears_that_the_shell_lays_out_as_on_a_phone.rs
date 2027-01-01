use super::*;

#[test]
fn every_editor_hears_that_the_shell_lays_out_as_on_a_phone() {
    for on_phone in [false, true] {
        crate::embedded::set_phone(on_phone);
        assert_eq!(shown_within(EditorShown::default()).on_phone, on_phone);
    }
}
