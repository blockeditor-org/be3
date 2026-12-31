use be_block_model::{BlockRef, Document, List, Misread, Model};

use super::*;
use crate::database::DatabaseRow;
use crate::database_schema::FieldDefault;

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct StyledDatabase {
    prefix: String,
    rows: List<DatabaseRow>,
    fields: List<StyledField>,
}

/// As `SchemaField`, with two more: one that changes only how the cells look, and one that says
/// what is in them.
#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct StyledField {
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
    style: Option<String>,
    #[schema(critical)]
    formula: Option<String>,
}

/// A field with a style is changed as any other, and has its style still. One with a formula is
/// locked with its cells, and the field beside it is not.
#[test]
fn what_a_later_build_adds_to_a_field_locks_it_only_if_it_must() {
    let field = |name: &str, style: Option<&str>, formula: Option<&str>| StyledField {
        name: name.to_owned(),
        style: style.map(str::to_owned),
        formula: formula.map(str::to_owned),
        ..StyledField::default()
    };
    let later = Document::new(&StyledDatabase {
        fields: [
            field("Styled", Some("bold"), None),
            field("Worked out", None, Some("1 + 1")),
        ]
        .into_iter()
        .collect(),
        ..StyledDatabase::default()
    });
    let mut held = DatabaseContent::from_bytes(&later.to_bytes()).expect("it reads");
    let [styled, formula] = &held.root().fields()[..] else {
        panic!("two fields were made")
    };
    let row = DatabaseRow::default();
    assert_eq!((styled.misread, styled.locks(&row)), (None, false));
    assert_eq!(
        (formula.misread, formula.locks(&row)),
        (Some(Misread::Newer), true)
    );

    held.apply(&SchemaField::rename(styled.id, "Bold"));
    let saved = Document::<StyledDatabase>::from_bytes(&held.to_bytes()).expect("it reads");
    let fields = saved.root().fields;
    let fields: Vec<_> = fields.iter().map(|field| (**field).clone()).collect();
    assert_eq!(
        fields,
        [
            field("Bold", Some("bold"), None),
            field("Worked out", None, Some("1 + 1"))
        ]
    );
}
