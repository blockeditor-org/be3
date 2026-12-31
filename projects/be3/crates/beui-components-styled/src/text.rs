use crate::state_shade::StateShade;
use beui_view::primitives;
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Color;
use beui_view::types::{FontFamily, FontId, Overflow, TextAlign};
use beui_view::types::{TextCaret, TextMark, TextScale};

use crate::frame::ColorRole;
use crate::material::{READABLE, SEEN, has_glass, held, within_panel};
use crate::theme::{ThemeStore, use_theme};
use crate::tokens::{Size, Space};
use beui_view::types::SpanBackground;
use beui_view::types::Vec2;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum TextSize {
    Xs,
    Sm,
    Base,
    Lg,
    Xl,
    Xl2,
    Xl3,
    Xl4,
    Xl5,
    Custom(f32),
}

impl TextSize {
    pub const ALL: [TextSize; 9] = [
        TextSize::Xs,
        TextSize::Sm,
        TextSize::Base,
        TextSize::Lg,
        TextSize::Xl,
        TextSize::Xl2,
        TextSize::Xl3,
        TextSize::Xl4,
        TextSize::Xl5,
    ];

    pub const fn px(self) -> f32 {
        match self {
            TextSize::Xs => 10.0,
            TextSize::Sm => 12.0,
            TextSize::Base => TextScale::BODY,
            TextSize::Lg => 16.0,
            TextSize::Xl => 20.0,
            TextSize::Xl2 => 24.0,
            TextSize::Xl3 => 30.0,
            TextSize::Xl4 => 36.0,
            TextSize::Xl5 => 48.0,
            TextSize::Custom(px) => px,
        }
    }

    /// What it is drawn at where text is shown `scale` times as large (`use_text_scale`), in whole
    /// points, which are drawn sharpest and keep every size apart from the next. A `Custom` size
    /// says itself what it is drawn at, as text in a zoomed world does. What is large already grows
    /// no more than text of the usual size does, as on Android: a heading twice as large would leave
    /// no room for what it heads.
    pub fn at(self, scale: TextScale) -> f32 {
        match self {
            TextSize::Custom(px) => px,
            named => {
                let px = named.px();
                (px + px.min(TextSize::Base.px()) * (scale.get() - 1.0)).round()
            }
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            TextSize::Xs => "xs",
            TextSize::Sm => "sm",
            TextSize::Base => "base",
            TextSize::Lg => "lg",
            TextSize::Xl => "xl",
            TextSize::Xl2 => "2xl",
            TextSize::Xl3 => "3xl",
            TextSize::Xl4 => "4xl",
            TextSize::Xl5 => "5xl",
            TextSize::Custom(_) => "custom",
        }
    }
}

impl Eq for TextSize {}

impl std::hash::Hash for TextSize {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.px().to_bits().hash(state);
    }
}

pub const ICON_SCALE: f32 = 16.0 / 14.0;
pub const ICON_SPACING_EM: f32 = 2.0 / 9.0;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Weight {
    Normal,
    Bold,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Family {
    Sans,
    Mono,
}

impl Family {
    pub const fn font(self) -> FontFamily {
        match self {
            Family::Sans => FontFamily::Proportional,
            Family::Mono => FontFamily::Monospace,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum TextColor {
    None,
    Default,
    Muted,
    Faint,
    Accent,
    OnAccent,
    OnDanger,
    Danger,
    Warning,
    Success,
    /// As `ColorRole::State`.
    State(StateShade),
    Custom(Color),
}

impl TextColor {
    pub const ROLES: [TextColor; 11] = [
        TextColor::Default,
        TextColor::Muted,
        TextColor::Faint,
        TextColor::Accent,
        TextColor::State(StateShade::AccentHover),
        TextColor::State(StateShade::AccentActive),
        TextColor::OnAccent,
        TextColor::OnDanger,
        TextColor::Danger,
        TextColor::Warning,
        TextColor::Success,
    ];

    pub fn resolve(self, theme: &ThemeStore) -> Color {
        match self {
            TextColor::None => Color::TRANSPARENT,
            TextColor::Default => theme.text.get(),
            TextColor::Muted => theme.text_muted.get(),
            TextColor::Faint => theme.text_faint.get(),
            TextColor::Accent => theme.accent.get(),
            TextColor::OnAccent => theme.on_accent.get(),
            TextColor::OnDanger => theme.on_danger.get(),
            TextColor::Danger => theme.danger.get(),
            TextColor::Warning => theme.warning.get(),
            TextColor::Success => theme.success.get(),
            TextColor::State(shade) => shade.resolve(theme),
            TextColor::Custom(color) => color,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            TextColor::None => "none",
            TextColor::Default => "default",
            TextColor::Muted => "muted",
            TextColor::Faint => "faint",
            TextColor::Accent => "accent",
            TextColor::OnAccent => "on accent",
            TextColor::OnDanger => "on danger",
            TextColor::Danger => "danger",
            TextColor::Warning => "warning",
            TextColor::Success => "success",
            TextColor::State(shade) => shade.name(),
            TextColor::Custom(_) => "custom",
        }
    }
}

impl From<Color> for TextColor {
    fn from(color: Color) -> Self {
        TextColor::Custom(color)
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct TextStyle {
    pub size: Option<TextSize>,
    pub weight: Option<Weight>,
    pub family: Option<Family>,
    pub italic: Option<bool>,
    pub color: Option<TextColor>,
    pub heading: Option<u8>,
}

impl TextStyle {
    pub const BODY: TextStyle = TextStyle::new();
    pub const CAPTION: TextStyle = TextStyle::new().size(TextSize::Sm).color(TextColor::Muted);
    pub const HEADING: TextStyle = TextStyle::new().size(TextSize::Lg).heading(2);
    pub const TITLE: TextStyle = TextStyle::new().size(TextSize::Xl).heading(1);
    pub const DISPLAY: TextStyle = TextStyle::new().size(TextSize::Xl5);
    pub const CODE: TextStyle = TextStyle::new().size(TextSize::Sm).family(Family::Mono);

    pub const fn new() -> Self {
        Self {
            size: None,
            weight: None,
            family: None,
            italic: None,
            color: None,
            heading: None,
        }
    }

    pub const fn size(self, size: TextSize) -> Self {
        Self {
            size: Some(size),
            ..self
        }
    }

    pub const fn weight(self, weight: Weight) -> Self {
        Self {
            weight: Some(weight),
            ..self
        }
    }

    pub const fn bold(self) -> Self {
        self.weight(Weight::Bold)
    }

    pub const fn family(self, family: Family) -> Self {
        Self {
            family: Some(family),
            ..self
        }
    }

    pub const fn italic(self, italic: bool) -> Self {
        Self {
            italic: Some(italic),
            ..self
        }
    }

    pub const fn color(self, color: TextColor) -> Self {
        Self {
            color: Some(color),
            ..self
        }
    }

    pub const fn heading(self, level: u8) -> Self {
        Self {
            heading: Some(level),
            ..self
        }
    }

    pub fn over(self, base: TextStyle) -> TextStyle {
        TextStyle {
            size: self.size.or(base.size),
            weight: self.weight.or(base.weight),
            family: self.family.or(base.family),
            italic: self.italic.or(base.italic),
            color: self.color.or(base.color),
            heading: self.heading.or(base.heading),
        }
    }

    /// The font it is drawn in where the person has text shown `scale` times as large
    /// (`use_text_scale`).
    pub fn font(self, scale: TextScale) -> FontId {
        FontId::new(
            self.size.unwrap_or(TextSize::Base).at(scale),
            self.family.unwrap_or(Family::Sans).font(),
        )
        .bold(self.weight == Some(Weight::Bold))
        .italic(self.italic.unwrap_or(false))
    }
}

/// The largest body text that everything of a fixed size has room for as it is: a phone's.
const ROOM_FOR: f32 = 16.0;

/// `size`, a height or a width that holds text, with the room that text larger than `ROOM_FOR` needs
/// (`use_text_scale`).
pub fn use_text_room(size: impl IntoProp<Size>) -> Memo<Size> {
    let size = size.into_prop();
    let scale = use_text_scale();
    create_memo(move || {
        let body = TextSize::Base.at(scale.get());
        match body > ROOM_FOR {
            true => Size::Custom(size.get().px() * body / ROOM_FOR),
            false => size.get(),
        }
    })
}

/// How large an icon beside text of `size` is shown, for what holds it.
pub fn use_icon_size(size: impl IntoProp<TextSize>) -> Memo<Size> {
    let size = size.into_prop();
    let scale = use_text_scale();
    create_memo(move || Size::Custom(size.get().at(scale.get()) * ICON_SCALE))
}

#[derive(Clone, Copy)]
struct Inherited(Memo<TextStyle>);

fn inherited() -> Option<Memo<TextStyle>> {
    use_context::<Inherited>().map(|inherited| inherited.0)
}

/// Gives styled text created within it a style its own props override. It is
/// context, so it reaches what is created inside it, not what is laid out there:
/// text a render callback builds for an overlay takes the provider around where
/// the callback was written. A heading level is not inherited from it.
#[component]
pub fn TextStyleProvider(
    style: Prop<TextStyle>,
    #[prop(children)] content: Build<NodeId>,
) -> NodeId {
    provide_text_style(style);
    content.call()
}

/// As a [`TextStyleProvider`] does, for what the component that calls it creates from then on.
pub(crate) fn provide_text_style(style: Prop<TextStyle>) {
    let outer = inherited();
    let merged = create_memo(move || {
        let style = style.get();
        outer.map_or(style, |outer| style.over(outer.get()))
    });
    provide_context(Inherited(merged));
}

fn resolved(
    style: Option<Prop<TextStyle>>,
    size: Option<Prop<TextSize>>,
    weight: Option<Prop<Weight>>,
    family: Option<Prop<Family>>,
    italic: Option<Prop<bool>>,
    color: Option<Prop<TextColor>>,
) -> Memo<TextStyle> {
    let outer = inherited();
    create_memo(move || {
        let base = outer.map(|outer| outer.get()).unwrap_or_default();
        let own = style.as_ref().map(Prop::get).unwrap_or_default();
        TextStyle {
            size: size.as_ref().map(Prop::get),
            weight: weight.as_ref().map(Prop::get),
            family: family.as_ref().map(Prop::get),
            italic: italic.as_ref().map(Prop::get),
            color: color.as_ref().map(Prop::get),
            heading: None,
        }
        .over(own)
        .over(TextStyle {
            heading: None,
            ..base
        })
    })
}

#[component]
pub fn Text(
    style: Option<Prop<TextStyle>>,
    size: Option<Prop<TextSize>>,
    weight: Option<Prop<Weight>>,
    family: Option<Prop<Family>>,
    italic: Option<Prop<bool>>,
    color: Option<Prop<TextColor>>,
    #[prop(default = false)] underline: Prop<bool>,
    #[prop(default = None)] align: Prop<Option<TextAlign>>,
    #[prop(default = None)] vertical_align: Prop<Option<TextAlign>>,
    #[prop(default = Overflow::default())] overflow: Prop<Overflow>,
    #[prop(default = Vec::new())] marks: Prop<Vec<TextMark>>,
    #[prop(default = Vec::new())] carets: Prop<Vec<TextCaret>>,
    on_truncated: Callback<bool>,
    children: Children<TextChild>,
) -> NodeId {
    let ink = use_ink(READABLE);
    let style = resolved(style, size, weight, family, italic, color);
    if style.get_untracked().heading.is_some() {
        component_accessibility(create_memo(move || match style.get().heading {
            Some(level) => {
                let mut node = accesskit::Node::new(accesskit::Role::Heading);
                node.set_level(usize::from(level));
                node
            }
            None => accesskit::Node::new(accesskit::Role::Label),
        }));
    }
    let scale = use_text_scale();
    let font = create_memo(move || style.get().font(scale.get()));
    let color = create_memo(move || ink(style.get().color.unwrap_or(TextColor::Default)));
    view! {
        <primitives::Text
            font
            color
            underline
            align
            vertical_align
            overflow
            marks
            carets
            on_truncated
        >
            {children}
        </primitives::Text>
    }
}

#[derive(Clone, Copy)]
struct OnGlass(Memo<bool>);

/// Says whether the text of what the component holds lies on a piece of a window's frame, a bar or
/// a menu, which may be glass, so that its colours are ones that can be read there (`held`).
pub fn provide_on_glass(on: impl Fn() -> bool + 'static) {
    provide_context(OnGlass(create_memo(on)));
}

/// Says that a control's own fill lies under what the component holds while it is `filled`. It hides
/// what is around it, but on a panel, where it is seen through.
pub(crate) fn provide_on_fill(filled: impl Fn() -> bool + 'static) {
    if within_panel() {
        return;
    }
    let around = use_context::<OnGlass>();
    provide_on_glass(move || !filled() && around.is_some_and(|OnGlass(on)| on.get()));
}

/// The colour what is written in a role is drawn in where it is built, with `least` contrast where
/// that is on glass.
pub(crate) fn use_ink(least: f32) -> impl Fn(TextColor) -> Color + Copy + 'static {
    let theme = use_theme();
    let on_glass = use_context::<OnGlass>();
    move |role| match role {
        // Faint is for what need not be read, and these two lie on a fill of their own.
        TextColor::None | TextColor::Faint | TextColor::OnAccent | TextColor::OnDanger => {
            role.resolve(&theme)
        }
        role if on_glass.is_some_and(|OnGlass(on)| on.get()) && has_glass(theme.kind.get()) => {
            let color = resolve_color(role.resolve(&theme));
            Color::literal(held(color, theme.kind.get(), least))
        }
        role => role.resolve(&theme),
    }
}

fn scaled_part(
    size: Option<Prop<TextSize>>,
    at: fn(TextSize, TextScale) -> f32,
) -> Prop<Option<f32>> {
    match size {
        None => Prop::Static(None),
        Some(size) => {
            let scale = use_text_scale();
            Prop::dynamic(move || Some(at(size.get(), scale.get())))
        }
    }
}

fn color_part(color: Option<Prop<TextColor>>, least: f32) -> Prop<Option<Color>> {
    let ink = use_ink(least);
    match color {
        None => Prop::Static(None),
        Some(color) => Prop::dynamic(move || Some(ink(color.get()))),
    }
}

fn part<T: Copy + PartialEq + 'static, U: Clone + 'static>(
    prop: Option<Prop<T>>,
    map: impl Fn(T) -> U + 'static,
) -> Prop<Option<U>> {
    match prop {
        None => Prop::Static(None),
        Some(prop) => prop.map(move |value| Some(map(value))),
    }
}

/// What a search matched in a [`Text`], told apart on a selected row too, where its background is
/// the row's own, and by its weight where a theme's accent is the text's colour.
#[component]
pub fn Mark(children: Children<SpanText>) -> primitives::Span {
    view! {
        <Span weight=Weight::Bold color=TextColor::Accent background=ColorRole::AccentSoft>
            {children}
        </Span>
    }
}

#[component]
pub fn Span(
    size: Option<Prop<TextSize>>,
    weight: Option<Prop<Weight>>,
    family: Option<Prop<Family>>,
    italic: Option<Prop<bool>>,
    color: Option<Prop<TextColor>>,
    #[prop(default = None)] underline: Prop<Option<bool>>,
    #[prop(default = None)] strikethrough: Prop<Option<bool>>,
    #[prop(default = false)] break_after: Prop<bool>,
    /// Isolates the run for bidi (`primitives::Span`'s `isolate`).
    #[prop(default = false)]
    isolate: Prop<bool>,
    background: Option<Prop<ColorRole>>,
    children: Children<SpanText>,
) -> primitives::Span {
    let theme = use_theme();
    let on_panel = within_panel();
    let size = scaled_part(size, TextSize::at);
    let bold = part(weight, |weight| weight == Weight::Bold);
    let family = part(family, Family::font);
    let italic = part(italic, |italic| italic);
    let color = color_part(color, READABLE);
    let background = match background {
        None => Prop::Static(None),
        Some(fill) => Prop::dynamic(move || {
            Some(SpanBackground {
                color: fill.get().resolve_fill(on_panel, &theme),
                radius: 0.0,
                outset: Vec2::ZERO,
            })
        }),
    };
    view! {
        <primitives::Span
            size
            family
            bold
            italic
            color
            underline
            strikethrough
            background
            break_after
            isolate
        >
            {children}
        </primitives::Span>
    }
}

/// An icon in a line of text. A `color` of its own needs less contrast than the text's to be seen, so
/// on glass it keeps more of its hue than the same colour given to the [`Text`] around it.
#[component]
pub fn Icon(
    glyph: Prop<Option<beui_view::types::icons::Glyph>>,
    size: Option<Prop<TextSize>>,
    color: Option<Prop<TextColor>>,
) -> primitives::Span {
    let size = scaled_part(size, |size, scale| size.at(scale) * ICON_SCALE);
    let color = color_part(color, SEEN);
    view! {
        <primitives::Icon glyph size color scale=ICON_SCALE spacing_em=ICON_SPACING_EM />
    }
}

#[component]
pub fn Gap(width: Space) -> primitives::Gap {
    let width = width.px();
    view! {
        <primitives::Gap width />
    }
}
