use beui_view::types::{DEFAULT_FONT_SIZE, Sides};

/// What a text is measured by: rows, carets, presses and scrolling are placed with it, so its
/// face lays its `Text` out in the same.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct TextAreaGeometry {
    pub font_size: f32,
    pub caret_width: f32,
    /// Around the text, inside what scrolls: a press there still reaches the text.
    pub padding: Sides,
}

/// How a text area of many lines spaces them, and what it lays out before and after their text.
/// The spaces are in points at the default font size and grow with the font, and there are none
/// unless given; the proportions, named `_em`, are in font sizes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct DocumentGeometry {
    /// Above and below the text of every row.
    pub line_padding: (f32, f32),
    /// Below the last line, for a press there, where that is more than the padding.
    pub end_room: f32,
    /// The gutter's width beside its digits, where its face puts the folding arrow.
    pub gutter: f32,
    /// Before the dots after a folded section's first line.
    pub ellipsis_gap: f32,
    /// Above a heading, by its level.
    pub heading_space: [f32; 3],
    pub quote_space: f32,
    pub code_space: f32,
    pub table_space: f32,
    /// Either side of a table cell's text.
    pub cell_padding: f32,
    /// The font size of a table's delimiter row.
    pub delimiter_size: f32,
    /// The span at the left of each quote level's column that its `>` owns, the bar drawn in
    /// its middle; the space after the `>` owns the rest of the column.
    pub quote_mark: f32,
    /// A list marker's column, and the gap between it and the text: together a list's indent.
    pub marker_column_em: f32,
    pub marker_gap_em: f32,
    /// A quote level's column.
    pub quote_indent_em: f32,
    /// The margin markers (a heading's six marks at the longest) hang into at the left of a text at
    /// least `margin_min_width_em` wide.
    pub margin_em: f32,
    pub margin_min_width_em: f32,
    /// The longest line of a document, centred in anything wider.
    pub column_max_em: f32,
    /// Either side of a code block's text inside its background, where markers hang.
    pub code_padding_em: f32,
}

impl Default for DocumentGeometry {
    fn default() -> Self {
        Self {
            line_padding: (0.0, 0.0),
            end_room: 0.0,
            gutter: 0.0,
            ellipsis_gap: 0.0,
            heading_space: [0.0; 3],
            quote_space: 0.0,
            code_space: 0.0,
            table_space: 0.0,
            cell_padding: 0.0,
            delimiter_size: DEFAULT_FONT_SIZE,
            quote_mark: 0.0,
            marker_column_em: 1.15,
            marker_gap_em: 0.55,
            quote_indent_em: 1.4,
            margin_em: 4.1,
            margin_min_width_em: 40.0,
            column_max_em: 48.0,
            code_padding_em: 1.0,
        }
    }
}

impl DocumentGeometry {
    pub fn list_indent_em(&self) -> f32 {
        self.marker_column_em + self.marker_gap_em
    }
}
