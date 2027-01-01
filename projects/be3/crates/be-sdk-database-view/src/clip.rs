//! Cells on the clipboard as be3's own, which keep what they hold beside their text.

use be_sdk_beui::beui::clipboard::{ClipFormat, ClipItem};
use be_sdk_beui::beui::styled::text_to_cells;
use be_type_database::database::{CellValue, DatabaseValue};
use be_wasm_schema::Schema;
use uuid::Uuid;

/// A cell on its way to another.
#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct CopiedCell {
    /// None where it is blank, and where only its text came.
    pub value: Option<CellValue>,
    pub text: String,
}

impl CopiedCell {
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            value: None,
            text: text.into(),
        }
    }
}

/// `be3/table-cells`: cells row by row. The blocks and tables they name travel in the refs, in the
/// cells' order.
#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct CopiedCells {
    pub rows: Vec<Vec<CopiedCell>>,
}

impl CopiedCells {
    fn blocks_mut(&mut self) -> Vec<&mut Uuid> {
        let cells = self.rows.iter_mut().flatten();
        let mut blocks = Vec::new();
        for value in cells.filter_map(|cell| cell.value.as_mut()) {
            match value {
                CellValue::Value(DatabaseValue::Block(block)) => blocks.push(block),
                CellValue::Value(_) => {}
                CellValue::Links(links) => {
                    blocks.extend(links.iter_mut().map(|link| &mut link.database));
                }
            }
        }
        blocks
    }

    /// The cells of a paste, whichever of the two it came as.
    pub fn of(item: &ClipItem) -> Option<Self> {
        let cells = item.decode::<Self>().or_else(|| {
            let rows = text_to_cells(&item.as_text()?).into_iter();
            let rows = rows.map(|row| row.into_iter().map(CopiedCell::text).collect());
            Some(Self {
                rows: rows.collect(),
            })
        })?;
        cells
            .rows
            .iter()
            .any(|row| !row.is_empty())
            .then_some(cells)
    }
}

impl ClipFormat for CopiedCells {
    const FORMAT: &'static str = "be3/table-cells";

    fn refs(&self) -> Vec<Uuid> {
        let mut cells = self.clone();
        cells.blocks_mut().into_iter().map(|block| *block).collect()
    }

    fn set_refs(&mut self, refs: &[Uuid]) -> Option<()> {
        let blocks = self.blocks_mut();
        if blocks.len() != refs.len() {
            return None;
        }
        for (block, named) in blocks.into_iter().zip(refs) {
            *block = *named;
        }
        Some(())
    }
}
