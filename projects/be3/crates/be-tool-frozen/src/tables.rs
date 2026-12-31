//! The tables of the scene (`scene.rs`): one block of a team's tasks, which has a field of each
//! type and with each setting, a cell of each value, formulas with each kind of piece, and styles;
//! one of the people those link to; and views with each filter and of each kind.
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
    ColumnRef, DatabaseViewKind, DatabaseViewSort, FilterCondition, FilterValue, SortDirection,
    ViewColumn, ViewFilter, Wanted,
};
use be_type_database::formula::{
    CellPlace, Formula, FormulaPiece, ReferredCell, ReferredColumn, ReferredRange, ReferredRows,
};
use be_type_database::style::{CellAlign, CellStyle, NumberFormat, NumberKind};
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
    pub page: Uuid,
    /// A text a cell links to.
    pub text: Uuid,
}

const PERSON: Uuid = Uuid::from_u128(0x10);
const RATE: Uuid = Uuid::from_u128(0x11);
const ADA: Uuid = Uuid::from_u128(0x20);
const GRACE: Uuid = Uuid::from_u128(0x21);

const NUMBER: Uuid = Uuid::from_u128(0x30);
const TASK: Uuid = Uuid::from_u128(0x31);
const COST: Uuid = Uuid::from_u128(0x32);
const STATUS: Uuid = Uuid::from_u128(0x33);
const NOTES: Uuid = Uuid::from_u128(0x34);
const URGENT: Uuid = Uuid::from_u128(0x35);
const MARK: Uuid = Uuid::from_u128(0x36);
const DUE: Uuid = Uuid::from_u128(0x37);
const MEETING: Uuid = Uuid::from_u128(0x38);
const WHO: Uuid = Uuid::from_u128(0x39);
const SHARE: Uuid = Uuid::from_u128(0x3a);

const FIRST: Uuid = Uuid::from_u128(0x40);
const SECOND: Uuid = Uuid::from_u128(0x41);
const THIRD: Uuid = Uuid::from_u128(0x42);
/// A row that was there and was removed.
const REMOVED: Uuid = Uuid::from_u128(0x43);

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

fn text(text: &str) -> FormulaPiece {
    FormulaPiece::Text(text.to_owned())
}

fn formula(pieces: impl IntoIterator<Item = FormulaPiece>) -> Formula {
    Formula {
        pieces: pieces.into_iter().collect(),
        ..Formula::default()
    }
}

fn place(field: Uuid, row: Uuid, field_moves: bool, row_moves: bool) -> CellPlace {
    CellPlace {
        field,
        row,
        field_moves,
        row_moves,
    }
}

fn column(table: Option<Uuid>, field: Uuid, rows: ReferredRows) -> FormulaPiece {
    FormulaPiece::Column(ReferredColumn {
        table: table.map(BlockRef),
        field,
        rows,
    })
}

fn number(kind: NumberKind, decimals: Option<u8>, grouped: bool) -> CellStyle {
    CellStyle {
        number: Some(NumberFormat {
            kind,
            decimals,
            grouped,
            ..NumberFormat::default()
        }),
        ..CellStyle::default()
    }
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

/// Whom the tasks link to, a table with the settings a new one has.
pub fn people() -> Database {
    let field = |name: &str, field_type| SchemaField {
        name: name.to_owned(),
        field_type,
        ..SchemaField::default()
    };
    let person = |name: &str, rate: f64| {
        let cells = [(PERSON, string(name)), (RATE, DatabaseValue::Number(rate))];
        row(cells.map(|(field, value)| (field, value.into())), None)
    };
    Database {
        rows: listed([(ADA, person("Ada", 80.0)), (GRACE, person("Grace", 92.5))]),
        fields: listed([
            (PERSON, field("Name", DatabaseFieldType::String)),
            (RATE, field("Rate", DatabaseFieldType::Number)),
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
        icon,
        closed: matches!(icon, ChoiceIcon::Done | ChoiceIcon::Canceled),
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
            SchemaField {
                style: CellStyle {
                    bold: Some(true),
                    italic: Some(false),
                    align: Some(CellAlign::Start),
                    color: Some(ChoiceColor::Blue),
                    background: Some(ChoiceColor::Yellow),
                    ..CellStyle::default()
                },
                ..field("Task", DatabaseFieldType::String, Some(string("New")))
            },
        ),
        (
            COST,
            SchemaField {
                minimum: Some(0.5),
                maximum: Some(10_000.0),
                step: Some(1.25),
                scale: DatabaseNumberScale::Logarithmic,
                style: number(NumberKind::Currency("EUR".to_owned()), Some(2), true),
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
        // Each of its cells has the field's formula, but for one with its own.
        (
            SHARE,
            SchemaField {
                formula: Some(formula([
                    column(None, COST, ReferredRows::This),
                    text("/SUM("),
                    column(None, COST, ReferredRows::All),
                    text(")"),
                ])),
                style: number(NumberKind::Percent, None, false),
                ..field("Share", DatabaseFieldType::Number, None)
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
    ];
    let links = CellValue::Links(vec![people(ADA), people(GRACE)]);
    let filled = values.map(|(field, value)| (field, CellValue::Value(value)));
    let first = DatabaseRow {
        page: Some(BlockRef(named.page)),
        styles: [
            (
                TASK,
                CellStyle {
                    bold: Some(false),
                    italic: Some(true),
                    align: Some(CellAlign::Center),
                    ..CellStyle::default()
                },
            ),
            (
                COST,
                CellStyle {
                    align: Some(CellAlign::End),
                    ..number(NumberKind::Plain, Some(0), false)
                },
            ),
        ]
        .into_iter()
        .collect(),
        ..row(
            filled.into_iter().chain([(WHO, links)]),
            made(1_798_675_200_123, Some(MAKER)),
        )
    };
    let rates = FormulaPiece::Range(ReferredRange {
        table: Some(BlockRef(named.people)),
        from: place(RATE, ADA, true, true),
        to: place(RATE, GRACE, false, false),
    });
    let above = FormulaPiece::Cell(ReferredCell {
        table: None,
        at: place(COST, FIRST, false, true),
    });
    let ada = FormulaPiece::Cell(ReferredCell {
        table: Some(BlockRef(named.people)),
        at: place(PERSON, ADA, true, false),
    });
    let own = FormulaPiece::Range(ReferredRange {
        table: None,
        from: place(NUMBER, FIRST, true, false),
        to: place(COST, SECOND, false, true),
    });
    let formulas = [
        // It names what the text of it looks like: neither is a reference.
        (TASK, formula([text("\"Task: \"\"No.\"\" \"&"), ada])),
        (
            COST,
            formula([
                text("IF(MAX("),
                rates,
                text(")>=1.5,"),
                above,
                text("*2,-1)"),
            ]),
        ),
        (
            SHARE,
            formula([
                text("COUNT("),
                own,
                text(")+AVERAGE("),
                column(Some(named.people), RATE, ReferredRows::All),
                text(")"),
            ]),
        ),
        // One that is all text, and is an error.
        (NOTES, formula([text("SUM(Cost")])),
    ];
    let formulas = formulas.map(|(field, formula)| (field, CellValue::Formula(formula)));
    listed([
        (FIRST, first),
        (SECOND, row(formulas, made(-1, None))),
        (THIRD, DatabaseRow::default()),
    ])
}

/// How `kind` shows the tasks: `table`, or none where it is the table's own.
fn shown(kind: DatabaseViewKind, table: Option<Uuid>, named: Named) -> DatabaseView {
    let field = |field| Some(ColumnRef::Field(field));
    let inverse = Some(ColumnRef::inverse(named.people, WHO));
    let sorts = [
        (field(DUE), SortDirection::Descending),
        (field(TASK), SortDirection::Ascending),
    ];
    let columns = [
        (field(TASK), false, Some(240.5), ""),
        (field(COST), false, None, "SUM"),
        (field(MARK), true, None, ""),
        (inverse, true, Some(80.0), "COUNT"),
    ];
    let value = Wanted::Value;
    let person = Wanted::Row(RowRef {
        database: named.people,
        row: ADA,
    });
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
        (WHO, FilterCondition::NoneOf, vec![person]),
        (STATUS, FilterCondition::IsOpen, vec![]),
        (STATUS, FilterCondition::IsClosed, vec![]),
    ];
    let filters = filters.into_iter().zip(1u128..);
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
        group_by: field(STATUS),
        scatter_x: field(COST),
        scatter_y: field(DUE),
        filters: numbered(
            0x300,
            filters.map(|((field, condition, wanted), at)| ViewFilter {
                column: Some(ColumnRef::Field(field)),
                condition,
                values: numbered(0x300 + at * 0x10, wanted.into_iter().map(FilterValue::from)),
                misread: None,
            }),
        ),
        columns: numbered(
            0x400,
            columns.map(|(column, hidden, width, total)| ViewColumn {
                column,
                hidden,
                width,
                total: total.to_owned(),
                misread: None,
            }),
        ),
        show_empty_groups: true,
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

/// A view of the tasks `table` that is a block of its own.
pub fn view(kind: DatabaseViewKind, table: Uuid, named: Named) -> DatabaseView {
    shown(kind, Some(table), named)
}
