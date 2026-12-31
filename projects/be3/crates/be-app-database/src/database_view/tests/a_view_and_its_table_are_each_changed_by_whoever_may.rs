use be_sdk_beui::be_block_content::BlockContent;
use be_sdk_beui::beui::Modifiers;
use be_sdk_beui::{AccessLevel, BlockInfo, BlockParent};

use super::*;

/// The view, a list of a table with one row, as somebody opens it who may edit it or only see it, and
/// the table likewise.
fn opened(view: AccessLevel, table: AccessLevel) -> (BeuiTest<DatabaseViewRoot>, Uuid) {
    let [view_id, table_id] = [1, 2].map(Uuid::from_u128);
    let host = Host::default();
    host.set_editable(view.can_edit());
    let owner = be_sdk_beui::testing::open(&host, view_id);
    let mut harness = BeuiTest::<DatabaseViewRoot>::new(owner);
    harness.set_size(Vec2::new(1600.0, 900.0));
    let mut info = BlockInfo::new(table_id, DatabaseContent::CONTENT_TYPE, BlockParent::Root);
    info.access = table;
    harness.store().add_block(info);

    let (name, add_name) = Database::add_field("Name", DatabaseFieldType::String);
    let titled = DatabaseValue::String("Ship it".into());
    let mut held = DatabaseContent::default();
    held.apply(&add_name);
    let row = ObjectId::from_uuid(Uuid::from_u128(ROWS));
    let blank = DatabaseRow::default();
    held.apply(
        &Database::ROWS
            .insert_as(row, ObjectId::ROOT, Anchor::End, &blank)
            .into(),
    );
    held.apply(&blank.set_cell(row, name, Some(titled.into()), Made::default()));
    harness.hold(Some(table_id), held);
    let mut shown = DatabaseView::of(table_id);
    shown.kind = DatabaseViewKind::List;
    harness.hold(None, DatabaseViewContent::new(&shown));
    harness.run();
    (harness, table_id)
}

/// The rows, the fields and the prefix are the table's, and go by who may edit that; the kind, the
/// filters and the order are the view's.
#[test]
fn a_view_and_its_table_are_each_changed_by_whoever_may() {
    for (view, table, painting) in [
        (
            AccessLevel::Edit,
            AccessLevel::View,
            "a_view_of_a_table_that_may_only_be_seen",
        ),
        (
            AccessLevel::View,
            AccessLevel::Edit,
            "a_view_that_may_only_be_seen_of_a_table_to_edit",
        ),
    ] {
        let (mut harness, table_id) = opened(view, table);
        harness.click("database-view.display");
        harness.run();
        harness.click("database-view.prefix");
        harness.run();
        harness.type_text("be");
        harness.run();
        harness.click("database-view.empty-groups");
        harness.run();
        harness.click("database-view.kind.Table");
        harness.run();
        harness.click("database-view.columns");
        harness.run();
        harness.click("database-schema.add-field");
        harness.run();
        harness.click("database-view.display");
        harness.run();
        harness.snapshot(painting);
        harness.key(Key::Escape, Modifiers::NONE);
        harness.run();
        harness.click("database-view.new");
        harness.run();

        let held = harness.content::<DatabaseContent>(Some(table_id)).root();
        let changed = (held.rows.len(), held.fields.len(), held.prefix.as_str());
        let wanted = match table.can_edit() {
            true => (2, 2, "be"),
            false => (1, 1, ""),
        };
        assert_eq!(changed, wanted, "{painting}");
        let held = harness.content::<DatabaseViewContent>(None).root();
        let wanted = match view.can_edit() {
            true => (DatabaseViewKind::Spreadsheet, true),
            false => (DatabaseViewKind::List, false),
        };
        assert_eq!(
            (held.kind, held.list_shows_empty_groups),
            wanted,
            "{painting}"
        );
    }
}
