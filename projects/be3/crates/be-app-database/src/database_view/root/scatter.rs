use be_sdk_beui::be_block_content::ObjectId;
use be_sdk_beui::beui::canvas::{Canvas, CanvasItem, Interactive};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{NodeId, Pos2, Rect, TextAlign, Vec2};
use be_sdk_database_view::table::Line;
use be_type_database::database::{DatabaseRow, DatabaseValue};
use be_type_database::database_schema::DatabaseField;
use uuid::Uuid;

use crate::database_view::root::data::Data;
use crate::database_view::root::header::{Heading, Whole};

/// The room for the values beside the plot, and for those and the X field's name beneath it.
const AXIS_LEFT: Size = Size::Custom(48.0);
const AXIS_BOTTOM: Size = Size::Custom(40.0);
const AXIS_RIGHT: f32 = 12.0;
/// The least height of the plot, in a place so low that it scrolls with the heading.
const PLOT_LEAST: f32 = 240.0;
const RULE: f32 = 1.0;
const POINT: f32 = 8.0;
const SELECTED_POINT: f32 = 14.0;
const HIT_RADIUS: f32 = 12.0;
const LABEL_HEIGHT: Size = Size::Custom(20.0);
const VALUE_WIDTH: Size = Size::Custom(60.0);
const NAME_WIDTH: Size = Size::Custom(120.0);
const NOTE_WIDTH: Size = Size::Custom(260.0);
const LABEL_GAP: f32 = 4.0;

/// A row with both fields set, and what they are.
type Values = (ObjectId, f64, f64);

#[derive(Clone, Copy, PartialEq)]
struct Point {
    row: ObjectId,
    x: f32,
    y: f32,
}

#[component]
pub fn Scatter(data: Data, heading: Memo<Heading>) -> NodeId {
    let axes = axis_fields(data);
    let ready = create_memo(move || axes.get().is_some());
    view! {
        <Frame fill=ColorRole::Background fill_insets=true>
            <Whole data={data} heading={heading}>
                <List spacing=Space::None>
                    <Show
                        value={ready}
                        fallback={|| view! {
                            <Frame padding=Space::Lg>
                                <Text style=TextStyle::CAPTION>
                                    "Choose X and Y fields to use the scatter view."
                                </Text>
                            </Frame>
                        }}
                    >
                        <ListItem grow=1.0 min=PLOT_LEAST>
                            <Plot data={data} axes={axes} />
                        </ListItem>
                    </Show>
                </List>
            </Whole>
        </Frame>
    }
}

#[component]
fn Plot(data: Data, axes: Memo<Option<(DatabaseField, DatabaseField)>>) -> NodeId {
    let size = create_signal(Vec2::ZERO);
    let [left, below, label, value_width, name_width, note_width] = [
        AXIS_LEFT,
        AXIS_BOTTOM,
        LABEL_HEIGHT,
        VALUE_WIDTH,
        NAME_WIDTH,
        NOTE_WIDTH,
    ]
    .map(|size| {
        let room = use_text_room(size);
        create_memo(move || room.get().px())
    });
    let area = create_memo(move || {
        let size = size.get();
        Rect::from_min_max(
            Pos2::new(left.get(), label.get()),
            Pos2::new(
                (size.x - AXIS_RIGHT).max(left.get() + 1.0),
                (size.y - below.get()).max(label.get() + 1.0),
            ),
        )
    });
    let values = create_memo(move || {
        let Some((x_field, y_field)) = axes.get() else {
            return Vec::new();
        };
        data.shown_rows()
            .into_iter()
            .filter_map(|(row, values)| {
                let x = number_value(&values, x_field.id)?;
                Some((row, x, number_value(&values, y_field.id)?))
            })
            .collect::<Vec<Values>>()
    });
    let bounds = create_memo(move || values.with(|values| plot_bounds(values)));
    let placed = create_memo(move || match bounds.get() {
        Some(bounds) => values.with(|values| place_points(values, bounds, area.get())),
        None => Vec::new(),
    });
    let plot_height = create_memo(move || area.get().height());
    let plot_width = create_memo(move || area.get().width());
    let rule_top = create_memo(move || area.get().bottom());
    let x_low = create_memo(move || {
        bounds
            .get()
            .map_or_else(String::new, |bounds| format_axis_value(bounds.0))
    });
    let x_high = create_memo(move || {
        bounds
            .get()
            .map_or_else(String::new, |bounds| format_axis_value(bounds.1))
    });
    let y_low = create_memo(move || {
        bounds
            .get()
            .map_or_else(String::new, |bounds| format_axis_value(bounds.2))
    });
    let y_high = create_memo(move || {
        bounds
            .get()
            .map_or_else(String::new, |bounds| format_axis_value(bounds.3))
    });
    let x_name = create_memo(move || {
        axes.get()
            .map_or_else(String::new, |(x_field, _)| x_field.name)
    });
    let y_name = create_memo(move || {
        axes.get()
            .map_or_else(String::new, |(_, y_field)| y_field.name)
    });
    let x_label_x = create_memo(move || area.get().center().x - name_width.get() * 0.5);
    let x_high_x = create_memo(move || area.get().right() - value_width.get());
    let x_label_y = create_memo(move || rule_top.get() + label.get());
    let value_y = create_memo(move || rule_top.get() + 2.0);
    let y_low_y = create_memo(move || rule_top.get() - label.get());
    let y_width = create_memo(move || left.get() - LABEL_GAP);
    let y_name_width = create_memo(move || left.get() * 2.0);
    let pick = move |at: Pos2| {
        let chosen = placed.with_untracked(|placed| nearest(placed, at));
        match chosen {
            Some(row) => data.open_row(row),
            None => data.cells.deselect(),
        }
    };
    let press = beui::styled::Press::new()
        .on_click_at(move |press: be_sdk_beui::beui::PointerPress| pick(press.local));
    let built = view! {
        <Interactive
            @test_id={"database-view.scatter"}
            presses={press.presses()}
            on_pointer={press.on_pointer()}
        >
            <Canvas>
                <CanvasItem x={left} y={label} width=RULE height={plot_height}>
                    <Frame fill=ColorRole::Border />
                </CanvasItem>
                <CanvasItem x={left} y={rule_top} width={plot_width} height=RULE>
                    <Frame fill=ColorRole::Border />
                </CanvasItem>
                <CanvasItem x={left} y={value_y} width={value_width} height={label}>
                    <Text style=TextStyle::CAPTION>{x_low}</Text>
                </CanvasItem>
                <CanvasItem x={x_high_x} y={value_y} width={value_width} height={label}>
                    <Text style=TextStyle::CAPTION align=TextAlign::End>{x_high}</Text>
                </CanvasItem>
                <CanvasItem x={x_label_x} y={x_label_y} width={name_width} height={label}>
                    <Text style=TextStyle::CAPTION align=TextAlign::Center>{x_name}</Text>
                </CanvasItem>
                <CanvasItem x=0.0 y={y_low_y} width={y_width} height={label}>
                    <Text style=TextStyle::CAPTION align=TextAlign::End>{y_low}</Text>
                </CanvasItem>
                <CanvasItem x=0.0 y={label} width={y_width} height={label}>
                    <Text style=TextStyle::CAPTION align=TextAlign::End>{y_high}</Text>
                </CanvasItem>
                <CanvasItem x=0.0 y=0.0 width={y_name_width} height={label}>
                    <Text style=TextStyle::CAPTION>{y_name}</Text>
                </CanvasItem>
                <ForEach
                    value={placed}
                    key={|point: &Point| point.row}
                    fallback={move || view! {
                        <CanvasItem x={left} y={label} width={note_width} height={label}>
                            <Text style=TextStyle::CAPTION>"No rows have both fields set"</Text>
                        </CanvasItem>
                    }}
                >|point: ReadSignal<Point>|
                    <Dot point={point} data={data} />
                </ForEach>
            </Canvas>
        </Interactive>
    };
    report_size(built, size);
    built
}

#[component]
fn Dot(point: ReadSignal<Point>, data: Data) -> CanvasItem {
    let row = point.get_untracked().row;
    let selected = create_memo(move || {
        data.cells
            .picked
            .get()
            .is_some_and(|selection| selection.row == Line::Row(row))
    });
    let side = create_memo(move || match selected.get() {
        true => SELECTED_POINT,
        false => POINT,
    });
    let x = create_memo(move || point.get().x - side.get() * 0.5);
    let y = create_memo(move || point.get().y - side.get() * 0.5);
    let color = move || match selected.get() {
        true => ColorRole::Accent,
        false => ColorRole::Text,
    };
    view! {
        <CanvasItem x={x} y={y} width={side} height={side}>
            <Frame
                @test_id={format!("database-view.point.{row}")}
                fill={color}
                radius=Radius::Full
            />
        </CanvasItem>
    }
}

pub fn axis_fields(data: Data) -> Memo<Option<(DatabaseField, DatabaseField)>> {
    let fields = data.fields;
    let x = data.scatter_x;
    let y = data.scatter_y;
    create_memo(move || {
        let (x, y) = (x.get()?, y.get()?);
        fields.with(|fields| {
            let x = fields.iter().find(|field| field.id == x)?;
            let y = fields.iter().find(|field| field.id == y)?;
            Some((x.clone(), y.clone()))
        })
    })
}

fn number_value(row: &DatabaseRow, field_id: Uuid) -> Option<f64> {
    match row.value(field_id) {
        Some(DatabaseValue::Number(value)) => Some(*value),
        _ => None,
    }
}

fn plot_bounds(values: &[Values]) -> Option<(f64, f64, f64, f64)> {
    if values.is_empty() {
        return None;
    }
    let (x_min, x_max) = bounds(values.iter().map(|(_, x, _)| *x));
    let (y_min, y_max) = bounds(values.iter().map(|(_, _, y)| *y));
    Some((x_min, x_max, y_min, y_max))
}

fn place_points(
    values: &[Values],
    (x_min, x_max, y_min, y_max): (f64, f64, f64, f64),
    area: Rect,
) -> Vec<Point> {
    values
        .iter()
        .map(|(row, x, y)| Point {
            row: *row,
            x: area.left() + normalize(*x, x_min, x_max) as f32 * area.width(),
            y: area.bottom() - normalize(*y, y_min, y_max) as f32 * area.height(),
        })
        .collect()
}

fn nearest(points: &[Point], at: Pos2) -> Option<ObjectId> {
    points
        .iter()
        .map(|point| {
            let distance = ((point.x - at.x).powi(2) + (point.y - at.y).powi(2)).sqrt();
            (point.row, distance)
        })
        .filter(|(_, distance)| *distance <= HIT_RADIUS)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(row, _)| row)
}

fn bounds(values: impl Iterator<Item = f64>) -> (f64, f64) {
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    for value in values {
        min = min.min(value);
        max = max.max(value);
    }
    if min >= max {
        (min - 1.0, max + 1.0)
    } else {
        (min, max)
    }
}

fn normalize(value: f64, min: f64, max: f64) -> f64 {
    if max <= min {
        0.5
    } else {
        (value - min) / (max - min)
    }
}

fn format_axis_value(value: f64) -> String {
    if value.fract().abs() < f64::EPSILON {
        format!("{value:.0}")
    } else {
        format!("{value:.2}")
    }
}
