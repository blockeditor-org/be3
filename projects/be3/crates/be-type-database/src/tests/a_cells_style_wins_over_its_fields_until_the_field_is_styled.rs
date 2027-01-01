use super::*;
use crate::style::StylePart;

/// A cell says only what differs from its field, and nothing of what is set on the field after it.
#[test]
fn a_cells_style_wins_over_its_fields_until_the_field_is_styled() {
    let (name, add_name) = Database::add_field("Name", DatabaseFieldType::String);
    let row = |name_is: &str| {
        let text = DatabaseValue::String(name_is.into());
        Database::add_row(Made::default(), [(name, text)])
    };
    let ((first, add_first), (second, add_second)) = (row("first"), row("second"));
    let mut table = edited(
        &DatabaseContent::default(),
        [
            add_name,
            add_first,
            add_second,
            SchemaField::set_style(name, &StylePart::Bold(true)),
        ],
    );
    let restyle = |table: &mut DatabaseContent, row: ObjectId, part: StylePart| {
        let root = table.root();
        let held = root.rows.get(row).unwrap();
        table.apply(&held.set_style(row, &root.fields()[0], [part]));
    };
    let bold = |table: &DatabaseContent| {
        let root = table.root();
        [first, second].map(|row| root.rows.get(row).unwrap().style(&root.fields()[0]).bold)
    };
    let says = |table: &DatabaseContent, row| {
        let root = table.root();
        let held = root.rows.get(row).unwrap();
        held.bold.len() + held.italic.len()
    };

    restyle(&mut table, second, StylePart::Bold(false));
    restyle(&mut table, second, StylePart::Italic(true));
    assert_eq!(bold(&table), [true, false]);
    assert_eq!((says(&table, first), says(&table, second)), (0, 2));

    table.apply(&Database::style_field(&table, name, &StylePart::Bold(true)));
    assert_eq!(bold(&table), [true, true]);
    assert_eq!(says(&table, second), 1, "it is italic still");

    restyle(&mut table, second, StylePart::Bold(false));
    restyle(&mut table, second, StylePart::Bold(true));
    assert_eq!(says(&table, second), 1, "the field says it is bold");
}
