use be_block_model::{BlockRef, Document, List, Misread, Model};

use super::*;
use crate::database::DatabaseRow;
use crate::database_schema::ChoiceColor;
use crate::database_schema::FieldDefault;
use crate::formula::Formula;
use crate::style::{CellAlign, NumberFormat};

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct NotedDatabase {
    prefix: String,
    rows: List<DatabaseRow>,
    fields: List<NotedField>,
}

/// As `SchemaField`, with two more: one that says only what they are for, and one that says
/// what is in them.
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct NotedField {
    name: String,
    field_type: DatabaseFieldType,
    enum_options: List<EnumOption>,
    minimum: Option<f64>,
    maximum: Option<f64>,
    step: Option<f64>,
    scale: DatabaseNumberScale,
    block_type: Option<Uuid>,
    links_to: Option<BlockRef>,
    multiple: bool,
    inverse: String,
    default: Option<FieldDefault>,
    bold: bool,
    italic: bool,
    align: CellAlign,
    color: Option<ChoiceColor>,
    highlight: Option<ChoiceColor>,
    number: NumberFormat,
    #[schema(critical)]
    formula: Option<Formula>,
    note: Option<String>,
    #[schema(critical)]
    query: Option<String>,
}

/// A field with a note is changed as any other, and has its note still. One with a query is
/// locked with its cells, and the field beside it is not.
#[test]
fn what_a_later_build_adds_to_a_field_locks_it_only_if_it_must() {
    let field = |name: &str, note: Option<&str>, query: Option<&str>| NotedField {
        name: name.to_owned(),
        note: note.map(str::to_owned),
        query: query.map(str::to_owned),
        ..NotedField::default()
    };
    let later = Document::new(&NotedDatabase {
        fields: [
            field("Noted", Some("net"), None),
            field("Looked up", None, Some("all")),
        ]
        .into_iter()
        .collect(),
        ..NotedDatabase::default()
    });
    let mut held = DatabaseContent::from_bytes(&later.to_bytes()).expect("it reads");
    let [noted, looked_up] = &held.root().fields()[..] else {
        panic!("two fields were made")
    };
    let row = DatabaseRow::default();
    assert_eq!((noted.misread, noted.locks(&row)), (None, false));
    assert_eq!(
        (looked_up.misread, looked_up.locks(&row)),
        (Some(Misread::Newer), true)
    );

    held.apply(&SchemaField::rename(noted.id, "Price"));
    let saved = Document::<NotedDatabase>::from_bytes(&held.to_bytes()).expect("it reads");
    let fields = saved.root().fields;
    let fields: Vec<_> = fields.iter().map(|field| (**field).clone()).collect();
    assert_eq!(
        fields,
        [
            field("Price", Some("net"), None),
            field("Looked up", None, Some("all"))
        ]
    );
}
