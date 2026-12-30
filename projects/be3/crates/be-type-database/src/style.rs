use be_wasm_schema::{Schema, Unknown};

use crate::database_schema::ChoiceColor;

/// How a cell looks, or how those of a field do. What is none is as the field says, and there as its
/// type does.
#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct CellStyle {
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub align: Option<CellAlign>,
    pub color: Option<ChoiceColor>,
    pub background: Option<ChoiceColor>,
    pub number: Option<NumberFormat>,
    #[schema(unknown)]
    pub rest: Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum CellAlign {
    Start,
    Center,
    End,
}

/// How a number is written out. The number stays as it is.
#[derive(Clone, Debug, Default, PartialEq, Schema)]
#[schema(unfrozen)]
pub struct NumberFormat {
    pub kind: NumberKind,
    /// How many digits stand after the point. None is as many as the number has.
    pub decimals: Option<u8>,
    /// Whether thousands are set apart.
    pub grouped: bool,
    #[schema(unknown)]
    pub rest: Unknown,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
#[schema(unfrozen, grows)]
pub enum NumberKind {
    #[default]
    #[schema(default)]
    Plain,
    /// A hundred times the number, before a `%`.
    Percent,
    /// An amount of the currency with this ISO 4217 code, such as `EUR`.
    Currency(String),
}

impl CellStyle {
    /// This style, and what `under` says of all it leaves out.
    pub fn over(&self, under: &Self) -> Self {
        Self {
            bold: self.bold.or(under.bold),
            italic: self.italic.or(under.italic),
            align: self.align.or(under.align),
            color: self.color.or(under.color),
            background: self.background.or(under.background),
            number: self.number.clone().or_else(|| under.number.clone()),
            rest: Unknown::default(),
        }
    }
}
