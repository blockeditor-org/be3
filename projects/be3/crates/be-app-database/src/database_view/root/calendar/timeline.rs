use be_sdk_beui::be_block_content::ObjectId;
use be_sdk_beui::beui::TextAlign;
use be_sdk_beui::beui::canvas::{Canvas, CanvasItem, Interactive};
use be_sdk_beui::beui::datetime::Date;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{NodeId, PointerPress, Pos2, Vec2};
use be_sdk_beui::narrow_chrome;

use super::{
    CELL_SPACING, DAY, DayFace, Event, EventLine, ITEM_PADDING, assign_lanes, events_on, forward, today,
    weekday_abbreviation,
};
use crate::database_view::root::header::{Heading, Part};
use beui::{Direction, Overflow, WrapAt};

const HEADER_HEIGHT: Size = Size::Custom(22.0);
const HOUR_HEIGHT: f32 = 40.0;
const GUTTER: Size = Size::Custom(52.0);
const HOUR_LABEL_HEIGHT: Size = Size::Custom(20.0);
const CONTENT_HEIGHT: f32 = HOUR_HEIGHT * 24.0;
const MIN_EVENT_HEIGHT: Size = Size::Custom(20.0);
/// Between two days and two hours, as between the days of a month.
const GAP: f32 = CELL_SPACING.px();

const HEADER_PADDING: Padding = Padding::horizontal(Space::Custom(GAP / 2.0)).bottom(CELL_SPACING);

#[derive(Clone, PartialEq)]
struct Placed {
    key: (ObjectId, i64),
    event: Event,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

#[component]
pub(super) fn Timeline(
    heading: Memo<Heading>,
    first_day: Memo<i64>,
    days: usize,
    events: Memo<Vec<Event>>,
    on_pick_slot: Callback<(i64, u8)>,
    on_pick_event: Callback<ObjectId>,
) -> NodeId {
    let columns = create_memo(move || {
        (0..days as i64)
            .map(|offset| first_day.get() + offset)
            .collect::<Vec<i64>>()
    });
    view! {
        <List spacing=Space::None>
            <ListItem sticky=true>
                <Frame fill=ColorRole::Background>
                    <List direction=Direction::Horizontal spacing=Space::None>
                        <Frame width={use_text_room(GUTTER)} />
                        <ForEach value={columns}>|day: i64|
                            <ListItem grow=1.0>
                                <DayHeader
                                    day={day}
                                    events={events}
                                    on_pick_event={forward(on_pick_event)}
                                />
                            </ListItem>
                        </ForEach>
                    </List>
                </Frame>
            </ListItem>
            <ListItem grow=1.0>
                <Part heading={heading}>
                    <Grid
                        first_day={first_day}
                        days={days}
                        events={events}
                        on_pick_slot={on_pick_slot}
                        on_pick_event={on_pick_event}
                    />
                </Part>
            </ListItem>
        </List>
    }
}

#[component]
fn DayHeader(day: i64, events: Memo<Vec<Event>>, on_pick_event: Callback<ObjectId>) -> NodeId {
    let whole = create_memo(move || {
        let mut events = events.with(|events| events_on(events, day));
        events.retain(|event| event.whole_days);
        events
    });
    let rows = create_memo(move || {
        whole.with(|events| {
            events
                .iter()
                .map(|event| event.row)
                .collect::<Vec<ObjectId>>()
        })
    });
    let narrow = narrow_chrome();
    let label = create_memo(move || {
        // A day of a week on a phone is narrower than the two beside each other.
        let between = if narrow.get() { "\n" } else { " " };
        let number = Date::from_days(day).day;
        format!("{}{between}{number}", weekday_abbreviation(day))
    });
    let color = move || match day == today() {
        true => TextColor::Accent,
        false => TextColor::Default,
    };
    // A day of a week on a phone is narrower than its name in large text.
    let size = move || match narrow.get() {
        true => TextSize::Small,
        false => TextSize::Body,
    };
    let height = use_text_room(HEADER_HEIGHT);
    view! {
        <List spacing=Space::Xs2>
            <Frame height={move || Length::AtLeast(height.get())}>
                <Text
                    size
                    weight=Weight::Medium
                    align=TextAlign::Center
                    color={color}
                >
                    {label}
                </Text>
            </Frame>
            <Frame padding=HEADER_PADDING>
                <List spacing=Space::Xs2>
                    <ForEach value={rows}>|row: ObjectId|
                        <EventLine row={row} events={whole} on_pick={forward(on_pick_event)} />
                    </ForEach>
                </List>
            </Frame>
        </List>
    }
}

#[component]
fn Grid(
    first_day: Memo<i64>,
    days: usize,
    events: Memo<Vec<Event>>,
    on_pick_slot: Callback<(i64, u8)>,
    on_pick_event: Callback<ObjectId>,
) -> NodeId {
    let size = create_signal(Vec2::ZERO);
    let [gutter, hour_label, least_event] =
        [GUTTER, HOUR_LABEL_HEIGHT, MIN_EVENT_HEIGHT].map(|size| {
            let room = use_text_room(size);
            create_memo(move || room.get().px())
        });
    let column_width = create_memo(move || ((size.get().x - gutter.get()) / days as f32).max(GAP));
    let rule_width = create_memo(move || days as f32 * column_width.get());
    let theme = use_theme();
    let hours = create_memo(|| (0..24u8).collect::<Vec<u8>>());
    let columns = create_memo(move || (0..days).collect::<Vec<usize>>());
    let rule = create_memo(move || match theme.lined.get() {
        true => (ColorRole::Border, Stroke::Hairline.px()),
        false => (ColorRole::Background, GAP),
    });
    let placed = placements(
        (first_day, days),
        events,
        (gutter, column_width),
        least_event,
    );
    let keys = create_memo(move || {
        placed.with(|placed| placed.iter().map(|item| item.key).collect::<Vec<_>>())
    });
    let slot = move |at: Pos2| {
        let x = at.x - gutter.get_untracked();
        if x < 0.0 {
            return;
        }
        let column = ((x / column_width.get_untracked()).floor() as usize).min(days - 1);
        let hour = (at.y / HOUR_HEIGHT).floor().clamp(0.0, 23.0) as u8;
        on_pick_slot.call((first_day.get_untracked() + column as i64, hour));
    };
    let press =
        beui::styled::Press::new().on_click_at(move |press: PointerPress| slot(press.local));
    let built = view! {
        <Frame height={Size::Custom(CONTENT_HEIGHT)}>
            <Interactive
                @test_id={"database-view.calendar.hours"}
                presses={press.presses()}
                on_pointer={press.on_pointer()}
            >
                <Canvas>
                    <ForEach value={columns}>|index: usize|
                        <DayColumn index first_day gutter width={column_width} />
                    </ForEach>
                    <ForEach value={hours}>|hour: u8| {
                        let top = f32::from(hour) * HOUR_HEIGHT;
                        view! {
                            {(hour > 0).then(|| view! {
                                <CanvasItem
                                    x={gutter}
                                    y={move || top - rule.get().1 / 2.0}
                                    width={rule_width}
                                    height={move || rule.get().1}
                                >
                                    <Frame fill={move || rule.get().0} />
                                </CanvasItem>
                            })}
                            <CanvasItem x=4.0 y={top + GAP} width={gutter} height={hour_label}>
                                <Text style=TextStyle::CAPTION>{format!("{hour:02}:00")}</Text>
                            </CanvasItem>
                        }
                    }</ForEach>
                    <ForEach value={keys}>|key: (ObjectId, i64)| {
                        let item = create_memo(move || {
                            placed.with(|placed| placed.iter().find(|item| item.key == key).cloned())
                        });
                        view! {
                            <EventBlock item={item} on_pick={forward(on_pick_event)} />
                        }
                    }</ForEach>
                </Canvas>
            </Interactive>
        </Frame>
    };
    report_size(built, size);
    built
}

/// The hours of a day, filled as that day is in a month.
#[component]
fn DayColumn(
    index: usize,
    first_day: Memo<i64>,
    gutter: Memo<f32>,
    width: Memo<f32>,
) -> CanvasItem {
    let today = create_memo(move || first_day.get() + index as i64 == today());
    view! {
        <CanvasItem
            x={move || gutter.get() + index as f32 * width.get() + GAP / 2.0}
            y=0.0
            width={move || width.get() - GAP}
            height=CONTENT_HEIGHT
        >
            <DayFace today>
                <Frame />
            </DayFace>
        </CanvasItem>
    }
}

#[component]
fn EventBlock(item: Memo<Option<Placed>>, on_pick: Callback<ObjectId>) -> CanvasItem {
    let x = create_memo(move || item.get().map_or(0.0, |item| item.x));
    let y = create_memo(move || item.get().map_or(0.0, |item| item.y));
    let width = create_memo(move || item.get().map_or(0.0, |item| item.width));
    let height = create_memo(move || item.get().map_or(0.0, |item| item.height));
    let title = create_memo(move || item.get().map(|item| item.event.title).unwrap_or_default());
    let element_test_id = item.get_untracked().map_or_else(String::new, |item| {
        format!("database-view.calendar.event.{}", item.event.row)
    });
    let text_scale = use_text_scale();
    // As many lines as it is high, the last cut short.
    let overflow = create_memo(move || {
        let line = TextSize::Detail
            .line(text_scale.get(), true)
            .expect("a caption says how far apart its lines are");
        match ((height.get() - 2.0 * Space::Xs.px()) / line) as u32 {
            0 | 1 => Overflow::Ellipsis,
            lines => Overflow::Wrap {
                at: WrapAt::default(),
                max_lines: Some(lines),
            },
        }
    });
    let open = move || {
        if let Some(item) = item.get_untracked() {
            on_pick.call(item.event.row);
        }
    };
    view! {
        <CanvasItem x={x} y={y} width={width} height={height}>
            <Pressable
                label={title}
                role=ButtonRole::Primary
                radius=Radius::Inner
                padding=ITEM_PADDING
                @test_id={element_test_id}
                on_click={open}
            >||
                <Text style=TextStyle::CAPTION color=TextColor::OnAccent overflow>{title}</Text>
            </Pressable>
        </CanvasItem>
    }
}

fn placements(
    (first_day, days): (Memo<i64>, usize),
    events: Memo<Vec<Event>>,
    (gutter, column_width): (Memo<f32>, Memo<f32>),
    least_height: Memo<f32>,
) -> Memo<Vec<Placed>> {
    create_memo(move || {
        let first = first_day.get();
        let width = column_width.get();
        let (gutter, least_height) = (gutter.get(), least_height.get());
        let mut placed = Vec::new();
        for offset in 0..days as i64 {
            let day = first + offset;
            let day_start = day * DAY;
            let day_end = day_start + DAY;
            let mut day_events = events.with(|events| events_on(events, day));
            day_events.retain(|event| !event.whole_days);
            let (lanes, lane_count) = assign_lanes(&day_events);
            let column = gutter + offset as f32 * width;
            let lane_width = (width - GAP) / lane_count as f32;
            for (event, lane) in day_events.into_iter().zip(lanes) {
                let start = fraction(event.start.max(day_start) - day_start);
                let end = fraction(event.end.min(day_end) - day_start);
                let top = start * CONTENT_HEIGHT;
                let bottom = (end * CONTENT_HEIGHT).max(top + least_height);
                placed.push(Placed {
                    key: (event.row, day),
                    event,
                    x: column + GAP / 2.0 + lane as f32 * lane_width,
                    y: top + GAP / 2.0,
                    width: (lane_width - GAP).max(1.0),
                    height: (bottom - top - GAP).max(least_height),
                });
            }
        }
        placed
    })
}

fn fraction(minutes: i64) -> f32 {
    (minutes as f32 / DAY as f32).clamp(0.0, 1.0)
}
