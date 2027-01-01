use super::*;

#[test]
fn keys_set_the_weight_of_the_cells_or_of_the_column_selected() {
    let (mut harness, fields) = words(&[&["a", "b"], &["c", "d"]]);
    let bold = |harness: &BeuiTest<TableRoot>| {
        let of = |line: usize| [fields[0], fields[1]].map(|field| style(harness, line, field).bold);
        [of(0), of(1)]
    };
    harness.click(cell(0, fields[0]));
    harness.key(Key::ArrowRight, Modifiers::SHIFT);
    harness.key(Key::B, Modifiers::CTRL);
    harness.run();
    assert_eq!(bold(&harness), [[true, true], [false, false]]);

    // The first cell of the column is bold, so none is then. Its cells go by what is set on it last,
    // and so do those of a row made later.
    harness.click(cell(1, fields[0]));
    harness.key(Key::Space, Modifiers::CTRL);
    harness.key(Key::I, Modifiers::CTRL);
    harness.key(Key::B, Modifiers::CTRL);
    harness.run();
    assert_eq!(bold(&harness), [[false, true], [false, false]]);
    let field = &harness.content::<DatabaseContent>(None).root().fields()[0];
    assert!(field.style.italic && !field.style.bold);
    undo(&mut harness);
    assert_eq!(bold(&harness), [[true, true], [false, false]]);
}
