use std::ops::Range;

use beui_text_editor_core::schema::basic;
use beui_text_editor_core::{LineLook, ListMarker, MarkSet, SynHlStyle, SyntaxHighlight};
use beui_view::primitives::*;
use beui_view::reactive::*;
use beui_view::types::icons::Glyph;
use beui_view::types::{
    Align, Align2, CaretHandle, Color, Extent, FontId, Overflow, Sides, TextAlign, TextCaret,
};

use super::Context;
use super::geometry::DocumentGeometry;
use super::lines::RowModel;
use super::rows::{Lettering, Row, RowTable, quote_in_text, quoted_nesting_em};
use super::state::TextAreaState;

/// A row of the area for its face to draw: the face returns a base `Text` in these, which the
/// area measures carets and presses against, holding the row's [`TextRuns`].
#[derive(Clone, Copy)]
pub struct TextRowHandle {
    pub font: Memo<FontId>,
    pub overflow: Memo<Overflow>,
    pub align: Memo<Option<TextAlign>>,
    pub line_padding: Memo<(f32, f32)>,
    pub hang: Memo<usize>,
    pub selections: Memo<Vec<TextSelection>>,
    pub invisibles: Memo<Vec<TextInvisible>>,
    pub carets: Memo<Vec<RowCaret>>,
    pub(super) cx: Context,
    pub(super) model: RowModel,
    /// Where the input method's anchor stands in the row, if it is on it.
    pub(super) anchor: Memo<Option<usize>>,
}

/// A part of a row that is selected, by who edits it here or by another person, in their colour.
#[derive(Clone, PartialEq, Debug)]
pub struct TextSelection {
    pub range: Range<usize>,
    pub remote: Option<Color>,
}

/// A character with nothing to see of its own (a selected space, a newline, a control character),
/// and the glyph to draw over its room.
#[derive(Clone, PartialEq, Debug)]
pub struct TextInvisible {
    pub range: Range<usize>,
    pub glyph: &'static str,
    pub font: FontId,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum CaretKind {
    /// Where typing goes: it blinks.
    Typing,
    /// Where what is dragged over the text would go.
    Drop,
    /// An end of a selection made by touch, or its caret, with the handle that drags it.
    Handle(CaretHandle),
    /// Another person's, in their colour.
    Remote(Color),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct RowCaret {
    pub at: usize,
    pub width: f32,
    pub kind: CaretKind,
}

impl RowCaret {
    /// The caret to give the row's `Text`, in `color` unless it is another person's.
    pub fn drawn(self, color: Color) -> TextCaret {
        let caret = |color| TextCaret::new(self.at, color, self.width);
        match self.kind {
            CaretKind::Typing => TextCaret {
                blink: true,
                ..caret(color)
            },
            CaretKind::Drop => caret(color),
            CaretKind::Handle(handle) => TextCaret {
                handle: Some(handle),
                ..caret(color)
            },
            CaretKind::Remote(color) => TextCaret {
                flag: true,
                ..caret(color)
            },
        }
    }
}

/// What a row holds in its text's flow, for the `item` face of [`TextRuns`].
pub enum TextInlineHandle {
    Marker(TextMarkerHandle),
    Widget(TextWidgetHandle),
}

#[derive(Clone, Copy)]
pub struct TextWidgetHandle {
    pub label: Memo<String>,
    pub icon: Memo<Option<Glyph>>,
    pub broken: Memo<bool>,
    pub style: Memo<Lettering>,
}

/// The gutter beside a row: its face draws `number` in `font`, and its folding arrow in a
/// [`TextFold`].
#[derive(Clone, Copy)]
pub struct TextGutterHandle {
    pub number: Memo<String>,
    pub font: Memo<FontId>,
    pub above: Memo<f32>,
    pub height: Memo<f32>,
    /// Whether the section this line starts is folded, `None` where none starts.
    pub folded: Memo<Option<bool>>,
    pub(super) fold: NodeRef,
}

/// Where a press folds or opens the section a gutter's line starts.
#[component]
pub fn TextFold(gutter: TextGutterHandle, children: Child) -> NodeId {
    let fold = gutter.fold;
    view! {
        <Frame @node_ref=&fold>{children}</Frame>
    }
}

#[derive(Clone)]
pub struct TextLeafHandle {
    pub text: String,
    pub style: Lettering,
    /// The document's own text says how it reads in its syntax.
    pub syntax: Option<SynHlStyle>,
}

#[derive(Clone, PartialEq, Debug)]
pub enum MarkerKind {
    Bullet,
    Number(usize),
    Check(bool),
    Void(MarkSet),
}

impl From<ListMarker> for MarkerKind {
    fn from(list: ListMarker) -> Self {
        match list {
            ListMarker::Bullet => MarkerKind::Bullet,
            ListMarker::Number(number) => MarkerKind::Number(number),
            ListMarker::Check(checked) => MarkerKind::Check(checked),
        }
    }
}

#[derive(Clone, Copy)]
pub struct TextMarkerHandle {
    pub(super) cx: Context,
    pub state: TextAreaState,
    pub line: usize,
    /// The marker's kind. Its variant, and whether a bullet is written (`written`), hold for the
    /// hook's life: the area builds the hook anew when they change, so a hook may choose what to
    /// draw from them once, untracked. What a kind carries (a number, a check) changes in place.
    pub kind: Memo<MarkerKind>,
    pub label: Memo<String>,
    pub depth: Memo<usize>,
    pub font: Memo<FontId>,
    pub(super) document: Memo<DocumentGeometry>,
    /// Whether there is a space between it and the text, as a dash just typed has none.
    pub(super) spaced: Memo<bool>,
    pub checked: Binding<bool>,
    pub disabled: Memo<bool>,
}

impl TextMarkerHandle {
    pub fn number(&self) -> Memo<String> {
        let (kind, label) = (self.kind, self.label);
        create_memo(move || match kind.get() {
            MarkerKind::Number(_) if !label.with(String::is_empty) => label.get(),
            MarkerKind::Number(number) => format!("{number}."),
            _ => String::new(),
        })
    }

    pub fn hollow(&self) -> Memo<bool> {
        let depth = self.depth;
        create_memo(move || depth.get() % 2 == 1)
    }

    pub fn written(&self) -> Memo<bool> {
        let label = self.label;
        create_memo(move || !label.with(String::is_empty))
    }

    /// The room after the marker, before the text: none until its space is typed, so the caret
    /// stands by the dash before that, and moves on to the text with it.
    pub fn gap(&self) -> Memo<Sides> {
        let (font, document, spaced) = (self.font, self.document, self.spaced);
        create_memo(move || match spaced.get() {
            true => Sides::ZERO.right(font.get().size * document.get().marker_gap_em),
            false => Sides::ZERO,
        })
    }
}

#[component]
pub fn MarkerColumn(marker: TextMarkerHandle, content: NodeId) -> NodeId {
    let (font, document) = (marker.font, marker.document);
    let gap = marker.gap();
    let width = create_memo(move || {
        Extent::at_least(font.get().size * document.get().marker_column_em + gap.get().right)
    });
    view! {
        <Frame width padding=gap align={Align2::new(Align::End, Align::Start)}>{content}</Frame>
    }
}

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub(super) struct Margin {
    left: f32,
    column: f32,
    right: f32,
    hangs: bool,
}

impl Margin {
    pub(super) fn centered(
        width: f32,
        size: f32,
        hangs: bool,
        document: &DocumentGeometry,
    ) -> Self {
        let lead = match hangs {
            true => size * document.margin_em,
            false => 0.0,
        };
        let column = (width - lead).min(size * document.column_max_em).max(0.0);
        let left = ((width - column) / 2.0).max(lead);
        Self {
            left,
            column,
            right: (width - column - left).max(0.0),
            hangs,
        }
    }
}

/// The parts of the `Margin`, each a signal of its own as every row reads some, and a view that
/// changes its width changes few: beside a narrow text only `column` does.
#[derive(Clone, Copy)]
pub(super) struct Margins {
    pub left: ReadSignal<f32>,
    pub column: ReadSignal<f32>,
    pub right: ReadSignal<f32>,
    pub hangs: ReadSignal<bool>,
}

impl Margins {
    pub fn of(margin: Memo<Margin>) -> Self {
        Self {
            left: create_linked_signal(move || margin.get().left).read_only(),
            column: create_linked_signal(move || margin.get().column).read_only(),
            right: create_linked_signal(move || margin.get().right).read_only(),
            hangs: create_linked_signal(move || margin.get().hangs).read_only(),
        }
    }
}

/// The widget that stands in place of a line, for the area's `block` to draw, and the room it has.
#[derive(Clone, Copy)]
pub struct TextBlockHandle {
    /// Which of the area's widgets it is.
    pub widget: usize,
    pub room: Memo<TextBlockRoom>,
}

/// The room of a widget that stands in place of its line: to the edges of the text's column, with
/// the padding around it, which are the page's where the text is no narrower than that. In a list it
/// starts where the item's text does.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct TextBlockRoom {
    pub width: f32,
    /// How far in from each of its sides the text's own lines lie.
    pub text: (f32, f32),
    /// Whether each of its sides is the page's, within the page's insets.
    pub page: (bool, bool),
}

/// How near the page's edge one laid out at it may be, in points: a rounding of its column.
const AT_EDGE: f32 = 0.5;

impl TextBlockRoom {
    pub(super) fn of(cx: &Context, row: &Row) -> Self {
        let (look, padding, margin) = (&row.look, cx.padding.get(), cx.margin);
        let (start, left) = (text_start(cx, look, row.outdent), margin.left.get());
        // Beside a marker it starts as the item's text does, where that hangs into the margin too.
        let nested = look.list.is_some() || look.continues || look.quote > 0;
        let before = match nested {
            true => 0.0,
            false => start - left,
        };
        let (left, right) = (start - before, margin.right.get());
        let gutter = cx.gutter.get();
        Self {
            width: (cx.view_width.get() - gutter - left - right).max(0.0),
            text: (before, padding.right),
            page: (left + gutter < AT_EDGE, right < AT_EDGE),
        }
    }
}

/// How far from the area's left the text of a line starts.
fn text_start(cx: &Context, look: &LineLook, outdent: f32) -> f32 {
    // Marks with no margin to hang into, or longer than it, start at the text's edge.
    let indent = cx.margin.left.get() + indent(look, cx.margin, cx.font_size, cx.document);
    cx.padding.get().left + (indent - outdent).max(0.0)
}

/// What a line hook lays out around a row's text. A hook starts the text at `left` plus
/// `code_lead` from the area's left: the area measures its content width from that
/// (`on_content_size`), not from where the text lands on screen. Around a widget in place of its line
/// the sides are its room's, and the line's own text keeps to the text's in it (`TextBlockRoom`).
#[derive(Clone, Copy)]
pub struct TextLineHandle {
    pub state: TextAreaState,
    model: RowModel,
    pub line: Memo<usize>,
    pub look: Memo<LineLook>,
    pub size: Memo<f32>,
    document: Memo<DocumentGeometry>,
    /// Where the document's own column starts, whatever the line is.
    pub column: Memo<f32>,
    pub left: Memo<f32>,
    pub right: Memo<f32>,
    pub code_padding: Memo<f32>,
    /// How far past `left` a code line's background starts: past its quote's gutter and any
    /// list nesting after it, which its row lays out before the text (`quote_in_text`).
    pub code_start: Memo<f32>,
    /// The code padding a line puts before its text: none where its row lays it out after the
    /// quote's gutter.
    pub code_lead: Memo<f32>,
    pub space: Memo<(f32, f32)>,
    pub table: Memo<Option<RowTable>>,
    /// How far short of the text's right edge a rule on this line ends, so a line hook draws
    /// it only as far as its characters' shares, where its carets and selection end.
    pub rule_short: Memo<f32>,
    /// How far past the text's left edge a rule on this line starts (past a quote's gutter).
    pub rule_start: Memo<f32>,
    pub text: NodeId,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct QuoteBar {
    pub level: usize,
    pub opens: bool,
    pub closes: bool,
}

impl TextLineHandle {
    pub(super) fn new(
        cx: Context,
        model: RowModel,
        room: Memo<Option<TextBlockRoom>>,
        text: NodeId,
    ) -> Self {
        let (size, document, padding, margin) = (cx.font_size, cx.document, cx.padding, cx.margin);
        let look = create_memo(move || model.row.get().look.clone());
        let table = create_memo(move || model.row.get().table.clone());
        let outdent = create_memo(move || model.row.get().outdent);
        let left = create_memo(move || {
            let start = look.with(|look| text_start(&cx, look, outdent.get()));
            start - room.get().map_or(0.0, |room| room.text.0)
        });
        let code_padding = create_memo(move || match look.get().code_block {
            true => cx.code_padding.get(),
            false => 0.0,
        });
        Self {
            state: cx.state,
            model,
            line: model.line,
            look,
            size,
            document,
            column: create_memo(move || padding.get().left + margin.left.get()),
            left,
            right: create_memo(move || {
                let past = table
                    .get()
                    .and_then(|table| table.edges.last().map(|edge| edge.0))
                    .map_or(0.0, |last| {
                        let end = padding.get().left + margin.left.get() + margin.column.get();
                        (left.get() + last + size.get() - end).max(0.0)
                    });
                let within = room.get().map_or(0.0, |room| room.text.1);
                padding.get().right - within + (margin.right.get() - past).max(0.0)
            }),
            code_padding,
            code_start: create_memo(move || {
                let (look, document) = (look.get(), document.get());
                match look.code_block && quote_in_text(&look) {
                    true => {
                        (look.quote as f32 * document.quote_indent_em
                            + quoted_nesting_em(&look, &document))
                            * size.get()
                    }
                    false => 0.0,
                }
            }),
            code_lead: create_memo(move || match quote_in_text(&look.get()) {
                true => 0.0,
                false => code_padding.get(),
            }),
            space: create_memo(move || model.row.get().space),
            table,
            rule_short: create_memo(move || model.row.get().rule_short),
            rule_start: create_memo(move || model.row.get().rule_start),
            text,
        }
    }

    pub fn quotes(&self) -> Memo<Vec<QuoteBar>> {
        let look = self.look;
        create_memo(move || {
            let look = look.get();
            (0..look.quote)
                .map(|level| QuoteBar {
                    level,
                    opens: level >= look.quote_above,
                    closes: level >= look.quote_below,
                })
                .collect()
        })
    }

    pub fn quote_indent(&self) -> Memo<f32> {
        let (size, document) = (self.size, self.document);
        create_memo(move || size.get() * document.get().quote_indent_em)
    }

    pub fn opens_code(&self) -> Memo<bool> {
        let look = self.look;
        create_memo(move || {
            let look = look.get();
            look.code_block && !look.code_above
        })
    }

    /// The language of the code block this line opens, nothing of a line that opens none.
    pub fn code_language(&self) -> Memo<String> {
        let (state, model) = (self.state, self.model);
        let opens = self.opens_code();
        let content = state.content();
        create_memo(move || {
            if !opens.get() {
                return String::new();
            }
            content.track();
            let start = model.start.get();
            state.with_snapshot(|snapshot| {
                snapshot
                    .formats
                    .as_deref()
                    .and_then(|formats| formats.block_at(start))
                    .and_then(|block| block.props.get(basic::CODE_BLOCK).cloned())
                    .and_then(|language| language.as_text().map(str::to_owned))
                    .unwrap_or_default()
            })
        })
    }

    pub fn code_text(&self) -> String {
        let start = untrack(|| self.model.start.get());
        self.state
            .with_snapshot(|snapshot| code_block_text(&snapshot.bytes, snapshot.highlight(), start))
    }
}

fn code_block_text(bytes: &[u8], highlight: &SyntaxHighlight, start: usize) -> String {
    let mut lines = Vec::new();
    let mut at = start.min(bytes.len());
    loop {
        let end = memchr::memchr(b'\n', &bytes[at..]).map_or(bytes.len(), |newline| at + newline);
        let look = highlight.line_look(at);
        lines.push(&bytes[look.marker.end.clamp(at, end)..end]);
        if !look.code_below || end >= bytes.len() {
            break;
        }
        at = end + 1;
    }
    let fence = |line: &[u8]| {
        let trimmed = line.trim_ascii_start();
        trimmed.starts_with(b"```") || trimmed.starts_with(b"~~~")
    };
    let indent = match lines.first() {
        Some(first) if fence(first) => {
            let indent = first.len() - first.trim_ascii_start().len();
            lines.remove(0);
            if lines.last().is_some_and(|last| fence(last)) {
                lines.pop();
            }
            indent
        }
        _ => lines
            .iter()
            .filter(|line| !line.trim_ascii().is_empty())
            .map(|line| line.len() - line.trim_ascii_start().len())
            .min()
            .unwrap_or(0),
    };
    let lines: Vec<String> = lines
        .iter()
        .map(|line| {
            let strip = line.len() - line.trim_ascii_start().len();
            String::from_utf8_lossy(&line[strip.min(indent)..]).into_owned()
        })
        .collect();
    lines.join("\n")
}

/// How far past the margin a line's list and quote take its text.
fn indent(
    look: &LineLook,
    margin: Margins,
    size: Memo<f32>,
    document: Memo<DocumentGeometry>,
) -> f32 {
    // A list's code line is nested as its continuation lines are (`quoted_nesting_em`).
    let listed = look.list.is_some() || look.continues || look.code_block && look.depth > 0;
    // A row that lays its quote's gutter out itself lays the nesting after it too.
    if quote_in_text(look) || !listed && look.quote == 0 {
        return 0.0;
    }
    let levels = match listed {
        true => look.depth as f32 + f32::from(u8::from(look.continues)),
        false => 0.0,
    };
    let document = document.get();
    let hung = listed && look.quote == 0 && margin.hangs.get();
    let nested = (levels - f32::from(u8::from(hung))) * document.list_indent_em();
    (look.quote as f32 * document.quote_indent_em + nested) * size.get()
}

#[component]
pub fn PlainLine(line: TextLineHandle) -> NodeId {
    let (left, right, code) = (line.left, line.right, line.code_padding);
    let lead = line.code_lead;
    let padding = create_memo(move || {
        let (above, below) = line.space.get();
        Sides::new(
            left.get() + lead.get(),
            above,
            right.get() + code.get(),
            below,
        )
    });
    let text = line.text;
    view! {
        <Frame padding>{text}</Frame>
    }
}
