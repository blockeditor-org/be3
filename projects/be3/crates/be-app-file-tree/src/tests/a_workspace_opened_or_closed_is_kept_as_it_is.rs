use be_sdk_beui::BlockQuery;
use be_sdk_beui::be_block_content::BlockContent;

use super::*;

/// One state for the block, never none for how it starts, which a folder and a workspace differ
/// in. A link to it shows none of what it holds, and has nothing to open.
#[test]
fn a_workspace_opened_or_closed_is_kept_as_it_is() {
    let mut fixture = viewed(EditorViewContent::default());
    containers_hold_blocks(&mut fixture);
    let (team, plan) = (Uuid::from_u128(4), Uuid::from_u128(5));
    let mut space = BlockInfo::new(team, WorkspaceContent::CONTENT_TYPE, BlockParent::Root);
    space.set_name("Team");
    space.author = Some(fixture.host.account_id());
    space.references = vec![plan];
    let mine = files_workspace(&fixture.host, std::slice::from_ref(&space));
    fixture
        .host
        .set_blocks(BlockQuery::Roots, vec![mine, space.clone()]);
    fixture.settle();
    fixture
        .host
        .set_blocks(BlockQuery::References(MY_FILES), vec![space]);
    let inside = named_block(5, PLAIN, team, "Plan");
    fixture
        .host
        .set_blocks(BlockQuery::References(team), vec![inside]);
    fixture.settle();

    let chevron = format!("file-tree.{team}.chevron");
    assert_eq!(fixture.places(team).len(), 2, "the link and itself");
    assert_eq!(fixture.test.document().find_test_ids(&chevron).len(), 1);
    assert_eq!(fixture.places(plan).len(), 1, "a workspace starts open");
    for open in [false, true, false] {
        fixture.test.click(&chevron);
        fixture.settle();
        assert_eq!(fixture.places(plan).len(), usize::from(open));
        let kept = fixture.test.kept_view(None);
        let held = kept.root();
        let of = held.state.keys().filter_map(|key| key.of);
        assert!(of.eq([team]), "one entry, changed");
    }
}
