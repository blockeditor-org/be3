use super::*;

fn order(fixture: &Fixture, blocks: &[Uuid]) -> Vec<Uuid> {
    let mut shown = blocks.to_vec();
    shown.sort_by(|left, right| {
        fixture
            .row(*left)
            .top()
            .total_cmp(&fixture.row(*right).top())
    });
    shown
}

#[test]
fn a_folder_sorted_by_size_reorders_as_a_child_grows() {
    let mut fixture = editor();
    containers_hold_blocks(&mut fixture);
    let folder = Uuid::from_u128(4);
    let mut small = named_block(5, PLAIN, folder, "Small");
    small.tree_size = 10;
    let mut large = named_block(6, PLAIN, folder, "Large");
    large.tree_size = 3_000;
    let inside = vec![small.clone(), large.clone()];
    let listed = folder_of(&mut fixture, 4, "Projects", inside.clone());
    my_files(&mut fixture, vec![listed.clone()]);
    fixture.settle();
    expand(&mut fixture, &listed, inside);
    fixture.open_menu(folder);
    fixture.click_item("View");
    fixture.click_item("Largest first");
    let ids = [small.id, large.id];
    assert_eq!(order(&fixture, &ids), [large.id, small.id], "largest first");

    // Typed into, the small one grows past the other: only its sizes change.
    small.tree_size = 5_000;
    fixture.host.set_blocks(
        be_sdk_beui::BlockQuery::References(folder),
        vec![small.clone(), large.clone()],
    );
    fixture.settle();
    assert_eq!(
        order(&fixture, &ids),
        [small.id, large.id],
        "a child that grows past another moves above it"
    );
}
