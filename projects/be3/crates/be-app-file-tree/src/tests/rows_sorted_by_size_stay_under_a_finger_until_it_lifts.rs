use be_sdk_beui::beui::TouchPhase;

use be_sdk_beui::be_block_content::BlockContent;
use be_type_workspace::FolderContent;

use super::*;

#[test]
fn rows_sorted_by_size_stay_under_a_finger_until_it_lifts() {
    let folder = Uuid::from_u128(4);
    let small = named_block(5, PLAIN, folder, "Small");
    let large = named_block(6, PLAIN, folder, "Large");
    let ids = [small.id, large.id];
    let inside = vec![small, large];
    let mut listed = named_block(4, FolderContent::CONTENT_TYPE, MY_FILES, "Projects");
    listed.references = inside.iter().map(|block| block.id).collect();
    let mut fixture = page(listed, inside);
    let query = be_sdk_beui::BlockQuery::References(folder);
    fixture.test.store().leave_listing(query);
    fixture.sort_by("size");
    fixture.sizes(folder, [(ids[0], 10), (ids[1], 3_000)]);
    fixture.test.step(vec![Input::PointerLeft]);
    let first = |fixture: &Fixture| match fixture.row(ids[0]).top() < fixture.row(ids[1]).top() {
        true => ids[0],
        false => ids[1],
    };
    assert_eq!(first(&fixture), ids[1], "largest first");

    let at = fixture.row(ids[0]).center();
    fixture.test.fingers(TouchPhase::Start, &[(1, at)]);
    fixture.sizes(folder, [(ids[0], 5_000), (ids[1], 3_000)]);
    assert_eq!(first(&fixture), ids[1], "no row moves from under a finger");
    let along = at + Vec2::new(0.0, 40.0);
    fixture.test.fingers(TouchPhase::Move, &[(1, along)]);
    fixture.sizes(folder, [(ids[0], 6_000), (ids[1], 3_000)]);
    assert_eq!(first(&fixture), ids[1], "nor while it drags or scrolls");
    fixture.test.fingers(TouchPhase::End, &[(1, along)]);
    fixture.settle();
    assert_eq!(first(&fixture), ids[0], "it lifted, so the grown one moves");
}
