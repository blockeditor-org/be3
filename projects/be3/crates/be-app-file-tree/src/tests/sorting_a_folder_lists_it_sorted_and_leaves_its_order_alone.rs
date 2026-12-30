use be_sdk_beui::BlockCommand;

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
fn sorting_a_folder_lists_it_sorted_and_leaves_its_order_alone() {
    let folder = Uuid::from_u128(4);
    let roadmap = named_block(7, PLAIN, folder, "Roadmap");
    let budget = named_block(5, PLAIN, folder, "budget");
    let notes = named_block(6, PLAIN, folder, "Notes");
    let inside = vec![roadmap.clone(), budget.clone(), notes.clone()];
    let mut listed = named_block(4, FolderContent::CONTENT_TYPE, MY_FILES, "Projects");
    listed.references = inside.iter().map(|block| block.id).collect();
    let mut fixture = page(listed.clone(), inside.clone());
    let ids = [roadmap.id, budget.id, notes.id];
    assert_eq!(
        order(&fixture, &ids),
        ids,
        "at first, the folder's own order"
    );
    fixture.asked();

    fixture.sort_by("name");
    assert_eq!(
        order(&fixture, &ids),
        [budget.id, notes.id, roadmap.id],
        "by name, whatever the case"
    );
    let above = files_workspace(&fixture.host, std::slice::from_ref(&listed));
    let view = fixture.test.kept_view(Some(PAGE_VIEW));
    let mut above = page_in(view, above, vec![listed.clone()]);
    expand(&mut above, &listed, inside);
    assert_eq!(
        order(&above, &ids),
        [budget.id, notes.id, roadmap.id],
        "and so within the page above it"
    );
    above.test.snapshot("a_folder_s_children_sorted_by_name");

    fixture.lift(roadmap.id);
    let above_budget = across(fixture.row(budget.id), 0.1);
    assert!(
        !fixture.carry(above_budget),
        "a sorted folder takes no row between its children"
    );
    fixture.put_down(above_budget);

    fixture.sort_by("size");
    fixture.sizes(
        folder,
        [(roadmap.id, 10), (budget.id, 3_000), (notes.id, 200)],
    );
    assert_eq!(order(&fixture, &ids), [budget.id, notes.id, roadmap.id]);
    fixture.sort_by("created");
    assert_eq!(
        order(&fixture, &ids),
        [roadmap.id, notes.id, budget.id],
        "block ids are UUIDv7, so the greatest is the newest"
    );
    assert!(
        fixture.asked().iter().all(|(_, command)| !matches!(
            command,
            BlockCommand::Reorder { .. } | BlockCommand::Move { .. }
        )),
        "sorting changes only the view: the folder's own order is left as it was"
    );

    fixture.sort_by("block-order");
    assert_eq!(
        order(&fixture, &ids),
        ids,
        "and the folder's order comes back"
    );
    fixture.lift(notes.id);
    let above_budget = across(fixture.row(budget.id), 0.1);
    assert!(fixture.carry(above_budget), "with it, rows reorder again");
}
