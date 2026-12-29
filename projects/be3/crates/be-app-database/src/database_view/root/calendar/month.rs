use be_sdk_beui::be_block_content::ObjectId;
use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::TextAlign;
use be_sdk_beui::beui::datetime::Date;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;

use super::{Event, FIRST_DAY, events_on, forward, today};
use beui::{Direction, Overflow};

const CELL_SPACING: Space = Space::Xs2;
/// Little at the sides, so that a day of a narrow month shows the start of each title.
const ITEM_PADDING: Padding = Padding::symmetric(Space::Xs, Space::Xs);
const MAX_VISIBLE: usize = 3;
const WEEKS: i64 = 6;

#[component]
pub(super) fn MonthGrid(
    anchor: Memo<i64>,
    events: Memo<Vec<Event>>,
    on_pick_day: Callback<i64>,
    on_pick_event: Callback<ObjectId>,
) -> NodeId {
    let weeks = create_memo(move || {
        let start = Date::from_days(anchor.get())
            .first_of_month()
            .start_of_week(FIRST_DAY)
            .days();
        (0..WEEKS)
            .map(|week| start + week * 7)
            .collect::<Vec<i64>>()
    });
    let names = create_memo(|| {
        (0..7)
            .map(|offset| &FIRST_DAY.offset(offset).name()[..3])
            .collect::<Vec<&'static str>>()
    });
    view! {
        <List spacing=CELL_SPACING>
            <List direction=Direction::Horizontal spacing=CELL_SPACING>
                <ForEach value={names}>|name: &'static str|
                    <ListItem grow=1.0>
                        <Text align=TextAlign::Center>{name}</Text>
                    </ListItem>
                </ForEach>
            </List>
            <ForEach value={weeks}>|start: i64|
                <ListItem grow=1.0 whole=true>
                    <MonthWeek
                        start={start}
                        anchor={anchor}
                        events={events}
                        on_pick_day={forward(on_pick_day)}
                        on_pick_event={forward(on_pick_event)}
                    />
                </ListItem>
            </ForEach>
        </List>
    }
}

#[component]
fn MonthWeek(
    start: i64,
    anchor: Memo<i64>,
    events: Memo<Vec<Event>>,
    on_pick_day: Callback<i64>,
    on_pick_event: Callback<ObjectId>,
) -> NodeId {
    let days = create_memo(move || (0..7).map(|offset| start + offset).collect::<Vec<i64>>());
    view! {
        <List direction=Direction::Horizontal spacing=CELL_SPACING>
            <ForEach value={days}>|day: i64|
                <ListItem grow=1.0>
                    <MonthCell
                        day={day}
                        anchor={anchor}
                        events={events}
                        on_pick_day={forward(on_pick_day)}
                        on_pick_event={forward(on_pick_event)}
                    />
                </ListItem>
            </ForEach>
        </List>
    }
}

#[component]
fn MonthCell(
    day: i64,
    anchor: Memo<i64>,
    events: Memo<Vec<Event>>,
    on_pick_day: Callback<i64>,
    on_pick_event: Callback<ObjectId>,
) -> NodeId {
    let date = Date::from_days(day);
    let in_month = create_memo(move || Date::from_days(anchor.get()).same_month(date));
    let today = day == today();
    let day_events = create_memo(move || events.with(|events| events_on(events, day)));
    let shown = create_memo(move || {
        day_events.with(|events| {
            events
                .iter()
                .take(MAX_VISIBLE)
                .map(|event| event.row)
                .collect::<Vec<_>>()
        })
    });
    let overflow = create_memo(move || {
        let count = day_events.with(Vec::len);
        match count > MAX_VISIBLE {
            true => format!("+{} more", count - MAX_VISIBLE),
            false => String::new(),
        }
    });
    let fill = move || match (today, in_month.get()) {
        (true, _) => ColorRole::AccentSoft,
        (false, true) => ColorRole::Surface,
        (false, false) => ColorRole::Background,
    };
    let number_color = move || match in_month.get() {
        true => TextColor::Default,
        false => TextColor::Muted,
    };
    let pick = move || on_pick_day.call(day);
    view! {
        <Frame
            fill={fill}
            border={match today {
                true => Border::new(ColorRole::Accent).width(Stroke::Focus),
                false => Border::DEFAULT,
            }}
            radius=Radius::Sm
            padding={Padding::symmetric(Space::Xs2, Space::Xs)}
        >
            <List spacing=Space::Xs2>
                <Pressable
                    label={format!("{} {}, {}", date.month_name(), date.day, date.year)}
                    padding=ITEM_PADDING
                    @test_id={format!("database-view.calendar.day.{day}")}
                    on_click={pick}
                >||
                    <Text style=TextStyle::CAPTION color={number_color}>
                        {date.day.to_string()}
                    </Text>
                </Pressable>
                <ForEach value={shown}>|row: ObjectId| {
                    let title = create_memo(move || {
                        day_events.with(|events| {
                            events
                                .iter()
                                .find(|event| event.row == row)
                                .map(|event| event.title.clone())
                                .unwrap_or_default()
                        })
                    });
                    let open = move || on_pick_event.call(row);
                    view! {
                        <Tooltip label={title}>
                                <Pressable
                                    label={title}
                                    role=ButtonRole::Primary
                                    radius=Radius::Xs
                                    padding=ITEM_PADDING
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
                }</ForEach>
                <Text style=TextStyle::CAPTION overflow=Overflow::Ellipsis>{overflow}</Text>
                <Spacer />
            </List>
        </Frame>
    }
}
