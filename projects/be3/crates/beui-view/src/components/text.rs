use crate::contract::{Active, Backend};
use crate::reactive::Callback;
use crate::reactive::Child;
use crate::reactive::Children;
use crate::reactive::NodeId;
use crate::reactive::Prop;
use crate::reactive::component;
pub use crate::text_children::{Blank, Break, Gap, Span, SpanText, TextChild, TextItem};
use crate::types::Color;
use crate::types::FontFamily;
use crate::types::FontId;
use crate::types::GapWidth;
use crate::types::Overflow;
use crate::types::SpanBackground;
use crate::types::TextAlign;
use crate::types::TextCaret;
use crate::types::TextGlyph;
use crate::types::TextMark;
use crate::types::Weight;
use crate::types::icons::Glyph;
use crate::types::text::DEFAULT_FONT_SIZE;
use std::rc::Rc;

#[component]
pub fn Text(
    #[prop(default = FontId::proportional(DEFAULT_FONT_SIZE))] font: Prop<FontId>,
    #[prop(default = None)] line_height: Prop<Option<f32>>,
    #[prop(default = Color::WHITE)] color: Prop<Color>,
    #[prop(default = None)] align: Prop<Option<TextAlign>>,
    #[prop(default = None)] vertical_align: Prop<Option<TextAlign>>,
    #[prop(default = Overflow::default())] overflow: Prop<Overflow>,
    #[prop(default = false)] underline: Prop<bool>,
    #[prop(default = (0.0, 0.0))] line_padding: Prop<(f32, f32)>,
    #[prop(default = 0)] hang: Prop<usize>,
    #[prop(default = Vec::new())] marks: Prop<Vec<TextMark>>,
    #[prop(default = Vec::new())] glyphs: Prop<Vec<TextGlyph>>,
    #[prop(default = Vec::new())] carets: Prop<Vec<TextCaret>>,
    on_truncated: Callback<bool>,
    children: Children<TextChild>,
) -> NodeId {
    Active::text(TextProps {
        font,
        line_height,
        color,
        align,
        vertical_align,
        overflow,
        underline,
        line_padding,
        hang,
        marks,
        glyphs,
        carets,
        on_truncated,
        children,
    })
}

/// What a core is handed to build a [`Text`].
pub(crate) struct TextProps {
    pub(crate) font: Prop<FontId>,
    pub(crate) line_height: Prop<Option<f32>>,
    pub(crate) color: Prop<Color>,
    pub(crate) align: Prop<Option<TextAlign>>,
    pub(crate) vertical_align: Prop<Option<TextAlign>>,
    pub(crate) overflow: Prop<Overflow>,
    pub(crate) underline: Prop<bool>,
    pub(crate) line_padding: Prop<(f32, f32)>,
    pub(crate) hang: Prop<usize>,
    pub(crate) marks: Prop<Vec<TextMark>>,
    pub(crate) glyphs: Prop<Vec<TextGlyph>>,
    pub(crate) carets: Prop<Vec<TextCaret>>,
    pub(crate) on_truncated: Callback<bool>,
    pub(crate) children: Children<TextChild>,
}

#[component]
pub fn Span(
    #[prop(default = None)] font: Prop<Option<FontId>>,
    #[prop(default = None)] size: Prop<Option<f32>>,
    #[prop(default = None)] family: Prop<Option<FontFamily>>,
    #[prop(default = None)] weight: Prop<Option<Weight>>,
    #[prop(default = None)] italic: Prop<Option<bool>>,
    #[prop(default = None)] color: Prop<Option<Color>>,
    #[prop(default = None)] underline: Prop<Option<bool>>,
    #[prop(default = None)] strikethrough: Prop<Option<bool>>,
    #[prop(default = None)] background: Prop<Option<SpanBackground>>,
    #[prop(default = false)] break_after: Prop<bool>,
    /// Isolates the run for bidi, as HTML's `<bdi>`: it takes its own direction, and the text
    /// around it sees it as one neutral character, so a right-to-left name cannot carry the
    /// words or punctuation beside it across itself. Text that quotes what someone typed (a
    /// name in a sentence) isolates it.
    #[prop(default = false)]
    isolate: Prop<bool>,
    children: Children<SpanText>,
) -> Span {
    crate::text_children::span(
        font,
        size,
        family,
        weight,
        italic,
        color,
        underline,
        strikethrough,
        background,
        break_after,
        isolate,
        children,
    )
}

#[component]
pub fn Icon(
    glyph: Prop<Option<Glyph>>,
    #[prop(default = None)] size: Prop<Option<f32>>,
    #[prop(default = 1.0)] scale: f32,
    #[prop(default = 0.0)] spacing_em: f32,
    #[prop(default = None)] color: Prop<Option<Color>>,
) -> Span {
    crate::text_children::icon(glyph, size, scale, spacing_em, color)
}

/// Room in a text that holds no bytes: `width` pixels, plus `share` of the width the text
/// wraps at (none while it wraps nowhere).
#[component]
pub fn Gap(#[prop(default = 0.0)] width: f32, #[prop(default = 0.0)] share: f32) -> Gap {
    Gap {
        width: GapWidth { px: width, share },
    }
}

/// A space `width` wide that holds one byte of the text (a space) and hangs past a line's end
/// as trailing spaces do: the room a text area keeps for a newline's marker, which never wraps
/// the line's last word and keeps its width beyond the edge for a mark or glyph over it. Its
/// line is as tall as text in `font` (the text's own when `None`) would make it.
#[component]
pub fn Blank(width: f32, #[prop(default = None)] font: Option<FontId>) -> Blank {
    Blank { width, font }
}

#[component]
pub fn TextItem(
    at: Option<Prop<Option<usize>>>,
    text: Option<Prop<Option<Rc<str>>>>,
    children: Option<Child>,
) -> TextItem {
    Active::text_item(TextItemProps { at, text, children })
}

/// What a core is handed to build a [`TextItem`].
pub(crate) struct TextItemProps {
    pub(crate) at: Option<Prop<Option<usize>>>,
    pub(crate) text: Option<Prop<Option<Rc<str>>>>,
    pub(crate) children: Option<Child>,
}

#[component]
pub fn Break() -> Break {
    Break {}
}
