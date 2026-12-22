use beui_components_unstyled as unstyled;
use beui_components_unstyled::{
    LeafStyle, TextFold, TextGutter, TextInline, TextLeaf, TextRow, TextRuns, TextTone,
    WidgetHandle,
};
use beui_text_editor_core::{SynHlColorScope, SynHlStyle};
use beui_view::primitives::{self, Span};
use beui_view::reactive::*;
use beui_view::types::icons::{ICON_CHEVRON_DOWN, ICON_CHEVRON_RIGHT};
use beui_view::types::{
    Color, Direction, FontId, SpanBackground, TextAlign, TextGlyph, TextMark, Vec2,
};

use super::DocumentMarker;
use crate::frame::{ColorRole, Frame, Radius};
use crate::list::List;
use crate::text::{TextColor, TextSize};
use crate::theme::{ThemeStore, use_theme};
use crate::tokens::{Padding, Size, Space};

const PLACEHOLDER_ALPHA: f32 = 0.4;
const REMOTE_SELECTION_ALPHA: f32 = 70.0 / 255.0;
const RUN_CHIP_HEIGHT: Size = Size::Xs;
const RUN_CHIP_PADDING: Space = Space::Xs;
const RUN_CHIP_RADIUS: Radius = Radius::Custom(3.0);
const WIDGET_HEIGHT: Size = Size::Md;
const WIDGET_RADIUS: Radius = Radius::Custom(5.0);
const WIDGET_ICON_WIDTH: Size = Size::Custom(26.0);
const CODE_OUTSET: Vec2 = Vec2::new(super::CODE_INSET, -1.0);
pub(super) const GUTTER_PADDING: Space = Space::Custom(10.0);
pub(super) const GUTTER_ARROW: TextSize = TextSize::Base;

/// What a text area's text is coloured in, for everything drawn in its rows.
#[derive(Clone, Copy)]
pub(super) struct TextInk {
    theme: ThemeStore,
    /// The one colour of all the text, else each piece has its syntax's.
    plain: Memo<Option<TextColor>>,
    /// The colours of those whose writing is told apart.
    authors: Memo<Vec<(u64, Color)>>,
}

impl TextInk {
    pub(super) fn new(plain: Memo<Option<TextColor>>, authors: Memo<Vec<(u64, Color)>>) -> Self {
        Self {
            theme: use_theme(),
            plain,
            authors,
        }
    }

    pub(super) fn body(&self) -> Color {
        self.scope(SynHlColorScope::MarkdownPlainText)
    }

    fn scope(&self, scope: SynHlColorScope) -> Color {
        match self.plain.get() {
            Some(color) => color.resolve(&self.theme),
            None => self.theme.syntax.get().scope(scope),
        }
    }

    fn author(&self, author: u64) -> Option<Color> {
        self.authors.with(|authors| {
            let named = authors.iter().find(|(named, _)| *named == author);
            named.map(|(_, color)| *color)
        })
    }

    fn tone(&self, tone: TextTone, syntax: Option<SynHlStyle>) -> Color {
        match tone {
            TextTone::Scope(scope) => self.scope(scope),
            TextTone::Author(author) => self.author(author).unwrap_or_else(|| {
                self.scope(syntax.map_or(SynHlColorScope::Unstyled, |style| style.color))
            }),
            TextTone::Removed(author) => self
                .author(author)
                .unwrap_or_else(|| self.theme.text_muted.get()),
            TextTone::Placeholder => match self.plain.get() {
                None | Some(TextColor::Default) => self.theme.text_muted.get(),
                Some(color) => color.resolve(&self.theme).scale_alpha(PLACEHOLDER_ALPHA),
            },
            TextTone::Fold => self.theme.text_muted.get(),
            TextTone::Unseen => Color::TRANSPARENT,
        }
    }
}

/// The ink of the text area drawn in, or the theme's outside one of ours.
pub(super) fn use_ink() -> TextInk {
    use_context::<TextInk>()
        .unwrap_or_else(|| TextInk::new(create_memo(|| None), create_memo(Vec::new)))
}

/// A row of a document's text, for an unstyled `TextArea`'s `text`.
#[component]
pub fn DocumentText(
    row: TextRow,
    /// Draws the list markers and rich text's inline items, else as a [`DocumentMarker`].
    marker: Option<RenderFn<unstyled::TextMarker, NodeId>>,
) -> NodeId {
    let ink = use_ink();
    let marker = marker.unwrap_or_else(|| {
        RenderFn::new(|marker: unstyled::TextMarker| {
            view! {
                <DocumentMarker marker />
            }
        })
    });
    view! {
        <RowText
            row
            ink
            item={Some(RenderFn::new(move |item: TextInline| match item {
                TextInline::Marker(it) => marker.call(it),
                TextInline::Widget(widget) => view! {
                    <WidgetPill widget />
                },
                TextInline::Run { label, author } => view! {
                    <RunChip label author />
                },
            }))}
        />
    }
}

/// The line of a field's text, for an unstyled `TextInput`'s `text`.
#[component]
pub fn FieldText(row: TextRow) -> NodeId {
    let ink = TextInk::new(
        create_memo(|| Some(TextColor::Default)),
        create_memo(Vec::new),
    );
    view! {
        <RowText row ink item=None />
    }
}

#[component]
fn RowText(row: TextRow, ink: TextInk, item: Option<RenderFn<TextInline, NodeId>>) -> NodeId {
    let theme = use_theme();
    let marks = create_memo(move || {
        let selected = theme.accent_soft.get();
        let mark = |selection: unstyled::TextSelection| {
            let color = selection
                .remote
                .map_or(selected, |color| color.scale_alpha(REMOTE_SELECTION_ALPHA));
            TextMark::new(selection.range, color)
        };
        row.selections
            .get()
            .into_iter()
            .map(mark)
            .collect::<Vec<_>>()
    });
    let glyphs = create_memo(move || {
        let color = ink.scope(SynHlColorScope::Invisible);
        let glyph = |invisible: unstyled::TextInvisible| {
            TextGlyph::new(invisible.range, invisible.glyph, invisible.font, color)
        };
        row.invisibles
            .get()
            .into_iter()
            .map(glyph)
            .collect::<Vec<_>>()
    });
    let carets = create_memo(move || {
        let color = theme.accent.get();
        let carets = row.carets.get();
        carets
            .into_iter()
            .map(|caret| caret.drawn(color))
            .collect::<Vec<_>>()
    });
    view! {
        <primitives::Text
            font={row.font}
            color={move || ink.body()}
            overflow={row.overflow}
            align={row.align}
            vertical_align={Some(TextAlign::Start)}
            line_padding={row.line_padding}
            hang={row.hang}
            marks
            glyphs
            carets
        >
            <TextRuns
                row
                run={move |leaf: TextLeaf| view! {
                    <Leaf leaf ink />
                }}
                item
            />
        </primitives::Text>
    }
}

#[component]
fn Leaf(leaf: TextLeaf, ink: TextInk) -> Span {
    let TextLeaf {
        text,
        style:
            LeafStyle {
                font,
                tone,
                underline,
                strikethrough,
            },
        syntax,
    } = leaf;
    let background = match syntax.is_some_and(|syntax| syntax.code) {
        true => Prop::dynamic(move || {
            Some(SpanBackground {
                color: ink.theme.shade.get(),
                radius: super::CODE_RADIUS.px(),
                outset: CODE_OUTSET,
            })
        }),
        false => Prop::Static(None),
    };
    view! {
        <Span
            font={Some(font)}
            color={create_memo(move || Some(ink.tone(tone, syntax)))}
            underline={Some(underline)}
            strikethrough={Some(strikethrough)}
            background
        >
            {text}
        </Span>
    }
}

/// A run's client and where in its writing it starts.
#[component]
fn RunChip(label: Memo<String>, author: Memo<u64>) -> NodeId {
    let ink = use_ink();
    view! {
        <Frame
            height=RUN_CHIP_HEIGHT
            fill=ColorRole::Pressed
            radius=RUN_CHIP_RADIUS
            padding={Padding::horizontal(RUN_CHIP_PADDING)}
        >
            <primitives::Text
                font={FontId::monospace(TextSize::Xs.px())}
                color={move || ink.tone(TextTone::Removed(author.get()), None)}
                align=TextAlign::Center
                vertical_align=TextAlign::Center
            >
                {label}
            </primitives::Text>
        </Frame>
    }
}

#[component]
fn WidgetPill(widget: WidgetHandle) -> NodeId {
    let ink = use_ink();
    let WidgetHandle {
        label,
        icon,
        broken,
        style,
    } = widget;
    let fill = create_memo(move || match broken.get() {
        true => ColorRole::DangerSoft,
        false => ColorRole::Pressed,
    });
    let color = create_memo(move || ink.tone(style.get().tone, None));
    let font = create_memo(move || style.get().font);
    view! {
        <Frame height=WIDGET_HEIGHT fill radius=WIDGET_RADIUS>
            <List direction=Direction::Horizontal spacing=Space::None>
                <Show value={move || icon.with(Option::is_some)}>
                    <Frame width=WIDGET_ICON_WIDTH>
                        <primitives::Text
                            font={FontId::proportional(TextSize::Lg.px())}
                            color
                            align=TextAlign::Center
                        >
                            <primitives::Icon glyph={icon} />
                        </primitives::Text>
                    </Frame>
                </Show>
                <primitives::Text font color vertical_align=TextAlign::Center>
                    {label}
                </primitives::Text>
            </List>
        </Frame>
    }
}

/// The gutter beside a document's line, for an unstyled `TextArea`'s `gutter`.
#[component]
pub fn DocumentGutter(gutter: TextGutter) -> NodeId {
    let TextGutter {
        number,
        font,
        above,
        height,
        folded,
        ..
    } = gutter;
    let theme = use_theme();
    let padding =
        create_memo(move || Padding::horizontal(GUTTER_PADDING).top(Space::Custom(above.get())));
    let height = create_memo(move || Size::Custom(height.get()));
    let arrow = create_memo(move || {
        folded.get().map(|folded| match folded {
            true => ICON_CHEVRON_RIGHT,
            false => ICON_CHEVRON_DOWN,
        })
    });
    view! {
        <Frame padding>
            <List direction=Direction::Horizontal spacing=Space::None>
                <TextFold gutter>
                    <Frame width={Size::Custom(GUTTER_ARROW.px())} height>
                        <primitives::Text
                            font={FontId::proportional(GUTTER_ARROW.px())}
                            color={theme.text_muted}
                            align=TextAlign::Center
                            vertical_align=TextAlign::Center
                        >
                            <primitives::Icon glyph={arrow} />
                        </primitives::Text>
                    </Frame>
                </TextFold>
                <ListItem grow=1.0>
                    <Frame height>
                        <primitives::Text font color={theme.text_muted} align=TextAlign::End>
                            {number}
                        </primitives::Text>
                    </Frame>
                </ListItem>
            </List>
        </Frame>
    }
}
