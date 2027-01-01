//! A table's cells in a `DataGrid`: what each shows, and what an edit does to the table.

use be_sdk_beui::beui::clipboard::ClipFormat as _;
use be_sdk_beui::beui::icons::{
    ICON_ARROW_DOWN, ICON_ARROW_UP, ICON_EYE_OFF, ICON_SIGMA, ICON_SQUARE_FUNCTION, ICON_X,
};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{NodeId, TextAlign};
use be_sdk_database::{ChoiceColors, color_of, use_choice_colors};
use be_sdk_formula::{Function, letters};
use be_sdk_ui_database::{cell_text, held_text, misfit};
use be_type_database::database::{CellValue, DatabaseRow, DatabaseValue};
use be_type_database::database_schema::{DatabaseField, DatabaseFieldType};
use be_type_database::database_view::SortDirection;
use be_type_database::style::CellAlign;
use uuid::Uuid;

use crate::clip::CopiedCells;
use crate::sort::BlockLabels;
use crate::styles::style_actions;
use crate::table::typing::formulas;
use crate::table::{Line, TOTALS, TableView};

const PARTS: &str = "database-view";
const TYPED_OVER: &str = "Typed over the column's formula";

/// The table as a grid of cells, whose head stays in view as the scroll around it goes down.
#[component]
pub fn Grid(data: TableView) -> NodeId {
    let cells = NodeRef::new();
    action_scope(&cells);
    for action in style_actions(data) {
        action.register();
    }
    let items = RenderFn::new(move |of: ReadSignal<Uuid>| {
        view! {
            <ColumnItems data={data} of={of} />
        }
    });
    let total_items = RenderFn::new(move |of: ReadSignal<Uuid>| {
        view! {
            <TotalItems data={data} of={of} />
        }
    });
    view! {
        <DataGrid
            @node_ref={&cells}
            selection={data.cells}
            source={source(data)}
            label="Table"
            column_items={items}
            total_items
            parts_test_id={PARTS}
        />
    }
}

/// The menu of the cells selected, for a bar beside the table.
#[component]
pub fn CellsMenu(data: TableView) -> NodeId {
    view! {
        <DataGridMenu selection={data.cells} source={source(data)} parts_test_id={PARTS} />
    }
}

pub(crate) fn source(data: TableView) -> GridSource<Line, Uuid> {
    let colors = use_choice_colors();
    GridSource {
        column: Func::new(move |id: Uuid| column(data, id)),
        number: Func::new(move |line: Line| data.index(line) + 1),
        value: Func::new(move |(line, id): (Line, Uuid)| {
            let (row, working) = match line {
                Line::Row(row) => (data.row(row), data.working(row, id)),
                Line::New(_) => (None, None),
            };
            let value = data.with_field(id, |field| {
                data.labels
                    .with(|labels| value(row.as_deref(), field, labels, colors))
            });
            let value = value.unwrap_or_default();
            let of_column = data.with_field(id, |field| field.formula.is_some()) == Some(true);
            let typed_over = match &working {
                Some(working) => !working.is_of_column,
                None => of_column && matches!(line, Line::Row(_)),
            };
            let note = (of_column && typed_over).then(|| TYPED_OVER.to_owned());
            match working.and_then(|working| working.error) {
                Some(error) => GridValue {
                    text: error.code().to_owned(),
                    wrong: Some(error.message()),
                    note,
                    ..value
                },
                None => GridValue { note, ..value },
            }
        }),
        takes: Func::new(move |(line, id): (Line, Uuid)| data.takes(line, id)),
        read_only: data.table_read_only,
        widths_read_only: data.view_read_only,
        format: Some(GridFormat {
            name: CopiedCells::FORMAT,
            copied: Func::new(move |area: GridArea| Some(data.copied(area).to_item())),
        }),
        formulas: Some(formulas(data)),
        totals: Some(GridTotals {
            shown: create_memo(move || data.has_totals()),
            of: Func::new(move |id: Uuid| {
                let total = data.total(id)?;
                Some(GridTotal {
                    name: total.name.to_owned(),
                    is_usual: total.function == Function::Sum,
                    text: total.text,
                    wrong: total.wrong,
                })
            }),
        }),
        on_edit: Callback::new(move |edit: GridEdit<Line, Uuid>| done(data, edit)),
    }
}

fn done(data: TableView, edit: GridEdit<Line, Uuid>) {
    match edit {
        GridEdit::Typed { row, column, text } => data.type_cell(row, column, &text),
        GridEdit::Formula { column, text } => {
            data.type_formula(None, column, text.trim_start_matches('='));
        }
        GridEdit::Toggled { row, column } => data.toggle(row, column),
        GridEdit::Cleared(area) => data.clear(&area),
        GridEdit::Pasted { area, item } => {
            if let Some(cells) = CopiedCells::of(&item) {
                data.paste(&area, &cells);
            }
        }
        GridEdit::Filled { from, to } => data.fill(&from, &to),
        GridEdit::Widened { column, width } => {
            if let Some(column) = untrack(|| data.column(Some(column))) {
                data.set_width(column, width);
            }
        }
    }
}

fn column(data: TableView, id: Uuid) -> GridColumn {
    let sorted = data.sort.get().filter(|(column, _)| column.id() == id);
    let column = data.with_field(id, |field| GridColumn {
        label: match data.position(id) {
            Some(position) => format!("{}  {}", letters(position), field.name),
            None => field.name.clone(),
        },
        name: field.name.clone(),
        width: data.width(field),
        sorted: sorted.map(|(_, direction)| match direction {
            SortDirection::Ascending => GridSort::Ascending,
            SortDirection::Descending => GridSort::Descending,
        }),
        worked_out: field.formula.is_some(),
    });
    column.unwrap_or_default()
}

fn value(
    row: Option<&DatabaseRow>,
    field: &DatabaseField,
    labels: &BlockLabels,
    colors: ChoiceColors,
) -> GridValue {
    let held = row.and_then(|row| row.cell(field));
    let wrong = held.as_ref().and_then(|held| misfit(held, field));
    let misread = row.is_some_and(|row| row.misread(field.id).is_some());
    let style = row.map_or_else(|| field.style.clone(), |row| row.style(field));
    let shown = row.map_or_else(String::new, |row| cell_text(row, field, labels));
    let text = held.as_ref().map_or_else(
        || shown.clone(),
        |held| held_text(held, field, &style, labels),
    );
    let held = match &held {
        Some(CellValue::Value(held)) => Some(held),
        _ => None,
    };
    let ticked = match held {
        Some(DatabaseValue::Boolean(ticked)) => Some(*ticked),
        None if !misread => Some(false),
        _ => None,
    };
    let number = wrong.is_none() && matches!(held, Some(DatabaseValue::Number(_)));
    GridValue {
        shown: (shown != text).then_some(shown),
        text,
        ticked: ticked.filter(|_| field.field_type == DatabaseFieldType::Boolean),
        wrong: wrong.map(str::to_owned),
        swatch: match held {
            Some(DatabaseValue::Color(color)) => Some(color_of(*color).into()),
            _ => None,
        },
        note: None,
        look: GridLook {
            bold: style.bold,
            italic: style.italic,
            align: match style.align {
                CellAlign::Start => Some(TextAlign::Start),
                CellAlign::Center => Some(TextAlign::Center),
                CellAlign::End => Some(TextAlign::End),
                CellAlign::Auto | CellAlign::Later(_) => number.then_some(TextAlign::End),
            },
            color: style.color.map(|color| colors.get(&color)),
            highlight: style.highlight.map(|color| colors.get(&color)),
        },
    }
}

/// What a column's menu has besides its width.
#[component]
fn ColumnItems(data: TableView, of: ReadSignal<Uuid>) -> Children<MenuItem> {
    let locked = data.view_read_only;
    let column = move || untrack(|| data.column(Some(of.get())));
    let sort = move |direction: Option<SortDirection>| {
        if let Some(column) = column() {
            data.sort_by(direction.map(|direction| (column, direction)));
        }
    };
    let sorted = create_memo(move || {
        let sort = data.sort.get();
        sort.filter(|(column, _)| column.id() == of.get())
            .map(|(_, direction)| direction)
    });
    let title = create_memo(move || data.title_field.get() == Some(of.get()));
    let cells = source(data);
    let works_out =
        create_memo(move || !data.table_read_only.get() && data.takes_formula(of.get()));
    let totals = create_memo(move || data.has_totals());
    view! {
        <MenuItem
            label="Sort ascending"
            glyph=ICON_ARROW_UP
            checked={move || Some(sorted.get() == Some(SortDirection::Ascending))}
            radio=true
            disabled={locked}
            @test_id={"database-view.column.sort-ascending"}
            on_click={move || sort(Some(SortDirection::Ascending))}
        />
        <MenuItem
            label="Sort descending"
            glyph=ICON_ARROW_DOWN
            checked={move || Some(sorted.get() == Some(SortDirection::Descending))}
            radio=true
            disabled={locked}
            @test_id={"database-view.column.sort-descending"}
            on_click={move || sort(Some(SortDirection::Descending))}
        />
        <MenuItem
            label="Don't sort"
            glyph=ICON_X
            disabled={move || locked.get() || sorted.get().is_none()}
            @test_id={"database-view.column.sort-none"}
            on_click={move || sort(None)}
        />
        <MenuItem
            label="Formula for every row"
            glyph=ICON_SQUARE_FUNCTION
            separated=true
            disabled={move || !works_out.get()}
            @test_id={"database-view.column.formula"}
            on_click={move || data.cells.type_formula(cells, of.get_untracked())}
        />
        <MenuItem label="Total" glyph=ICON_SIGMA disabled={locked}>
            <TotalItems data={data} of={of} />
        </MenuItem>
        <MenuItem
            label={move || if totals.get() { "Hide totals" } else { "Show totals" }.to_owned()}
            disabled={locked}
            @test_id={"database-view.column.totals"}
            on_click={move || data.show_totals(!totals.get_untracked())}
        />
        <MenuItem
            label="Hide"
            glyph=ICON_EYE_OFF
            separated=true
            disabled={move || locked.get() || title.get()}
            @test_id={"database-view.column.hide"}
            on_click={move || {
                if let Some(column) = column() {
                    data.set_hidden(column, true);
                }
            }}
        />
    }
}

/// What may stand below a column.
#[component]
fn TotalItems(data: TableView, of: ReadSignal<Uuid>) -> Children<MenuItem> {
    view! {
        <ForEach value={(0..TOTALS.len()).collect::<Vec<usize>>()}>|at: usize| {
            let (function, name) = TOTALS[at];
            view! {
                <TotalItem data={data} of={of} function={Some(function)} name />
            }
        }</ForEach>
        <TotalItem data={data} of={of} function={None::<Function>} name="None" />
    }
}

#[component]
fn TotalItem(
    data: TableView,
    of: ReadSignal<Uuid>,
    function: Option<Function>,
    name: &'static str,
) -> MenuItem {
    let held = create_memo(move || data.totals.with(|totals| totals.get(&of.get()).copied()));
    view! {
        <MenuItem
            label={name}
            checked={move || Some(held.get() == function)}
            radio=true
            disabled={data.view_read_only}
            @test_id={format!("database-view.total.{}", name.to_lowercase())}
            on_click={move || data.set_total(of.get_untracked(), function)}
        />
    }
}
