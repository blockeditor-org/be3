use be_block_model::BlockRef;
use be_wasm_schema::{Schema, Unknown};
use uuid::Uuid;

/// What a cell, or each cell of a field, is worked out from: text as it was typed, with what it
/// refers to in it by id, so that a new name or another order changes nothing of it.
///
/// Whether a word is a reference is settled as it is typed: what names something then becomes a
/// `Referred`, and all else stays `Text`, in which no build ever looks for one. So a word that
/// named nothing never comes to mean what is named so later.
///
/// The text is alike whatever the language of who typed it: functions by their English names in
/// capitals, operators in ASCII, `.` in a number, `,` between arguments, `"` around a string and
/// `""` for one in it, and no `=` before all of it. No text is empty, and none stands beside another. What a text means never changes: a
/// newer build may only give a meaning to what was an error.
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
    Column(ReferredColumn),
    Cell(ReferredCell),
    Range(ReferredRange),
}

/// A field of `table`, or of the table the formula is in where that is none.
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen, gains_critical)]
pub struct ReferredColumn {
    pub table: Option<BlockRef>,
    pub field: Uuid,
    pub rows: ReferredRows,
}

/// Which rows a column is of. It is kept as it was typed: all as the argument of a function that
/// takes many values, else this one. A build that doesn't know the function couldn't tell.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum ReferredRows {
    /// The row the formula is in.
    #[default]
    #[schema(default)]
    This,
    All,
}

#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen, gains_critical)]
pub struct ReferredCell {
    pub table: Option<BlockRef>,
    pub at: CellPlace,
}

/// The cells between two corners, both included, in the table's own order of its rows and fields. It
/// is an error where a corner is gone.
#[derive(Clone, Debug, PartialEq, Schema)]
#[schema(unfrozen, gains_critical)]
pub struct ReferredRange {
    pub table: Option<BlockRef>,
    pub from: CellPlace,
    pub to: CellPlace,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, gains_critical)]
pub struct CellPlace {
    pub field: Uuid,
    pub row: Uuid,
    /// Whether a copy of the formula some fields or rows away names the cell as far away: not where
    /// a `$` was typed before it.
    pub field_moves: bool,
    pub row_moves: bool,
}

impl Formula {
    /// The formula with the table `new` in the place of `old`, if it names that.
    pub fn relinked(&self, old: Uuid, new: Uuid) -> Option<Self> {
        let mut formula = self.clone();
        let mut found = false;
        for piece in &mut formula.pieces {
            let table = match piece {
                FormulaPiece::Text(_) => continue,
                FormulaPiece::Column(column) => &mut column.table,
                FormulaPiece::Cell(cell) => &mut cell.table,
                FormulaPiece::Range(range) => &mut range.table,
            };
            if *table == Some(BlockRef(old)) {
                *table = Some(BlockRef(new));
                found = true;
            }
        }
        found.then_some(formula)
    }
}
