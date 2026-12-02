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
use crate::text::{Text, TextColor, TextStyle};
use crate::theme::use_theme;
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
/// The gap between neighbouring bars, where they are wide enough to keep one.
const BAR_GAP: Stroke = Stroke::Hairline;

/// A bar chart: each bar a stack of one value per series, standing in its place from the
/// right (the newest last), on a scale from zero to the tallest bar or `top`, whichever is
/// higher. `reference` draws a line across at a value (a budget). A pointer over a bar, a click
/// or the arrow keys pick one, which `picked` holds; the face tints the bar told of. Bars are
/// drawn as one path per series, so a chart of many bars costs a handful of shapes.
#[component]
pub fn BarChart(
    bars: Prop<Vec<ChartBar>>,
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
) -> NodeId {
    view! {
        <unstyled::BarChart bars slots picked label text>|handle: BarChartHandle|
            <BarChartFace handle series top reference height />
        </unstyled::BarChart>
    }
}

#[derive(Clone, PartialEq)]
struct Chart {
    bars: Vec<ChartBar>,
    slots: usize,
    colors: Vec<Color>,
    top: f32,
    reference: Option<(f32, Color)>,
    hovered: Option<(u64, Color)>,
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
    let colors = create_memo(move || {
        series.with(|series| {
            series
                .iter()
                .map(|series| series.color.resolve(&theme))
                .collect::<Vec<_>>()
        })
    });
    let chart = create_memo(move || Chart {
        bars: handle.bars.get(),
        slots: handle.slots.get(),
        colors: colors.get(),
        top: top.get(),
        reference: reference
            .get()
            .map(|value| (value, ColorRole::Danger.resolve(&theme))),
        hovered: handle
            .hovered
            .get()
            .map(|key| (key, ColorRole::Hover.resolve(&theme))),
        picked: handle
            .picked
            .get()
            .map(|key| (key, ColorRole::AccentSoft.resolve(&theme))),
    });
    let draw = Prop::dynamic(move || {
        let chart = chart.get();
        Rc::new(move |painter: &Painter, rect: Rect| chart.paint(painter, rect)) as Draw
    });
    view! {
        <Frame
            height
            fill=ColorRole::Shade
            radius=Radius::Sm
            focus={handle.focused}
        >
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
        for (index, bar) in self.bars.iter().enumerate() {
            let band = [self.hovered, self.picked]
                .into_iter()
                .flatten()
                .find(|(key, _)| *key == bar.key);
            if let Some((_, color)) = band {
                let (left, right) = span(index);
                let band = Rect::from_min_max(pos2(left, rect.top()), pos2(right, rect.bottom()));
                painter.rect_filled(grid.snap_rect(band), 0.0, color);
            }
        }
        // One path per series: each bar's segment of it a rectangle on the one below.
        let mut paths = vec![Path::new(); self.colors.len()];
        for (index, bar) in self.bars.iter().enumerate() {
            let (left, right) = span(index);
            let mut bottom = rect.bottom();
            for (path, value) in paths.iter_mut().zip(&bar.values) {
                let top = bottom - height(*value);
                if bottom - top > 0.0 {
                    let segment = grid.snap_rect(Rect::from_min_max(
                        pos2(left, top),
                        pos2(right, bottom),
                    ));
                    *path = rectangle(std::mem::take(path), segment);
                }
                bottom = top;
            }
        }
        for (path, color) in paths.iter().zip(&self.colors) {
            painter.fill_path(path, FillRule::NonZero, *color);
        }
        if let Some((value, color)) = self.reference {
            let y = grid.snap(rect.bottom() - height(value));
            painter.line(
                pos2(rect.left(), y),
                pos2(rect.right(), y),
                Stroke::Hairline.px(),
                color,
            );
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
    let series = create_memo(move || series.get());
    let values = create_memo(move || values.get());
    let rows = create_memo(move || (0..series.with(Vec::len)).collect::<Vec<_>>());
    view! {
        <List spacing=LEGEND_SPACING>
            <ForEach value={rows}>|place: usize| {
                let entry = create_memo(move || series.with(|series| series.get(place).cloned()));
                let color = create_memo(move || entry.with(|entry| entry.as_ref().map_or(ColorRole::None, |entry| entry.color)));
                let name = create_memo(move || entry.with(|entry| entry.as_ref().map(|entry| entry.label.clone()).unwrap_or_default()));
                let value = create_memo(move || values.with(|values| values.get(place).cloned().unwrap_or_default()));
                view! {
                    <List direction=Direction::Horizontal align=Align::Center spacing=LEGEND_SPACING>
                        <Frame width={Length::Size(SWATCH)} height={Length::Size(SWATCH)} fill={color} radius=Radius::Xs />
                        <ListItem grow=1.0>
                            <Text style=TextStyle::CAPTION>{name}</Text>
                        </ListItem>
                        <Text style=TextStyle::CODE color=TextColor::Muted align={Some(TextAlign::End)}>{value}</Text>
                    </List>
                }
            }</ForEach>
        </List>
    }
}
