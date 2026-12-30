use be_sdk_beui::be_block_content::BlockContent;
use be_type_workspace::FolderContent;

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
    let folder = Uuid::from_u128(4);
    let small = named_block(5, PLAIN, folder, "Small");
    let large = named_block(6, PLAIN, folder, "Large");
    let ids = [small.id, large.id];
    let inside = vec![small, large];
    let mut listed = named_block(4, FolderContent::CONTENT_TYPE, MY_FILES, "Projects");
    listed.references = inside.iter().map(|block| block.id).collect();
    let mut fixture = page(listed.clone(), inside.clone());
    let query = be_sdk_beui::BlockQuery::References(folder);
    fixture.test.store().leave_listing(query);
    fixture.sort_by("size");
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

    fixture.sort_by("name");
    assert!(
        fixture.host.watched_sizes().is_empty(),
        "sorted otherwise, it asks for no size"
    );
    fixture.sort_by("size");

    // Within the page above it, it shows no order but the one its sizes give.
    let above = files_workspace(&fixture.host, std::slice::from_ref(&listed));
    let view = fixture.test.kept_view(Some(PAGE_VIEW));
    let mut above = page_in(view, above, vec![listed.clone()]);
    assert!(above.host.watched_sizes().is_empty());
    above.test.store().leave_listing(query);
    expand(&mut above, &listed, inside);
    assert!(
        !above.test.shown(&format!("file-tree.{}.row", ids[0])),
        "its rows wait for the sizes that order them"
    );
    above.sizes(folder, [(ids[0], 10), (ids[1], 3_000)]);
    assert_eq!(order(&above, &ids), [ids[1], ids[0]]);
}
