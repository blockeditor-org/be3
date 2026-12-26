use beui_components_styled::state_shade::StateShade;
use beui_components_styled::{
    Border, ColorRole, Frame, Icon, Padding, Radius, Space, Text, TextColor, TextSize, TextStyle,
};
use beui_core::context::Context;
use beui_types::{Pos2, Rect, TextLayout, Vec2, WindowEdge, WindowId, pos2, vec2};
use beui_view::primitives::{Canvas, CanvasItem};
use beui_view::reactive::*;
use beui_view::types::icons::{ICON_MOVE, ICON_ROTATE_3D, ICON_ROTATE_CW_SQUARE, ICON_SPLINE};
use beui_view::types::{Align2, Overflow};
use glam::{Quat, Vec3};
use std::f32::consts::{PI, TAU};

use crate::head::Ray;
use crate::panel::{Hit, MOST_BEND, Panel};

pub const GAP: f32 = 0.006;
pub const ARM: f32 = 0.0225;
pub const THICKNESS: f32 = 0.0035;
pub const SLOP: f32 = 0.0025;
pub const BAR_GAP: f32 = 0.008;
pub const BAR: f32 = 0.02;
pub const BUTTON: f32 = 0.016;
pub const TRACK: f32 = 0.07;
pub const KNOB: f32 = 0.009;
pub const FAINT: f32 = 0.35;
pub const TURN_GAIN: f32 = 2.0;
pub const SMALLEST_SCALE: f32 = 0.2;
pub const LARGEST_SCALE: f32 = 8.0;
pub const LIFT: f32 = 0.001;
pub const TITLE_PADDING: f32 = 0.006;
pub const REFERENCE: f32 = 0.6;
pub const KEPT: f32 = 1.05;
const NEAREST: f32 = 0.05;
const TITLE: TextSize = TextSize::Base;
/// The points of its sheet a metre of chrome is laid out in at a scale of 1, at which the theme's
/// text and icons fit it.
pub const DENSITY: f32 = 1750.0;

const BUTTONS: [Part; 4] = [Part::Move, Part::Turn, Part::Roll, Part::Bend];
const GROOVE_HEIGHT: f32 = 0.002;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomRight,
    BottomLeft,
}

impl Corner {
    pub const ALL: [Self; 4] = [
        Self::TopLeft,
        Self::TopRight,
        Self::BottomRight,
        Self::BottomLeft,
    ];

    pub fn opposite(self) -> Self {
        match self {
            Self::TopLeft => Self::BottomRight,
            Self::TopRight => Self::BottomLeft,
            Self::BottomRight => Self::TopLeft,
            Self::BottomLeft => Self::TopRight,
        }
    }

    fn signs(self) -> (f32, f32) {
        match self {
            Self::TopLeft => (-1.0, -1.0),
            Self::TopRight => (1.0, -1.0),
            Self::BottomRight => (1.0, 1.0),
            Self::BottomLeft => (-1.0, 1.0),
        }
    }

    pub fn of(self, size: Vec2) -> Pos2 {
        let (x, y) = self.signs();
        pos2(
            if x > 0.0 { size.x } else { 0.0 },
            if y > 0.0 { size.y } else { 0.0 },
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

impl Side {
    pub const ALL: [Self; 4] = [Self::Top, Self::Bottom, Self::Left, Self::Right];

    pub fn edge(self) -> WindowEdge {
        match self {
            Self::Top => WindowEdge::Top,
            Self::Bottom => WindowEdge::Bottom,
            Self::Left => WindowEdge::Left,
            Self::Right => WindowEdge::Right,
        }
    }

    pub fn of(edge: WindowEdge) -> Option<Self> {
        match edge {
            WindowEdge::Top => Some(Self::Top),
            WindowEdge::Bottom => Some(Self::Bottom),
            WindowEdge::Left => Some(Self::Left),
            WindowEdge::Right => Some(Self::Right),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Fit {
    pub scale: f32,
    pub title: f32,
}

impl Default for Fit {
    fn default() -> Self {
        Self {
            scale: 1.0,
            title: 0.0,
        }
    }
}

/// Chrome keeps one size to the eye, as the cursor does: its lengths are metres
/// at `REFERENCE` distance times this. `Space` changes a panel's fit only once it
/// is off by more than `KEPT`, so small head moves do not repaint the chrome.
pub fn fitted(panel: &Panel, eye: Vec3) -> f32 {
    let held = panel.chrome.scale;
    let wanted = (panel
        .world(pos2(panel.size.x / 2.0, panel.size.y / 2.0))
        .distance(eye)
        / REFERENCE)
        .max(NEAREST);
    match (wanted / held).max(held / wanted) > KEPT {
        true => wanted,
        false => held,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Part {
    Scale(Corner),
    Resize(Side),
    Title,
    Move,
    Turn,
    Roll,
    Bend,
    Slider,
}

/// A drag on chrome. Scale, roll and slider drags map the ray onto the panel as
/// it was when they began. Scale changes `metres_per_point`, so the window keeps
/// its points and aspect and gets no `Resized`. A later carry turns the panel back
/// to face the viewer, overriding turn and roll.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gesture {
    Scale {
        original: Panel,
        anchor: Pos2,
        grab: Pos2,
    },
    Move {
        window: WindowId,
        by: Part,
    },
    Resize {
        window: WindowId,
        side: Side,
    },
    Turn {
        window: WindowId,
        rotation: Quat,
        start: Ray,
        sight: Sight,
        aim: Vec3,
        grab: Option<Pos2>,
    },
    Roll {
        original: Panel,
        start: f32,
    },
    Bend {
        original: Panel,
    },
    Press {
        window: WindowId,
    },
}

impl Gesture {
    pub fn window(&self) -> WindowId {
        match self {
            Self::Scale { original, .. }
            | Self::Roll { original, .. }
            | Self::Bend { original } => original.window,
            Self::Move { window, .. }
            | Self::Resize { window, .. }
            | Self::Turn { window, .. }
            | Self::Press { window } => *window,
        }
    }

    pub fn part(&self) -> Part {
        match self {
            Self::Scale {
                original, anchor, ..
            } => Part::Scale(
                Corner::ALL
                    .into_iter()
                    .find(|corner| corner.opposite().of(original.size) == *anchor)
                    .unwrap_or(Corner::BottomRight),
            ),
            Self::Move { by, .. } => *by,
            Self::Resize { side, .. } => Part::Resize(*side),
            Self::Turn { .. } => Part::Turn,
            Self::Roll { .. } => Part::Roll,
            Self::Bend { .. } => Part::Slider,
            Self::Press { .. } => Part::Bend,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Chrome {
    pub hovered: Option<(WindowId, Part)>,
    pub slider: Option<WindowId>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Title {
    pub text: String,
    pub notice: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Look {
    /// The panel, at a scale of 1.
    pub metres: Vec2,
    /// The title's metres, at a scale of 1.
    pub width: f32,
    pub title: Option<Title>,
    pub hovered: Option<Part>,
    pub held: Option<Part>,
    pub slider: bool,
    pub bend: f32,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Layout {
    pub parts: Vec<(Part, Rect)>,
    pub buttons: Vec<(Part, Rect)>,
    pub brackets: Vec<(Corner, [Rect; 2])>,
    pub sides: Vec<(Side, Rect)>,
    pub pill: Rect,
    pub track: Rect,
    pub title: Option<Rect>,
    pub bounds: Rect,
}

fn between(a: Pos2, b: Pos2) -> Rect {
    Rect::from_min_max(
        pos2(a.x.min(b.x), a.y.min(b.y)),
        pos2(a.x.max(b.x), a.y.max(b.y)),
    )
}

pub fn layout(metres: Vec2, fit: Fit, slider: bool) -> Layout {
    let scale = fit.scale;
    let (thickness, slop) = (THICKNESS * scale, SLOP * scale);
    let (bar, button) = (BAR * scale, BUTTON * scale);
    let reach = (GAP + THICKNESS) * scale;
    let arm = (ARM * scale).min(reach + metres.x.min(metres.y) / 2.0);
    let mut parts = Vec::new();

    let padding = (bar - button) / 2.0;
    let top = metres.y + BAR_GAP * scale;
    let middle = top + bar / 2.0;
    let centre = metres.x / 2.0;
    let step = button + padding;
    let first = centre - step * (BUTTONS.len() - 1) as f32 / 2.0;
    let buttons = BUTTONS.map(|part| {
        let at = BUTTONS.iter().position(|each| *each == part).unwrap_or(0);
        let x = first + step * at as f32;
        (
            part,
            Rect::from_center_size(pos2(x, middle), vec2(button, button)),
        )
    });
    let last = buttons.len() - 1;
    let closed = Rect::from_min_max(
        pos2(buttons[0].1.min.x - padding, top),
        pos2(buttons[last].1.max.x + padding, top + bar),
    );
    let track = Rect::from_min_max(
        pos2(closed.max.x, top),
        pos2(closed.max.x + TRACK * scale, top + bar),
    );
    let open = Rect::from_min_max(closed.min, pos2(track.max.x + padding, closed.max.y));
    let below = top + bar + slop;
    let split = |rect: Rect| rect.max.x + padding / 2.0;
    for (at, (part, rect)) in buttons.iter().enumerate() {
        let left = match at {
            0 => closed.min.x - slop,
            _ => split(buttons[at - 1].1),
        };
        let right = match (at == last, slider) {
            (true, false) => closed.max.x + slop,
            _ => split(*rect),
        };
        parts.push((
            *part,
            Rect::from_min_max(pos2(left, metres.y), pos2(right, below)),
        ));
    }
    let sliding = Rect::from_min_max(
        pos2(split(buttons[last].1), metres.y),
        pos2(open.max.x + slop, below),
    );
    if slider {
        parts.push((Part::Slider, sliding));
    }

    let tip = arm - reach;
    let label = (fit.title > 0.0)
        .then_some((fit.title + 2.0 * TITLE_PADDING) * scale)
        .map(|width| width.min(metres.x - 2.0 * tip))
        .filter(|width| *width >= button)
        .map(|width| {
            Rect::from_min_max(
                pos2(centre - width / 2.0, -(BAR_GAP * scale) - bar),
                pos2(centre + width / 2.0, -(BAR_GAP * scale)),
            )
        });
    if let Some(label) = label {
        parts.push((
            Part::Title,
            Rect::from_min_max(label.min - vec2(slop, slop), pos2(label.max.x + slop, 0.0)),
        ));
    }

    let mut brackets = Vec::new();
    for corner in Corner::ALL {
        let (x, y) = corner.signs();
        let at = corner.of(metres);
        let outer = pos2(at.x + x * reach, at.y + y * reach);
        let across = between(outer, pos2(outer.x - x * arm, outer.y - y * thickness));
        let down = between(outer, pos2(outer.x - x * thickness, outer.y - y * arm));
        let beyond = pos2(outer.x + x * slop, outer.y + y * slop);
        parts.push((
            Part::Scale(corner),
            between(beyond, pos2(outer.x - x * (arm + slop), at.y)),
        ));
        parts.push((
            Part::Scale(corner),
            between(beyond, pos2(at.x, outer.y - y * (arm + slop))),
        ));
        brackets.push((corner, [across, down]));
    }

    let (width, height) = (metres.x, metres.y);
    let mut sides = Vec::new();
    for side in Side::ALL {
        let (drawn, hit) = match side {
            Side::Top => (
                between(pos2(tip, -reach), pos2(width - tip, thickness - reach)),
                between(pos2(0.0, -reach - slop), pos2(width, 0.0)),
            ),
            Side::Bottom => (
                between(
                    pos2(tip, height + reach - thickness),
                    pos2(width - tip, height + reach),
                ),
                between(pos2(0.0, height), pos2(width, height + reach + slop)),
            ),
            Side::Left => (
                between(pos2(-reach, tip), pos2(thickness - reach, height - tip)),
                between(pos2(-reach - slop, 0.0), pos2(0.0, height)),
            ),
            Side::Right => (
                between(
                    pos2(width + reach - thickness, tip),
                    pos2(width + reach, height - tip),
                ),
                between(pos2(width, 0.0), pos2(width + reach + slop, height)),
            ),
        };
        parts.push((Part::Resize(side), hit));
        if (width - 2.0 * tip).min(height - 2.0 * tip) > 0.0 {
            sides.push((side, drawn));
        }
    }

    let bounds = parts
        .iter()
        .fold(sliding.union(open.expand(slop)), |bounds, (_, rect)| {
            bounds.union(*rect)
        });
    Layout {
        parts,
        buttons: buttons.to_vec(),
        brackets,
        sides,
        pill: if slider { open } else { closed },
        track,
        title: label,
        bounds,
    }
}

/// The metres a title is wide, at a scale of 1.
pub fn title_width(context: &Context, title: &str) -> f32 {
    let text_scale = context.preferences().current().text_scale;
    let font = TextStyle::new().size(TITLE).font(text_scale);
    context.layout(title, font, TextLayout::DEFAULT).size().x / DENSITY
}

fn inset(track: Rect) -> f32 {
    (KNOB / 2.0 + 0.002) * track.height() / BAR
}

pub fn fraction(track: Rect, x: f32) -> f32 {
    let inset = inset(track);
    ((x - track.min.x - inset) / (track.width() - 2.0 * inset)).clamp(0.0, 1.0)
}

fn knob(track: Rect, fraction: f32) -> Pos2 {
    let inset = inset(track);
    pos2(
        track.min.x + inset + fraction * (track.width() - 2.0 * inset),
        track.center().y,
    )
}

/// The line the knob slides on, filled as far as `fraction` of it.
fn groove(track: Rect, fraction: f32) -> Rect {
    let from = pos2(knob(track, 0.0).x, track.center().y - GROOVE_HEIGHT / 2.0);
    let to = pos2(
        knob(track, fraction).x,
        track.center().y + GROOVE_HEIGHT / 2.0,
    );
    Rect::from_min_max(from, to)
}

fn metres_of(panel: &Panel) -> Vec2 {
    let metres = panel.metres();
    vec2(metres.x, metres.y)
}

pub fn bounds(panel: &Panel) -> Rect {
    layout(metres_of(panel), panel.chrome, true).bounds
}

/// The pixels of each point of the chrome's sheet: as many a metre as its window's, `window`.
pub fn pixels_per_point(panel: &Panel, window: f32) -> f32 {
    let points = DENSITY / panel.chrome.scale;
    let size = bounds(panel).size() * points;
    let largest = crate::scale::LARGEST_TEXTURE / size.x.max(size.y).max(1.0);
    (window / (panel.metres_per_point * points)).min(largest)
}

/// Hit areas leave no gap next to the window: brackets and sides take the band
/// from the window's edge out to them (and `SLOP` beyond), and the buttons, slider
/// and title take everything between them and the edge, so a ray between a window
/// and its chrome never falls through to a window behind.
pub fn part_at(panel: &Panel, pos: Pos2, slider: bool) -> Option<Part> {
    if panel.contains(pos) {
        return None;
    }
    let at = pos2(
        pos.x * panel.metres_per_point,
        pos.y * panel.metres_per_point,
    );
    layout(metres_of(panel), panel.chrome, slider)
        .parts
        .into_iter()
        .find(|(_, rect)| rect.contains(at))
        .map(|(part, _)| part)
}

/// By depth alone, focused or not, so a popped-out window's chrome takes the click
/// over content behind it.
pub fn pick(panels: &[Panel], ray: Ray, slider: Option<WindowId>) -> Option<(Part, Hit)> {
    panels
        .iter()
        .filter(|panel| panel.framed())
        .filter_map(|panel| {
            let hit = panel.intersect(ray)?;
            let part = part_at(panel, hit.pos, slider == Some(panel.window))?;
            Some((part, hit))
        })
        .min_by(|a, b| a.1.distance.total_cmp(&b.1.distance))
}

pub fn bend_of(original: &Panel, pos: Pos2) -> f32 {
    let track = layout(metres_of(original), original.chrome, true).track;
    fraction(track, pos.x * original.metres_per_point) * MOST_BEND
}

pub fn scaled(original: &Panel, anchor: Pos2, grab: Pos2, pos: Pos2) -> Panel {
    let along = grab - anchor;
    let moved = pos - anchor;
    let factor =
        (moved.x * along.x + moved.y * along.y) / (along.x * along.x + along.y * along.y).max(1e-6);
    let factor = factor.clamp(SMALLEST_SCALE, LARGEST_SCALE);
    let mut panel = *original;
    panel.metres_per_point = original.metres_per_point * factor;
    panel.anchor(anchor, original.frame_at(anchor));
    panel
}

/// A trackball about the panel's centre as seen from the eye. The aim's change on
/// the screen times `TURN_GAIN` turns the panel about the sight's up (the head's
/// up made perpendicular to the line to the centre) and tilts it about its right,
/// tilt first, so the nearer edge follows the drag, a level edge stays level, and
/// the panel never rolls however the cursor circles.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sight {
    pub view: Quat,
    pub forward: Vec3,
    pub up: Vec3,
    pub right: Vec3,
}

impl Sight {
    pub fn new(eye: Vec3, centre: Vec3, view: Quat) -> Self {
        let forward = (centre - eye).normalize_or(view * Vec3::NEG_Z);
        let up = view * Vec3::Y;
        let up = (up - forward * up.dot(forward)).normalize_or(forward.any_orthonormal_vector());
        Self {
            view,
            forward,
            up,
            right: forward.cross(up),
        }
    }

    fn on_screen(&self, direction: Vec3) -> glam::Vec2 {
        let local = self.view.inverse() * direction;
        glam::Vec2::new(local.x, local.y) / (-local.z).max(1e-4)
    }

    pub fn turn(&self, from: Vec3, to: Vec3) -> Quat {
        let along = self.on_screen(to) - self.on_screen(from);
        let angle = from.angle_between(to) * TURN_GAIN;
        let along = along.normalize_or_zero() * angle;
        Quat::from_axis_angle(self.up, along.x) * Quat::from_axis_angle(self.right, -along.y)
    }
}

pub fn turned(rotation: Quat, from: Vec3, to: Vec3, sight: Sight) -> Quat {
    (sight.turn(from, to) * rotation).normalize()
}

pub fn roll_angle(original: &Panel, ray: Ray) -> Option<f32> {
    let pos = original.intersect(ray)?.pos;
    let from = pos.to_vec2() - original.size / 2.0;
    (from.length() > 1e-3).then(|| (-from.y).atan2(from.x))
}

pub fn rolled(original: &Panel, start: f32, angle: f32) -> Quat {
    let mut turned = angle - start;
    if turned > PI {
        turned -= TAU;
    } else if turned < -PI {
        turned += TAU;
    }
    (original.pose.rotation * Quat::from_rotation_z(turned)).normalize()
}

pub fn span(panel: &Panel) -> [f32; 4] {
    let bounds = bounds(panel);
    let metres = panel.metres();
    [
        bounds.min.x / metres.x,
        bounds.min.y / metres.y,
        bounds.max.x / metres.x,
        bounds.max.y / metres.y,
    ]
}

pub fn look(panel: &Panel, chrome: &Chrome, held: Option<Part>, title: Option<&Title>) -> Look {
    let mine = |window: WindowId| window == panel.window;
    Look {
        metres: metres_of(panel) / panel.chrome.scale,
        width: panel.chrome.title,
        title: title.cloned(),
        hovered: chrome
            .hovered
            .filter(|(window, _)| mine(*window))
            .map(|(_, part)| part),
        held,
        slider: chrome.slider.is_some_and(mine),
        bend: panel.bend / MOST_BEND,
    }
}

impl Look {
    fn layout(&self) -> Layout {
        let fit = Fit {
            scale: 1.0,
            title: self.width,
        };
        layout(self.metres, fit, self.slider)
    }

    /// The points its sheet is laid out in.
    pub fn size(&self) -> Vec2 {
        self.layout().bounds.size() * DENSITY
    }

    fn hot(&self, part: Part) -> bool {
        self.held
            .map_or(self.hovered == Some(part), |held| held == part)
    }
}

/// A panel's chrome where `layout` puts it, in the points of its sheet.
#[component]
pub fn Bars(look: ReadSignal<Look>) -> NodeId {
    let layout = create_memo(move || look.with(Look::layout));
    let on_sheet = move |rect: Rect| {
        let origin = layout.with(|layout| layout.bounds.min);
        let point = |at: Pos2| Pos2::ZERO + (at - origin) * DENSITY;
        Rect::from_min_max(point(rect.min), point(rect.max))
    };
    let hot = move |part: Part| look.with(|look| look.hot(part));
    let bar = move |part: Part, rest: ColorRole| {
        move || match hot(part) {
            true => ColorRole::Accent,
            false => rest,
        }
    };
    let side = move |side: Side| {
        layout.with(|layout| {
            let drawn = layout.sides.iter().find(|(each, _)| *each == side);
            drawn.map_or(Rect::ZERO, |(_, rect)| *rect)
        })
    };
    let arm = move |corner: usize, arm: usize| layout.with(|layout| layout.brackets[corner].1[arm]);
    let arms = (0..Corner::ALL.len()).flat_map(|corner| [(corner, 0), (corner, 1)]);
    let button = move |button: usize| layout.with(|layout| layout.buttons[button].1);
    let label = move || {
        let label = layout.with(|layout| layout.title)?;
        look.with(|look| look.title.clone())
            .map(|title| (label, title))
    };
    let track = move || {
        look.with(|look| look.slider)
            .then(|| layout.with(|layout| layout.track))
    };
    view! {
        <Canvas>
            <ForEach value={Side::ALL.to_vec()}>|each: Side|
                <Bar
                    rect={move || on_sheet(side(each))}
                    fill={bar(Part::Resize(each), ColorRole::None)}
                />
            </ForEach>
            <ForEach value={arms.collect::<Vec<_>>()}>|(corner, each): (usize, usize)|
                <Bar
                    rect={move || on_sheet(arm(corner, each))}
                    fill={bar(Part::Scale(Corner::ALL[corner]), ColorRole::Knob)}
                />
            </ForEach>
            <Bar
                rect={move || on_sheet(layout.with(|layout| layout.pill))}
                fill=ColorRole::Surface
            />
            <ForEach value={(0..BUTTONS.len()).collect::<Vec<_>>()}>|each: usize|
                <Button
                    part={BUTTONS[each]}
                    rect={move || on_sheet(button(each))}
                    hot={move || hot(BUTTONS[each])}
                    on={move || BUTTONS[each] == Part::Bend && look.with(|look| look.slider)}
                />
            </ForEach>
            <Show value={label}>|label: ReadSignal<(Rect, Title)>|
                <Label
                    rect={move || on_sheet(label.with(|(rect, _)| *rect))}
                    title={move || label.with(|(_, title)| title.clone())}
                    hot={move || hot(Part::Title)}
                />
            </Show>
            <Show value={track}>|track: ReadSignal<Rect>|
                <Bar rect={move || on_sheet(groove(track.get(), 1.0))} fill=ColorRole::Track />
                <Bar
                    rect={move || on_sheet(groove(track.get(), look.with(|look| look.bend)))}
                    fill=ColorRole::Accent
                />
                <Bar
                    rect={move || {
                        let at = knob(track.get(), look.with(|look| look.bend));
                        on_sheet(Rect::from_center_size(at, vec2(KNOB, KNOB)))
                    }}
                    fill={bar(Part::Slider, ColorRole::Knob)}
                />
            </Show>
        </Canvas>
    }
}

/// A round-ended piece of the chrome.
#[component]
fn Bar(rect: Prop<Rect>, fill: Prop<ColorRole>, children: Option<Child>) -> CanvasItem {
    let rect = create_memo(move || rect.get());
    let filled = fill.clone();
    // What lies on the scene itself is outlined, for a ground of its own colour.
    let border = move || match filled.get() {
        ColorRole::Surface => Some(Border::DEFAULT),
        ColorRole::Knob => Some(Border::new(ColorRole::KnobOutline)),
        _ => None,
    };
    let content = children.unwrap_or_else(|| {
        view! {
            <Frame />
        }
        .into()
    });
    view! {
        <CanvasItem
            x={move || rect.get().min.x}
            y={move || rect.get().min.y}
            width={move || rect.get().width()}
            height={move || rect.get().height()}
        >
            <Frame fill radius=Radius::Full border align=Align2::CENTER>{content}</Frame>
        </CanvasItem>
    }
}

#[component]
fn Button(part: Part, rect: Prop<Rect>, hot: Prop<bool>, on: Prop<bool>) -> CanvasItem {
    let glyph = match part {
        Part::Move => ICON_MOVE,
        Part::Turn => ICON_ROTATE_3D,
        Part::Roll => ICON_ROTATE_CW_SQUARE,
        _ => ICON_SPLINE,
    };
    let lit = on.clone();
    let fill = move || match (on.get(), hot.get()) {
        (true, _) => ColorRole::AccentSoft,
        (false, true) => ColorRole::State(StateShade::Hover),
        (false, false) => ColorRole::None,
    };
    let color = move || match lit.get() {
        true => TextColor::Accent,
        false => TextColor::Default,
    };
    view! {
        <Bar rect fill>
            <Text color>
                <Icon glyph={Some(glyph)} />
            </Text>
        </Bar>
    }
}

#[component]
fn Label(rect: Prop<Rect>, title: Prop<Title>, hot: Prop<bool>) -> CanvasItem {
    let title = create_memo(move || title.get());
    let notice = move || title.with(|title| title.notice);
    let text = create_memo(move || title.with(|title| title.text.clone()));
    let fill = move || match (notice(), hot.get()) {
        (true, _) => ColorRole::AccentSoft,
        (false, true) => ColorRole::State(StateShade::Hover),
        (false, false) => ColorRole::Surface,
    };
    let color = move || match notice() {
        true => TextColor::Accent,
        false => TextColor::Default,
    };
    view! {
        <Bar rect fill>
            <Frame padding={Padding::horizontal(Space::Custom(TITLE_PADDING * DENSITY / 2.0))}>
                <Text size=TITLE color overflow=Overflow::Ellipsis>{text}</Text>
            </Frame>
        </Bar>
    }
}
