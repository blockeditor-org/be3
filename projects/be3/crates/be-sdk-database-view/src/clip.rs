//! Cells on the clipboard as be3's own, which keep what they hold beside their text.

use be_sdk_beui::beui::clipboard::{ClipFormat, ClipItem};
use be_sdk_beui::beui::styled::text_to_cells;
use be_sdk_ui_database::{ValueLabels, copied_text, typed_cell};
use be_type_database::database::{CellValue, DatabaseRow, DatabaseValue};
use be_type_database::database_schema::DatabaseField;
use be_type_database::formula::Formula;
use be_type_database::style::CellStyle;
use be_wasm_schema::Schema;
use uuid::Uuid;

/// A cell on its way to another.
#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct CopiedCell {
    /// None where it is blank, and where only its text came.
    pub value: Option<CellValue>,
    /// None where no text says what it holds (`copied_text`).
    pub text: Option<String>,
    /// None where only its text came.
    pub style: Option<CellStyle>,
    /// What it is worked out from: `value` is what that came to.
    pub formula: Option<Formula>,
}

impl CopiedCell {
    pub fn typed(text: String) -> Self {
        Self {
            text: Some(text),
            ..Self::default()
        }
    }

    pub fn of(row: Option<&DatabaseRow>, field: &DatabaseField, labels: &ValueLabels) -> Self {
        let style = row.map_or_else(|| field.style.clone(), |row| row.style(field));
        match row.and_then(|row| row.cell(field)) {
            Some(value) => Self::holding(value, style, field, labels),
            None => Self {
                value: None,
                text: row
                    .and_then(|row| row.misread(field.id))
                    .is_none()
                    .then(String::new),
                style: Some(style),
                formula: None,
            },
        }
    }

    pub fn holding(
        value: CellValue,
        style: CellStyle,
        field: &DatabaseField,
        labels: &ValueLabels,
    ) -> Self {
        Self {
            text: copied_text(&value, field, &style, labels),
            value: Some(value),
            style: Some(style),
            formula: None,
        }
    }

    /// What a cell of `field` that looks as `style` says holds once this is put in it, which came
    /// from one of `from`, and how it looks then where that changes. None where the first is not
    /// known, and leaves the cell as it is.
    pub fn put_in(
        &self,
        field: &DatabaseField,
        style: &CellStyle,
        from: Option<Uuid>,
        labels: &ValueLabels,
    ) -> Option<(Option<CellValue>, Option<CellStyle>)> {
        let value = self.value.as_ref();
        if let Some(value) = value.filter(|value| from == Some(field.id) || goes_in(value, field)) {
            return Some((Some(value.clone()), self.style.clone()));
        }
        let looks = self.style.as_ref().unwrap_or(style);
        let (value, number) = typed_cell(self.text.as_ref()?, field, looks, labels);
        let typed = number.map(|number| CellStyle {
            number,
            ..looks.clone()
        });
        Some((value, typed.or_else(|| self.style.clone())))
    }
}

/// `be3/table-cells`: cells row by row. The blocks and tables they name travel in the refs, in the
/// cells' order.
#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct CopiedCells {
    /// The table they are of, where they came from one.
    pub table: Option<Uuid>,
    /// The fields they are of there, and where its rows stand among its own.
    pub fields: Vec<Uuid>,
    pub lines: Vec<u64>,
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
            let rows = rows.map(|row| row.into_iter().map(CopiedCell::typed).collect());
            Some(Self {
                rows: rows.collect(),
                ..Self::default()
            })
        })?;
        cells
            .rows
            .iter()
            .any(|row| !row.is_empty())
            .then_some(cells)
    }
}

/// Whether the value is one the field may hold as it is, rather than by its text.
fn goes_in(value: &CellValue, field: &DatabaseField) -> bool {
    match value {
        CellValue::Value(value) => field.suits(value),
        CellValue::Links(links) => {
            let to = field.relation_options.database;
            links.iter().all(|link| Some(link.database) == to)
                && (field.relation_options.multiple || links.len() == 1)
        }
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
