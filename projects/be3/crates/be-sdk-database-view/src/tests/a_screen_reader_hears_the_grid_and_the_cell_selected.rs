use super::*;

#[test]
fn a_screen_reader_hears_the_grid_and_the_cell_selected() {
    let kinds = [
        ("Name", DatabaseFieldType::String),
        ("Done", DatabaseFieldType::Boolean),
    ];
    let (mut harness, fields) = table(&kinds);
    fill(&mut harness, &fields, &[&["a", "true"], &["b", ""]]);
    harness.click(cell(0, fields[0]));
    harness.key(Key::ArrowRight, Modifiers::SHIFT);
    harness.run();
    let tree = harness.tree();
    for said in [
        "Grid \"Table\" focused",
        "ColumnHeader \"Done\"",
        "RowHeader \"1\"",
        "GridCell \"a\" selected",
        "GridCell \"Checked\" selected",
        "GridCell \"Not checked\"",
        "GridCell \"Blank\"",
    ] {
        assert!(tree.text().contains(said), "{said} in\n{}", tree.text());
    }
}
