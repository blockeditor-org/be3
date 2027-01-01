//! The rows of a grid, and their cells.

use std::fmt::Display;
use std::ops::Range;

use accesskit::{Node, Role};
use beui_view::primitives::*;
use beui_view::reactive::*;
use beui_view::types::Direction;

use super::{GridArea, GridKey, GridValue, Sheet};

/// What the face of a row's head is drawn from.
pub struct GridRowHeadHandle {
    /// Which row it is ([`GridSource::number`](super::GridSource::number)).
    pub number: Memo<String>,
    /// Whether any of its cells is selected.
    pub chosen: Memo<bool>,
    pub width: f32,
    pub height: Memo<f32>,
}

/// What a cell's face is drawn from.
pub struct GridCellHandle {
    /// What the cell is called in a test.
    pub test_id: Memo<String>,
    pub value: Memo<GridValue>,
    pub state: Memo<GridCellState>,
    pub width: Func<(), f32>,
    pub height: Memo<f32>,
}

/// What is selected of a cell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GridCellState {
    /// Whether it is the cell the keys go on from.
    pub picked: bool,
    /// Whether it is among the cells selected, and filled as one: not the picked one of several,
    /// which the line around it shows.
    pub filled: bool,
}

#[component]
pub(super) fn Row<R, C>(
    sheet: Sheet<R, C>,
    key: ReadSignal<R>,
    position: ReadSignal<usize>,
) -> NodeId
where
    R: GridKey,
    C: GridKey + Display,
{
    let selection = sheet.selection;
    let number = create_memo(move || sheet.source.number.call(key.get()).to_string());
    let chosen = create_memo(move || {
        let position = position.get();
        sheet.chosen.of(&position, |held| held.of_row(position))
    });
    let height = sheet.cell_height();
    let shared = Shared {
        key,
        position,
        height,
        chosen,
    };
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::Row);
        node.set_row_index(position.get() + 1);
        node
    }));
    let cells = view! {
        <List direction=Direction::Horizontal spacing={sheet.metrics.line}>
            <RowHead sheet number chosen height />
            <ForEach value={selection.columns}>|column: C|
                <Cell sheet row={shared} column />
            </ForEach>
        </List>
    };
    sheet.face.row.call(cells)
}

#[component]
fn RowHead<R, C>(
    sheet: Sheet<R, C>,
    number: Memo<String>,
    chosen: Memo<Option<RowChosen>>,
    height: Memo<f32>,
) -> NodeId
where
    R: GridKey,
    C: GridKey,
{
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::RowHeader);
        node.set_label(number.get());
        node
    }));
    sheet.face.row_head.call(GridRowHeadHandle {
        number,
        chosen: create_memo(move || chosen.with(Option::is_some)),
        width: sheet.metrics.row_head - sheet.metrics.line,
        height,
    })
}

/// What the cells of a row have from it.
struct Shared<R: 'static> {
    key: ReadSignal<R>,
    position: ReadSignal<usize>,
    height: Memo<f32>,
    /// What is selected of the row.
    chosen: Memo<Option<RowChosen>>,
}

impl<R> Clone for Shared<R> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<R> Copy for Shared<R> {}

/// What is selected, by its places. Each row asks for its own part alone, so that going from one
/// cell to another wakes only their rows.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Chosen {
    pub area: Option<GridArea>,
    pub picked: Option<(usize, usize)>,
}

#[derive(Clone, Debug, PartialEq)]
struct RowChosen {
    columns: Range<usize>,
    /// The column of the picked cell, if the row has it.
    picked: Option<usize>,
    /// Whether that is all there is.
    alone: bool,
}

impl Chosen {
    fn of_row(&self, row: usize) -> Option<RowChosen> {
        let area = self.area.as_ref().filter(|area| area.rows.contains(&row))?;
        let picked = self.picked.filter(|(picked, _)| *picked == row);
        Some(RowChosen {
            columns: area.columns.clone(),
            picked: picked.map(|(_, column)| column),
            alone: area.is_cell(),
        })
    }
}

impl Selection<usize> for Chosen {
    fn holds(&self, row: &usize) -> bool {
        self.of_row(*row).is_some()
    }

    fn differing(&self, other: &Self, changed: impl FnMut(&usize)) {
        let rows = |held: &Self| held.area.as_ref().map_or(0..0, |area| area.rows.clone());
        let (before, now) = (rows(self), rows(other));
        let new = now.filter(|row| !before.contains(row));
        before
            .clone()
            .chain(new)
            .filter(|row| self.of_row(*row) != other.of_row(*row))
            .collect::<Vec<usize>>()
            .iter()
            .for_each(changed);
    }
}

fn said(value: &GridValue) -> &str {
    match value.ticked {
        Some(true) => "Checked",
        Some(false) => "Not checked",
        None if value.text.is_empty() => "Blank",
        None => value.shown(),
    }
}

#[component]
fn Cell<R, C>(sheet: Sheet<R, C>, row: Shared<R>, column: C) -> NodeId
where
    R: GridKey,
    C: GridKey + Display,
{
    // Every row in view has as many of these as there are columns, so each works out as much as it
    // can at once.
    let place = move || sheet.selection.column_at(column);
    let value = create_memo(move || sheet.source.value.call((row.key.get(), column)));
    let state = create_memo(move || {
        row.chosen.with(|held| {
            let (Some(held), Some(place)) = (held, place()) else {
                return GridCellState::default();
            };
            let picked = held.picked == Some(place);
            GridCellState {
                picked,
                filled: held.columns.contains(&place) && (held.alone || !picked),
            }
        })
    });
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::GridCell);
        if let Some(place) = place() {
            node.set_column_index(place + 1);
        }
        value.with(|value| {
            node.set_label(said(value));
            if let Some(said) = value.wrong.as_ref().or(value.note.as_ref()) {
                node.set_description(said.as_str());
            }
        });
        node.set_selected(state.get() != GridCellState::default());
        node
    }));
    let node = component_node();
    create_effect(move || {
        let now = node.try_get().filter(|_| state.get().picked);
        match now {
            Some(_) => sheet.active.set(now),
            None if sheet.active.get_untracked() == node.try_get() => sheet.active.set(None),
            None => {}
        }
    });
    sheet.face.cell.call(GridCellHandle {
        test_id: create_memo(move || {
            sheet.part(format_args!("cell.{}.{column}", row.position.get()))
        }),
        value,
        state,
        width: Func::new(move |()| {
            let width = place().map_or(0.0, |place| sheet.width(place));
            (width - sheet.metrics.line).max(0.0)
        }),
        height: row.height,
    })
}
