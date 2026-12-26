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
    let small = named_block(5, PLAIN, folder, "Small");
    let large = named_block(6, PLAIN, folder, "Large");
    let ids = [small.id, large.id];
    let inside = vec![small, large];
    let listed = folder_of(&mut fixture, 4, "Projects", inside.clone());
    my_files(&mut fixture, vec![listed.clone()]);
    fixture.settle();
    expand(&mut fixture, &listed, inside);
    let query = be_sdk_beui::BlockQuery::References(folder);
    fixture.test.store().leave_listing(query);
    fixture.open_menu(folder);
    fixture.click_item("View");
    fixture.click_item("Largest first");
    assert_eq!(
        fixture.host.watched_sizes(),
        [query],
        "only the folder sorted by size has its sizes asked for"
    );
    assert_eq!(
        order(&fixture, &ids),
        ids,
        "until the sizes come, the folder stays in the order it was in"
    );
    fixture.sizes(folder, [(ids[0], 10), (ids[1], 3_000)]);
    assert_eq!(order(&fixture, &ids), [ids[1], ids[0]], "largest first");

    // Typed into, the small one grows past the other, while the pointer rests on a row.
    let over = fixture.row(ids[0]).center();
    fixture.test.step(vec![Input::PointerMoved(over)]);
    fixture.sizes(folder, [(ids[0], 5_000), (ids[1], 3_000)]);
    assert_eq!(
        order(&fixture, &ids),
        [ids[1], ids[0]],
        "no row moves from under the pointer"
    );
    fixture.test.step(vec![Input::PointerLeft]);
    fixture.settle();
    assert_eq!(
        order(&fixture, &ids),
        ids,
        "once the pointer left, a child that grew past another moves above it"
    );

    // Opened again, it shows no order but the one its sizes give.
    let chevron = format!("file-tree.{folder}.chevron");
    fixture.test.click(chevron.clone());
    fixture.settle();
    assert!(fixture.host.watched_sizes().is_empty());
    fixture.test.click(chevron);
    fixture.settle();
    let small = format!("file-tree.{}.row", ids[0]);
    assert!(
        !fixture.test.shown(&small),
        "its rows wait for the sizes that order them"
    );
    fixture.sizes(folder, [(ids[0], 10), (ids[1], 3_000)]);
    assert_eq!(order(&fixture, &ids), [ids[1], ids[0]]);

    fixture.open_menu(folder);
    fixture.click_item("View");
    fixture.click_item("Name");
    assert!(
        fixture.host.watched_sizes().is_empty(),
        "sorted otherwise, it asks for no size"
    );
}
