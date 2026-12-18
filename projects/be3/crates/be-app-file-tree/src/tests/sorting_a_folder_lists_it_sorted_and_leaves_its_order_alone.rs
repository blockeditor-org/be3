use be_sdk_beui::BlockCommand;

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
    let mut fixture = editor();
    containers_hold_blocks(&mut fixture);
    let folder = Uuid::from_u128(4);
    let mut roadmap = named_block(7, PLAIN, folder, "Roadmap");
    roadmap.tree_size = 10;
    let mut budget = named_block(5, PLAIN, folder, "budget");
    budget.tree_size = 3_000;
    let mut notes = named_block(6, PLAIN, folder, "Notes");
    notes.tree_size = 200;
    let inside = vec![roadmap.clone(), budget.clone(), notes.clone()];
    let listed = folder_of(&mut fixture, 4, "Projects", inside.clone());
    my_files(&mut fixture, vec![listed.clone()]);
    fixture.settle();
    expand(&mut fixture, &listed, inside);
    let ids = [roadmap.id, budget.id, notes.id];
    assert_eq!(
        order(&fixture, &ids),
        ids,
        "at first, the folder's own order"
    );
    fixture.test.take_block_commands();

    fixture.open_menu(folder);
    fixture.click_item("View");
    fixture.click_item("Name");
    assert_eq!(
        order(&fixture, &ids),
        [budget.id, notes.id, roadmap.id],
        "by name, whatever the case"
    );
    fixture.test.snapshot("a_folder_s_children_sorted_by_name");

    fixture.lift(roadmap.id);
    let above_budget = across(fixture.row(budget.id), 0.1);
    assert_eq!(
        fixture.carry(roadmap.id, PLAIN, above_budget),
        Some(false),
        "a sorted folder takes no row between its children"
    );
    fixture.put_down(roadmap.id, PLAIN, above_budget);

    fixture.open_menu(folder);
    fixture.click_item("View");
    fixture.click_item("Largest first");
    assert_eq!(order(&fixture, &ids), [budget.id, notes.id, roadmap.id]);
    fixture.open_menu(folder);
    fixture.click_item("View");
    fixture.click_item("Newest first");
    assert_eq!(
        order(&fixture, &ids),
        [roadmap.id, notes.id, budget.id],
        "block ids are UUIDv7, so the greatest is the newest"
    );
    assert!(
        fixture
            .test
            .take_block_commands()
            .iter()
            .all(|(_, command)| !matches!(
                command,
                BlockCommand::Reorder { .. } | BlockCommand::Move { .. }
            )),
        "sorting changes only the view: the folder's own order is left as it was"
    );

    fixture.open_menu(folder);
    fixture.click_item("View");
    fixture.click_item("Block order");
    assert_eq!(
        order(&fixture, &ids),
        ids,
        "and the folder's order comes back"
    );
    fixture.lift(roadmap.id);
    let above_budget = across(fixture.row(budget.id), 0.1);
    assert_eq!(
        fixture.carry(roadmap.id, PLAIN, above_budget),
        Some(true),
        "with it, rows reorder again"
    );
}
