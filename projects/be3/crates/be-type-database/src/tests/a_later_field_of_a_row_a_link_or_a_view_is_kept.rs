use be_block_model::{BlockRef, Document, List, Map, Model};
use be_wasm_schema::Schema;

use super::*;
use crate::database::{RowLink, RowRef};
use crate::database_schema::ChoiceColor;
use crate::database_view::{
    ColumnRef, ColumnWidth, DatabaseViewKind, DatabaseViewSort, ViewFilter,
};
use crate::style::{CellAlign, NumberFormat};

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct LaterDatabase {
    prefix: String,
    rows: List<LaterRow>,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct LaterRow {
    values: Map<Uuid, DatabaseValue>,
    links: Map<RowLink, LaterLinked>,
    page: Option<BlockRef>,
    made: Option<LaterMade>,
    bold: Map<Uuid, bool>,
    italic: Map<Uuid, bool>,
    align: Map<Uuid, CellAlign>,
    color: Map<Uuid, Option<ChoiceColor>>,
    highlight: Map<Uuid, Option<ChoiceColor>>,
    number: Map<Uuid, NumberFormat>,
    height: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
struct LaterLinked {
    note: String,
}

#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
struct LaterMade {
    at: i64,
    by: Option<Uuid>,
    from: String,
}

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
struct LaterView {
    database: Option<BlockRef>,
    sorts: List<DatabaseViewSort>,
    kind: DatabaseViewKind,
    group_by: Option<ColumnRef>,
    scatter_x: Option<ColumnRef>,
    scatter_y: Option<ColumnRef>,
    filters: List<ViewFilter>,
    hidden: Map<Uuid, ColumnRef>,
    widths: Map<Uuid, ColumnWidth>,
    list_shows_empty_groups: bool,
    calendar_start: Option<ColumnRef>,
    calendar_end: Option<ColumnRef>,
    frozen: Map<Uuid, u32>,
}

/// This build edits what a later one saved, a link moved to a copy of the database it names among
/// it, and saves all of it again.
#[test]
fn a_later_field_of_a_row_a_link_or_a_view_is_kept() {
    let [field, name, old, copy, row] = [(); 5].map(|()| Uuid::new_v4());
    let link = |database| RowLink {
        field,
        target: RowRef { database, row },
    };
    let linked = LaterLinked {
        note: "since May".into(),
    };
    let made = LaterMade {
        at: 1,
        by: Some(Uuid::new_v4()),
        from: "an import".into(),
    };
    let later = Document::new(&LaterDatabase {
        rows: [LaterRow {
            links: [(link(old), linked.clone())].into_iter().collect(),
            made: Some(made.clone()),
            height: Some(40),
            ..LaterRow::default()
        }]
        .into_iter()
        .collect(),
        ..LaterDatabase::default()
    });
    let mut held = DatabaseContent::from_bytes(&later.to_bytes()).expect("it reads");
    let text = CellValue::Value(DatabaseValue::String("Ada".into()));
    held.apply(&Database::set_cell(
        &held,
        Made::default(),
        0,
        name,
        Some(text),
    ));
    let moved = ChildChange::Replace { old, new: copy };
    held.apply(&Database::child_edit(&held, moved, 0).expect("it takes a copy"));
    let saved = Document::<LaterDatabase>::from_bytes(&held.to_bytes()).expect("it reads");
    let row = &saved.root().rows[0];
    assert_eq!(row.values.len(), 1);
    assert_eq!(row.made.as_ref(), Some(&made));
    assert_eq!(row.height, Some(40));
    assert_eq!(row.links, [(link(copy), linked)].into_iter().collect());

    let frozen: Map<_, _> = [(name, 240)].into_iter().collect();
    let later = Document::new(&LaterView {
        frozen: frozen.clone(),
        ..LaterView::default()
    });
    let mut held = DatabaseViewContent::from_bytes(&later.to_bytes()).expect("it reads");
    held.apply(&DatabaseView::set_kind(
        ObjectId::ROOT,
        DatabaseViewKind::Calendar,
    ));
    let saved = Document::<LaterView>::from_bytes(&held.to_bytes()).expect("it reads");
    assert_eq!(saved.root().kind, DatabaseViewKind::Calendar);
    assert_eq!(saved.root().frozen, frozen);
}
