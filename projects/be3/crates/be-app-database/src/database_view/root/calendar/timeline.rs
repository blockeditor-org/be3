use be_sdk_beui::be_block_content::ObjectId;
use be_sdk_beui::beui::TextAlign;
use be_sdk_beui::beui::canvas::{Canvas, CanvasItem, Interactive};
use be_sdk_beui::beui::datetime::Date;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_sdk_beui::beui::{NodeId, PointerPress, Pos2, Vec2};

use super::{
    DAY, Event, EventLine, ITEM_PADDING, assign_lanes, events_on, forward, today,
    weekday_abbreviation,
};
use beui::Direction;

const HEADER_HEIGHT: Size = Size::Custom(22.0);
const HOUR_HEIGHT: f32 = 40.0;
const GUTTER: f32 = 52.0;
const CONTENT_HEIGHT: f32 = HOUR_HEIGHT * 24.0;
const MIN_EVENT_HEIGHT: f32 = 16.0;
const MIN_COLUMN_WIDTH: f32 = 90.0;
const RULE: f32 = 1.0;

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
            <List direction=Direction::Horizontal spacing=Space::None>
                <Frame width={Size::Custom(GUTTER)} />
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
            <Separator />
            <ListItem grow=1.0>
                <Scroll>
                    <Grid
                        first_day={first_day}
                        days={days}
                        events={events}
                        on_pick_slot={on_pick_slot}
                        on_pick_event={on_pick_event}
                    />
                </Scroll>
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
    let label = format!("{} {}", weekday_abbreviation(day), Date::from_days(day).day);
    let color = move || match day == today() {
        true => TextColor::Accent,
        false => TextColor::Default,
    };
    view! {
        <List spacing=Space::Xs2>
            <Frame height=HEADER_HEIGHT>
                <Text align=TextAlign::Center color={color}>{label}</Text>
            </Frame>
            <ForEach value={rows}>|row: ObjectId|
                <EventLine row={row} events={whole} on_pick={forward(on_pick_event)} />
            </ForEach>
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
    let across = create_memo(move || size.get().x);
    let column_width =
        create_memo(move || ((size.get().x - GUTTER) / days as f32).max(MIN_COLUMN_WIDTH));
    let hours = create_memo(|| (0..=24u8).collect::<Vec<u8>>());
    let rules = create_memo(move || (0..=days).collect::<Vec<usize>>());
    let placed = placements(first_day, days, events, column_width);
    let keys = create_memo(move || {
        placed.with(|placed| placed.iter().map(|item| item.key).collect::<Vec<_>>())
    });
    let slot = move |at: Pos2| {
        let x = at.x - GUTTER;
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
            <Interactive presses={press.presses()} on_pointer={press.on_pointer()}>
                <Canvas>
                    <ForEach value={hours}>|hour: u8| {
                        let top = f32::from(hour) * HOUR_HEIGHT;
                        view! {
                            <CanvasItem x=0.0 y={top} width={across} height=RULE>
                                <Frame fill=ColorRole::Border />
                            </CanvasItem>
                        }
                    }</ForEach>
                    <ForEach value={hours}>|hour: u8| {
                        let top = f32::from(hour) * HOUR_HEIGHT + 2.0;
                        let label = match hour < 24 {
                            true => format!("{hour:02}:00"),
                            false => String::new(),
                        };
                        view! {
                            <CanvasItem x=4.0 y={top} width=GUTTER height=16.0>
                                <Text style=TextStyle::CAPTION>{label}</Text>
                            </CanvasItem>
                        }
                    }</ForEach>
                    <ForEach value={rules}>|index: usize| {
                        let x = create_memo(move || GUTTER + index as f32 * column_width.get());
                        view! {
                            <CanvasItem x={x} y=0.0 width=RULE height=CONTENT_HEIGHT>
                                <Frame fill=ColorRole::Border />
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
                radius=Radius::Xs
                padding=ITEM_PADDING
                @test_id={element_test_id}
                on_click={open}
            >||
                <Text style=TextStyle::CAPTION color=TextColor::OnAccent>{title}</Text>
            </Pressable>
        </CanvasItem>
    }
}

fn placements(
    first_day: Memo<i64>,
    days: usize,
    events: Memo<Vec<Event>>,
    column_width: Memo<f32>,
) -> Memo<Vec<Placed>> {
    create_memo(move || {
        let first = first_day.get();
        let width = column_width.get();
        let mut placed = Vec::new();
        for offset in 0..days as i64 {
            let day = first + offset;
            let day_start = day * DAY;
            let day_end = day_start + DAY;
            let mut day_events = events.with(|events| events_on(events, day));
            day_events.retain(|event| !event.whole_days);
            let (lanes, lane_count) = assign_lanes(&day_events);
            let column = GUTTER + offset as f32 * width;
            let lane_width = (width - 2.0) / lane_count as f32;
            for (event, lane) in day_events.into_iter().zip(lanes) {
                let start = fraction(event.start.max(day_start) - day_start);
                let end = fraction(event.end.min(day_end) - day_start);
                let top = start * CONTENT_HEIGHT;
                let bottom = (end * CONTENT_HEIGHT).max(top + MIN_EVENT_HEIGHT);
                placed.push(Placed {
                    key: (event.row, day),
                    event,
                    x: column + 1.0 + lane as f32 * lane_width,
                    y: top + 1.0,
                    width: (lane_width - 2.0).max(1.0),
                    height: (bottom - top - 2.0).max(MIN_EVENT_HEIGHT),
                });
            }
        }
        placed
    })
}

fn fraction(minutes: i64) -> f32 {
    (minutes as f32 / DAY as f32).clamp(0.0, 1.0)
}
