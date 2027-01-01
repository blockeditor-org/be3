//! What is selected in a grid: a cell, and how far from it.

use std::hash::Hash;
use std::ops::Range;

use beui_view::reactive::*;
use beui_view::types::Vec2;

use super::{GridSource, GridTyping};

/// What names a row or a column of a grid.
pub trait GridKey: Copy + Eq + Hash + 'static {}

impl<K: Copy + Eq + Hash + 'static> GridKey for K {}

/// The selected cell, or a row of what shows none of its cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridPick<R, C> {
    pub row: R,
    pub column: Option<C>,
}

/// The corner across from the selected cell, of all that is selected with it: a row, or every row,
/// and a column, or every column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridReach<R, C> {
    pub row: Option<R>,
    pub column: Option<C>,
}

/// Cells by their places: which of the grid's rows, and which of its columns.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct GridArea {
    pub rows: Range<usize>,
    pub columns: Range<usize>,
}

impl GridArea {
    pub fn cell(row: usize, column: usize) -> Self {
        Self {
            rows: row..row + 1,
            columns: column..column + 1,
        }
    }

    pub fn is_cell(&self) -> bool {
        self.rows.len() == 1 && self.columns.len() == 1
    }

    pub fn holds(&self, row: usize, column: usize) -> bool {
        self.rows.contains(&row) && self.columns.contains(&column)
    }

    /// The least that holds this and the cell.
    pub fn with(&self, row: usize, column: usize) -> Self {
        let with = |held: &Range<usize>, at: usize| held.start.min(at)..held.end.max(at + 1);
        Self {
            rows: with(&self.rows, row),
            columns: with(&self.columns, column),
        }
    }
}

/// A cell typed in where it is, or with no row the formula of a column over its head.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Editing<R, C> {
    pub row: Option<R>,
    pub column: C,
    /// What was typed on the cell, which takes the place of what it held. The arrows then go on to
    /// another cell rather than about the text.
    pub typed: Option<String>,
}

/// The rows and columns of a grid, and which of their cells are selected. Whoever keeps the grid
/// holds it, so that what stands beside the grid shows and moves the same selection.
pub struct GridSelection<R: 'static, C: 'static> {
    pub(super) rows: Memo<Vec<R>>,
    pub(super) filled: Memo<usize>,
    pub(super) columns: Memo<Vec<C>>,
    pub picked: Signal<Option<GridPick<R, C>>>,
    /// How far the selection goes from the picked cell, if it is more than that.
    pub reach: Signal<Option<GridReach<R, C>>>,
    /// The cells selected, by their places.
    pub area: Memo<Option<GridArea>>,
    pub(super) editing: Signal<Option<Editing<R, C>>>,
    pub(super) typing: Signal<Option<GridTyping<R, C>>>,
    /// What has the keyboard while the cells are gone over.
    pub(super) keyboard: NodeRef,
    /// Where the picked row is among `rows`, or was when it left them.
    was_at: Signal<usize>,
}

impl<R, C> Clone for GridSelection<R, C> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<R, C> Copy for GridSelection<R, C> {}

impl<R: GridKey, C: GridKey> GridSelection<R, C> {
    /// Of `rows`, whose first `filled` hold something and whose others are blank ones to type in,
    /// with the cell in `picked` selected.
    pub fn new(
        picked: Signal<Option<GridPick<R, C>>>,
        rows: Memo<Vec<R>>,
        filled: Memo<usize>,
        columns: Memo<Vec<C>>,
    ) -> Self {
        let reach = create_signal(None::<GridReach<R, C>>);
        let was_at = create_signal(0);
        create_effect(move || {
            let Some(picked) = picked.get() else {
                return;
            };
            if let Some(at) = place(rows, picked.row) {
                was_at.set(at);
            }
        });
        Self {
            rows,
            filled,
            columns,
            picked,
            reach,
            area: create_memo(move || area(picked, reach, rows, filled, columns)),
            editing: create_signal(None),
            typing: create_signal(None),
            keyboard: NodeRef::new(),
            was_at,
        }
    }

    /// Whether a cell is being typed in.
    pub fn is_typed_in(&self) -> bool {
        self.editing.with(Option::is_some)
    }

    /// What is in the field of the cell typed in.
    pub fn typing(&self) -> ReadSignal<Option<GridTyping<R, C>>> {
        self.typing.read_only()
    }

    /// Types in the picked cell where it is, over what it holds if something was `typed`.
    pub fn type_in_cell(&self, source: GridSource<R, C>, typed: Option<String>) {
        let picked = self.picked.get_untracked();
        let Some((row, column)) = picked.and_then(|picked| Some((picked.row, picked.column?)))
        else {
            return;
        };
        if untrack(|| !source.read_only.get() && source.takes.call((row, column))) {
            self.editing.set(Some(Editing {
                row: Some(row),
                column,
                typed,
            }));
        }
    }

    /// Types the formula of the whole column, over its head.
    pub fn type_formula(&self, source: GridSource<R, C>, column: C) {
        if source.formulas.is_some() && !source.read_only.get_untracked() {
            self.editing.set(Some(Editing {
                row: None,
                column,
                typed: None,
            }));
        }
    }

    /// Gives the grid the keyboard.
    pub fn focus(&self) {
        if let Some(keyboard) = self.keyboard.try_get() {
            keyboard.focus();
        }
    }

    pub(super) fn column_at(&self, column: C) -> Option<usize> {
        place(self.columns, column)
    }

    pub(super) fn row_at(&self, row: R) -> Option<usize> {
        place(self.rows, row)
    }

    /// Where the picked cell is.
    pub fn cursor(&self) -> Option<(usize, usize)> {
        let picked = self.picked.get()?;
        Some((self.row_at(picked.row)?, self.column_at(picked.column?)?))
    }

    /// Where the corner across from the picked cell is: the cell itself, of one alone.
    pub(super) fn corner(&self) -> Option<(usize, usize)> {
        let (row, column) = self.cursor()?;
        let area = self.area.get()?;
        let far = |held: Range<usize>, at: usize| match at == held.start {
            true => held.end - 1,
            false => held.start,
        };
        Some((far(area.rows, row), far(area.columns, column)))
    }

    /// The cell at this place.
    pub fn cell_of(&self, row: usize, column: usize) -> Option<(R, C)> {
        let row = self.rows.with(|rows| rows.get(row).copied())?;
        let column = self.columns.with(|columns| columns.get(column).copied())?;
        Some((row, column))
    }

    /// How many rows and columns there are.
    pub(super) fn size(&self) -> (usize, usize) {
        (
            self.rows.with_untracked(Vec::len),
            self.columns.with_untracked(Vec::len),
        )
    }

    pub(super) fn filled(&self) -> usize {
        self.filled.get_untracked()
    }

    pub fn select(&self, row: R, column: Option<C>) {
        self.reach.set(None);
        self.picked.set(Some(GridPick { row, column }));
    }

    pub fn deselect(&self) {
        self.reach.set(None);
        self.picked.set(None);
    }

    pub fn select_at(&self, row: usize, column: usize) {
        if let Some((row, column)) = untrack(|| self.cell_of(row, column)) {
            self.select(row, Some(column));
        }
    }

    /// Has the selection go from the picked cell to this one.
    pub fn reach_to(&self, row: usize, column: usize) {
        if let Some((row, column)) = untrack(|| self.cell_of(row, column)) {
            self.reach.set(Some(GridReach {
                row: Some(row),
                column: Some(column),
            }));
        }
    }

    /// Selects `area`, whose first cell is the picked one.
    pub fn select_area(&self, area: &GridArea) {
        self.select_at(area.rows.start, area.columns.start);
        if !area.is_cell() {
            self.reach_to(area.rows.end - 1, area.columns.end - 1);
        }
    }

    /// Whether what is selected is every cell of its columns, as columns rather than as cells: their
    /// heads were pressed.
    pub fn holds_whole_columns(&self) -> bool {
        let reach = self.reach.get();
        reach.is_some_and(|reach| reach.row.is_none())
    }

    /// Selects every cell of the row, and of those to the picked one with `extend`.
    pub fn select_row(&self, row: usize, extend: bool) {
        if !extend || self.picked.with_untracked(Option::is_none) {
            self.select_at(row, 0);
        }
        let row = self.rows.with_untracked(|rows| rows.get(row).copied());
        self.reach.set(Some(GridReach { row, column: None }));
    }

    /// Selects the column's cell of every row that holds something, and of the columns to the picked
    /// one with `extend`.
    pub fn select_column(&self, column: C, extend: bool) {
        if !extend || self.picked.with_untracked(Option::is_none) {
            let first = self.rows.with_untracked(|rows| rows.first().copied());
            let Some(first) = first else {
                return;
            };
            self.select(first, Some(column));
        }
        self.reach.set(Some(GridReach {
            row: None,
            column: Some(column),
        }));
    }

    pub fn select_all(&self) {
        self.select_at(0, 0);
        self.reach.set(Some(GridReach {
            row: None,
            column: None,
        }));
    }

    /// Selects the cell `rows` down and `columns` across, or the first with none selected. From a
    /// row that left the grid, down is the row now in its place.
    pub fn step(&self, rows: isize, columns: isize) {
        let (row_count, column_count) = self.size();
        let step = |at: usize, by: isize, count: usize| {
            at.saturating_add_signed(by).min(count.saturating_sub(1))
        };
        let Some(picked) = self.picked.get_untracked() else {
            self.select_at(0, 0);
            return;
        };
        let column = untrack(|| picked.column.and_then(|column| self.column_at(column)));
        let column = step(column.unwrap_or(0), columns, column_count);
        let Some(column) = self
            .columns
            .with_untracked(|held| held.get(column).copied())
        else {
            return;
        };
        let row = match (rows, untrack(|| self.row_at(picked.row))) {
            (0, _) => Some(picked.row),
            (_, at) => {
                let at = match at {
                    Some(at) => step(at, rows, row_count),
                    None => {
                        let by = rows - rows.max(0).signum();
                        step(self.was_at.get_untracked(), by, row_count)
                    }
                };
                self.rows.with_untracked(|held| held.get(at).copied())
            }
        };
        if let Some(row) = row {
            self.select(row, Some(column));
        }
    }
}

fn place<K: GridKey>(among: Memo<Vec<K>>, key: K) -> Option<usize> {
    among.with(|held| held.iter().position(|held| *held == key))
}

/// What is selected, by its places: the cell alone, or as far as the selection reaches.
fn area<R: GridKey, C: GridKey>(
    picked: Signal<Option<GridPick<R, C>>>,
    reach: Signal<Option<GridReach<R, C>>>,
    rows: Memo<Vec<R>>,
    filled: Memo<usize>,
    columns: Memo<Vec<C>>,
) -> Option<GridArea> {
    let picked = picked.get()?;
    let column = place(columns, picked.column?)?;
    let row = place(rows, picked.row)?;
    let cell = GridArea::cell(row, column);
    let Some(reach) = reach.get() else {
        return Some(cell);
    };
    let down = match reach.row {
        Some(far) => place(rows, far).map(|far| (far, far)),
        None => Some((0, filled.get().saturating_sub(1))),
    };
    let across = match reach.column {
        Some(far) => place(columns, far).map(|far| (far, far)),
        None => Some((0, columns.with(Vec::len).saturating_sub(1))),
    };
    Some(match (down, across) {
        (Some((top, bottom)), Some((left, right))) => cell.with(top, left).with(bottom, right),
        _ => cell,
    })
}

/// Where the menu of the cells is open, in the cells' own space.
pub(super) type MenuAt = Option<Vec2>;
