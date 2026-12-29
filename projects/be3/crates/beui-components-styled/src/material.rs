use be_lib_glass_look::{GlassHang, GlassLook, GlassStain, NAME};
use beui_view::primitives;
use beui_view::reactive::NodeId;
use beui_view::reactive::{
    Child, Get, IntoProp, Memo, Prop, ReadSignal, Set, Signal, component, create_effect,
    create_memo, create_signal, measure, on_cleanup, provide_context, resolve_color, untrack,
    use_context, view,
};
use beui_view::types::{Align2, Color32, Direction, Effect, EffectPart, Sides, ThemeKind};

use crate::frame::{
    Border, ColorRole, Radius, border_outline, fill_color, focus_outline, over_insets, rounded,
};
use crate::state_shade::StateShade;
use crate::text::TextColor;
use crate::theme::use_theme;
use crate::tokens::{CornerSet, Length, Padding, Stroke};

/// What a piece of a window's frame, bar or menu is made of: glass where the window's host draws
/// glass, and else a plain fill. The layout is the same either way.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Material {
    /// Nothing: what is behind it shows, and no glass is there.
    None,
    /// What content lies on, in the content's own background. Only its edges are glass.
    Plate,
    /// The empty rest of a title bar or a bar: clear, so nothing is written on it.
    Bar,
    /// Tabs.
    Chrome,
    /// The chosen or focused one of them.
    Active,
    /// Menus and popovers.
    Panel,
    /// What closes a window.
    Danger,
    /// What lies between the pieces a frame holds: its fill shows there where they are not glass,
    /// and where they are, whatever is behind them all.
    Seam,
    /// The line between two pieces of the pane it lies in, which it cuts.
    Cut,
}

const NO_LIGHT: [f32; 3] = [0.0; 3];
/// How far a face that is written on scatters what is behind it, and that of a menu.
const FROST: f32 = 0.085;
const PANEL_FROST: f32 = 0.16;
/// How much of each colour glass takes from light along its way through, at full strength.
const TINT: [f32; 3] = [0.70, 0.19, 0.035];
const TINT_IN_DARK: f32 = 1.34;
/// Full strength would outline each piece in dark blue over a light plain colour.
const TINT_IN_LIGHT: f32 = 0.4;
/// How much of its edges' colour glass has at the full tint.
const EDGE_STRENGTH: f32 = 0.65;

fn luminance([red, green, blue]: [f32; 3]) -> f32 {
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

fn plus(light: [f32; 3], more: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|channel| light[channel] + more[channel])
}

impl Material {
    pub const ALL: [Material; 8] = [
        Material::Plate,
        Material::Bar,
        Material::Chrome,
        Material::Active,
        Material::Panel,
        Material::Danger,
        Material::Seam,
        Material::Cut,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Material::None => "none",
            Material::Plate => "plate",
            Material::Bar => "bar",
            Material::Chrome => "chrome",
            Material::Active => "active",
            Material::Panel => "panel",
            Material::Danger => "danger",
            Material::Seam => "seam",
            Material::Cut => "cut",
        }
    }

    /// What fills it where it is not glass.
    fn fill(self, hovered: bool) -> ColorRole {
        match (self, hovered) {
            (Material::None, _) => ColorRole::None,
            (Material::Plate, _) => ColorRole::Background,
            (Material::Active, _) => ColorRole::AccentSoft,
            (Material::Seam | Material::Cut, _) => ColorRole::Border,
            (Material::Danger, true) => ColorRole::DangerSoft,
            (Material::Chrome | Material::Panel, true) => ColorRole::State(StateShade::Hover),
            (Material::Bar | Material::Chrome | Material::Panel | Material::Danger, _) => {
                ColorRole::Surface
            }
        }
    }

    /// What it is in the host's glass in a theme of `kind` whose content has the sRGB
    /// `background`, if that theme has glass at all.
    fn part(
        self,
        kind: ThemeKind,
        hovered: bool,
        background: [u8; 3],
        reach: Sides,
        over_page: bool,
    ) -> Option<EffectPart> {
        match self {
            _ if !has_glass(kind) => None,
            Material::None => None,
            Material::Seam => Some(EffectPart::Gap),
            _ => {
                let mut look = self.look(kind, hovered, background);
                look.hang = match (over_page, self) {
                    (false, _) => GlassHang::Behind,
                    (true, Material::Panel) => GlassHang::Page(PANEL_OVER_PAGE),
                    (true, _) => GlassHang::Page(BAR_OVER_PAGE),
                };
                Some(EffectPart::Pane {
                    params: look.params().into(),
                    reach,
                })
            }
        }
    }

    /// How a pane of it looks as glass in a theme of `kind` that has glass (`has_glass`), whose
    /// content has the sRGB `background`.
    pub fn look(self, kind: ThemeKind, hovered: bool, background: [u8; 3]) -> GlassLook {
        // An OLED display shows black best, so its glass keeps black where nothing is.
        let (light, oled) = (kind == ThemeKind::Light, kind == ThemeKind::OledDark);
        let plate = (self == Material::Plate).then_some(background);
        // `held` counts on these: what is written on a pane is to be readable over any page.
        let stain = match (self, light) {
            (Material::Active | Material::Bar | Material::Plate, false) => {
                GlassStain::AtMost(0.075)
            }
            (Material::Panel, false) => GlassStain::AtMost(0.085),
            (_, false) => GlassStain::AtMost(0.105),
            (Material::Bar | Material::Plate, true) => GlassStain::None,
            (Material::Panel, true) => GlassStain::AtLeast(0.44),
            (Material::Active, true) => GlassStain::AtLeast(0.58),
            (_, true) => GlassStain::AtLeast(0.40),
        };
        let grey = |color: [f32; 3]| match oled {
            true => [luminance(color); 3],
            false => color,
        };
        // An OLED theme's glass adds light only where something is chosen, pressed or dangerous,
        // so that over black it is black.
        let glow = match (self, light, oled) {
            (Material::Danger, _, _) if hovered => [0.40, 0.03, 0.035],
            (Material::Danger, false, _) => [0.14, 0.012, 0.016],
            (Material::Active, false, true) => [0.032; 3],
            (Material::Active, false, false) => [0.030, 0.052, 0.110],
            (Material::Active, true, _) => [0.10; 3],
            (Material::Chrome | Material::Panel, false, false) => [0.011, 0.016, 0.026],
            _ => NO_LIGHT,
        };
        let lit = match (self, light) {
            (Material::Chrome | Material::Panel, true) if hovered => [0.06; 3],
            (Material::Chrome | Material::Panel, false) if hovered => grey([0.022, 0.030, 0.045]),
            _ => NO_LIGHT,
        };
        let edge = match self {
            Material::Danger => [0.98, 0.18, 0.22],
            _ => grey(GlassLook::CLEAR.edge),
        };
        let strength = if light { TINT_IN_LIGHT } else { TINT_IN_DARK };
        let absorption = TINT.map(|taken| taken * strength);
        GlassLook {
            plate,
            stain,
            glow: plus(glow, lit),
            frost: match self {
                Material::Plate | Material::Bar => 0.0,
                Material::Panel => PANEL_FROST,
                _ => FROST,
            },
            edge,
            edge_strength: EDGE_STRENGTH * strength,
            absorption: grey(absorption),
            passes: match self {
                Material::Danger => [1.0, 0.45, 0.48],
                _ => [1.0; 3],
            },
            around: background.map(|channel| (f32::from(channel) / 255.0).powf(2.2)),
            hang: GlassHang::Behind,
            cut: self == Material::Cut,
            reflects: !oled,
        }
    }
}

/// How strong what is not available is drawn on glass, where a muted colour hardly differs from any
/// other that can be read there (`held`), and the colour it has. On e-paper, where nothing is half
/// drawn, it is muted.
pub(crate) fn unavailable(disabled: Memo<bool>) -> (Memo<TextColor>, Memo<f32>) {
    let theme = use_theme().kind;
    let color = create_memo(move || match (disabled.get(), theme.get()) {
        (true, ThemeKind::EPaper) => TextColor::Muted,
        _ => TextColor::Default,
    });
    let strength = create_memo(move || match (disabled.get(), theme.get()) {
        (true, ThemeKind::EPaper) | (false, _) => 1.0,
        (true, _) => UNAVAILABLE,
    });
    (color, strength)
}

const UNAVAILABLE: f32 = 0.5;

/// How the corners of a bar are rounded, for the pieces at its ends.
#[derive(Clone)]
pub struct BarCorners(pub Radius, pub Memo<CornerSet>);

impl BarCorners {
    /// Those of what is being built, whose node `piece` says.
    pub(crate) fn of(piece: ReadSignal<Option<NodeId>>) -> (Radius, Prop<CornerSet>) {
        if let Some(Self(radius, corners)) = use_context() {
            return (radius, corners.into_prop());
        }
        match use_context::<BarEnds>() {
            Some(ends) => (Radius::Full, ends.corners(piece).into_prop()),
            None => (Radius::None, Prop::Static(CornerSet::NONE)),
        }
    }
}

/// The ends of a bar whose pieces are whatever is put in it: the first and the last of them, as
/// they come and go, have its corners. Provided to what the bar holds.
#[derive(Clone, Copy)]
pub struct BarEnds {
    direction: Memo<Direction>,
    /// Whether the bar is in pieces now.
    pieces: Memo<bool>,
    content: Signal<Option<NodeId>>,
    taken: Signal<Vec<(NodeId, CornerSet)>>,
}

/// How far from an end a piece may be laid out and be at it.
const AT_END: f32 = 0.5;

impl BarEnds {
    pub fn new(direction: Memo<Direction>, pieces: Memo<bool>) -> Self {
        Self {
            direction,
            pieces,
            content: create_signal(None),
            taken: create_signal(Vec::new()),
        }
    }

    /// Says which node is around all the bar holds, with nothing between that moves it.
    pub fn around(self, content: NodeId) {
        self.content.set(Some(content));
    }

    /// Those of the bar's corners that a piece of it has. What stands at an end and is none keeps
    /// clear of the curve.
    pub fn taken(self) -> Memo<CornerSet> {
        create_memo(move || {
            let either = |all: CornerSet, more: CornerSet| {
                CornerSet::new(
                    all.top_left || more.top_left,
                    all.top_right || more.top_right,
                    all.bottom_right || more.bottom_right,
                    all.bottom_left || more.bottom_left,
                )
            };
            let corners = |taken: &Vec<(NodeId, CornerSet)>| {
                taken
                    .iter()
                    .map(|(_, corners)| *corners)
                    .fold(CornerSet::NONE, either)
            };
            self.taken.with(corners)
        })
    }

    /// The corners the piece `piece` has where it is now.
    pub fn corners(self, piece: ReadSignal<Option<NodeId>>) -> Memo<CornerSet> {
        let corners = create_memo(move || {
            if !self.pieces.get() {
                return CornerSet::NONE;
            }
            let rects = piece
                .get()
                .zip(self.content.get())
                .and_then(|(piece, content)| measure(piece).get().zip(measure(content).get()));
            let Some((piece, content)) = rects else {
                return CornerSet::NONE;
            };
            match self.direction.get() {
                Direction::Horizontal => {
                    let start = piece.min.x <= content.min.x + AT_END;
                    let end = piece.max.x >= content.max.x - AT_END;
                    CornerSet::new(start, end, end, start)
                }
                Direction::Vertical => {
                    let start = piece.min.y <= content.min.y + AT_END;
                    let end = piece.max.y >= content.max.y - AT_END;
                    CornerSet::new(start, start, end, end)
                }
            }
        });
        let taken = self.taken;
        let tell = move |piece: NodeId, corners: CornerSet| {
            let known = |taken: &Vec<(NodeId, CornerSet)>| {
                let held = taken.iter().find(|(held, _)| *held == piece);
                held.map_or(CornerSet::NONE, |(_, corners)| *corners)
            };
            if !taken.is_alive() || taken.with_untracked(known) == corners {
                return;
            }
            taken.update(|taken| {
                taken.retain(|(held, _)| *held != piece);
                if corners != CornerSet::NONE {
                    taken.push((piece, corners));
                }
            });
        };
        create_effect(move || {
            if let Some(piece) = piece.get() {
                let corners = corners.get();
                untrack(|| tell(piece, corners));
            }
        });
        create_effect(move || {
            if let Some(piece) = piece.get() {
                on_cleanup(move || tell(piece, CornerSet::NONE));
            }
        });
        corners
    }
}

/// What the panes built here hang over, where that is not what lies behind their window.
#[derive(Clone, Copy)]
struct OverPage(Memo<bool>);

/// Says of what the component holds, and of what opens from it, that its panes hang over their own
/// window's page, while `over` it.
pub fn provide_over_page(over: impl Fn() -> bool + 'static) {
    provide_context(OverPage(create_memo(over)));
}

/// How many thicknesses of glass over its page a bar hangs, and a menu, which clears the bar.
const BAR_OVER_PAGE: f32 = 0.5;
const PANEL_OVER_PAGE: f32 = 2.4;

/// Whether a theme has glass, where its window's host draws glass: e-paper would only smear it.
pub const fn has_glass(kind: ThemeKind) -> bool {
    !matches!(kind, ThemeKind::EPaper)
}

/// The brightest a dark theme's glass that is written on gets over any page, and the darkest a
/// light one's does.
const DARK_AT_MOST: f32 = 0.157;
const LIGHT_AT_LEAST: f32 = 0.39;
/// The least contrast text may have to be read, and an icon to be seen (WCAG's AA).
pub const READABLE: f32 = 4.5;
pub const SEEN: f32 = 3.0;

/// `color` as what is written on a piece of a window's frame is drawn in it: as it is where it has
/// `least` contrast to glass over any page, and else as much lighter or darker as that takes. It is
/// the same where the piece is not glass.
pub fn held(color: Color32, kind: ThemeKind, least: f32) -> Color32 {
    let light = luminance(linear(color));
    let (toward, wanted) = match kind {
        ThemeKind::EPaper => return color,
        ThemeKind::Dark | ThemeKind::OledDark => (1.0, (DARK_AT_MOST + 0.05) * least - 0.05),
        ThemeKind::Light => (0.0, (LIGHT_AT_LEAST + 0.05) / least - 0.05),
    };
    let short = (wanted - light) / (toward - light);
    if !(short > 0.0) {
        return color;
    }
    let [red, green, blue] =
        linear(color).map(|part| encoded(part + (toward - part) * short.min(1.0), toward));
    Color32::from_rgb(red, green, blue)
}

fn linear(color: Color32) -> [f32; 3] {
    let [red, green, blue, _] = color.to_array();
    [red, green, blue].map(|part| {
        let part = f32::from(part) / 255.0;
        match part <= 0.04045 {
            true => part / 12.92,
            false => ((part + 0.055) / 1.055).powf(2.4),
        }
    })
}

/// A linear `part` as sRGB, rounded `toward` 0 or 1.
fn encoded(part: f32, toward: f32) -> u8 {
    let part = match part <= 0.003_130_8 {
        true => part * 12.92,
        false => 1.055 * part.powf(1.0 / 2.4) - 0.055,
    } * 255.0;
    match toward > 0.5 {
        true => part.ceil() as u8,
        false => part.floor() as u8,
    }
}

/// A piece of a window's frame, a bar or a menu, made of a [`Material`], beside others with a seam
/// between: glass where the window's host draws glass and the theme has it, unless it is `solid`,
/// and else filled. `reach` has the glass go on past its own edges, to be one piece with the pane
/// it meets there, as a shown tab is with its body. `corners` are those rounded by `radius`; the
/// others, where it meets the pieces beside it, are square. `focus` draws the keyboard focus ring
/// at its edge. Where it is glass, only that ring still shows of its outline. `fill` shows while it
/// is made of nothing (`Material::None`).
/// `fill_insets` is the [`Frame`](crate::Frame)'s.
#[component]
pub fn Pane(
    material: Prop<Material>,
    #[prop(default = false)] hovered: Prop<bool>,
    #[prop(default = false)] focus: Prop<bool>,
    #[prop(default = Length::INTRINSIC)] width: Prop<Length>,
    #[prop(default = Length::INTRINSIC)] height: Prop<Length>,
    #[prop(default = Padding::ZERO)] padding: Prop<Padding>,
    #[prop(default = Align2::STRETCH)] align: Prop<Align2>,
    #[prop(default = Radius::None)] radius: Prop<Radius>,
    #[prop(default = CornerSet::NONE)] corners: Prop<CornerSet>,
    #[prop(default = Sides::ZERO)] reach: Prop<Sides>,
    #[prop(default = None)] border: Prop<Option<Border>>,
    #[prop(default = false)] fill_insets: bool,
    #[prop(default = false)] solid: bool,
    #[prop(default = ColorRole::None)] fill: Prop<ColorRole>,
    children: Option<Child>,
) -> NodeId {
    let theme = use_theme();
    let over_page = use_context::<OverPage>();
    let fill = fill_color(
        Prop::dynamic(move || match material.get() {
            Material::None => fill.get(),
            material => material.fill(hovered.get()),
        }),
        theme,
    );
    let effect = Prop::dynamic(move || {
        if solid {
            return None;
        }
        let [red, green, blue, _] = resolve_color(theme.background.get()).to_array();
        let background = [red, green, blue];
        let part = material.get().part(
            theme.kind.get(),
            hovered.get(),
            background,
            reach.get(),
            over_page.is_some_and(|OverPage(over)| over.get()),
        )?;
        Some(Effect { name: NAME, part })
    });
    let border = border_outline(border, theme);
    let outline = focus_outline(focus, Prop::Static(Stroke::None), border, theme);
    let radius = rounded(radius, corners);
    let width = width.map(Length::px);
    let height = height.map(Length::px);
    let (takes_insets, on_insets, padding) = over_insets(fill_insets, padding.map(Padding::px));
    match children {
        Some(child) => view! {
            <primitives::Frame
                width
                height
                padding
                align
                fill
                effect
                radius
                outline
                takes_insets
                on_insets
            >
                {child}
            </primitives::Frame>
        },
        None => view! {
            <primitives::Frame
                width
                height
                padding
                align
                fill
                effect
                radius
                outline
                takes_insets
                on_insets
            />
        },
    }
}
