use be_lib_stable_hash::HashMap;

use be_lib_ui_types::ThemeKind;
use beui_tree::reactive::{IntoProp, Memo, Prop, ReadSignal, Signal};

use super::Color32;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ColorVar {
    id: u32,
    module: &'static str,
    name: &'static str,
}

#[macro_export]
macro_rules! color_var {
    ($($vis:vis $name:ident),+ $(,)?) => {
        $(
            $vis const $name: $crate::ColorVar =
                $crate::ColorVar::__declared_at(module_path!(), stringify!($name));
        )+
    };
}

/// The name of a set of colours that what lies on a surface is drawn in (a frame's `palette`): a
/// colour variable is there what the palette says it is, and else what the document says.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Palette(ColorVar);

#[macro_export]
macro_rules! color_palette {
    ($($vis:vis $name:ident),+ $(,)?) => {
        $(
            $vis const $name: $crate::Palette =
                $crate::Palette::__declared_at(module_path!(), stringify!($name));
        )+
    };
}

impl Palette {
    #[doc(hidden)]
    pub const fn __declared_at(module: &'static str, name: &'static str) -> Self {
        Self(ColorVar::__declared_at(module, name))
    }

    pub fn css_name(self) -> String {
        self.0.css_name()
    }

    pub const fn name(self) -> &'static str {
        self.0.name()
    }
}

impl ColorVar {
    #[doc(hidden)]
    pub const fn __declared_at(module: &'static str, name: &'static str) -> Self {
        let mut hash: u32 = 0x811c_9dc5;
        let parts = [module.as_bytes(), b"::", name.as_bytes()];
        let mut part = 0;
        while part < parts.len() {
            let bytes = parts[part];
            let mut index = 0;
            while index < bytes.len() {
                hash ^= bytes[index] as u32;
                hash = hash.wrapping_mul(0x0100_0193);
                index += 1;
            }
            part += 1;
        }
        Self {
            id: hash,
            module,
            name,
        }
    }

    /// Another variable of the same name for each `number`, for what is there any number of times
    /// with colours of its own.
    pub const fn numbered(self, number: u32) -> Self {
        let mut hash = self.id;
        let bytes = number.to_le_bytes();
        let mut index = 0;
        while index < bytes.len() {
            hash ^= bytes[index] as u32;
            hash = hash.wrapping_mul(0x0100_0193);
            index += 1;
        }
        Self { id: hash, ..self }
    }

    pub fn css_name(self) -> String {
        format!("v-{:08x}", self.id)
    }

    pub const fn name(self) -> &'static str {
        self.name
    }

    pub const fn module(self) -> &'static str {
        self.module
    }

    pub const fn color(self) -> Color {
        Color::var(self)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum ColorScheme {
    #[default]
    Light,
    Dark,
}

impl From<ThemeKind> for ColorScheme {
    fn from(theme: ThemeKind) -> Self {
        match theme {
            ThemeKind::Light | ThemeKind::EPaper => Self::Light,
            ThemeKind::Dark | ThemeKind::OledDark => Self::Dark,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct SchemeColors {
    pub light: Color32,
    pub dark: Color32,
}

impl SchemeColors {
    pub const fn new(light: Color32, dark: Color32) -> Self {
        Self { light, dark }
    }

    pub const fn both(color: Color32) -> Self {
        Self::new(color, color)
    }

    pub const fn get(self, scheme: ColorScheme) -> Color32 {
        match scheme {
            ColorScheme::Light => self.light,
            ColorScheme::Dark => self.dark,
        }
    }
}

pub type ColorDefinitions = HashMap<ColorVar, SchemeColors>;

/// What the colour variables of a document are, there and in each palette it has.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct ColorSheet {
    document: ColorDefinitions,
    palettes: HashMap<Palette, ColorDefinitions>,
}

impl ColorSheet {
    /// Adds `definitions` to those of `palette`, or of the document.
    pub fn define(&mut self, palette: Option<Palette>, definitions: &ColorDefinitions) {
        let into = match palette {
            Some(_) if definitions.is_empty() => return,
            Some(palette) => self.palettes.entry(palette).or_default(),
            None => &mut self.document,
        };
        into.extend(definitions.iter().map(|(var, colors)| (*var, *colors)));
    }

    pub fn document(&self) -> &ColorDefinitions {
        &self.document
    }

    pub fn palettes(&self) -> impl Iterator<Item = (Palette, &ColorDefinitions)> {
        self.palettes
            .iter()
            .map(|(palette, definitions)| (*palette, definitions))
    }

    /// Whether anything is another colour in `palette`.
    pub fn has(&self, palette: Palette) -> bool {
        self.palettes.contains_key(&palette)
    }

    pub fn resolve(&self, color: Color, palette: Option<Palette>, scheme: ColorScheme) -> Color32 {
        let palette = palette.and_then(|palette| self.palettes.get(&palette));
        color.resolve(|var| {
            palette
                .and_then(|palette| palette.get(&var))
                .or_else(|| self.document.get(&var))
                .map(|colors| colors.get(scheme))
        })
    }

    /// Whether what `self` draws may look otherwise with `next`: more than new names in it.
    pub fn redraws(&self, next: &Self) -> bool {
        let kept = |held: &ColorDefinitions, next: Option<&ColorDefinitions>| {
            held.iter()
                .all(|(var, colors)| next.and_then(|next| next.get(var)) == Some(colors))
        };
        let same_names = |palette: &Palette, held: &ColorDefinitions| {
            next.palettes
                .get(palette)
                .is_some_and(|next| next.len() == held.len())
        };
        // Nothing drawn has a colour whose name the document did not have.
        let tells = |(palette, added): (&Palette, &ColorDefinitions)| {
            !self.has(*palette) && added.keys().any(|var| self.document.contains_key(var))
        };
        !kept(&self.document, Some(&next.document))
            || next.palettes.iter().any(tells)
            || self.palettes.iter().any(|(palette, held)| {
                !same_names(palette, held) || !kept(held, next.palettes.get(palette))
            })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ColorSource {
    Literal(Color32),
    Var(ColorVar),
}

impl ColorSource {
    fn resolve(self, lookup: &impl Fn(ColorVar) -> Option<Color32>) -> Color32 {
        match self {
            Self::Literal(color) => color,
            Self::Var(var) => lookup(var).unwrap_or(Color32::TRANSPARENT),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Color {
    base: ColorSource,
    mixed: Option<(ColorSource, u8)>,
    alpha: u8,
}

impl Default for Color {
    fn default() -> Self {
        Self::TRANSPARENT
    }
}

impl Color {
    pub const TRANSPARENT: Self = Self::literal(Color32::TRANSPARENT);
    pub const BLACK: Self = Self::literal(Color32::BLACK);
    pub const WHITE: Self = Self::literal(Color32::WHITE);

    pub const fn literal(color: Color32) -> Self {
        Self {
            base: ColorSource::Literal(color),
            mixed: None,
            alpha: 255,
        }
    }

    pub const fn var(var: ColorVar) -> Self {
        Self {
            base: ColorSource::Var(var),
            mixed: None,
            alpha: 255,
        }
    }

    pub fn scale_alpha(self, factor: f32) -> Self {
        let alpha = (f32::from(self.alpha) * factor.clamp(0.0, 1.0)).round() as u8;
        Self { alpha, ..self }
    }

    pub fn mix(self, other: Color, share: f32) -> Self {
        debug_assert!(
            self.mixed.is_none() && other.mixed.is_none() && other.alpha == 255,
            "mix takes colours that are not mixed already, and an other colour of full alpha"
        );
        let share = (share.clamp(0.0, 1.0) * 255.0).round() as u8;
        Self {
            mixed: Some((other.base, share)),
            ..self
        }
    }

    pub fn source(self) -> ColorSource {
        self.base
    }

    pub fn mixed(self) -> Option<(ColorSource, f32)> {
        self.mixed
            .map(|(source, share)| (source, f32::from(share) / 255.0))
    }

    pub fn alpha_factor(self) -> f32 {
        f32::from(self.alpha) / 255.0
    }

    pub fn as_literal(self) -> Option<Color32> {
        let literal = |source| match source {
            ColorSource::Literal(color) => Some(color),
            ColorSource::Var(_) => None,
        };
        literal(self.base)?;
        if let Some((source, _)) = self.mixed {
            literal(source)?;
        }
        Some(self.resolve(|_| None))
    }

    pub fn is_clear(self) -> bool {
        self.alpha == 0 || self.as_literal().is_some_and(|color| color.alpha() == 0)
    }

    pub fn describe(self) -> String {
        let source = |source: ColorSource| match source {
            ColorSource::Literal(color) => super::format_hex(color, true),
            ColorSource::Var(var) => format!("var({})", var.name()),
        };
        let mut out = source(self.base);
        if let Some((other, share)) = self.mixed {
            out = format!(
                "{out} mixed {}% with {}",
                u32::from(share) * 100 / 255,
                source(other)
            );
        }
        if self.alpha != 255 {
            out = format!("{out} at {}%", u32::from(self.alpha) * 100 / 255);
        }
        out
    }

    pub fn resolve(self, lookup: impl Fn(ColorVar) -> Option<Color32>) -> Color32 {
        let base = self.base.resolve(&lookup);
        let color = match self.mixed {
            None => base,
            Some((other, share)) => mix(base, other.resolve(&lookup), f32::from(share) / 255.0),
        };
        match self.alpha {
            255 => color,
            alpha => color.scale_alpha(f32::from(alpha) / 255.0),
        }
    }
}

fn mix(from: Color32, to: Color32, share: f32) -> Color32 {
    let [from, to] = [from, to].map(|color| {
        let [red, green, blue, alpha] = color.to_array().map(f32::from);
        let alpha = alpha / 255.0;
        [red * alpha, green * alpha, blue * alpha, alpha]
    });
    let lerp = |index: usize| from[index] + (to[index] - from[index]) * share;
    let alpha = lerp(3);
    if alpha <= 0.0 {
        return Color32::TRANSPARENT;
    }
    let channel = |index: usize| (lerp(index) / alpha).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(
        channel(0),
        channel(1),
        channel(2),
        (alpha * 255.0).round() as u8,
    )
}

impl From<Color32> for Color {
    fn from(color: Color32) -> Self {
        Self::literal(color)
    }
}

impl From<ColorVar> for Color {
    fn from(var: ColorVar) -> Self {
        Self::var(var)
    }
}

macro_rules! into_color_prop {
    ($target:ty, $value:ty, $convert:expr) => {
        impl IntoProp<$target> for $value {
            fn into_prop(self) -> Prop<$target> {
                Prop::Static(self).map($convert)
            }
        }

        impl IntoProp<$target> for Prop<$value> {
            fn into_prop(self) -> Prop<$target> {
                self.map($convert)
            }
        }

        impl IntoProp<$target> for Memo<$value> {
            fn into_prop(self) -> Prop<$target> {
                IntoProp::<$value>::into_prop(self).map($convert)
            }
        }

        impl IntoProp<$target> for ReadSignal<$value> {
            fn into_prop(self) -> Prop<$target> {
                IntoProp::<$value>::into_prop(self).map($convert)
            }
        }

        impl IntoProp<$target> for Signal<$value> {
            fn into_prop(self) -> Prop<$target> {
                IntoProp::<$value>::into_prop(self).map($convert)
            }
        }
    };
}

into_color_prop!(Color, Color32, Color::literal);
into_color_prop!(Color, ColorVar, Color::var);

impl IntoProp<Option<Color>> for Color32 {
    fn into_prop(self) -> Prop<Option<Color>> {
        Prop::Static(Some(Color::literal(self)))
    }
}
