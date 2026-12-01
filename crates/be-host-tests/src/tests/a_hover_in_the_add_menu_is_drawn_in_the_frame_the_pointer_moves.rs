use super::*;

/// The add menu's rows are the picker's, an app of their own: the frame the pointer moves in
/// draws the row hovered, and the host then owes nothing, so no frame follows it that a next
/// move would wait behind.
#[test]
fn a_hover_in_the_add_menu_is_drawn_in_the_frame_the_pointer_moves() {
    let mut host = HostTest::start(Options::default());
    let state = hover_another_add_menu_row_in_one_frame(&mut host);
    assert!(
        state.contains("settled"),
        "the frame the pointer moved in drew the hover, and nothing is owed after it:\n{state}"
    );
    host.snapshot("a_hover_in_the_add_menu_is_drawn_in_the_frame_the_pointer_moves");
    host.close();
}
