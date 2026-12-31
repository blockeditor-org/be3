use super::*;

#[test]
fn an_unlocked_tab_split_off_among_the_editors_is_still_there_when_the_workspace_reopens() {
    let (fixture, _) = profiled_sized(Some(WIDE), None);
    let (mut fixture, places) = with_two_blocks(fixture);
    open_grip_menu(&mut fixture, "editors");
    fixture.click_text("Locked");
    let edge = be_sdk_beui::beui::Pos2::new(WIDE.x / 2.0, WIDE.y - 10.0);
    fixture.drag_text("Minutes", edge);
    let split = |fixture: &Fixture| {
        let children = fixture.test.children();
        let place = |block| {
            let placed = children
                .iter()
                .find(|placed| placed.content.block_id() == Some(block));
            placed.expect("the block is placed").rect
        };
        (place(places.budget), place(places.minutes))
    };
    let (above, below) = split(&fixture);
    assert!(above.bottom() <= below.top(), "{above:?} {below:?}");

    let layout = profile(&mut fixture)
        .stored(SavedLayout::ID)
        .cloned()
        .expect("the layout is saved in the profile");
    let (mut reopened, _) = profiled_sized(Some(WIDE), Some(layout));
    reopened.settle();
    assert_eq!(split(&reopened), (above, below));
}
