use std::cell::Cell;
use std::rc::Rc;

use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Color, Color32, ColorDefinitions, ColorVar, MainPointer, SchemeColors};

use crate::frame::{Border, ColorRole};
use crate::text::use_text_room;
use crate::tokens::{Length, Size, Space};

pub use beui_view::types::ThemeKind;

/// The theme's colour tokens; the one place theme colours live. The built-in
/// themes (`DARK`, `OLED`, `LIGHT`, `EPAPER`) are literal. A document
/// uses references instead (one CSS-style variable per token,
/// light values from `LIGHT` or `EPAPER`, dark from `DARK` or `OLED`), so the
/// colour scheme picks between them on either core and a prerendered page hydrates
/// unchanged. So does each `ThemeProvider`, with variables of its own that are its
/// theme's in either scheme. Add a field, with a value in every built-in theme, for a colour that
/// belongs to the theme rather than to one component.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Theme {
    pub kind: ThemeKind,
    pub background: Color32,
    pub surface: Color32,
    pub control: Color32,
    pub shade: Color32,
    pub hover: Color32,
    pub pressed: Color32,
    pub border: Color32,
    /// Around what floats, to tell it from what is beneath it, and around what can be picked.
    pub edge: Color32,
    /// Between two groups of a menu's rows. A dark theme's menu is as light as its `border`.
    pub menu_line: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    /// What need not be read: a separator in a text, what is not available.
    pub text_faint: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_active: Color32,
    /// Filled behind text in `on_accent`: a primary button, a count, a chosen day.
    pub accent_fill: Color32,
    pub accent_fill_hover: Color32,
    pub accent_fill_active: Color32,
    pub accent_soft: Color32,
    /// What is chosen: a row, a tile, a segment. `accent_soft` is only tinted.
    pub picked: Color32,
    pub picked_hover: Color32,
    /// Behind selected text.
    pub selection: Color32,
    pub on_accent: Color32,
    pub danger: Color32,
    pub danger_fill: Color32,
    pub danger_fill_hover: Color32,
    pub danger_fill_active: Color32,
    pub danger_soft: Color32,
    pub on_danger: Color32,
    pub warning: Color32,
    pub warning_soft: Color32,
    pub success: Color32,
    pub chart_1: Color32,
    pub chart_2: Color32,
    pub chart_3: Color32,
    pub chart_4: Color32,
    pub chart_5: Color32,
    pub chart_6: Color32,
    pub scroll_thumb: Color32,
    pub scroll_thumb_hover: Color32,
    pub scroll_thumb_active: Color32,
    pub track: Color32,
    pub track_hover: Color32,
    pub knob: Color32,
    /// What a control is filled with on a `Material::Panel`, hovered, and held down: seen through,
    /// so that it shows whatever colour the panel has. Darker than `held` counts on, or lighter in a
    /// dark theme, what is written there could not be read.
    pub on_panel: Color32,
    pub on_panel_hover: Color32,
    pub on_panel_pressed: Color32,
    /// A track there, which nothing is written on.
    pub on_panel_track: Color32,
    pub on_panel_track_hover: Color32,
    /// Whether every piece of a window is the one white, told apart by lines alone: a seam is a
    /// hairline, and a row of pieces ends in one. A chart's bars are told apart by
    /// stripes then, and the keyboard focus ring keeps a gap from the solid fill it is on or around.
    pub lined: bool,
    /// Around a control, and around a fill that says something, a hovered one, a tinted one or a
    /// track (`ColorRole::marks`), where the fill alone would not show it.
    pub control_outline: Option<Color32>,
    pub knob_outline: Option<Color32>,
    pub dim: Color32,
    /// Dims the program under a dialog, sheet or dock dialog.
    pub scrim: Color32,
    /// Dims under the command palette and launcher, leaving the program readable.
    pub scrim_soft: Color32,
    /// Dims under `Fullscreen`.
    pub scrim_strong: Color32,
    pub syntax: SyntaxColors,
}

impl Theme {
    pub const fn of(kind: ThemeKind) -> Self {
        match kind {
            ThemeKind::Dark => Self::DARK,
            ThemeKind::OledDark => Self::OLED,
            ThemeKind::Light => Self::LIGHT,
            ThemeKind::EPaper => Self::EPAPER,
        }
    }

    pub const DARK: Theme = Theme {
        kind: ThemeKind::Dark,
        background: Color32::from_rgb(14, 17, 23),
        surface: Color32::from_rgb(22, 26, 34),
        control: Color32::from_rgb(31, 37, 48),
        shade: Color32::from_rgb(31, 37, 48),
        hover: Color32::from_rgb(40, 48, 62),
        pressed: Color32::from_rgb(49, 58, 75),
        border: Color32::from_rgb(42, 50, 64),
        edge: Color32::from_rgb(74, 87, 112),
        menu_line: Color32::from_rgba_unmultiplied(154, 166, 186, 140),
        text: Color32::from_rgb(230, 235, 243),
        text_muted: Color32::from_rgb(154, 166, 186),
        text_faint: Color32::from_rgb(42, 50, 64),
        accent: Color32::from_rgb(82, 137, 255),
        accent_hover: Color32::from_rgb(110, 159, 255),
        accent_active: Color32::from_rgb(58, 106, 212),
        accent_fill: Color32::from_rgb(58, 106, 212),
        accent_fill_hover: Color32::from_rgb(50, 94, 194),
        accent_fill_active: Color32::from_rgb(42, 80, 168),
        accent_soft: Color32::from_rgb(33, 48, 84),
        picked: Color32::from_rgb(33, 48, 84),
        picked_hover: Color32::from_rgb(40, 58, 100),
        selection: Color32::from_rgb(33, 48, 84),
        on_accent: Color32::from_rgb(247, 250, 255),
        danger: Color32::from_rgb(255, 118, 117),
        danger_fill: Color32::from_rgb(214, 62, 62),
        danger_fill_hover: Color32::from_rgb(230, 84, 84),
        danger_fill_active: Color32::from_rgb(184, 46, 46),
        danger_soft: Color32::from_rgb(72, 32, 36),
        on_danger: Color32::from_rgb(255, 247, 247),
        warning: Color32::from_rgb(247, 190, 86),
        warning_soft: Color32::from_rgb(74, 53, 14),
        success: Color32::from_rgb(115, 209, 133),
        chart_1: Color32::from_rgb(68, 153, 221),
        chart_2: Color32::from_rgb(190, 75, 19),
        chart_3: Color32::from_rgb(57, 181, 65),
        chart_4: Color32::from_rgb(233, 61, 149),
        chart_5: Color32::from_rgb(140, 89, 243),
        chart_6: Color32::from_rgb(30, 129, 99),
        scroll_thumb: Color32::from_rgb(60, 71, 92),
        scroll_thumb_hover: Color32::from_rgb(84, 98, 124),
        scroll_thumb_active: Color32::from_rgb(110, 127, 158),
        track: Color32::from_rgb(48, 57, 73),
        track_hover: Color32::from_rgb(62, 73, 93),
        knob: Color32::from_rgb(226, 232, 244),
        on_panel: Color32::from_rgba_unmultiplied(255, 255, 255, 20),
        on_panel_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 40),
        on_panel_pressed: Color32::from_rgba_unmultiplied(255, 255, 255, 30),
        on_panel_track: Color32::from_rgba_unmultiplied(255, 255, 255, 51),
        on_panel_track_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 66),
        lined: false,
        control_outline: None,
        knob_outline: None,
        dim: Color32::from_rgba_unmultiplied(0, 0, 0, 96),
        scrim: Color32::from_rgba_unmultiplied(0, 0, 0, 150),
        scrim_soft: Color32::from_rgba_unmultiplied(0, 0, 0, 90),
        scrim_strong: Color32::from_rgba_unmultiplied(0, 0, 0, 230),
        syntax: DARK_SYNTAX,
    };

    pub const OLED: Theme = Theme {
        kind: ThemeKind::OledDark,
        background: Color32::BLACK,
        surface: Color32::BLACK,
        control: Color32::from_rgb(24, 27, 33),
        shade: Color32::from_rgb(24, 27, 33),
        hover: Color32::from_rgb(34, 39, 48),
        pressed: Color32::from_rgb(44, 50, 62),
        border: Color32::from_rgb(40, 45, 55),
        edge: Color32::from_rgb(72, 82, 102),
        menu_line: Color32::from_rgba_unmultiplied(154, 166, 186, 140),
        text: Color32::from_rgb(230, 235, 243),
        text_muted: Color32::from_rgb(154, 166, 186),
        text_faint: Color32::from_rgb(40, 45, 55),
        accent: Color32::from_rgb(82, 137, 255),
        accent_hover: Color32::from_rgb(110, 159, 255),
        accent_active: Color32::from_rgb(58, 106, 212),
        accent_fill: Color32::from_rgb(58, 106, 212),
        accent_fill_hover: Color32::from_rgb(50, 94, 194),
        accent_fill_active: Color32::from_rgb(42, 80, 168),
        accent_soft: Color32::from_rgb(22, 34, 62),
        picked: Color32::from_rgb(22, 34, 62),
        picked_hover: Color32::from_rgb(32, 48, 86),
        selection: Color32::from_rgb(22, 34, 62),
        on_accent: Color32::from_rgb(247, 250, 255),
        danger: Color32::from_rgb(255, 118, 117),
        danger_fill: Color32::from_rgb(214, 62, 62),
        danger_fill_hover: Color32::from_rgb(230, 84, 84),
        danger_fill_active: Color32::from_rgb(184, 46, 46),
        danger_soft: Color32::from_rgb(56, 22, 26),
        on_danger: Color32::from_rgb(255, 247, 247),
        warning: Color32::from_rgb(247, 190, 86),
        warning_soft: Color32::from_rgb(60, 42, 8),
        success: Color32::from_rgb(115, 209, 133),
        chart_1: Color32::from_rgb(68, 153, 221),
        chart_2: Color32::from_rgb(190, 75, 19),
        chart_3: Color32::from_rgb(57, 181, 65),
        chart_4: Color32::from_rgb(233, 61, 149),
        chart_5: Color32::from_rgb(140, 89, 243),
        chart_6: Color32::from_rgb(30, 129, 99),
        scroll_thumb: Color32::from_rgb(52, 60, 76),
        scroll_thumb_hover: Color32::from_rgb(78, 90, 114),
        scroll_thumb_active: Color32::from_rgb(110, 127, 158),
        track: Color32::from_rgb(40, 46, 58),
        track_hover: Color32::from_rgb(54, 62, 78),
        knob: Color32::from_rgb(226, 232, 244),
        on_panel: Color32::from_rgba_unmultiplied(255, 255, 255, 20),
        on_panel_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 40),
        on_panel_pressed: Color32::from_rgba_unmultiplied(255, 255, 255, 30),
        on_panel_track: Color32::from_rgba_unmultiplied(255, 255, 255, 51),
        on_panel_track_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 66),
        lined: false,
        control_outline: None,
        knob_outline: None,
        dim: Color32::from_rgba_unmultiplied(0, 0, 0, 96),
        scrim: Color32::from_rgba_unmultiplied(0, 0, 0, 150),
        scrim_soft: Color32::from_rgba_unmultiplied(0, 0, 0, 90),
        scrim_strong: Color32::from_rgba_unmultiplied(0, 0, 0, 230),
        syntax: DARK_SYNTAX,
    };

    pub const LIGHT: Theme = Theme {
        kind: ThemeKind::Light,
        background: Color32::from_rgb(243, 245, 248),
        surface: Color32::WHITE,
        control: Color32::from_rgb(230, 234, 240),
        shade: Color32::from_rgb(230, 234, 240),
        hover: Color32::from_rgb(221, 226, 234),
        pressed: Color32::from_rgb(212, 218, 228),
        border: Color32::from_rgb(208, 214, 224),
        edge: Color32::from_rgb(150, 160, 178),
        menu_line: Color32::from_rgb(208, 214, 224),
        text: Color32::from_rgb(24, 29, 38),
        text_muted: Color32::from_rgb(86, 96, 116),
        text_faint: Color32::from_rgb(208, 214, 224),
        accent: Color32::from_rgb(37, 99, 235),
        accent_hover: Color32::from_rgb(29, 84, 210),
        accent_active: Color32::from_rgb(24, 70, 180),
        accent_fill: Color32::from_rgb(37, 99, 235),
        accent_fill_hover: Color32::from_rgb(29, 84, 210),
        accent_fill_active: Color32::from_rgb(24, 70, 180),
        accent_soft: Color32::from_rgb(214, 228, 255),
        picked: Color32::from_rgb(214, 228, 255),
        picked_hover: Color32::from_rgb(202, 219, 254),
        selection: Color32::from_rgb(214, 228, 255),
        on_accent: Color32::WHITE,
        danger: Color32::from_rgb(200, 40, 40),
        danger_fill: Color32::from_rgb(200, 40, 40),
        danger_fill_hover: Color32::from_rgb(178, 32, 32),
        danger_fill_active: Color32::from_rgb(156, 26, 26),
        danger_soft: Color32::from_rgb(248, 214, 214),
        on_danger: Color32::WHITE,
        warning: Color32::from_rgb(170, 110, 0),
        warning_soft: Color32::from_rgb(255, 230, 170),
        success: Color32::from_rgb(30, 135, 60),
        chart_1: Color32::from_rgb(33, 127, 216),
        chart_2: Color32::from_rgb(226, 85, 0),
        chart_3: Color32::from_rgb(36, 147, 91),
        chart_4: Color32::from_rgb(205, 48, 161),
        chart_5: Color32::from_rgb(98, 56, 210),
        chart_6: Color32::from_rgb(28, 95, 49),
        scroll_thumb: Color32::from_rgb(190, 197, 210),
        scroll_thumb_hover: Color32::from_rgb(160, 169, 186),
        scroll_thumb_active: Color32::from_rgb(130, 141, 162),
        track: Color32::from_rgb(196, 203, 215),
        track_hover: Color32::from_rgb(178, 186, 200),
        knob: Color32::WHITE,
        on_panel: Color32::from_rgba_unmultiplied(16, 24, 40, 20),
        on_panel_hover: Color32::from_rgba_unmultiplied(16, 24, 40, 25),
        on_panel_pressed: Color32::from_rgba_unmultiplied(16, 24, 40, 12),
        on_panel_track: Color32::from_rgba_unmultiplied(16, 24, 40, 51),
        on_panel_track_hover: Color32::from_rgba_unmultiplied(16, 24, 40, 66),
        lined: false,
        control_outline: None,
        knob_outline: Some(Color32::from_rgb(190, 197, 210)),
        dim: Color32::from_rgba_unmultiplied(16, 24, 40, 40),
        scrim: Color32::from_rgba_unmultiplied(0, 0, 0, 150),
        scrim_soft: Color32::from_rgba_unmultiplied(0, 0, 0, 90),
        scrim_strong: Color32::from_rgba_unmultiplied(0, 0, 0, 230),
        syntax: LIGHT_SYNTAX,
    };

    /// For an e-paper panel, which shows solid white and solid black best: what is chosen or pressed
    /// is black, with what lies on it in the colours of `PICKED_ON_PAPER`, what the pointer is over
    /// or only has a tint is white with an outline, and all else is white. Grey is only for
    /// antialiasing, small parts and selected text. Nothing is dimmed, so what opens over a page has
    /// a line around it.
    pub const EPAPER: Theme = Theme {
        kind: ThemeKind::EPaper,
        background: Color32::WHITE,
        surface: Color32::WHITE,
        control: Color32::WHITE,
        shade: Color32::WHITE,
        hover: Color32::WHITE,
        pressed: Color32::BLACK,
        border: Color32::BLACK,
        edge: Color32::BLACK,
        menu_line: Color32::BLACK,
        text: Color32::BLACK,
        text_muted: Color32::from_gray(80),
        text_faint: Color32::from_gray(80),
        accent: Color32::BLACK,
        accent_hover: Color32::BLACK,
        accent_active: Color32::BLACK,
        accent_fill: Color32::BLACK,
        accent_fill_hover: Color32::BLACK,
        accent_fill_active: Color32::BLACK,
        accent_soft: Color32::WHITE,
        picked: Color32::BLACK,
        picked_hover: Color32::BLACK,
        selection: Color32::from_gray(212),
        on_accent: Color32::WHITE,
        danger: Color32::BLACK,
        danger_fill: Color32::BLACK,
        danger_fill_hover: Color32::BLACK,
        danger_fill_active: Color32::BLACK,
        danger_soft: Color32::WHITE,
        on_danger: Color32::WHITE,
        warning: Color32::from_gray(80),
        warning_soft: Color32::WHITE,
        success: Color32::from_gray(80),
        chart_1: Color32::BLACK,
        chart_2: Color32::BLACK,
        chart_3: Color32::BLACK,
        chart_4: Color32::BLACK,
        chart_5: Color32::BLACK,
        chart_6: Color32::BLACK,
        scroll_thumb: Color32::BLACK,
        scroll_thumb_hover: Color32::BLACK,
        scroll_thumb_active: Color32::BLACK,
        track: Color32::WHITE,
        track_hover: Color32::WHITE,
        knob: Color32::WHITE,
        on_panel: Color32::WHITE,
        on_panel_hover: Color32::WHITE,
        on_panel_pressed: Color32::BLACK,
        on_panel_track: Color32::WHITE,
        on_panel_track_hover: Color32::WHITE,
        lined: true,
        control_outline: Some(Color32::BLACK),
        knob_outline: Some(Color32::BLACK),
        dim: Color32::TRANSPARENT,
        scrim: Color32::TRANSPARENT,
        scrim_soft: Color32::TRANSPARENT,
        scrim_strong: Color32::WHITE,
        syntax: EPAPER_SYNTAX,
    };

    /// What lies on something `picked` or `pressed` is drawn in, where that is another ground than
    /// a page's.
    pub(crate) const fn on_picked(kind: ThemeKind) -> Option<Self> {
        match kind {
            ThemeKind::EPaper => Some(Self::PICKED_ON_PAPER),
            ThemeKind::Dark | ThemeKind::OledDark | ThemeKind::Light => None,
        }
    }

    /// What lies on the fill of a control, or of an area or a row that is pointed at or pressed, is
    /// filled with: one on another is still seen, and its states told apart. On a panel, both fills
    /// together are no more than what is written there is `held` for.
    fn on_fill(&self) -> Self {
        let on_panel = match self.kind {
            ThemeKind::Dark | ThemeKind::OledDark => [10, 21, 15],
            ThemeKind::Light => [11, 17, 6],
            ThemeKind::EPaper => return *self,
        };
        Self {
            control: self.hover,
            shade: self.hover,
            hover: self.pressed,
            pressed: between(self.hover, self.pressed),
            ..self.controls_at(on_panel)
        }
    }

    /// As `on_fill`, on one that is pointed at or pressed. What is written over a panel can't be read
    /// on any more of its controls' colour, so one there goes back towards the panel instead.
    fn on_hover(&self) -> Self {
        let (back, at) = match self.kind {
            ThemeKind::Dark | ThemeKind::OledDark => (Color32::BLACK, [90, 180, 135]),
            ThemeKind::Light => (Color32::WHITE, [150, 255, 200]),
            ThemeKind::EPaper => return *self,
        };
        let on_fill = Self {
            on_panel: back,
            ..self.on_fill()
        };
        on_fill.controls_at(at)
    }

    fn controls_at(&self, [rest, hover, pressed]: [u8; 3]) -> Self {
        let [red, green, blue, _] = self.on_panel.to_array();
        let at = |alpha| Color32::from_rgba_unmultiplied(red, green, blue, alpha);
        Self {
            on_panel: at(rest),
            on_panel_hover: at(hover),
            on_panel_pressed: at(pressed),
            ..*self
        }
    }

    const PICKED_ON_PAPER: Theme = Theme {
        kind: ThemeKind::EPaper,
        background: Color32::BLACK,
        surface: Color32::BLACK,
        control: Color32::BLACK,
        shade: Color32::BLACK,
        hover: Color32::BLACK,
        pressed: Color32::BLACK,
        border: Color32::WHITE,
        edge: Color32::WHITE,
        menu_line: Color32::WHITE,
        text: Color32::WHITE,
        text_muted: Color32::from_gray(190),
        text_faint: Color32::from_gray(190),
        accent: Color32::WHITE,
        accent_hover: Color32::WHITE,
        accent_active: Color32::WHITE,
        accent_fill: Color32::WHITE,
        accent_fill_hover: Color32::WHITE,
        accent_fill_active: Color32::WHITE,
        accent_soft: Color32::BLACK,
        picked: Color32::BLACK,
        picked_hover: Color32::BLACK,
        selection: Color32::from_gray(70),
        on_accent: Color32::BLACK,
        danger: Color32::WHITE,
        danger_fill: Color32::WHITE,
        danger_fill_hover: Color32::WHITE,
        danger_fill_active: Color32::WHITE,
        danger_soft: Color32::BLACK,
        on_danger: Color32::BLACK,
        warning: Color32::from_gray(190),
        warning_soft: Color32::BLACK,
        success: Color32::from_gray(190),
        chart_1: Color32::WHITE,
        chart_2: Color32::WHITE,
        chart_3: Color32::WHITE,
        chart_4: Color32::WHITE,
        chart_5: Color32::WHITE,
        chart_6: Color32::WHITE,
        scroll_thumb: Color32::WHITE,
        scroll_thumb_hover: Color32::WHITE,
        scroll_thumb_active: Color32::WHITE,
        track: Color32::BLACK,
        track_hover: Color32::BLACK,
        knob: Color32::BLACK,
        on_panel: Color32::BLACK,
        on_panel_hover: Color32::BLACK,
        on_panel_pressed: Color32::BLACK,
        on_panel_track: Color32::BLACK,
        on_panel_track_hover: Color32::BLACK,
        lined: true,
        control_outline: Some(Color32::WHITE),
        knob_outline: Some(Color32::WHITE),
        dim: Color32::TRANSPARENT,
        scrim: Color32::TRANSPARENT,
        scrim_soft: Color32::TRANSPARENT,
        scrim_strong: Color32::BLACK,
        syntax: PICKED_ON_PAPER_SYNTAX,
    };
}

const fn rgb(hex: u32) -> Color {
    Color::literal(Color32::from_rgb(
        (hex >> 16) as u8,
        (hex >> 8) as u8,
        hex as u8,
    ))
}

const DARK_SYNTAX: SyntaxColors = SyntaxColors {
    invalid: rgb(0xff0000),
    keyword: rgb(0x5ec4ff),
    keyword_storage: rgb(0x008b94),
    keyword_primitive_type: rgb(0x70e1e8),
    literal: rgb(0xe27e8d),
    literal_string: rgb(0x68a1f0),
    comment: rgb(0xff9d1c),
    punctuation: rgb(0x718ca1),
    punctuation_important: rgb(0xb7c5d3),
    variable: rgb(0x718ca1),
    variable_constant: rgb(0x8bd49c),
    variable_function: rgb(0x70e1e8),
    variable_mutable: rgb(0xb7c5d3),
    markdown_plain_text: rgb(0xffffff),
    markdown_symbol: rgb(0x5a6579),
    markdown_link: rgb(0x7aa5ff),
    markdown_code: rgb(0x8bd49c),
    unstyled: rgb(0xb7c5d3),
    invisible: rgb(0x43515c),
};

const LIGHT_SYNTAX: SyntaxColors = SyntaxColors {
    invalid: rgb(0xd1242f),
    keyword: rgb(0xcf222e),
    keyword_storage: rgb(0x953800),
    keyword_primitive_type: rgb(0x0550ae),
    literal: rgb(0x0550ae),
    literal_string: rgb(0x0a3069),
    comment: rgb(0x6e7781),
    punctuation: rgb(0x57606a),
    punctuation_important: rgb(0x24292f),
    variable: rgb(0x57606a),
    variable_constant: rgb(0x116329),
    variable_function: rgb(0x8250df),
    variable_mutable: rgb(0x24292f),
    markdown_plain_text: rgb(0x181d26),
    markdown_symbol: rgb(0x9ea8b7),
    markdown_link: rgb(0x1d54d2),
    markdown_code: rgb(0x116329),
    unstyled: rgb(0x24292f),
    invisible: rgb(0xc0c6cf),
};

const EPAPER_SYNTAX: SyntaxColors = SyntaxColors {
    comment: Color::literal(Color32::from_gray(80)),
    punctuation: Color::literal(Color32::from_gray(80)),
    markdown_symbol: Color::literal(Color32::from_gray(80)),
    invisible: Color::literal(Color32::from_gray(180)),
    ..SyntaxColors::uniform(Color::BLACK)
};

const PICKED_ON_PAPER_SYNTAX: SyntaxColors = SyntaxColors {
    comment: Color::literal(Color32::from_gray(190)),
    punctuation: Color::literal(Color32::from_gray(190)),
    markdown_symbol: Color::literal(Color32::from_gray(190)),
    invisible: Color::literal(Color32::from_gray(110)),
    ..SyntaxColors::uniform(Color::WHITE)
};

// What lies on something chosen or pressed is drawn in `PICKED`, and on a panel what lies on a
// control's fill, which is seen through, in `ON_FILL`, or `ON_HOVER` while it is pointed at or
// pressed.
beui_view::types::color_palette!(pub(crate) PICKED, pub(crate) ON_FILL, pub(crate) ON_HOVER);

macro_rules! color_roles {
    (roles: [$($role:ident),* $(,)?], outlines: [$($outline:ident),* $(,)?], syntax: [$($syntax:ident),* $(,)?] $(,)?) => {
        #[allow(non_upper_case_globals)]
        mod role_vars {
            beui_view::types::color_var!($(pub $role,)* $(pub $outline,)*);
        }

        #[allow(non_upper_case_globals)]
        mod syntax_vars {
            beui_view::types::color_var!($(pub $syntax,)*);
        }

        #[derive(Clone, Copy, PartialEq, Eq, Debug, Store)]
        pub struct ThemeTokens {
            pub kind: ThemeKind,
            pub referenced: bool,
            pub lined: bool,
            $(pub $role: Color,)*
            $(pub $outline: Option<Color>,)*
            pub syntax: SyntaxColors,
        }

        impl ThemeTokens {
            pub fn literal(theme: &Theme) -> Self {
                Self {
                    kind: theme.kind,
                    referenced: false,
                    lined: theme.lined,
                    $($role: theme.$role.into(),)*
                    $($outline: theme.$outline.map(Color::from),)*
                    syntax: theme.syntax,
                }
            }

            pub fn resolve(&self) -> Theme {
                Theme {
                    kind: self.kind,
                    lined: self.lined,
                    $($role: resolve_color(self.$role),)*
                    $($outline: self.$outline.map(resolve_color),)*
                    syntax: self.syntax,
                }
            }

            fn named(light: &Theme, dark: &Theme, vars: Vars) -> Self {
                Self {
                    kind: light.kind,
                    referenced: vars == Vars::Document,
                    lined: light.lined,
                    $($role: vars.of(role_vars::$role).color(),)*
                    $($outline: (light.$outline.is_some() || dark.$outline.is_some())
                        .then(|| vars.of(role_vars::$outline).color()),)*
                    syntax: SyntaxColors {
                        $($syntax: vars.of(syntax_vars::$syntax).color(),)*
                    },
                }
            }
        }

        impl Theme {
            fn definitions(light: &Theme, dark: &Theme, vars: Vars) -> ColorDefinitions {
                let syntax = |color: Color| color.as_literal().unwrap_or(Color32::TRANSPARENT);
                let outline = |color: Option<Color32>| color.unwrap_or(Color32::TRANSPARENT);
                ColorDefinitions::from_iter([
                    $((
                        vars.of(role_vars::$role),
                        SchemeColors::new(light.$role, dark.$role),
                    ),)*
                    $((
                        vars.of(role_vars::$outline),
                        SchemeColors::new(outline(light.$outline), outline(dark.$outline)),
                    ),)*
                    $((
                        vars.of(syntax_vars::$syntax),
                        SchemeColors::new(syntax(light.syntax.$syntax), syntax(dark.syntax.$syntax)),
                    ),)*
                ])
            }
        }
    };
}

pub type ThemeStore = ThemeTokensStore;

/// Whose variables a theme's colours are in: the document's, or a provider's of its own.
#[derive(Clone, Copy, PartialEq)]
enum Vars {
    Document,
    Provider(u32),
}

impl Vars {
    fn of(self, var: ColorVar) -> ColorVar {
        match self {
            Vars::Document => var,
            Vars::Provider(number) => var.numbered(number),
        }
    }

    /// Defines them as `themes`, light and dark, says, and what they are on something picked.
    fn define(self, themes: Memo<(Theme, Theme)>) {
        define_colors(create_memo(move || {
            let (light, dark) = themes.get();
            Theme::definitions(&light, &dark, self)
        }));
        define_palette(
            PICKED,
            create_memo(move || {
                let (light, dark) = themes.get();
                let on = |theme: &Theme| Theme::on_picked(theme.kind);
                match (on(&light), on(&dark)) {
                    (None, None) => ColorDefinitions::default(),
                    (on_light, on_dark) => {
                        let (light, dark) = (on_light.unwrap_or(light), on_dark.unwrap_or(dark));
                        Theme::definitions(&light, &dark, self)
                    }
                }
            }),
        );
        for (palette, on) in [
            (ON_FILL, Theme::on_fill as fn(&Theme) -> Theme),
            (ON_HOVER, Theme::on_hover),
        ] {
            define_palette(
                palette,
                create_memo(move || {
                    let (light, dark) = themes.get();
                    let (light, dark) = (on(&light), on(&dark));
                    let color = |var: ColorVar, of: fn(&Theme) -> Color32| {
                        (self.of(var), SchemeColors::new(of(&light), of(&dark)))
                    };
                    ColorDefinitions::from_iter([
                        color(role_vars::control, |theme| theme.control),
                        color(role_vars::shade, |theme| theme.shade),
                        color(role_vars::hover, |theme| theme.hover),
                        color(role_vars::pressed, |theme| theme.pressed),
                        color(role_vars::on_panel, |theme| theme.on_panel),
                        color(role_vars::on_panel_hover, |theme| theme.on_panel_hover),
                        color(role_vars::on_panel_pressed, |theme| theme.on_panel_pressed),
                    ])
                }),
            );
        }
    }
}

color_roles! {
    roles: [
        background, surface, control, shade, hover, pressed, border, edge, menu_line, text, text_muted, text_faint, accent,
        accent_hover, accent_active, accent_fill, accent_fill_hover, accent_fill_active, accent_soft, picked, picked_hover, selection, on_accent, danger, danger_fill,
        danger_fill_hover, danger_fill_active, danger_soft, on_danger, warning, warning_soft, success, chart_1,
        chart_2, chart_3, chart_4, chart_5, chart_6,
        scroll_thumb, scroll_thumb_hover, scroll_thumb_active, track, track_hover, knob, on_panel, on_panel_hover, on_panel_pressed,
        on_panel_track, on_panel_track_hover, dim, scrim, scrim_soft,
        scrim_strong,
    ],
    outlines: [control_outline, knob_outline],
    syntax: [
        invalid, keyword, keyword_storage, keyword_primitive_type, literal, literal_string, comment,
        punctuation, punctuation_important, variable, variable_constant, variable_function,
        variable_mutable, markdown_plain_text, markdown_symbol, markdown_link,
        markdown_code, unstyled, invisible,
    ],
}

impl Default for Theme {
    fn default() -> Self {
        Self::DARK
    }
}

#[component]
pub fn ThemeProvider(theme: Prop<Theme>, #[prop(children)] content: Build<NodeId>) -> NodeId {
    let providers = tree_local(|| Rc::new(Cell::new(0)));
    let vars = Vars::Provider(providers.replace(providers.get() + 1));
    let themes = create_memo(move || {
        let theme = theme.get();
        (theme, theme)
    });
    vars.define(themes);
    let named = move || {
        let (light, dark) = themes.get();
        ThemeTokens::named(&light, &dark, vars)
    };
    let store = ThemeStore::new(untrack(named));
    create_effect(move || store.set(named()));
    provide_context(store);
    content.call()
}

pub fn control_border(theme: &ThemeStore) -> Memo<Option<Border>> {
    let outline = theme.control_outline;
    create_memo(move || {
        outline
            .get()
            .map(|_| Border::new(ColorRole::ControlOutline))
    })
}

pub fn knob_border(theme: &ThemeStore) -> Memo<Option<Border>> {
    let outline = theme.knob_outline;
    create_memo(move || outline.get().map(|_| Border::new(ColorRole::KnobOutline)))
}

/// The line around an empty tick box or radio mark, which is all there is to see of it: a muted
/// colour shows on every surface, and a `lined` theme's line does. One that can't be changed has it
/// too: that it is empty is still to be read.
pub(crate) fn mark_border(theme: &ThemeStore) -> ColorRole {
    match theme.lined.get() {
        true => ColorRole::Border,
        false => ColorRole::TextMuted,
    }
}

/// The colour half way between two that are opaque.
fn between(one: Color32, other: Color32) -> Color32 {
    let ([red, green, blue, _], other) = (one.to_array(), other.to_array());
    Color32::from_rgb(
        red.midpoint(other[0]),
        green.midpoint(other[1]),
        blue.midpoint(other[2]),
    )
}

pub fn use_theme() -> ThemeStore {
    use_context::<ThemeStore>().unwrap_or_else(tree_theme_store)
}

fn scheme_kinds(kind: ThemeKind) -> (ThemeKind, ThemeKind) {
    let light = match kind {
        ThemeKind::EPaper => ThemeKind::EPaper,
        _ => ThemeKind::Light,
    };
    let dark = match kind {
        ThemeKind::OledDark => ThemeKind::OledDark,
        _ => ThemeKind::Dark,
    };
    (light, dark)
}

fn scheme_themes(kind: ThemeKind) -> (Theme, Theme) {
    let (light, dark) = scheme_kinds(kind);
    (Theme::of(light), Theme::of(dark))
}

pub type ThemedDefinitions = fn(light: ThemeKind, dark: ThemeKind) -> ColorDefinitions;

#[derive(Clone, Copy)]
struct ThemedColors(Signal<Vec<ThemedDefinitions>>);

pub fn define_themed_colors(definitions: ThemedDefinitions) {
    let preferences = use_preferences();
    let ThemedColors(held) = tree_local(|| {
        let held = create_signal(Vec::<ThemedDefinitions>::new());
        define_colors(create_memo(move || {
            let (light, dark) = scheme_kinds(preferences.get().theme);
            held.with(|held| {
                held.iter()
                    .flat_map(|define| define(light, dark))
                    .collect::<ColorDefinitions>()
            })
        }));
        ThemedColors(held)
    });
    let known = held.with_untracked(|held| {
        held.iter()
            .any(|known| std::ptr::fn_addr_eq(*known, definitions))
    });
    if !known {
        held.update(|held| held.push(definitions));
    }
}

/// How much of an icon of a colour of its own is the colour of text.
const ICON_INK: f32 = 0.2;

fn icon_ink(color: Color32, text: Color) -> Color {
    Color::from(color).mix(text, ICON_INK)
}

impl ThemeTokensStore {
    /// What `color`, which something has of its own, is drawn as: the colour of text on e-paper,
    /// which would only dither it.
    pub fn own_color(&self, color: Color32) -> Color {
        match self.lined.get() {
            true => self.text.get(),
            false => color.into(),
        }
    }

    /// What an icon that stands for a kind of `color` is drawn in: as much of the colour of text in
    /// it as has the icon stand out 3:1 on every surface of the light theme too, which the colours
    /// of kinds are not made for.
    pub fn icon_color(&self, color: Color32) -> Color {
        match self.lined.get() {
            true => self.text.get(),
            false => icon_ink(color, self.text.get()),
        }
    }

    /// A caller's own colour for each theme, in `var` as it has `define_themed_colors` define it: on
    /// e-paper an `own_color`.
    pub fn themed(&self, var: ColorVar, literal: impl FnOnce(ThemeKind) -> Color32) -> Color {
        match (self.lined.get(), self.referenced.get()) {
            (true, _) => self.text.get(),
            (false, true) => var.color(),
            (false, false) => literal(self.kind.get()).into(),
        }
    }
}

fn tree_theme_store() -> ThemeStore {
    tree_local(|| {
        let preferences = use_preferences();
        let kind = create_memo(move || preferences.get().theme);
        let themes = create_memo(move || scheme_themes(kind.get()));
        Vars::Document.define(themes);
        let referenced = move || {
            let (light, dark) = themes.get();
            ThemeTokens {
                kind: kind.get(),
                ..ThemeTokens::named(&light, &dark, Vars::Document)
            }
        };
        let store = ThemeStore::new(untrack(referenced));
        create_effect(move || store.set(referenced()));
        store
    })
}

/// How tall something of one line that is pressed is, a field or a row: `compact`, or under
/// `MainPointer::Coarse` tall enough to tap, and with the room the person's larger text needs.
pub fn use_tap_room(compact: impl IntoProp<Size>) -> Memo<Size> {
    let compact = compact.into_prop();
    let pointer = use_main_pointer();
    use_text_room(create_memo(move || match (pointer.get(), compact.get()) {
        (MainPointer::Coarse, compact) if compact.px() < Size::Touch.px() => Size::Touch,
        (_, compact) => compact,
    }))
}

/// The least height of what is pressed and is otherwise as tall as its content: enough to tap under
/// `MainPointer::Coarse`.
pub fn use_tap_height() -> Memo<Length> {
    let pointer = use_main_pointer();
    create_memo(move || match pointer.get() {
        MainPointer::Fine => Length::INTRINSIC,
        MainPointer::Coarse => Length::AtLeast(Size::Touch),
    })
}

pub const NARROW_WIDTH: f32 = 700.0;
/// How wide a dock shows a first page beside its panes from.
pub const BESIDE_WIDTH: f32 = 900.0;
pub const SHORT_HEIGHT: f32 = 500.0;
pub const PHONE_LANDSCAPE_WIDTH: f32 = 1000.0;

pub const SCROLLBAR_WIDTH: f32 = Size::Track.px() + Space::Xs2.px();
/// How far what scrolls fades at an edge it goes on past.
pub const SCROLL_FADE: f32 = 24.0;

mod syntax;
#[cfg(test)]
mod tests;

pub use syntax::SyntaxColors;
