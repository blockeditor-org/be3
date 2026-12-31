//! The tables of the scene (`scene.rs`): one block of a team's tasks, which has a field of each
//! type and with each setting, a cell of each value, cells and settings of a field that is gone and
//! so many rows that they are saved in parts; one of the people those link to, who link back; and
//! views with each filter, each setting of a column and of each kind.
//!
//! As the rest of the scene, they are what old data looks like: add to them, never edit them.

use be_block_content::BlockContent as _;
use be_block_content::be_block_model::{BlockRef, Document, List, ObjectId};
use be_type_database::database::{
    CellValue, DatabaseColor, DatabaseRow, DatabaseValue, Made, RowRef,
};
use be_type_database::database_schema::{
    ChoiceColor, ChoiceIcon, DatabaseFieldType, DatabaseNumberScale, EnumOption, FieldDefault,
    SchemaField,
};
use be_type_database::database_view::{
    ColumnRef, ColumnWidth, DatabaseViewKind, DatabaseViewSort, FilterCondition, FilterValue,
    SortDirection, ViewFilter, Wanted,
};
use be_type_database::{Database, DatabaseContent, DatabaseView};
use be_type_text::TextContent;
use uuid::Uuid;

pub const TABLES: &str = "Tables";
/// What is on the page of the first task.
pub const PAGE: &str = "Ask the printer first.\n";
/// The kinds of the views that are blocks of their own. The tasks' own is a spreadsheet.
pub const VIEWS: [DatabaseViewKind; 4] = [
    DatabaseViewKind::Kanban,
    DatabaseViewKind::Scatter,
    DatabaseViewKind::List,
    DatabaseViewKind::Calendar,
];

/// The blocks the tables name.
#[derive(Clone, Copy)]
pub struct Named {
    pub people: Uuid,
    pub tasks: Uuid,
    pub page: Uuid,
    /// A text a cell links to.
    pub text: Uuid,
}

const PERSON: Uuid = Uuid::from_u128(0x10);
const RATE: Uuid = Uuid::from_u128(0x11);
const REVIEWS: Uuid = Uuid::from_u128(0x12);
const ADA: Uuid = Uuid::from_u128(0x20);
const GRACE: Uuid = Uuid::from_u128(0x21);

const NUMBER: Uuid = Uuid::from_u128(0x30);
pub const TASK: Uuid = Uuid::from_u128(0x31);
pub const COST: Uuid = Uuid::from_u128(0x32);
const STATUS: Uuid = Uuid::from_u128(0x33);
const NOTES: Uuid = Uuid::from_u128(0x34);
const URGENT: Uuid = Uuid::from_u128(0x35);
const MARK: Uuid = Uuid::from_u128(0x36);
const DUE: Uuid = Uuid::from_u128(0x37);
const MEETING: Uuid = Uuid::from_u128(0x38);
const WHO: Uuid = Uuid::from_u128(0x39);
const LEAD: Uuid = Uuid::from_u128(0x3a);
/// A field someone removed as others went on with it.
const GONE: Uuid = Uuid::from_u128(0x3b);

const FIRST: Uuid = Uuid::from_u128(0x40);
pub const SECOND: Uuid = Uuid::from_u128(0x41);
pub const THIRD: Uuid = Uuid::from_u128(0x42);
/// A row that was there and was removed.
const REMOVED: Uuid = Uuid::from_u128(0x43);

/// The rows after those, enough that the list of them is saved in parts.
const MANY: u128 = 1000;

const MAKER: Uuid = Uuid::from_u128(0x50);

fn listed<T>(items: impl IntoIterator<Item = (Uuid, T)>) -> List<T> {
    let items = items.into_iter();
    List::with_ids(items.map(|(id, item)| (ObjectId::from_uuid(id), item)))
}

/// `items` under ids that follow `first`.
fn numbered<T>(first: u128, items: impl IntoIterator<Item = T>) -> List<T> {
    listed((first..).map(Uuid::from_u128).zip(items))
}

fn string(value: &str) -> DatabaseValue {
    DatabaseValue::String(value.to_owned())
}

fn made(at: i64, by: Option<Uuid>) -> Option<Made> {
    Some(Made {
        at,
        by,
        ..Made::default()
    })
}

fn row(cells: impl IntoIterator<Item = (Uuid, CellValue)>, made: Option<Made>) -> DatabaseRow {
    let (values, links) = be_type_database::database::stored(cells);
    DatabaseRow {
        values,
        links,
        made,
        ..DatabaseRow::default()
    }
}

/// Whom the tasks link to and who link to one each, a table with the settings a new one has.
pub fn people(named: Named) -> Database {
    let field = |name: &str, field_type| SchemaField {
        name: name.to_owned(),
        field_type,
        ..SchemaField::default()
    };
    let person = |name: &str, rate: f64| {
        let cells = [(PERSON, string(name)), (RATE, DatabaseValue::Number(rate))];
        let reviews = CellValue::Links(vec![RowRef {
            database: named.tasks,
            row: FIRST,
        }]);
        let cells = cells.map(|(field, value)| (field, value.into()));
        row(cells.into_iter().chain([(REVIEWS, reviews)]), None)
    };
    let reviews = SchemaField {
        links_to: Some(BlockRef(named.tasks)),
        inverse: "Reviewers".to_owned(),
        ..field("Reviews", DatabaseFieldType::Relation)
    };
    Database {
        rows: listed([(ADA, person("Ada", 80.0)), (GRACE, person("Grace", 92.5))]),
        fields: listed([
            (PERSON, field("Name", DatabaseFieldType::String)),
            (RATE, field("Rate", DatabaseFieldType::Number)),
            (REVIEWS, reviews),
        ]),
        ..Database::default()
    }
}

/// An option for each icon, in turn of each colour.
fn options() -> impl Iterator<Item = EnumOption> {
    let colors = ChoiceColor::ALL.into_iter().cycle();
    let options = ChoiceIcon::ALL.into_iter().zip(colors);
    options.map(|(icon, color)| EnumOption {
        name: icon.name().to_owned(),
        color,
        closed: matches!(icon, ChoiceIcon::Done | ChoiceIcon::Canceled),
        icon,
        misread: None,
    })
}

/// The option with the `at`th icon.
fn option(at: u128) -> Uuid {
    Uuid::from_u128(0x100 + at)
}

fn fields(named: Named) -> List<SchemaField> {
    let field = |name: &str, field_type, default: Option<DatabaseValue>| SchemaField {
        name: name.to_owned(),
        field_type,
        default: default.map(FieldDefault::Value),
        ..SchemaField::default()
    };
    listed([
        // Before the one that names a row (`Database::title`).
        (NUMBER, field("No.", DatabaseFieldType::String, None)),
        (
            TASK,
            field("Task", DatabaseFieldType::String, Some(string("New"))),
        ),
        (
            COST,
            SchemaField {
                minimum: Some(0.5),
                maximum: Some(10_000.0),
                step: Some(1.25),
                scale: DatabaseNumberScale::Logarithmic,
                ..field(
                    "Cost",
                    DatabaseFieldType::Number,
                    Some(DatabaseValue::Number(1.0)),
                )
            },
        ),
        (
            STATUS,
            SchemaField {
                enum_options: numbered(0x100, options()),
                ..field(
                    "Status",
                    DatabaseFieldType::Enum,
                    Some(DatabaseValue::Enum(option(2))),
                )
            },
        ),
        (
            NOTES,
            SchemaField {
                block_type: Some(TextContent::CONTENT_TYPE),
                ..field(
                    "Notes",
                    DatabaseFieldType::Block,
                    Some(DatabaseValue::Block(named.text)),
                )
            },
        ),
        (
            URGENT,
            field(
                "Urgent",
                DatabaseFieldType::Boolean,
                Some(DatabaseValue::Boolean(false)),
            ),
        ),
        (MARK, field("Mark", DatabaseFieldType::Color, None)),
        (DUE, field("Due", DatabaseFieldType::Date, None)),
        (
            MEETING,
            field("Meeting", DatabaseFieldType::LocalDateTime, None),
        ),
        (
            WHO,
            SchemaField {
                links_to: Some(BlockRef(named.people)),
                multiple: true,
                inverse: "Tasks".to_owned(),
                ..field("Who", DatabaseFieldType::Relation, None)
            },
        ),
        (
            LEAD,
            SchemaField {
                links_to: Some(BlockRef(named.people)),
                ..field("Lead", DatabaseFieldType::Relation, None)
            },
        ),
    ])
}

fn rows(named: Named) -> List<DatabaseRow> {
    let people = |row| RowRef {
        database: named.people,
        row,
    };
    let values = [
        (NUMBER, string("1")),
        (TASK, string("Print the \"héllo\" posters, 世界")),
        (COST, DatabaseValue::Number(1234.5)),
        (STATUS, DatabaseValue::Enum(option(3))),
        (NOTES, DatabaseValue::Block(named.text)),
        (URGENT, DatabaseValue::Boolean(true)),
        (
            MARK,
            DatabaseValue::Color(DatabaseColor {
                red: 1,
                green: 2,
                blue: 253,
                alpha: 128,
            }),
        ),
        (DUE, DatabaseValue::Date(20_818)),
        (MEETING, DatabaseValue::LocalDateTime(29_978_430)),
        (GONE, string("Left behind")),
    ];
    let links = [
        (WHO, CellValue::Links(vec![people(ADA), people(GRACE)])),
        (LEAD, CellValue::Links(vec![people(GRACE)])),
    ];
    let filled = values.map(|(field, value)| (field, CellValue::Value(value)));
    let first = DatabaseRow {
        page: Some(BlockRef(named.page)),
        ..row(
            filled.into_iter().chain(links),
            made(1_798_675_200_123, Some(MAKER)),
        )
    };
    let second = [(TASK, string("")), (COST, DatabaseValue::Number(-0.25))];
    let second = second.map(|(field, value)| (field, value.into()));
    let many = (1..=MANY).map(|at| {
        let cells = [
            (TASK, string(&format!("Put up poster {at}"))),
            (STATUS, DatabaseValue::Enum(option(at % 13))),
        ];
        let cells = cells.map(|(field, value)| (field, value.into()));
        (Uuid::from_u128(0x1000 + at), row(cells, None))
    });
    let first = [
        (FIRST, first),
        (SECOND, row(second, made(-1, None))),
        (THIRD, DatabaseRow::default()),
    ];
    listed(first.into_iter().chain(many))
}

/// How `kind` shows the tasks: `table`, or none where it is the table's own.
fn shown(kind: DatabaseViewKind, table: Option<Uuid>, named: Named) -> DatabaseView {
    let field = |field| Some(ColumnRef::Field(field));
    let gone = ColumnRef::Field(GONE);
    let inverse = ColumnRef::inverse(named.people, REVIEWS);
    let hidden = [ColumnRef::Field(MARK), inverse, gone];
    let widths = [
        (ColumnRef::Field(TASK), 240.5),
        (inverse, 80.0),
        (gone, 60.0),
    ];
    let sorts = [
        (field(DUE), SortDirection::Descending),
        (Some(inverse), SortDirection::Descending),
        (field(GONE), SortDirection::Ascending),
        (field(TASK), SortDirection::Ascending),
    ];
    let value = Wanted::Value;
    let person = Wanted::Row(RowRef {
        database: named.people,
        row: ADA,
    });
    let number = value(DatabaseValue::Number(1234.5));
    let date = value(DatabaseValue::Date(20_818));
    let block = value(DatabaseValue::Block(named.text));
    let filters = [
        (TASK, FilterCondition::IsSet, vec![]),
        (MARK, FilterCondition::IsEmpty, vec![]),
        (
            TASK,
            FilterCondition::Contains,
            vec![value(string("print"))],
        ),
        (
            STATUS,
            FilterCondition::AnyOf,
            vec![
                value(DatabaseValue::Enum(option(2))),
                value(DatabaseValue::Enum(option(3))),
            ],
        ),
        (WHO, FilterCondition::NoneOf, vec![person.clone()]),
        (STATUS, FilterCondition::IsOpen, vec![]),
        (STATUS, FilterCondition::IsClosed, vec![]),
        (COST, FilterCondition::AnyOf, vec![number]),
        (DUE, FilterCondition::NoneOf, vec![date]),
        (NOTES, FilterCondition::AnyOf, vec![block]),
        (GONE, FilterCondition::IsSet, vec![]),
    ];
    let filters =
        filters.map(|(field, condition, wanted)| (ColumnRef::Field(field), condition, wanted));
    let linked = (inverse, FilterCondition::AnyOf, vec![person]);
    let filters = filters.into_iter().chain([linked]).zip(1u128..);
    DatabaseView {
        database: table.map(BlockRef),
        sorts: numbered(
            0x200,
            sorts.map(|(column, direction)| DatabaseViewSort {
                column,
                direction,
                misread: None,
            }),
        ),
        kind,
        group_by: match kind {
            DatabaseViewKind::List => Some(inverse),
            _ => field(STATUS),
        },
        scatter_x: field(COST),
        scatter_y: field(DUE),
        filters: numbered(
            0x300,
            filters.map(|((column, condition, wanted), at)| ViewFilter {
                column: Some(column),
                condition,
                values: numbered(0x300 + at * 0x10, wanted.into_iter().map(FilterValue::from)),
                misread: None,
            }),
        ),
        hidden: hidden
            .map(|column| (column.id(), column))
            .into_iter()
            .collect(),
        widths: widths
            .map(|(column, width)| {
                let held = ColumnWidth {
                    column,
                    width,
                    rest: Default::default(),
                };
                (column.id(), held)
            })
            .into_iter()
            .collect(),
        list_shows_empty_groups: true,
        calendar_start: field(DUE),
        calendar_end: field(MEETING),
    }
}

/// The tasks.
pub fn tasks(named: Named) -> Database {
    Database {
        prefix: "TASK".to_owned(),
        rows: rows(named),
        fields: fields(named),
        title: Some(TASK),
        ..Database::viewed(shown(DatabaseViewKind::Spreadsheet, None, named))
    }
}

/// The tasks as they are saved, once a row was removed from them.
pub(crate) fn saved_tasks(named: Named) -> DatabaseContent {
    let mut table = tasks(named);
    let rows = table.rows.iter().map(|row| (row.id, row.value.clone()));
    let removed = (ObjectId::from_uuid(REMOVED), DatabaseRow::default());
    table.rows = List::with_ids(rows.chain([removed]));
    let mut saved = Document::new(&table);
    saved.apply(&Database::remove_row(ObjectId::from_uuid(REMOVED)));
    saved
}

/// A view of the tasks that is a block of its own.
pub fn view(kind: DatabaseViewKind, named: Named) -> DatabaseView {
    shown(kind, Some(named.tasks), named)
}
