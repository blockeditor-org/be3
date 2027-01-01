use super::*;
use be_sdk_beui::be_block_content::ObjectId;
use be_sdk_beui::beui::Input;
use be_sdk_beui::beui::clipboard::ClipItem;

/// Rows of a table that link to each other, whose links show at both ends: a cell of the far end
/// keeps no text, as what it shows is worked out from the rows that link there.
#[test]
fn a_link_from_another_row_is_kept_whatever_is_typed_over_it() {
    let (mut harness, fields) = table(&[
        ("Name", DatabaseFieldType::String),
        ("Blocks", DatabaseFieldType::Relation),
    ]);
    let [name, blocks] = fields[..] else {
        unreachable!("two fields were made")
    };
    let mut edit = SchemaField::set_links_to(blocks, Some(TABLE));
    edit.0.extend(SchemaField::set_multiple(blocks, true).0);
    edit.0
        .extend(SchemaField::set_inverse(blocks, "Blocked by").0);
    harness.edit::<DatabaseContent>(None, &edit);
    fill(&mut harness, &[name], &[&["one"], &["two"]]);
    let rows = harness.content::<DatabaseContent>(None);
    let rows = rows.ids(ObjectId::ROOT, Database::ROWS);
    let rows: Vec<Uuid> = rows.iter().map(|row| row.as_uuid()).collect();
    let link = |row: Uuid| RowRef {
        database: TABLE,
        row,
    };
    let linked = Database::link(ObjectId::from_uuid(rows[0]), blocks, link(rows[1]));
    harness.edit::<DatabaseContent>(None, &linked);
    harness.run();
    let links = |harness: &BeuiTest<TableRoot>| {
        let held = harness.content::<DatabaseContent>(None).root();
        let links = held.rows.iter().map(|row| row.links_of(blocks));
        links.collect::<Vec<Vec<RowRef>>>()
    };
    let before = vec![vec![link(rows[1])], Vec::new()];
    assert_eq!(links(&harness), before);

    // The far end is the column past the table's own.
    harness.click(cell(1, blocks));
    harness.key(Key::ArrowRight, Modifiers::NONE);
    assert_eq!(copied_text(&mut harness), ["one"]);
    harness.type_text("nobody");
    harness.key(Key::Enter, Modifiers::NONE);
    harness.run();
    assert_eq!(links(&harness), before, "typed");
    harness.key(Key::ArrowUp, Modifiers::NONE);
    let text = ClipItem::text("nobody\nnobody\nnobody");
    harness.step(vec![Input::Paste(text)]);
    harness.run();
    assert_eq!(links(&harness), before, "pasted, also over a blank line");

    harness.click(cell(0, blocks));
    harness.key(Key::ArrowDown, Modifiers::NONE);
    harness.key(Key::ArrowRight, Modifiers::NONE);
    harness.key(Key::Delete, Modifiers::NONE);
    harness.run();
    assert_eq!(links(&harness), [Vec::new(), Vec::new()], "cleared alone");
    undo(&mut harness);
    assert_eq!(links(&harness), before);
}
