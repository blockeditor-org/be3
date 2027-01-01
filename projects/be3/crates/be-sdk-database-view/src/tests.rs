use std::cell::Cell;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::rc::Rc;

use be_sdk_beui::be_block_content::Edit;
use be_sdk_beui::be_sdk_ui::BlockLabel;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::Root;
use be_sdk_beui::testing::Host;
use be_sdk_beui::{BeuiRoot, Editor};
use be_sdk_database::DatabaseBlockPickRequest;
use be_sdk_test::BeuiTest;
use be_sdk_test::prelude::*;
use be_type_database::database::{
    Database, DatabaseColor, DatabaseContent, DatabaseValue, Made, RowRef,
};
use be_type_database::database_schema::{
    DatabaseField, DatabaseFieldType, HoldsFields, SchemaField,
};
use be_type_database::database_view::{DatabaseView, DatabaseViewKind, SortDirection, Wanted};
use uuid::Uuid;

use crate::grid::Grid;
use crate::sort::{BlockLabels, sort_value};
use crate::table::{TableView, value_block_filter};

mod an_edit_costs_what_it_touches_whatever_the_number_of_rows;
mod block_values_sort_by_resolved_label_then_reference;
mod new_values_sort_by_their_typed_order;
mod value_picker_filter_is_exact;

struct TableRoot;

be_sdk_test::test_editor!(TableRoot);

#[component]
impl BeuiRoot for TableRoot {
    #[component]
    fn View(editor: Editor) -> Root {
        view! {
            <Root>
                <Grid data={TableView::of_table(editor)} />
            </Root>
        }
    }
}

const TABLE: Uuid = Uuid::from_u128(0xdb_1002);

/// A table shown by its own view, with these fields, and their ids.
fn table(fields: &[(&str, DatabaseFieldType)]) -> (BeuiTest<TableRoot>, TableView, Vec<Uuid>) {
    let mut content = DatabaseContent::default();
    let mut add = |(name, kind): &(&str, DatabaseFieldType)| {
        let (id, edit) = Database::add_field(*name, *kind);
        content.apply(&edit);
        id
    };
    let ids = fields.iter().map(&mut add).collect();
    let host = Host::default();
    host.set_editable(true);
    let owner = be_sdk_beui::testing::open(&host, TABLE);
    let editor = *owner;
    let held = Rc::new(Cell::new(None));
    let keep = Rc::clone(&held);
    let mut harness = BeuiTest::with_view(owner, move || {
        let data = TableView::of_table(editor);
        keep.set(Some(data));
        view! {
            <Root>
                <Grid data={data} />
            </Root>
        }
    });
    harness.hold(None, content);
    harness.run();
    let data = held.get().expect("the view was built");
    (harness, data, ids)
}

fn order(
    a: &DatabaseValue,
    b: &DatabaseValue,
    field: &DatabaseField,
    labels: &BlockLabels,
) -> Ordering {
    sort_value(a, field, labels).cmp(&sort_value(b, field, labels))
}

fn field(field_type: DatabaseFieldType) -> DatabaseField {
    DatabaseField {
        id: Uuid::new_v4(),
        inverse: None,
        name: "Field".into(),
        field_type,
        enum_options: Vec::new(),
        number_options: Default::default(),
        block_type: None,
        relation_options: Default::default(),
        default: None,
        misread: None,
    }
}
