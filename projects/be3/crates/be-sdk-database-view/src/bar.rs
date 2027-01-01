//! What a bar beside the table has of the formula of the cell selected.

use be_sdk_beui::beui::icons::ICON_SQUARE_FUNCTION;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{Align, Direction, NodeId, Overflow};
use be_type_database::formula::Formula;
use uuid::Uuid;

use crate::grid::source;
use crate::table::{Line, TableView};

/// The formula being typed, or else that of the cell selected, if it has one.
pub type ShownFormula = Memo<Option<(GridTyping<Line, Uuid>, GridFormula)>>;

pub fn shown_formula(data: TableView) -> ShownFormula {
    data.cells.watch_formula(source(data).formulas)
}

/// Starts a formula in the cell selected, or goes on typing the one it has.
#[component]
pub fn FormulaButton(data: TableView, formula: ShownFormula) -> NodeId {
    let cells = source(data);
    let takes = create_memo(move || {
        let picked = data.cells.picked.get()?;
        let field = picked.column?;
        let can = !data.table_read_only.get() && data.takes_formula(field);
        can.then(|| data.takes(picked.row, field))
    });
    let started = move || {
        let begun = formula.with_untracked(Option::is_some);
        let typed = (!begun).then(|| "=".to_owned());
        data.cells.type_in_cell(cells, typed);
    };
    view! {
        <Button
            icon_only=true
            glyph=ICON_SQUARE_FUNCTION
            label="Formula"
            disabled={move || takes.get() != Some(true)}
            @test_id={"database-view.formula.start"}
            on_click={started}
        />
    }
}

/// The formula in the colours of the cells it names, and why it comes to nothing if it does. A
/// press goes on typing it in its cell.
#[component]
pub fn FormulaLine(data: TableView, formula: ShownFormula) -> NodeId {
    let cells = source(data);
    let text = create_memo(move || {
        formula.with(|formula| {
            let typing = formula.as_ref().map(|(typing, _)| typing.text.clone());
            typing.unwrap_or_default()
        })
    });
    let references = create_memo(move || {
        formula.with(|formula| {
            let references = formula.as_ref().map(|(_, said)| said.references.clone());
            references.unwrap_or_default()
        })
    });
    // While it is typed, its field says so.
    let wrong = create_memo(move || {
        let typed = data.cells.is_typed_in();
        formula.with(|formula| {
            let (_, said) = formula.as_ref().filter(|(_, said)| said.wrong && !typed)?;
            Some(said.note.clone())
        })
    });
    let typed = move || {
        if !data.cells.is_typed_in() {
            data.cells.type_in_cell(cells, None);
        }
    };
    view! {
        <Pressable
            label={move || format!("Formula {}", text.get())}
            padding={Padding::symmetric(Space::Sm, Space::Xs)}
            @test_id={"database-view.formula"}
            on_click={typed}
        >||
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                <ListItem grow=1.0 shrink=1.0>
                    <GridFormulaText text references />
                </ListItem>
                <Show value={wrong}>|wrong: ReadSignal<String>|
                    <ListItem shrink=1.0>
                        <Text
                            style=TextStyle::CAPTION
                            color=TextColor::Danger
                            overflow=Overflow::Ellipsis
                            @test_id={"database-view.formula.wrong"}
                        >
                            {wrong}
                        </Text>
                    </ListItem>
                </Show>
            </List>
        </Pressable>
    }
}

/// The formula the cell selected has of its own, which its whole column may have.
pub fn own_formula(data: TableView) -> Memo<Option<(Formula, Uuid)>> {
    create_memo(move || {
        let picked = data.cells.picked.get()?;
        let (Line::Row(row), field) = (picked.row, picked.column?) else {
            return None;
        };
        let working = data.working(row, field)?;
        let can = !working.is_of_column && !data.table_read_only.get() && data.takes_formula(field);
        can.then_some((working.formula, field))
    })
}
