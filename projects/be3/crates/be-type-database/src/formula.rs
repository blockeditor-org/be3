use be_block_model::BlockRef;
use be_wasm_schema::{Schema, Unknown};
use uuid::Uuid;

use crate::database_view::ColumnRef;

/// What a cell, or each cell of a field, is worked out from: text as it was typed, with what it
/// refers to in it by id, so that a new name or another order changes nothing of it. be-sdk-formula
/// reads, shows and works it out.
///
/// Whether a word is a reference is settled as it is typed: what names something then becomes a
/// piece of its own, and all else stays `Text`, in which no build ever looks for one.
///
/// No text is empty, and none stands beside another. Each is whole tokens of be-sdk-formula's
/// grammar, and each reference is one operand.
#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct Formula {
    pub pieces: Vec<FormulaPiece>,
    #[schema(unknown)]
    pub rest: Unknown,
}

#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum FormulaPiece {
    Text(String),
    Column(FormulaColumn),
    Cell(FormulaCell),
    Range(FormulaRange),
    Choice(FormulaChoice),
}

/// A column of `table`, or of the table the formula is in where that is none: the only way that
/// one is named, in every piece.
#[derive(Clone, Copy, Debug, PartialEq, Schema)]
#[schema(unfrozen, gains_critical)]
pub struct FormulaColumn {
    pub table: Option<BlockRef>,
    pub column: ColumnRef,
    pub rows: FormulaRows,
    pub written: ColumnWritten,
}

/// Which rows a column is of, as it was settled when it was typed: all as what a function takes
/// many of, and of another table, else this one. A build that doesn't know the function couldn't
/// tell.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum FormulaRows {
    /// The row the formula is worked out for, so never of another table.
    #[default]
    #[schema(default)]
    This,
    All,
}

/// How a column was typed, which says how it is shown, and whether a copy of the formula some
/// columns away names the one as far away.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum ColumnWritten {
    /// By its name, which a copy keeps.
    #[default]
    #[schema(default)]
    Name,
    /// `C:C`, which moves with a copy.
    Letter,
    /// `$C:$C`, which does not.
    FixedLetter,
}

#[derive(Clone, Copy, Debug, PartialEq, Schema)]
#[schema(unfrozen, gains_critical)]
pub struct FormulaCell {
    pub table: Option<BlockRef>,
    pub at: CellPlace,
    /// Typed by the title of its row, which a copy keeps, not as `A1`.
    pub named: bool,
}

/// The cells between two corners, both included, in the table's own order of its rows and columns.
#[derive(Clone, Copy, Debug, PartialEq, Schema)]
#[schema(unfrozen, gains_critical)]
pub struct FormulaRange {
    pub table: Option<BlockRef>,
    pub from: CellPlace,
    pub to: CellPlace,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, gains_critical)]
pub struct CellPlace {
    pub column: ColumnRef,
    pub row: Uuid,
    /// Typed with a `$` before it: a copy of the formula some columns, or rows, away names the same.
    pub column_fixed: bool,
    pub row_fixed: bool,
}

/// An option of a column of choices.
#[derive(Clone, Copy, Debug, PartialEq, Schema)]
#[schema(unfrozen, gains_critical)]
pub struct FormulaChoice {
    pub table: Option<BlockRef>,
    pub column: ColumnRef,
    pub option: Uuid,
}

impl FormulaPiece {
    /// The table it names, which is none for the one the formula is in, and for text.
    pub fn table(&self) -> Option<Uuid> {
        let table = match self {
            Self::Text(_) => None,
            Self::Column(column) => column.table,
            Self::Cell(cell) => cell.table,
            Self::Range(range) => range.table,
            Self::Choice(choice) => choice.table,
        };
        table.map(|table| table.0)
    }

    pub fn set_table(&mut self, to: Option<Uuid>) {
        let table = match self {
            Self::Text(_) => return,
            Self::Column(column) => &mut column.table,
            Self::Cell(cell) => &mut cell.table,
            Self::Range(range) => &mut range.table,
            Self::Choice(choice) => &mut choice.table,
        };
        *table = to.map(BlockRef);
    }

    fn columns_mut(&mut self) -> Vec<&mut ColumnRef> {
        match self {
            Self::Text(_) => Vec::new(),
            Self::Column(column) => vec![&mut column.column],
            Self::Cell(cell) => vec![&mut cell.at.column],
            Self::Range(range) => vec![&mut range.from.column, &mut range.to.column],
            Self::Choice(choice) => vec![&mut choice.column],
        }
    }
}

impl Formula {
    /// The rows of the formula's own table that it names.
    pub fn own_rows(&self) -> impl Iterator<Item = Uuid> {
        let pieces = self.pieces.iter().filter(|piece| piece.table().is_none());
        pieces.flat_map(|piece| match piece {
            FormulaPiece::Cell(cell) => vec![cell.at.row],
            FormulaPiece::Range(range) => vec![range.from.row, range.to.row],
            _ => Vec::new(),
        })
    }

    /// The formula with the table `new` in the place of `old`, if it names that.
    pub fn relinked(&self, old: Uuid, new: Uuid) -> Option<Self> {
        let mut formula = self.clone();
        for piece in &mut formula.pieces {
            if piece.table() == Some(old) {
                piece.set_table(Some(new));
            }
            for column in piece.columns_mut() {
                *column = column.relinked(old, new).unwrap_or(*column);
            }
        }
        (formula != *self).then_some(formula)
    }
}
