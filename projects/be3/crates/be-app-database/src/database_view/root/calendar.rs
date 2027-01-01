use be_sdk_beui::be_block_content::ObjectId;
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::clock;
use be_sdk_beui::beui::datetime::{Date, Weekday};
use be_sdk_beui::beui::icons::{ICON_CHEVRON_LEFT, ICON_CHEVRON_RIGHT};
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;
use be_type_database::database::DatabaseValue;
use be_type_database::database_schema::DatabaseFieldType;
use uuid::Uuid;

use crate::database_view::root::data::Data;
use crate::database_view::root::header::{Heading, Part, Whole};
use beui::{Align, Direction, Overflow};

mod month;
mod timeline;

use month::MonthGrid;
use timeline::Timeline;

/// In minutes, as what is on the calendar is kept.
const HOUR: i64 = 60;
const DAY: i64 = 24 * HOUR;
const FIRST_DAY: Weekday = Weekday::Sunday;
/// Around the number of a day and the title of an event.
const ITEM_PADDING: Padding = Padding::symmetric(Space::Md, Space::Xs);
/// Little at the sides, so that a day of a narrow month shows the start of each title.
const LINE_PADDING: Padding = Padding::symmetric(Space::Xs, Space::Xs);
/// Between two days.
const CELL_SPACING: Space = Space::Xs2;
const NEW_EVENT_HOUR: u8 = 9;
const GUTTER: Space = Space::Lg;

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
enum Layout {
    Day,
    Week,
    #[default]
    Month,
}

impl Layout {
    fn label(self) -> &'static str {
        match self {
            Self::Day => "Day",
            Self::Week => "Week",
            Self::Month => "Month",
        }
    }

    fn step(self, anchor: i64, by: i64) -> i64 {
        let anchor = Date::from_days(anchor);
        match self {
            Self::Day => anchor.add_days(by),
            Self::Week => anchor.add_days(7 * by),
            Self::Month => anchor.first_of_month().add_months(by as i32),
        }
        .days()
    }

    fn header(self, anchor: i64) -> String {
        let anchor = Date::from_days(anchor);
        match self {
            Self::Day => format!(
                "{}, {} {}, {}",
                anchor.weekday().name(),
                anchor.month_name(),
                anchor.day,
                anchor.year
            ),
            Self::Week => {
                let start = anchor.start_of_week(FIRST_DAY);
                let end = start.add_days(6);
                match start.same_month(end) {
                    true => format!(
                        "{} {} - {}, {}",
                        start.month_name(),
                        start.day,
                        end.day,
                        start.year
                    ),
                    false => format!(
                        "{} {} - {} {}, {}",
                        start.month_name(),
                        start.day,
                        end.month_name(),
                        end.day,
                        end.year
                    ),
                }
            }
            Self::Month => anchor.month_label(),
        }
    }
}

#[derive(Clone, PartialEq)]
pub(crate) struct Event {
    pub(crate) row: ObjectId,
    pub(crate) title: String,
    pub(crate) start: i64,
    pub(crate) end: i64,
    /// One on dates, not at a time.
    pub(crate) whole_days: bool,
}

#[component]
pub fn CalendarView(data: Data, heading: Memo<Heading>) -> NodeId {
    let ready = create_memo(move || {
        let start = data.calendar_start.get();
        data.fields.with(|fields| {
            fields
                .iter()
                .any(|field| Some(field.id) == start && field.field_type.is_date())
        })
    });
    // Kept where the heading goes elsewhere, which builds the calendar anew.
    let layout = create_signal(Layout::default());
    let anchor = create_signal(untrack(today));
    view! {
        <Frame fill=ColorRole::Background fill_insets=true>
            <Whole data={data} heading={heading}>
                <List spacing=Space::None>
                    <Show
                        value={ready}
                        fallback={|| view! {
                            <Frame padding=GUTTER>
                                <Text style=TextStyle::CAPTION>
                                    "Choose a date field to use the calendar view."
                                </Text>
                            </Frame>
                        }}
                    >
                        <ListItem grow=1.0>
                            <Calendar
                                data={data}
                                heading={heading}
                                layout={layout}
                                anchor={anchor}
                            />
                        </ListItem>
                    </Show>
                </List>
            </Whole>
        </Frame>
    }
}

#[component]
fn Calendar(
    data: Data,
    heading: Memo<Heading>,
    layout: Signal<Layout>,
    anchor: Signal<i64>,
) -> NodeId {
    let events = events(data);
    let header = create_memo(move || layout.get().header(anchor.get()));
    let previous = move || anchor.set(layout.get_untracked().step(anchor.get_untracked(), -1));
    let next = move || anchor.set(layout.get_untracked().step(anchor.get_untracked(), 1));
    let to_today = move || anchor.set(untrack(today));
    let pick_day = move |day: i64| add_event(data, day, NEW_EVENT_HOUR);
    let pick_slot = move |(day, hour): (i64, u8)| add_event(data, day, hour);
    let pick_event = move |row: ObjectId| data.open_row(row);
    view! {
        <List spacing=Space::None>
            <Frame padding={Padding::symmetric(GUTTER, Space::Sm)}>
                <List
                    direction=Direction::Horizontal
                    align=Align::Center
                    spacing=Space::Sm
                    wrap=true
                >
                    <Button
                        icon_only=true
                        glyph=ICON_CHEVRON_LEFT
                        label="Previous"
                        @test_id={"database-view.calendar.previous"}
                        on_click={previous}
                    />
                    <Button
                        label="Today"
                        @test_id={"database-view.calendar.today"}
                        on_click={to_today}
                    />
                    <Button
                        icon_only=true
                        glyph=ICON_CHEVRON_RIGHT
                        label="Next"
                        @test_id={"database-view.calendar.next"}
                        on_click={next}
                    />
                    <Text style=TextStyle::HEADING>{header}</Text>
                    <SegmentedControl
                        label="Layout"
                        options={view! {
                            <ChoiceItem value=Layout::Day label={Layout::Day.label()} />
                            <ChoiceItem value=Layout::Week label={Layout::Week.label()} />
                            <ChoiceItem value=Layout::Month label={Layout::Month.label()} />
                        }}
                        selected={layout}
                        @test_id={"database-view.calendar.layout"}
                    />
                </List>
            </Frame>
            <ListItem grow=1.0>
                <Frame padding={Padding::horizontal(GUTTER).bottom(GUTTER)}>
                    <List spacing=Space::None>
                        <Dynamic value={layout}>|shown: Layout|
                            <ListItem grow=1.0>
                                {match shown {
                                    Layout::Month => view! {
                                        <Part heading={heading}>
                                            <MonthGrid
                                                anchor={create_memo(move || anchor.get())}
                                                events={events}
                                                on_pick_day={pick_day}
                                                on_pick_event={pick_event}
                                            />
                                        </Part>
                                    },
                                    Layout::Week => view! {
                                        <Timeline
                                            heading={heading}
                                            first_day={create_memo(move || week_start(anchor.get()))}
                                            days=7
                                            events={events}
                                            on_pick_slot={pick_slot}
                                            on_pick_event={pick_event}
                                        />
                                    },
                                    Layout::Day => view! {
                                        <Timeline
                                            heading={heading}
                                            first_day={create_memo(move || anchor.get())}
                                            days=1
                                            events={events}
                                            on_pick_slot={pick_slot}
                                            on_pick_event={pick_event}
                                        />
                                    },
                                }}
                            </ListItem>
                        </Dynamic>
                    </List>
                </Frame>
            </ListItem>
        </List>
    }
}

fn add_event(data: Data, day: i64, hour: u8) {
    let Some(start) = data.calendar_start.get_untracked() else {
        return;
    };
    if data.table_read_only.get_untracked() {
        return;
    }
    let starts = day * DAY + i64::from(hour) * HOUR;
    let at = |column: Uuid, minutes: i64| {
        let field = data.fields.with_untracked(|fields| {
            let field = fields.iter().find(|field| field.id == column);
            field.map(|field| field.field_type)
        });
        let value = match field {
            Some(DatabaseFieldType::Date) => DatabaseValue::Date(day),
            _ => DatabaseValue::LocalDateTime(minutes),
        };
        (column, value.into())
    };
    let mut values = vec![at(start, starts)];
    if let Some(end) = data.calendar_end.get_untracked() {
        values.push(at(end, starts + HOUR));
    }
    if let Some(title) = data.title_field.get_untracked() {
        values.push((title, DatabaseValue::String(String::new()).into()));
    }
    data.new_row(values);
}

fn events(data: Data) -> Memo<Vec<Event>> {
    create_memo(move || {
        let Some(start) = data.calendar_start.get() else {
            return Vec::new();
        };
        let end = data.calendar_end.get();
        let title = data.title_field.get();
        let mut events: Vec<Event> = data
            .shown_rows()
            .into_iter()
            .filter_map(|(id, row)| {
                let starts = row.value(start)?;
                let whole_days = matches!(starts, DatabaseValue::Date(_));
                // To the end of the day it ends on, where that is a date.
                let ends = end.and_then(|end| match row.value(end)? {
                    DatabaseValue::Date(day) => Some(day.saturating_add(1).saturating_mul(DAY)),
                    value => value.minutes(),
                });
                let starts = starts.minutes()?;
                let least = match whole_days {
                    true => starts.saturating_add(DAY),
                    false => starts,
                };
                let ends = ends.map_or(least.max(starts.saturating_add(HOUR)), |ends| {
                    ends.max(least)
                });
                let title = title
                    .and_then(|title| match row.value(title) {
                        Some(DatabaseValue::String(text)) if !text.trim().is_empty() => {
                            Some(text.clone())
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| "Untitled".to_owned());
                Some(Event {
                    row: id,
                    title,
                    start: starts,
                    end: ends,
                    whole_days,
                })
            })
            .collect();
        events.sort_by_key(|event| event.start);
        events
    })
}

/// What a day of a calendar is filled with: today's, one `among` the days shown, or one beside them.
#[component]
pub(crate) fn DayFace(
    today: Memo<bool>,
    #[prop(default = true)] among: Prop<bool>,
    #[prop(default = Padding::ZERO)] padding: Prop<Padding>,
    children: Child,
) -> NodeId {
    let theme = use_theme();
    let fill = move || match (today.get(), among.get()) {
        (true, _) => ColorRole::AccentSoft,
        (false, true) => ColorRole::Surface,
        (false, false) => ColorRole::Background,
    };
    view! {
        <Frame
            fill={fill}
            border={move || match (theme.lined.get(), today.get()) {
                (false, _) => None,
                (true, true) => Some(Border::FOCUS),
                (true, false) => Some(Border::DEFAULT),
            }}
            radius=Radius::Row
            padding
        >
            {children}
        </Frame>
    }
}

/// The event of `row` as a line, titled as `events` has it.
#[component]
pub(crate) fn EventLine(
    row: ObjectId,
    events: Memo<Vec<Event>>,
    on_pick: Callback<ObjectId>,
) -> NodeId {
    let title = create_memo(move || {
        events.with(|events| {
            events
                .iter()
                .find(|event| event.row == row)
                .map(|event| event.title.clone())
                .unwrap_or_default()
        })
    });
    let open = move || on_pick.call(row);
    view! {
        <Tooltip label={title}>
            <Pressable
                label={title}
                role=ButtonRole::Primary
                radius=Radius::Inner
                padding=LINE_PADDING
                @test_id={format!("database-view.calendar.event.{row}")}
                on_click={open}
            >||
                <Text
                    style=TextStyle::CAPTION
                    color=TextColor::OnAccent
                    overflow=Overflow::Ellipsis
                >
                    {title}
                </Text>
            </Pressable>
        </Tooltip>
    }
}

pub(crate) fn events_on(events: &[Event], day: i64) -> Vec<Event> {
    let start = day * DAY;
    let end = start + DAY;
    events
        .iter()
        .filter(|event| event.start < end && event.end.max(event.start + 1) > start)
        .cloned()
        .collect()
}

pub(crate) fn assign_lanes(events: &[Event]) -> (Vec<usize>, usize) {
    let mut lane_ends: Vec<i64> = Vec::new();
    let mut lanes = Vec::with_capacity(events.len());
    for event in events {
        match lane_ends.iter().position(|end| *end <= event.start) {
            Some(lane) => {
                lane_ends[lane] = event.end;
                lanes.push(lane);
            }
            None => {
                lanes.push(lane_ends.len());
                lane_ends.push(event.end);
            }
        }
    }
    (lanes, lane_ends.len().max(1))
}

pub(crate) fn week_start(day: i64) -> i64 {
    Date::from_days(day).start_of_week(FIRST_DAY).days()
}

pub(crate) fn weekday_abbreviation(day: i64) -> &'static str {
    &Date::from_days(day).weekday().name()[..3]
}

pub(crate) fn today() -> i64 {
    clock::today().days()
}

pub(crate) fn forward<T: 'static>(callback: Callback<T>) -> impl Fn(T) + 'static {
    move |value| callback.call(value)
}
