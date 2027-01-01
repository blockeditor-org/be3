//! Cells on the clipboard: as be3's own cells, which keep what they hold, and as text whose
//! columns are parted by tabs, which every spreadsheet reads and writes.

use be_sdk_beui::beui::clipboard::{ClipFormat, ClipItem};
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
            let rows = parsed(&item.as_text()?).into_iter();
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

    /// The text other programs read.
    pub fn written(&self) -> String {
        let rows = self.rows.iter().map(|row| {
            let cells = row.iter().map(|cell| quoted(&cell.text));
            cells.collect::<Vec<String>>().join("\t")
        });
        rows.collect::<Vec<String>>().join("\n")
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

/// A cell with a tab, a line break or a quote at its start goes in quotes, its own doubled, as every
/// spreadsheet has it.
fn quoted(text: &str) -> String {
    match text.contains(['\t', '\n', '\r']) || text.starts_with('"') {
        true => format!("\"{}\"", text.replace('"', "\"\"")),
        false => text.to_owned(),
    }
}

/// The cells of text from a spreadsheet, or of any text, a line a row. The line break at its end
/// begins no row.
fn parsed(text: &str) -> Vec<Vec<String>> {
    let mut rows = vec![vec![String::new()]];
    let mut characters = text.chars().peekable();
    let mut quotes = false;
    let mut begins = true;
    while let Some(character) = characters.next() {
        let row = rows.last_mut().expect("there is always a row");
        let cell = row.last_mut().expect("a row always has a cell");
        match character {
            '"' if quotes => match characters.next_if_eq(&'"') {
                Some(quote) => cell.push(quote),
                None => quotes = false,
            },
            _ if quotes => cell.push(character),
            '"' if begins => quotes = true,
            '\t' => row.push(String::new()),
            '\r' | '\n' => {
                if character == '\r' {
                    characters.next_if_eq(&'\n');
                }
                if characters.peek().is_some() {
                    rows.push(vec![String::new()]);
                }
            }
            _ => cell.push(character),
        }
        begins = !quotes && matches!(character, '\t' | '\r' | '\n');
    }
    rows
}
