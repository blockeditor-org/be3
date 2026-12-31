use std::rc::Rc;

use beui_components_unstyled as unstyled;
use beui_components_unstyled::{BarChartHandle, ChartBar, bar_slot};
use beui_view::primitives::Drawing;
use beui_view::reactive::NodeId;
use beui_view::reactive::Painter;
use beui_view::reactive::*;
use beui_view::types::{Align, Color, Direction, FillRule, Path, Pos2, Rect, TextAlign, pos2};

use crate::frame::{ColorRole, Frame, Radius};
use crate::list::List;
use crate::material::within_panel;
use crate::state_shade::StateShade;
use crate::text::{Text, TextColor, TextStyle};
use crate::theme::{PICKED, ThemeStore, use_theme};
use crate::tokens::{Length, Size, Space, Stroke};

/// A series of a chart: what it is called, and its colour, by convention the chart colour of
/// its place (`ColorRole::CHART`), which follows the series whatever others are shown.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartSeries {
    pub label: String,
    pub color: ColorRole,
}

impl ChartSeries {
    pub fn new(label: impl Into<String>, color: ColorRole) -> Self {
        Self {
            label: label.into(),
            color,
        }
    }
}

const SWATCH: Size = Size::Xs;
const LEGEND_SPACING: Space = Space::Xs;
/// How far apart the stripes of the series after a chart's second are, where patterns tell them
/// apart.
const STRIPES: [f32; 4] = [3.0, 5.0, 8.0, 12.0];
/// The gap between neighbouring bars, where they are wide enough to keep one.
const BAR_GAP: Stroke = Stroke::Hairline;

/// A bar chart: each bar a stack of one value per series, standing in its place from the
/// right (the newest last), on a scale from zero to the tallest bar or `top`, whichever is
/// higher. `reference` draws a hairline across at a value (a budget). A click or the arrow keys
/// pick a bar, which `picked` holds, Home and End the oldest and newest, and Escape, or Right
/// past the newest, let it go; `on_hover_change` tells of the bar under the pointer. The face
/// bands the bar hovered and the one picked. A caller telling of a bar tells
/// of the one hovered, else the one picked, else the newest, as a screen reader hears it. Bars
/// are drawn as one path per series, so a chart of many bars costs a handful of shapes. Where the
/// theme has no colours to tell series apart (`ThemeTokens::lined`), patterns do.
#[component]
pub fn BarChart(
    bars: Prop<Rc<[ChartBar]>>,
    series: Prop<Vec<ChartSeries>>,
    /// How many places the bars stand in; more than the bars leaves the left empty, so bars
    /// that arrive one at a time fill it from the right.
    #[prop(default = 0)]
    slots: Prop<usize>,
    #[prop(default = 0.0)] top: Prop<f32>,
    #[prop(default = None)] reference: Prop<Option<f32>>,
    #[prop(default = Length::Size(Size::Xl3))] height: Prop<Length>,
    picked: Binding<Option<u64>>,
    label: Prop<String>,
    /// What a screen reader says of a bar, by its key.
    text: Callback<u64, String>,
    /// The bar under the pointer, as it changes.
    on_hover_change: Callback<Option<u64>>,
) -> NodeId {
    view! {
        <unstyled::BarChart bars slots picked label text on_hover_change>|handle: BarChartHandle|
            <BarChartFace handle series top reference height />
        </unstyled::BarChart>
    }
}

/// How a series' part of a bar is filled.
#[derive(Clone, Copy, PartialEq)]
enum Pattern {
    Solid,
    Hollow,
    Striped(f32),
}

impl Pattern {
    fn of(place: usize, theme: &ThemeStore) -> Self {
        match (theme.lined.get(), place) {
            (false, _) | (true, 0) => Pattern::Solid,
            (true, 1) => Pattern::Hollow,
            (true, place) => Pattern::Striped(STRIPES[(place - 2) % STRIPES.len()]),
        }
    }

    fn add(self, path: Path, rect: Rect) -> Path {
        let line = Stroke::Hairline.px();
        let gap = match self {
            _ if rect.width() <= 2.0 * line || rect.height() <= 2.0 * line => {
                return rectangle(path, rect);
            }
            Pattern::Solid => return rectangle(path, rect),
            Pattern::Hollow => f32::INFINITY,
            Pattern::Striped(gap) => gap,
        };
        let (left, right) = (rect.left(), rect.right());
        let across = |path: Path, top: f32| {
            let stripe = Rect::from_min_max(pos2(left, top), pos2(right, top + line));
            rectangle(path, stripe)
        };
        let mut path = across(across(path, rect.top()), rect.bottom() - line);
        let mut stripe = rect.bottom() - line - gap;
        while stripe > rect.top() + line {
            path = across(path, stripe);
            stripe -= gap;
        }
        [left, right - line].into_iter().fold(path, |path, left| {
            let side = Rect::from_min_max(pos2(left, rect.top()), pos2(left + line, rect.bottom()));
            rectangle(path, side)
        })
    }
}

fn series_ink(series: &ChartSeries, place: usize, theme: &ThemeStore) -> (Pattern, Color) {
    (Pattern::of(place, theme), series.color.resolve(theme))
}

#[derive(Clone, PartialEq)]
struct Chart {
    bars: Rc<[ChartBar]>,
    slots: usize,
    inks: Rc<[(Pattern, Color)]>,
    top: f32,
    reference: Option<(f32, Color)>,
    hovered: Option<(u64, Color)>,
    /// Around the bar hovered.
    outline: Color,
    picked: Option<(u64, Color)>,
}

#[component]
fn BarChartFace(
    handle: BarChartHandle,
    series: Prop<Vec<ChartSeries>>,
    top: Prop<f32>,
    reference: Prop<Option<f32>>,
    height: Prop<Length>,
) -> NodeId {
    let theme = use_theme();
    let on_panel = within_panel();
    let inks = create_memo(move || {
        series.with(|series| {
            series
                .iter()
                .enumerate()
                .map(|(place, series)| series_ink(series, place, &theme))
                .collect::<Rc<[(Pattern, Color)]>>()
        })
    });
    // The chart's fields are shared, so neither the memo nor the drawing copies the bars.
    let chart = create_memo(move || Chart {
        bars: handle.bars.get(),
        slots: handle.slots.get(),
        inks: inks.get(),
        top: top.get(),
        reference: reference
            .get()
            .map(|value| (value, ColorRole::TextMuted.resolve(&theme))),
        hovered: handle
            .hovered
            .get()
            .map(|key| (key, ColorRole::Track.resolve_fill(on_panel, &theme))),
        outline: ColorRole::ControlOutline.resolve(&theme),
        picked: handle.picked.get().map(|key| {
            let fill = match handle.hovered.get() == Some(key) {
                true => ColorRole::State(StateShade::PickedHover),
                false => ColorRole::Picked,
            };
            (key, fill.resolve(&theme))
        }),
    });
    let draw = Prop::dynamic(move || {
        let chart = chart.get();
        Rc::new(move |painter: &Painter, rect: Rect| chart.paint(painter, rect)) as Draw
    });
    view! {
        <Frame height fill=ColorRole::Shade radius=Radius::Inner focus={handle.focused}>
            <Drawing draw />
        </Frame>
    }
}

impl Chart {
    fn paint(&self, painter: &Painter, rect: Rect) {
        let grid = painter.pixel_grid();
        let slots = self.slots.max(self.bars.len()).max(1);
        let slot = rect.width() / slots as f32;
        let gap = match slot > 3.0 * BAR_GAP.px() {
            true => BAR_GAP.px(),
            false => 0.0,
        };
        let ceiling = self
            .bars
            .iter()
            .map(ChartBar::total)
            .fold(self.top, f32::max);
        if ceiling <= 0.0 {
            return;
        }
        let height = |value: f32| value.max(0.0) / ceiling * rect.height();
        let span = |index: usize| {
            let left = rect.left() + bar_slot(index, self.bars.len(), slots) as f32 * slot;
            (left, left + slot - gap)
        };
        let placed = |key: u64| self.bars.iter().position(|bar| bar.key == key);
        let band = |index: usize| {
            let (left, right) = span(index);
            grid.snap_rect(Rect::from_min_max(
                pos2(left, rect.top()),
                pos2(right, rect.bottom()),
            ))
        };
        let picked = self
            .picked
            .and_then(|(key, color)| Some((placed(key)?, color)));
        if let Some((index, color)) = picked {
            painter.rect_filled(band(index), 0.0, color);
        }
        let hovered = self
            .hovered
            .and_then(|(key, color)| Some((placed(key)?, color)));
        if let Some((index, color)) = hovered {
            let outline = |painter: &Painter| {
                painter.rect_stroke(band(index), 0.0, Stroke::Hairline.px(), self.outline);
            };
            match picked.is_some_and(|(picked, _)| picked == index) {
                true => outline(&painter.in_palette(PICKED)),
                false => {
                    painter.rect_filled(band(index), 0.0, color);
                    outline(painter);
                }
            }
        }
        // One path per series: each bar's segment of it a rectangle on the one below.
        let stack = |paths: &mut [Path], index: usize, bar: &ChartBar| {
            let (left, right) = span(index);
            let mut bottom = rect.bottom();
            for ((path, value), (pattern, _)) in
                paths.iter_mut().zip(&bar.values).zip(self.inks.iter())
            {
                let top = bottom - height(*value);
                if bottom - top > 0.0 {
                    let segment =
                        grid.snap_rect(Rect::from_min_max(pos2(left, top), pos2(right, bottom)));
                    *path = pattern.add(std::mem::take(path), segment);
                }
                bottom = top;
            }
        };
        let fill = |painter: &Painter, paths: &[Path]| {
            for (path, (_, color)) in paths.iter().zip(self.inks.iter()) {
                painter.fill_path(path, FillRule::NonZero, *color);
            }
        };
        let mut paths = vec![Path::new(); self.inks.len()];
        for (index, bar) in self.bars.iter().enumerate() {
            if picked.is_none_or(|(picked, _)| picked != index) {
                stack(&mut paths, index, bar);
            }
        }
        fill(painter, &paths);
        if let Some((index, _)) = picked {
            let mut paths = vec![Path::new(); self.inks.len()];
            stack(&mut paths, index, &self.bars[index]);
            fill(&painter.in_palette(PICKED), &paths);
        }
        if let Some((value, color)) = self.reference {
            let y = rect.bottom() - height(value);
            let line = Rect::from_min_max(
                pos2(rect.left(), y - Stroke::Hairline.px() / 2.0),
                pos2(rect.right(), y + Stroke::Hairline.px() / 2.0),
            );
            painter.rect_filled(grid.snap_rect(line), 0.0, color);
        }
    }
}

fn rectangle(path: Path, rect: Rect) -> Path {
    let corner = |x: f32, y: f32| Pos2::new(x, y);
    path.move_to(corner(rect.left(), rect.bottom()))
        .line_to(corner(rect.right(), rect.bottom()))
        .line_to(corner(rect.right(), rect.top()))
        .line_to(corner(rect.left(), rect.top()))
        .close()
}

/// The series of a chart, each its colour and name and, beside it, `values` of the same place.
#[component]
pub fn ChartLegend(
    series: Prop<Vec<ChartSeries>>,
    #[prop(default = Vec::new())] values: Prop<Vec<String>>,
) -> NodeId {
    let theme = use_theme();
    let series = series.memo();
    let values = values.memo();
    let rows = create_memo(move || (0..series.with(Vec::len)).collect::<Vec<_>>());
    view! {
        <List spacing=LEGEND_SPACING>
            <ForEach value={rows}>|place: usize| {
                let entry = create_memo(move || series.with(|series| series.get(place).cloned()));
                let ink = create_memo(move || {
                    entry.with(|entry| Some(series_ink(entry.as_ref()?, place, &theme)))
                });
                let swatch = Prop::dynamic(move || {
                    let ink = ink.get();
                    Rc::new(move |painter: &Painter, rect: Rect| match ink {
                        Some((Pattern::Solid, color)) => {
                            painter.rect_filled(rect, Radius::Mark.px(), color);
                        }
                        Some((pattern, color)) => {
                            let rect = painter.pixel_grid().snap_rect(rect);
                            let path = pattern.add(Path::new(), rect);
                            painter.fill_path(&path, FillRule::NonZero, color);
                        }
                        None => {}
                    }) as Draw
                });
                let name = create_memo(move || entry.with(|entry| entry.as_ref().map(|entry| entry.label.clone()).unwrap_or_default()));
                let value = create_memo(move || values.with(|values| values.get(place).cloned().unwrap_or_default()));
                view! {
                    <List
                        direction=Direction::Horizontal
                        align=Align::Center
                        spacing=LEGEND_SPACING
                    >
                        <Frame width={Length::Size(SWATCH)} height={Length::Size(SWATCH)}>
                            <Drawing draw={swatch} />
                        </Frame>
                        <ListItem grow=1.0>
                            <Text style=TextStyle::CAPTION>{name}</Text>
                        </ListItem>
                        <Text
                            style=TextStyle::CODE
                            color=TextColor::Muted
                            align={Some(TextAlign::End)}
                        >
                            {value}
                        </Text>
                    </List>
                }
            }</ForEach>
        </List>
    }
}
