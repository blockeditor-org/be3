use crate::reactive::view;
use crate::reactive::{
    BuildsNode, ChildSegment, ChildValue, Children, ComponentContext, Get, IntoChild, IntoSegment,
    Memo, NodeId, Prop, ReadSignal, Ready, ScopeContext, Signal,
};
use crate::reactive::{DynamicSegment, ForEach, create_memo};
use crate::types::icons::Glyph;
use crate::types::text::{FontPatch, IconSpan, Phrase, PhraseRun};
use crate::types::{Color, FontFamily, FontId, GapWidth, SpanBackground, Weight};

// Not boxed: a span is the child text has most of, and boxing it would allocate for every one
// to make the rarer children smaller.
#[allow(clippy::large_enum_variant)]
pub enum TextChild {
    Span(Span),
    Gap(Gap),
    Blank(Blank),
    Break(Break),
    Item(TextItem),
}

impl ChildValue for TextChild {
    fn finish_component(&mut self, component: &ComponentContext, scope: &ScopeContext) {
        match self {
            Self::Span(value) => value.finish_component(component, scope),
            Self::Gap(value) => value.finish_component(component, scope),
            Self::Blank(value) => value.finish_component(component, scope),
            Self::Break(value) => value.finish_component(component, scope),
            Self::Item(value) => value.finish_component(component, scope),
        }
    }
}

crate::child_type!(TextChild);

pub struct SpanText(pub(crate) Prop<String>);

crate::value_child_type!(SpanText);

type BuildControl = Box<dyn FnOnce(Prop<String>, Option<NodeId>) -> NodeId>;

pub struct Span {
    pub(crate) text: Prop<String>,
    pub(crate) font: Prop<FontPatch>,
    pub(crate) color: Prop<Option<Color>>,
    pub(crate) underline: Prop<Option<bool>>,
    pub(crate) strikethrough: Prop<Option<bool>>,
    pub(crate) background: Prop<Option<SpanBackground>>,
    pub(crate) break_after: Prop<bool>,
    pub(crate) isolate: Prop<bool>,
    pub(crate) icon: Option<IconSpan>,
    pub(crate) control: Option<BuildControl>,
}

impl ChildValue for Span {}

fn font_patch(
    font: Option<FontId>,
    size: Option<f32>,
    family: Option<FontFamily>,
    weight: Option<Weight>,
    italic: Option<bool>,
) -> FontPatch {
    let whole = font.map(FontPatch::from).unwrap_or_default();
    FontPatch {
        size: size.or(whole.size),
        family: family.or(whole.family),
        weight: weight.or(whole.weight),
        italic: italic.or(whole.italic),
    }
}

impl Span {
    pub(crate) fn plain(text: Prop<String>) -> Self {
        Self {
            text,
            font: Prop::Static(FontPatch::default()),
            color: Prop::Static(None),
            underline: Prop::Static(None),
            strikethrough: Prop::Static(None),
            background: Prop::Static(None),
            break_after: Prop::Static(false),
            isolate: Prop::Static(false),
            icon: None,
            control: None,
        }
    }

    pub(crate) fn is_plain(&self) -> bool {
        matches!(self.font, Prop::Static(font) if font == FontPatch::default())
            && matches!(self.color, Prop::Static(None))
            && matches!(self.underline, Prop::Static(None))
            && matches!(self.strikethrough, Prop::Static(None))
            && matches!(self.background, Prop::Static(None))
            && matches!(self.break_after, Prop::Static(false))
            && matches!(self.isolate, Prop::Static(false))
            && self.icon.is_none()
            && self.control.is_none()
    }

    /// Puts the node `build` makes over the span's characters, to take their input: an
    /// `Interactive` whose `hit_area` is `Area::Span`. `build` is handed the span's text and what
    /// the node goes around: the span's own element on the HTML core, and nothing on the native
    /// one, where the `Text` lays it over the characters.
    pub fn controlled_by(
        self,
        build: impl FnOnce(Prop<String>, Option<NodeId>) -> NodeId + 'static,
    ) -> Self {
        Self {
            control: Some(Box::new(build)),
            ..self
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn span(
    font: Prop<Option<FontId>>,
    size: Prop<Option<f32>>,
    family: Prop<Option<FontFamily>>,
    weight: Prop<Option<Weight>>,
    italic: Prop<Option<bool>>,
    color: Prop<Option<Color>>,
    underline: Prop<Option<bool>>,
    strikethrough: Prop<Option<bool>>,
    background: Prop<Option<SpanBackground>>,
    break_after: Prop<bool>,
    isolate: Prop<bool>,
    children: Children<SpanText>,
) -> Span {
    let text = match children.into_only() {
        Ok(SpanText(text)) => text,
        Err(children) => {
            let run = children.into_run();
            Prop::dynamic(move || run.items().iter().map(|piece| piece.0.get()).collect())
        }
    };
    let font = match (font, size, family, weight, italic) {
        (
            Prop::Static(font),
            Prop::Static(size),
            Prop::Static(family),
            Prop::Static(weight),
            Prop::Static(italic),
        ) => Prop::Static(font_patch(font, size, family, weight, italic)),
        (font, size, family, weight, italic) => Prop::dynamic(move || {
            font_patch(
                font.get(),
                size.get(),
                family.get(),
                weight.get(),
                italic.get(),
            )
        }),
    };
    Span {
        text,
        font,
        color,
        underline,
        strikethrough,
        background,
        break_after,
        isolate,
        icon: None,
        control: None,
    }
}

pub(crate) fn icon(
    glyph: Prop<Option<Glyph>>,
    size: Prop<Option<f32>>,
    scale: f32,
    spacing_em: f32,
    color: Prop<Option<Color>>,
) -> Span {
    Span {
        font: size.map(|size| FontPatch {
            size,
            ..FontPatch::default()
        }),
        color,
        icon: Some(IconSpan { scale, spacing_em }),
        ..Span::plain(
            glyph.map(|glyph| glyph.map_or_else(String::new, |glyph| glyph.as_str().to_owned())),
        )
    }
}

macro_rules! text_child_from {
    ($($ty:ty),*) => {
        $(
            impl IntoChild<TextChild> for $ty {
                fn into_child(self) -> TextChild {
                    TextChild::Span(Span::plain(beui_tree::reactive::IntoPropValue::<beui_tree::reactive::Prop<String>, _>::into_prop_value(self)))
                }
            }

            impl IntoSegment<TextChild> for $ty {
                fn into_segment(self) -> ChildSegment<TextChild> {
                    ChildSegment::One(self.into_child())
                }
            }

            impl IntoSegment<SpanText> for $ty {
                fn into_segment(self) -> ChildSegment<SpanText> {
                    ChildSegment::One(SpanText(beui_tree::reactive::IntoPropValue::<beui_tree::reactive::Prop<String>, _>::into_prop_value(self)))
                }
            }
        )*
    };
}

text_child_from!(
    &'static str,
    String,
    Prop<String>,
    Memo<String>,
    Memo<Ready<String>>,
    ReadSignal<String>,
    Signal<String>
);

impl Span {
    /// The span of a phrase's run `index`, following the phrase as it changes.
    fn of_run(phrase: Memo<Phrase>, index: usize) -> Self {
        let run = move |read: fn(&PhraseRun) -> String| {
            Prop::dynamic(move || phrase.with(|phrase| phrase.runs().get(index).map(read)))
        };
        Self {
            isolate: Prop::dynamic(move || {
                phrase.with(|phrase| phrase.runs().get(index).is_some_and(|run| run.isolate))
            }),
            ..Self::plain(run(|run| run.text.clone()).map(Option::unwrap_or_default))
        }
    }
}

macro_rules! text_counted {
    ($($ty:ty),*) => {
        $(impl crate::reactive::Counted for $ty {
            type Count = crate::reactive::CountOne;
        })*
    };
}

text_counted!(Span, Gap, Blank, Break, TextItem);

impl IntoSegment<TextChild> for Phrase {
    fn into_segment(self) -> ChildSegment<TextChild> {
        ChildSegment::Many(
            self.runs()
                .iter()
                .map(|run| {
                    TextChild::Span(Span {
                        isolate: Prop::Static(run.isolate),
                        ..Span::plain(Prop::Static(run.text.clone()))
                    })
                })
                .collect(),
        )
    }
}

/// A changing phrase keeps a span per run and changes only what each shows.
impl IntoSegment<TextChild> for Memo<Phrase> {
    fn into_segment(self) -> ChildSegment<TextChild> {
        let phrase = self;
        let keys: Memo<Vec<usize>> =
            create_memo(move || phrase.with(|phrase| (0..phrase.runs().len()).collect()));
        let runs: DynamicSegment<TextChild> = view! {
            <ForEach value={keys}>|index: usize| { Span::of_run(phrase, index) }</ForEach>
        };
        ChildSegment::Dynamic(runs)
    }
}

impl IntoSegment<TextChild> for Prop<Phrase> {
    fn into_segment(self) -> ChildSegment<TextChild> {
        match self {
            Prop::Static(phrase) => phrase.into_segment(),
            Prop::Dynamic(_) => {
                let phrase = self;
                create_memo(move || phrase.get()).into_segment()
            }
        }
    }
}

impl IntoChild<TextChild> for Span {
    fn into_child(self) -> TextChild {
        TextChild::Span(self)
    }
}

impl IntoChild<Span> for Span {
    fn into_child(self) -> Span {
        self
    }
}

impl IntoSegment<TextChild> for Span {
    fn into_segment(self) -> ChildSegment<TextChild> {
        ChildSegment::One(TextChild::Span(self))
    }
}

pub struct Gap {
    pub(crate) width: GapWidth,
}

impl ChildValue for Gap {}

impl IntoChild<TextChild> for Gap {
    fn into_child(self) -> TextChild {
        TextChild::Gap(self)
    }
}

impl IntoSegment<TextChild> for Gap {
    fn into_segment(self) -> ChildSegment<TextChild> {
        ChildSegment::One(TextChild::Gap(self))
    }
}

pub struct Blank {
    pub(crate) width: f32,
    pub(crate) font: Option<FontId>,
}

impl ChildValue for Blank {}

impl IntoChild<TextChild> for Blank {
    fn into_child(self) -> TextChild {
        TextChild::Blank(self)
    }
}

impl IntoSegment<TextChild> for Blank {
    fn into_segment(self) -> ChildSegment<TextChild> {
        ChildSegment::One(TextChild::Blank(self))
    }
}

pub struct Break {}

impl ChildValue for Break {}

impl IntoChild<TextChild> for Break {
    fn into_child(self) -> TextChild {
        TextChild::Break(self)
    }
}

impl IntoSegment<TextChild> for Break {
    fn into_segment(self) -> ChildSegment<TextChild> {
        ChildSegment::One(TextChild::Break(self))
    }
}

pub struct TextItem {
    pub(crate) node: NodeId,
    pub(crate) data: crate::core::text::ItemData,
}

impl BuildsNode for TextItem {
    fn built_node(&self) -> NodeId {
        self.node
    }
}

impl ChildValue for TextItem {
    fn finish_component(&mut self, component: &ComponentContext, scope: &ScopeContext) {
        self.node.finish_component(component, scope);
    }
}

impl IntoChild<TextChild> for TextItem {
    fn into_child(self) -> TextChild {
        TextChild::Item(self)
    }
}

impl IntoSegment<TextChild> for TextItem {
    fn into_segment(self) -> ChildSegment<TextChild> {
        ChildSegment::One(TextChild::Item(self))
    }
}

impl From<TextItem> for Children<TextChild> {
    fn from(item: TextItem) -> Self {
        Self::from(ChildSegment::One(TextChild::Item(item)))
    }
}
