use super::*;

#[test]
fn the_editors_pane_says_no_file_is_open_once_its_tabs_are_in_another() {
    let (fixture, _) = profiled_sized(Some(WIDE), None);
    let (mut fixture, _) = with_two_blocks(fixture);
    let edge = be_sdk_beui::beui::Pos2::new(WIDE.x / 2.0, WIDE.y - 10.0);
    fixture.drag_text("Minutes", edge);
    for tab in ["Budget", "My files"] {
        assert!(!fixture.says("No file open"));
        let last = fixture.text_rect("Minutes");
        let after = be_sdk_beui::beui::Pos2::new(WIDE.x - 200.0, last.center().y);
        fixture.drag_text(tab, after);
    }
    assert!(fixture.says("No file open"));
}
