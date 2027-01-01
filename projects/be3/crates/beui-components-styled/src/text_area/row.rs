use crate::state_shade::StateShade;
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{
    Lettering, TextFold, TextGutterHandle, TextInlineHandle, TextLeafHandle, TextRowHandle,
    TextRuns, TextTone, TextWidgetHandle,
};
use beui_text_editor_core::SynHlColorScope;
use beui_view::primitives::{self, Span};
use beui_view::reactive::*;
use beui_view::types::icons::{ICON_CHEVRON_DOWN, ICON_CHEVRON_RIGHT};
use beui_view::types::{
    Color, Direction, FontId, SpanBackground, TextAlign, TextGlyph, TextMark, Vec2,
};

use super::DocumentMarker;
use crate::frame::{ColorRole, Frame, Radius};
use crate::list::List;
use crate::material::{READABLE, SEEN, unavailable, within_panel};
use crate::text::{self, ICON_SCALE, TextColor, TextSize, use_text_room};
use crate::theme::{ThemeStore, use_theme};
use crate::tokens::{Padding, Size, Space};

const PLACEHOLDER_ALPHA: f32 = 0.4;
const REMOTE_SELECTION_ALPHA: f32 = 70.0 / 255.0;
const WIDGET_HEIGHT: Size = Size::Md;
const WIDGET_ICON_WIDTH: Size = Size::Custom(26.0);
const CODE_OUTSET: Vec2 = Vec2::new(super::CODE_INSET, -1.0);
pub(super) const GUTTER_PADDING: Space = Space::Custom(10.0);
pub(super) const GUTTER_ARROW: TextSize = TextSize::Body;

/// What a text area's text is coloured in, for everything drawn in its rows.
#[derive(Clone, Copy)]
pub(super) struct TextInk {
    theme: ThemeStore,
    /// The one colour of all the text, else each piece has its syntax's.
    plain: Memo<Option<TextColor>>,
    /// That as it can be read where the text lies, and a placeholder's, which is dimmer: read as
    /// easily, it would look like what was typed.
    written: Memo<Option<Color>>,
    muted: Memo<Color>,
}

impl TextInk {
    pub(super) fn new(plain: Memo<Option<TextColor>>) -> Self {
        let (ink, dim) = (text::use_ink(READABLE), text::use_ink(SEEN));
        Self {
            theme: use_theme(),
            plain,
            written: create_memo(move || plain.get().map(ink)),
            muted: create_memo(move || dim(TextColor::Muted)),
        }
    }

    pub(super) fn body(&self) -> Color {
        self.scope(SynHlColorScope::MarkdownPlainText)
    }

    fn scope(&self, scope: SynHlColorScope) -> Color {
        match self.written.get() {
            Some(color) => color,
            None => self.theme.syntax.get().scope(scope),
        }
    }

    fn tone(&self, tone: TextTone) -> Color {
        match tone {
            TextTone::Scope(scope) => self.scope(scope),
            TextTone::Placeholder => match self.plain.get() {
                None | Some(TextColor::Default | TextColor::Muted) => self.muted.get(),
                Some(_) => self.body().scale_alpha(PLACEHOLDER_ALPHA),
            },
            TextTone::Fold => self.muted.get(),
            TextTone::Unseen => Color::TRANSPARENT,
        }
    }
}

/// The ink of the text area drawn in, or the theme's outside one of ours.
pub(super) fn use_ink() -> TextInk {
    use_context::<TextInk>().unwrap_or_else(|| TextInk::new(create_memo(|| None)))
}

/// A row of a document's text, for an unstyled `TextArea`'s `text`.
#[component]
pub fn DocumentText(row: TextRowHandle) -> NodeId {
    let ink = use_ink();
    view! {
        <RowText
            row
            ink
            item={Some(RenderFn::new(move |item: TextInlineHandle| match item {
                TextInlineHandle::Marker(marker) => view! {
                    <DocumentMarker marker />
                },
                TextInlineHandle::Widget(widget) => view! {
                    <WidgetPill widget />
                },
            }))}
        />
    }
}

/// The line of a field's text, for an unstyled `TextInput`'s `text`, while that is `disabled` in the
/// colour of what can't be used. How strongly it is drawn then is its face's to say.
#[component]
pub fn FieldText(
    row: TextRowHandle,
    #[prop(default = false)] disabled: Prop<bool>,
    /// What is marked of the text, under what is selected of it.
    #[prop(default = Vec::new())]
    marks: Prop<Vec<TextMark>>,
) -> NodeId {
    let (color, _) = unavailable(disabled.memo(), || TextColor::Default);
    let ink = TextInk::new(create_memo(move || Some(color.get())));
    view! {
        <RowText row ink item=None under={marks} />
    }
}

#[component]
fn RowText(
    row: TextRowHandle,
    ink: TextInk,
    item: Option<RenderFn<TextInlineHandle, NodeId>>,
    #[prop(default = Vec::new())] under: Prop<Vec<TextMark>>,
) -> NodeId {
    let theme = use_theme();
    let marks = create_memo(move || {
        let selected = theme.selection.get();
        let lined = theme.lined.get();
        let mark = |selection: unstyled::TextSelection| {
            let color = match selection.remote {
                Some(color) if !lined => color.scale_alpha(REMOTE_SELECTION_ALPHA),
                _ => selected,
            };
            TextMark::new(selection.range, color)
        };
        let mut marks = under.get();
        marks.extend(row.selections.get().into_iter().map(mark));
        marks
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
                run={move |leaf: TextLeafHandle| view! {
                    <Leaf leaf ink />
                }}
                item
            />
        </primitives::Text>
    }
}

#[component]
fn Leaf(leaf: TextLeafHandle, ink: TextInk) -> Span {
    let TextLeafHandle {
        text,
        style:
            Lettering {
                font,
                tone,
                underline,
                strikethrough,
            },
        syntax,
    } = leaf;
    let on_panel = within_panel();
    let background = match syntax.is_some_and(|syntax| syntax.code) {
        true => Prop::dynamic(move || {
            Some(SpanBackground {
                color: ColorRole::Shade.resolve_fill(on_panel, &ink.theme),
                radius: super::CODE_RADIUS.px(),
                outset: CODE_OUTSET,
            })
        }),
        false => Prop::Static(None),
    };
    view! {
        <Span
            font={Some(font)}
            color={create_memo(move || Some(ink.tone(tone)))}
            underline={Some(underline)}
            strikethrough={Some(strikethrough)}
            background
        >
            {text}
        </Span>
    }
}

#[component]
fn WidgetPill(widget: TextWidgetHandle) -> NodeId {
    let ink = use_ink();
    let TextWidgetHandle {
        label,
        icon,
        broken,
        style,
    } = widget;
    let fill = create_memo(move || match broken.get() {
        true => ColorRole::DangerSoft,
        false => ColorRole::State(StateShade::Hover),
    });
    let color = create_memo(move || ink.tone(style.get().tone));
    let font = create_memo(move || style.get().font);
    let icon_width = use_text_room(WIDGET_ICON_WIDTH);
    let icon_font = create_memo(move || {
        let size = style.get().font.size * ICON_SCALE;
        FontId::proportional(size.min(icon_width.get().px()))
    });
    view! {
        <Frame height={use_text_room(WIDGET_HEIGHT)} fill radius=Radius::Inner>
            <List direction=Direction::Horizontal spacing=Space::None>
                <Show value={move || icon.with(Option::is_some)}>
                    <Frame width={icon_width}>
                        <primitives::Text font={icon_font} color align=TextAlign::Center>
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
pub fn DocumentGutter(gutter: TextGutterHandle) -> NodeId {
    let TextGutterHandle {
        number,
        font,
        above,
        height,
        folded,
        ..
    } = gutter;
    let theme = use_theme();
    let scale = use_text_scale();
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
                    <Frame
                        width={create_memo(move || Size::Custom(GUTTER_ARROW.at(scale.get())))}
                        height
                    >
                        <primitives::Text
                            font={move || FontId::proportional(GUTTER_ARROW.at(scale.get()))}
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
