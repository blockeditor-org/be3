use crate::icons::Glyph;

/// An icon that marks something it stands beside, and what it says in words, for a pointer over it
/// and for a screen reader.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Badge {
    pub glyph: Glyph,
    pub label: String,
}
