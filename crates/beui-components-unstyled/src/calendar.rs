use accesskit::{Node, Role};

use crate::datetime::{Date, Weekday};
use crate::roving::{CompositeItem, CompositeItemHandle, Roving, RovingOptions};
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Direction;
use beui_view::types::{CursorIcon, Key, KeyPress};

const WEEKS: usize = 6;
const DAYS_PER_WEEK: usize = 7;
const MONTH_COLUMNS: usize = 3;
const MONTH_ROWS: usize = 4;
const YEAR_COLUMNS: usize = 4;
const YEAR_ROWS: usize = 5;
const YEARS_PER_PAGE: i32 = (YEAR_COLUMNS * YEAR_ROWS) as i32;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum CalendarMode {
    #[default]
    Days,
    Months,
    Years,
}

pub struct CalendarHeaderHandle {
    pub month: Memo<Date>,
    pub label: Memo<String>,
    pub month_label: Memo<String>,
    pub year_label: Memo<String>,
    pub mode: ReadSignal<CalendarMode>,
    pub previous: Callback<()>,
    pub next: Callback<()>,
    pub show_months: Callback<()>,
    pub show_years: Callback<()>,
    pub can_previous: Memo<bool>,
    pub can_next: Memo<bool>,
    pub previous_label: Memo<String>,
    pub next_label: Memo<String>,
    pub months_open: Memo<bool>,
    pub years_open: Memo<bool>,
    /// What the month and year toggles are read as: the shown label and where the toggle
    /// goes ("March, choose a month"). They are expanded while their page is open.
    pub month_toggle_name: Memo<String>,
    pub year_toggle_name: Memo<String>,
}

pub struct CalendarCellHandle {
    pub kind: CalendarMode,
    pub label: Memo<String>,
    pub selected: Memo<bool>,
    pub marked: Memo<bool>,
    pub outside: Memo<bool>,
    pub disabled: Memo<bool>,
    pub hovered: ReadSignal<bool>,
    pub active: ReadSignal<bool>,
    pub focused: ReadSignal<bool>,
}

#[derive(Clone, Copy)]
struct State {
    selected: Binding<Option<Date>>,
    active: Signal<Date>,
    /// The day cells, by their place in the six weeks shown.
    days: Roving<i64>,
    /// The month cells, by their month's number.
    months: Roving<u8>,
    /// The year cells, by their place in the twenty years shown.
    years: Roving<i32>,
    grid_start: Memo<Date>,
    first_year: Memo<i32>,
    mode: Signal<CalendarMode>,
    min: Memo<Option<Date>>,
    max: Memo<Option<Date>>,
    today: Date,
    first_weekday: Weekday,
}

/// A month of days, with grids of months and of twenty years behind the title.
///
/// Each cell is a `CompositeItem` on its grid's `Roving`, keyed by its place in the
/// grid, so a page of another month keeps its cells. Each grid is one Tab stop, at
/// its focused cell, else the one of the active date. In days, Left/Right move a
/// day and Up/Down a week, crossing months; Home/End reach the start and end of
/// the week (from `first_weekday`); Page Up/Down move a month and Shift+Page
/// Up/Down a year, keeping the day within the month. In months, the arrows move
/// a month and a row, Home/End reach January and December, and Page Up/Down a
/// year. In years, the arrows move a year and a row, Home/End reach the ends of
/// the page, and Page Up/Down move twenty years. Every move is clamped to `min`
/// and `max`. Picking a year shows its months, and a month its days.
#[component]
pub fn Calendar(
    #[prop(default = ComponentRef::new())] api: ComponentRef<CalendarApi>,
    selected: Binding<Option<Date>>,
    #[prop(default = None)] min: Prop<Option<Date>>,
    #[prop(default = None)] max: Prop<Option<Date>>,
    #[prop(default = None)] today: Prop<Option<Date>>,
    #[prop(default = Weekday::Monday)] first_weekday: Weekday,
    #[prop(default = false)] focused: Prop<bool>,
    #[prop(default = None)] show: Prop<Option<Date>>,
    #[prop(default = 0.0)] spacing: f32,
    header: Render<CalendarHeaderHandle, NodeId>,
    weekday: RenderFn<Weekday, NodeId>,
    cell: RenderFn<CalendarCellHandle, NodeId>,
) -> NodeId {
    let today = today.get_untracked().unwrap_or_else(Date::today);
    let min = create_memo(move || min.get());
    let max = create_memo(move || max.get());
    let starting = selected
        .get_untracked()
        .unwrap_or(today)
        .clamp_to(min.get_untracked(), max.get_untracked());
    let active = create_signal(starting);
    let grid_start =
        create_memo(move || active.get().first_of_month().start_of_week(first_weekday));
    let first_year = create_memo(move || page_start(active.get().year));
    let days = Roving::new(
        create_memo(|| (0..(WEEKS * DAYS_PER_WEEK) as i64).collect()),
        create_memo(move || Some(active.get().days() - grid_start.get().days())),
        RovingOptions {
            disabled: Some(Func::new(move |offset: i64| {
                let date = grid_start.get().add_days(offset);
                !(min.get().is_none_or(|min| date >= min) && max.get().is_none_or(|max| date <= max))
            })),
            ..RovingOptions::default()
        },
    );
    let months = Roving::new(
        create_memo(|| (1..=12).collect()),
        create_memo(move || Some(active.get().month)),
        RovingOptions {
            disabled: Some(Func::new(move |number: u8| {
                month_disabled(min.get(), max.get(), Date::new(active.get().year, number, 1))
            })),
            ..RovingOptions::default()
        },
    );
    let years = Roving::new(
        create_memo(|| (0..YEARS_PER_PAGE).collect()),
        create_memo(move || Some(active.get().year - first_year.get())),
        RovingOptions {
            disabled: Some(Func::new(move |offset: i32| {
                year_disabled(min.get(), max.get(), first_year.get() + offset)
            })),
            ..RovingOptions::default()
        },
    );
    let mode = create_signal(CalendarMode::Days);
    let state = State {
        selected,
        active,
        days,
        months,
        years,
        grid_start,
        first_year,
        mode,
        min,
        max,
        today,
        first_weekday,
    };
    api.fill(CalendarApi(state));

    create_effect(move || {
        if let Some(date) = selected.get() {
            state.active.set(clamp(state, date));
        }
    });
    create_effect(move || {
        if let Some(date) = show.get() {
            state.active.set(clamp(state, date));
            state.mode.set(CalendarMode::Days);
        }
    });
    create_effect(move || {
        if focused.get() {
            reset(state);
            state.mode.set(CalendarMode::Days);
            focus_day(state, state.active.get_untracked());
        }
    });
    // A day that takes the focus (a press on one outside the month) is the active date, and
    // keeps the focus as its month's page replaces the cells.
    create_effect(move || {
        let Some(offset) = state.days.focused() else {
            return;
        };
        let date = state.grid_start.get_untracked().add_days(offset);
        if state.active.get_untracked() != date {
            state.active.set(date);
            focus_day(state, date);
        }
    });

    let shown_month = create_memo(move || active.get().first_of_month());
    let label = create_memo(move || match mode.get() {
        CalendarMode::Days => shown_month.get().month_label(),
        CalendarMode::Months => shown_month.get().year.to_string(),
        CalendarMode::Years => years_label(first_year.get()),
    });
    let month_label = create_memo(move || shown_month.get().month_name().to_owned());
    let year_label = create_memo(move || match mode.get() {
        CalendarMode::Years => years_label(first_year.get()),
        CalendarMode::Days | CalendarMode::Months => shown_month.get().year.to_string(),
    });
    let can_previous = create_memo(move || {
        let edge = match state.mode.get() {
            CalendarMode::Days => shown_month.get().add_days(-1),
            CalendarMode::Months => Date::new(shown_month.get().year - 1, 12, 31),
            CalendarMode::Years => Date::new(first_year.get() - 1, 12, 31),
        };
        edge.year >= Date::MIN_YEAR && state.min.get().is_none_or(|min| edge >= min)
    });
    let can_next = create_memo(move || {
        let edge = match state.mode.get() {
            CalendarMode::Days => shown_month.get().last_of_month().add_days(1),
            CalendarMode::Months => Date::new(shown_month.get().year + 1, 1, 1),
            CalendarMode::Years => Date::new(first_year.get() + YEARS_PER_PAGE, 1, 1),
        };
        edge.year <= Date::MAX_YEAR && state.max.get().is_none_or(|max| edge <= max)
    });
    let unit = create_memo(move || match mode.get() {
        CalendarMode::Days => "month",
        CalendarMode::Months => "year",
        CalendarMode::Years => "years",
    });
    let previous_label = create_memo(move || format!("Previous {}", unit.get()));
    let next_label = create_memo(move || format!("Next {}", unit.get()));
    let months_open = create_memo(move || mode.get() == CalendarMode::Months);
    let years_open = create_memo(move || mode.get() == CalendarMode::Years);
    let month_toggle_name = toggle_name(month_label, "choose a month", months_open);
    let year_toggle_name = toggle_name(year_label, "choose a year", years_open);
    let header_node = header.call(CalendarHeaderHandle {
        month: shown_month,
        label,
        month_label,
        year_label,
        mode: mode.read_only(),
        previous: Callback::new(move |()| page(state, -1)),
        next: Callback::new(move |()| page(state, 1)),
        show_months: Callback::new(move |()| show_mode(state, CalendarMode::Months)),
        show_years: Callback::new(move |()| show_mode(state, CalendarMode::Years)),
        can_previous,
        can_next,
        previous_label,
        next_label,
        months_open,
        years_open,
        month_toggle_name,
        year_toggle_name,
    });

    view! {
        <List spacing>
            {header_node}
            <Match value={mode}>
                <Case is={CalendarMode::Days}>
                    <CalendarGrid label=label spacing>
                        <List direction=Direction::Horizontal spacing>
                            <ForEach value={(0..DAYS_PER_WEEK).collect::<Vec<_>>()}>|column: usize|
                                <ListItem grow=1.0>
                                    <CalendarWeekday
                                        weekday={first_weekday.offset(column as u32)}
                                        face={weekday}
                                    />
                                </ListItem>
                            </ForEach>
                        </List>
                        <ForEach value={(0..WEEKS).collect::<Vec<_>>()}>|week: usize|
                            <CalendarWeek
                                state={state}
                                week
                                spacing
                                day={cell}
                            />
                        </ForEach>
                    </CalendarGrid>
                </Case>
                <Case is={CalendarMode::Months}>
                    <CalendarGrid label=label spacing>
                        <ForEach value={(0..MONTH_ROWS).collect::<Vec<_>>()}>|row: usize|
                            <CalendarMonthRow state={state} row spacing month={cell} />
                        </ForEach>
                    </CalendarGrid>
                </Case>
                <Case is={CalendarMode::Years}>
                    <CalendarGrid label spacing>
                        <ForEach value={(0..YEAR_ROWS).collect::<Vec<_>>()}>|row: usize|
                            <CalendarYearRow
                                state={state}
                                row
                                spacing
                                year={cell}
                            />
                        </ForEach>
                    </CalendarGrid>
                </Case>
            </Match>
        </List>
    }
}

#[component]
fn CalendarYearRow(
    state: State,
    row: usize,
    spacing: f32,
    year: RenderFn<CalendarCellHandle, NodeId>,
) -> NodeId {
    component_accessibility(Node::new(Role::Row));
    view! {
        <List direction=Direction::Horizontal spacing>
            <ForEach value={(0..YEAR_COLUMNS).collect::<Vec<_>>()}>|column: usize|
                <ListItem grow=1.0>
                    <CalendarYear
                        state={state}
                        offset={(row * YEAR_COLUMNS + column) as i32}
                        face={year}
                    />
                </ListItem>
            </ForEach>
        </List>
    }
}

#[component]
fn CalendarYear(state: State, offset: i32, face: RenderFn<CalendarCellHandle, NodeId>) -> NodeId {
    let year = create_memo(move || state.first_year.get() + offset);
    let selected = create_memo(move || {
        state
            .selected
            .get()
            .is_some_and(|selected| selected.year == year.get())
    });
    let current = create_memo(move || state.today.year == year.get());
    view! {
        <CompositeItem
            roving={state.years}
            item_key=offset
            role=Role::GridCell
            label={move || year.get().to_string()}
            selected={move || Some(selected.get())}
            cursor=CursorIcon::PointingHand
            on_click={move || pick_year(state, year.get_untracked())}
            on_key={move |press: KeyPress| year_key(state, year.get_untracked(), press)}
        >|cell: CompositeItemHandle| {
            face.call(CalendarCellHandle {
                kind: CalendarMode::Years,
                label: create_memo(move || year.get().to_string()),
                selected,
                marked: current,
                outside: create_memo(|| false),
                disabled: cell.disabled,
                hovered: cell.hovered,
                active: cell.active,
                focused: cell.focused,
            })
        }</CompositeItem>
    }
}

#[component]
fn CalendarGrid(
    label: Memo<String>,
    spacing: f32,
    children: beui_view::reactive::Children<beui_view::reactive::ListItem>,
) -> NodeId {
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::Grid);
        node.set_label(label.get());
        node
    }));
    view! {
        <List spacing children />
    }
}

#[component]
fn CalendarWeekday(weekday: Weekday, face: RenderFn<Weekday, NodeId>) -> NodeId {
    let mut node = Node::new(Role::ColumnHeader);
    node.set_label(weekday.name());
    component_accessibility(node);
    view! {
        <List spacing=0.0>{face.call(weekday)}</List>
    }
}

#[component]
fn CalendarWeek(
    state: State,
    week: usize,
    spacing: f32,
    day: RenderFn<CalendarCellHandle, NodeId>,
) -> NodeId {
    component_accessibility(Node::new(Role::Row));
    view! {
        <List direction=Direction::Horizontal spacing>
            <ForEach value={(0..DAYS_PER_WEEK).collect::<Vec<_>>()}>|column: usize|
                <ListItem grow=1.0>
                    <CalendarDay
                        state={state}
                        offset={(week * DAYS_PER_WEEK + column) as i64}
                        face={day}
                    />
                </ListItem>
            </ForEach>
        </List>
    }
}

#[component]
fn CalendarDay(state: State, offset: i64, face: RenderFn<CalendarCellHandle, NodeId>) -> NodeId {
    let date = create_memo(move || state.grid_start.get().add_days(offset));
    let selected = create_memo(move || state.selected.get() == Some(date.get()));
    let today = create_memo(move || date.get() == state.today);
    let outside = create_memo(move || !date.get().same_month(state.active.get()));
    view! {
        <CompositeItem
            roving={state.days}
            item_key=offset
            role=Role::GridCell
            label={move || {
                let mut label = date.get().label();
                if today.get() {
                    label.push_str(", today");
                }
                label
            }}
            selected={move || Some(selected.get())}
            cursor=CursorIcon::PointingHand
            on_click={move || choose(state, date.get_untracked())}
            on_key={move |press: KeyPress| day_key(state, date.get_untracked(), press)}
        >|cell: CompositeItemHandle| {
            face.call(CalendarCellHandle {
                kind: CalendarMode::Days,
                label: create_memo(move || date.get().day.to_string()),
                selected,
                marked: today,
                outside,
                disabled: cell.disabled,
                hovered: cell.hovered,
                active: cell.active,
                focused: cell.focused,
            })
        }</CompositeItem>
    }
}

#[component]
fn CalendarMonthRow(
    state: State,
    row: usize,
    spacing: f32,
    month: RenderFn<CalendarCellHandle, NodeId>,
) -> NodeId {
    component_accessibility(Node::new(Role::Row));
    view! {
        <List direction=Direction::Horizontal spacing>
            <ForEach value={(0..MONTH_COLUMNS).collect::<Vec<_>>()}>|column: usize|
                <ListItem grow=1.0>
                    <CalendarMonth
                        state={state}
                        number={(row * MONTH_COLUMNS + column + 1) as u8}
                        face={month}
                    />
                </ListItem>
            </ForEach>
        </List>
    }
}

#[component]
fn CalendarMonth(state: State, number: u8, face: RenderFn<CalendarCellHandle, NodeId>) -> NodeId {
    let month = create_memo(move || Date::new(state.active.get().year, number, 1));
    let selected = create_memo(move || {
        state
            .selected
            .get()
            .is_some_and(|selected| selected.same_month(month.get()))
    });
    let current = create_memo(move || state.today.same_month(month.get()));
    view! {
        <CompositeItem
            roving={state.months}
            item_key=number
            role=Role::GridCell
            label={move || month.get().month_label()}
            selected={move || Some(selected.get())}
            cursor=CursorIcon::PointingHand
            on_click={move || pick_month(state, month.get_untracked())}
            on_key={move |press: KeyPress| month_key(state, number, press)}
        >|cell: CompositeItemHandle| {
            face.call(CalendarCellHandle {
                kind: CalendarMode::Months,
                label: create_memo(move || month.get().month_name()[..3].to_owned()),
                selected,
                marked: current,
                outside: create_memo(|| false),
                disabled: cell.disabled,
                hovered: cell.hovered,
                active: cell.active,
                focused: cell.focused,
            })
        }</CompositeItem>
    }
}

fn month_disabled(min: Option<Date>, max: Option<Date>, month: Date) -> bool {
    min.is_some_and(|min| month.last_of_month() < min) || max.is_some_and(|max| month > max)
}

fn year_disabled(min: Option<Date>, max: Option<Date>, year: i32) -> bool {
    !(Date::MIN_YEAR..=Date::MAX_YEAR).contains(&year)
        || min.is_some_and(|min| year < min.year)
        || max.is_some_and(|max| year > max.year)
}

/// Sends the keyboard to the day cell of `date`, in the page shown now.
fn focus_day(state: State, date: Date) {
    let start = state.grid_start.get_untracked();
    state.days.focus(Some(date.days() - start.days()));
}

fn toggle_name(label: Memo<String>, choose: &'static str, open: Memo<bool>) -> Memo<String> {
    create_memo(move || match open.get() {
        true => format!("{}, back to the days", label.get()),
        false => format!("{}, {choose}", label.get()),
    })
}

fn clamp(state: State, date: Date) -> Date {
    date.clamp_to(state.min.get_untracked(), state.max.get_untracked())
}

fn reset(state: State) {
    let date = state.selected.get_untracked().unwrap_or(state.today);
    state.active.set(clamp(state, date));
}

fn choose(state: State, date: Date) {
    let date = clamp(state, date);
    state.selected.update(|selected| *selected = Some(date));
    state.active.set(date);
}

fn page(state: State, direction: i32) {
    let active = state.active.get_untracked();
    let next = match state.mode.get_untracked() {
        CalendarMode::Days => active.add_months(direction),
        CalendarMode::Months => active.add_years(direction),
        CalendarMode::Years => active.add_years(direction * YEARS_PER_PAGE),
    };
    state.active.set(clamp(state, next));
}

fn show_mode(state: State, wanted: CalendarMode) {
    state.mode.update(|mode| {
        *mode = match *mode == wanted {
            true => CalendarMode::Days,
            false => wanted,
        }
    });
}

fn page_start(year: i32) -> i32 {
    year - year.rem_euclid(YEARS_PER_PAGE)
}

fn years_label(first: i32) -> String {
    format!(
        "{}–{}",
        first.max(Date::MIN_YEAR),
        (first + YEARS_PER_PAGE - 1).min(Date::MAX_YEAR)
    )
}

fn pick_year(state: State, year: i32) {
    let active = state.active.get_untracked();
    let date = clamp(state, Date::new(year, active.month, active.day));
    state.active.set(date);
    state.mode.set(CalendarMode::Months);
    state.years.focus(None);
    state.months.focus(Some(date.month));
}

fn year_key(state: State, year: i32, press: KeyPress) -> bool {
    if press.modifiers.ctrl || press.modifiers.alt {
        return false;
    }
    let first = page_start(year);
    let columns = YEAR_COLUMNS as i32;
    let next = match press.key {
        Key::ArrowLeft => year - 1,
        Key::ArrowRight => year + 1,
        Key::ArrowUp => year - columns,
        Key::ArrowDown => year + columns,
        Key::Home => first,
        Key::End => first + YEARS_PER_PAGE - 1,
        Key::PageUp => year - YEARS_PER_PAGE,
        Key::PageDown => year + YEARS_PER_PAGE,
        _ => return false,
    };
    if press.pressed {
        let active = state.active.get_untracked();
        let next = clamp(state, Date::new(next, active.month, active.day));
        state.active.set(next);
        state.years.focus(Some(next.year - state.first_year.get_untracked()));
    }
    true
}

fn pick_month(state: State, month: Date) {
    let active = state.active.get_untracked();
    let date = clamp(state, Date::new(month.year, month.month, active.day));
    state.active.set(date);
    state.mode.set(CalendarMode::Days);
    state.months.focus(None);
    focus_day(state, date);
}

fn day_key(state: State, date: Date, press: KeyPress) -> bool {
    if press.modifiers.ctrl || press.modifiers.alt {
        return false;
    }
    let next = match press.key {
        Key::ArrowLeft => date.add_days(-1),
        Key::ArrowRight => date.add_days(1),
        Key::ArrowUp => date.add_days(-(DAYS_PER_WEEK as i64)),
        Key::ArrowDown => date.add_days(DAYS_PER_WEEK as i64),
        Key::Home => date.start_of_week(state.first_weekday),
        Key::End => date
            .start_of_week(state.first_weekday)
            .add_days(DAYS_PER_WEEK as i64 - 1),
        Key::PageUp if press.modifiers.shift => date.add_years(-1),
        Key::PageDown if press.modifiers.shift => date.add_years(1),
        Key::PageUp => date.add_months(-1),
        Key::PageDown => date.add_months(1),
        _ => return false,
    };
    if press.pressed {
        let next = clamp(state, next);
        state.active.set(next);
        focus_day(state, next);
    }
    true
}

fn month_key(state: State, number: u8, press: KeyPress) -> bool {
    if press.modifiers.ctrl || press.modifiers.alt {
        return false;
    }
    let columns = MONTH_COLUMNS as i32;
    let offset = match press.key {
        Key::ArrowLeft => -1,
        Key::ArrowRight => 1,
        Key::ArrowUp => -columns,
        Key::ArrowDown => columns,
        Key::Home => 1 - i32::from(number),
        Key::End => 12 - i32::from(number),
        Key::PageUp => -12,
        Key::PageDown => 12,
        _ => return false,
    };
    if press.pressed {
        let active = state.active.get_untracked();
        let next = clamp(
            state,
            Date::new(active.year, number, active.day).add_months(offset),
        );
        state.active.set(next);
        state.months.focus(Some(next.month));
    }
    true
}

#[derive(Clone, Copy)]
pub struct CalendarApi(State);

impl CalendarApi {
    pub fn selected(&self) -> Option<Date> {
        self.0.selected.get_untracked()
    }

    pub fn active(&self) -> Date {
        self.0.active.get_untracked()
    }

    pub fn mode(&self) -> CalendarMode {
        self.0.mode.get_untracked()
    }
}
