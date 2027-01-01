//! What is selected in a table: a cell, and how far from it.

use std::ops::Range;

use uuid::Uuid;

use crate::table::Line;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    pub line: Line,
    pub field: Option<Uuid>,
}

/// The corner across from the selected cell, of all that is selected with it: a line, or every row,
/// and a column, or every column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reach {
    pub line: Option<Line>,
    pub field: Option<Uuid>,
}

/// Cells by their places: which of the view's lines, and which of its columns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Area {
    pub lines: Range<usize>,
    pub columns: Range<usize>,
}

impl Area {
    pub fn cell(line: usize, column: usize) -> Self {
        Self {
            lines: line..line + 1,
            columns: column..column + 1,
        }
    }

    pub fn is_cell(&self) -> bool {
        self.lines.len() == 1 && self.columns.len() == 1
    }

    pub fn holds(&self, line: usize, column: usize) -> bool {
        self.lines.contains(&line) && self.columns.contains(&column)
    }

    /// The least that holds this and the cell.
    pub fn with(&self, line: usize, column: usize) -> Self {
        let with = |held: &Range<usize>, at: usize| held.start.min(at)..held.end.max(at + 1);
        Self {
            lines: with(&self.lines, line),
            columns: with(&self.columns, column),
        }
    }
}

/// A cell typed in where it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Editing {
    pub line: Line,
    pub field: Uuid,
    /// What was typed on the cell, which takes the place of what it held. The arrows then go on to
    /// another cell rather than about the text.
    pub typed: Option<String>,
}
