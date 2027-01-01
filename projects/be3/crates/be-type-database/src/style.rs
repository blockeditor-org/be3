//! How a cell looks: said by its row for the cell alone, and by its field for all its cells.

use be_wasm_schema::{Schema, Unknown, UnknownVariant};

use crate::database_schema::ChoiceColor;

/// One thing a style says. `SchemaField` and `DatabaseRow` hold each in a field of its own, so that
/// two people who style one cell at once both have what they set.
///
/// None says what is in a cell, so no field for one a later build adds is `#[schema(critical)]`.
#[derive(Clone, Debug, PartialEq)]
pub enum StylePart {
    Bold(bool),
    Italic(bool),
    Align(CellAlign),
    Color(Option<ChoiceColor>),
    Highlight(Option<ChoiceColor>),
    Number(NumberFormat),
}

/// Where a cell's text stands. One a later build adds is kept and drawn as `Auto`.
#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub enum CellAlign {
    /// As its value has it: a number at the end, anything else at the start.
    #[default]
    #[schema(default)]
    Auto,
    Start,
    Center,
    End,
    #[schema(unknown)]
    Later(UnknownVariant),
}

/// How a number is written out. The number stays as it is.
#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct NumberFormat {
    pub kind: NumberKind,
    /// How many digits stand after the point. None is as many as the number has, or as its
    /// currency does.
    pub decimals: Option<u8>,
    /// Whether thousands are set apart.
    pub grouped: bool,
    #[schema(unknown)]
    pub rest: Unknown,
}

/// One a later build adds is kept and drawn as `Plain`.
#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen)]
pub enum NumberKind {
    #[default]
    #[schema(default)]
    Plain,
    /// A hundred times the number, before a `%`.
    Percent,
    /// An amount of the currency with this ISO 4217 code, such as `EUR`.
    Currency(String),
    #[schema(unknown)]
    Later(UnknownVariant),
}

/// All the parts together. Each has its default where nothing says it.
#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct CellStyle {
    pub bold: bool,
    pub italic: bool,
    pub align: CellAlign,
    pub color: Option<ChoiceColor>,
    pub highlight: Option<ChoiceColor>,
    pub number: NumberFormat,
}

impl NumberFormat {
    /// The format of this kind as it is first chosen.
    pub fn of(kind: NumberKind) -> Self {
        Self {
            grouped: matches!(kind, NumberKind::Currency(_)),
            kind,
            ..Self::default()
        }
    }
}

impl CellStyle {
    pub fn parts(&self) -> [StylePart; 6] {
        [
            StylePart::Bold(self.bold),
            StylePart::Italic(self.italic),
            StylePart::Align(self.align.clone()),
            StylePart::Color(self.color.clone()),
            StylePart::Highlight(self.highlight.clone()),
            StylePart::Number(self.number.clone()),
        ]
    }

    pub fn says(&self, part: &StylePart) -> bool {
        match part {
            StylePart::Bold(bold) => self.bold == *bold,
            StylePart::Italic(italic) => self.italic == *italic,
            StylePart::Align(align) => self.align == *align,
            StylePart::Color(color) => self.color == *color,
            StylePart::Highlight(highlight) => self.highlight == *highlight,
            StylePart::Number(number) => self.number == *number,
        }
    }
}
