use accesskit::{Node, Role};

use crate::roving::{
    CompositeItem, CompositeItemHandle, Navigation, Roving, RovingLayout, RovingOptions,
};
use be_lib_datetime::{HourCycle, MINUTES_PER_DAY, Time};
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{CursorIcon, Key, KeyPress};

const PAGE_MINUTES: u32 = 60;
const MORNING: u32 = 9 * 60;
const LEAD_ROWS: usize = 2;
const PAGE_ROWS: usize = 4;

/// What a [`TimeList`] tells its face, which lays a [`TimeOption`] out for each time.
#[derive(Clone, Copy)]
pub struct TimeListHandle {
    /// The rows, from 0: as many as there are times in one column.
    pub rows: Memo<Vec<usize>>,
    /// The row to show first: a little above the chosen time.
    pub first: Memo<usize>,
    times: Memo<Vec<u32>>,
    columns: usize,
}

impl TimeListHandle {
    /// The times of `row`, in order.
    pub fn times_in(&self, row: usize) -> Memo<Vec<Time>> {
        let (times, columns) = (self.times, self.columns);
        create_memo(move || {
            times.with(|times| {
                times
                    .iter()
                    .skip(row * columns)
                    .take(columns)
                    .map(|minutes| Time::from_minutes(*minutes))
                    .collect()
            })
        })
    }
}

pub struct TimeOptionHandle {
    pub time: Time,
    pub label: String,
    pub selected: Memo<bool>,
    pub hovered: ReadSignal<bool>,
    pub active: ReadSignal<bool>,
    pub focused: ReadSignal<bool>,
}

#[derive(Clone, Copy)]
struct State {
    times: Memo<Vec<u32>>,
    selected: Binding<Option<Time>>,
    roving: Roving<u32>,
    anchor: Memo<u32>,
    columns: usize,
    hour_cycle: HourCycle,
}

/// A list of times every `step_minutes`, laid out in up to `max_columns`
/// columns, each a [`TimeOption`] its face places.
///
/// One Tab stop, at the focused time, else the selected one. In one column, Up/Down move a time and
/// Page Up/Down an hour. As a grid, Left/Right move a time, Up/Down a row and
/// Page Up/Down four rows. Home/End reach the first and last time; moves stop
/// at the ends.
#[component]
pub fn TimeList(
    #[prop(default = ComponentRef::new())] api: ComponentRef<TimeListApi>,
    value: Binding<Option<Time>>,
    #[prop(default = 15)] step_minutes: u32,
    #[prop(default = HourCycle::H24)] hour_cycle: HourCycle,
    #[prop(default = false)] focused: Prop<bool>,
    #[prop(default = 1)] max_columns: usize,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(children)] face: Render<TimeListHandle, NodeId>,
) -> NodeId {
    let step_minutes = step_minutes.clamp(1, MINUTES_PER_DAY);
    let columns = grid_columns(step_minutes, max_columns);
    let selected = value;
    let times = create_memo(move || {
        let mut times: Vec<u32> = (0..MINUTES_PER_DAY)
            .step_by(step_minutes as usize)
            .collect();
        if columns == 1
            && let Some(time) = selected.get()
            && let Err(index) = times.binary_search(&time.minutes())
        {
            times.insert(index, time.minutes());
        }
        times
    });
    // The time at or before the selected one (else nine in the morning).
    let resting = create_memo(move || {
        let wanted = selected.get().map_or(MORNING, Time::minutes);
        times.with(|times| {
            times
                .iter()
                .rev()
                .find(|minutes| **minutes <= wanted)
                .or(times.first())
                .copied()
                .unwrap_or(0)
        })
    });
    let roving = Roving::new(
        times,
        create_memo(move || Some(resting.get())),
        RovingOptions::default(),
    );
    let anchor = create_memo(move || roving.focused().unwrap_or_else(|| resting.get()));
    let first = create_memo(move || {
        let wanted = selected.get().map_or(MORNING, Time::minutes);
        let index = times.with(|times| times.iter().filter(|minutes| **minutes < wanted).count());
        (index / columns).saturating_sub(LEAD_ROWS)
    });
    let state = State {
        times,
        selected,
        roving,
        anchor,
        columns,
        hour_cycle,
    };
    provide_context(state);
    api.fill(TimeListApi(state));
    create_effect(move || {
        if focused.get() {
            state.roving.focus(Some(state.anchor.get_untracked()));
        }
    });
    let rows =
        create_memo(move || (0..times.with(Vec::len).div_ceil(columns)).collect::<Vec<usize>>());
    component_accessibility(create_memo(move || {
        let mut node = Node::new(Role::ListBox);
        let label = label.get();
        if !label.is_empty() {
            node.set_label(label);
        }
        node
    }));
    view! {
        <Frame>
            {face.call(TimeListHandle {
                rows,
                first,
                times,
                columns,
            })}
        </Frame>
    }
}

/// One time of the [`TimeList`] it is placed in, an item of its `Roving`.
#[component]
pub fn TimeOption(time: Time, #[prop(children)] face: Render<TimeOptionHandle, NodeId>) -> NodeId {
    let state = use_context::<State>().expect("a `TimeOption` is placed in a `TimeList`");
    let minutes = time.minutes();
    let label = time.format(state.hour_cycle);
    let selected = create_memo(move || state.selected.get() == Some(time));
    view! {
        <CompositeItem
            roving={state.roving}
            item_key=minutes
            role=Role::ListBoxOption
            label={label.clone()}
            selected={move || Some(selected.get())}
            cursor=CursorIcon::PointingHand
            on_click={move || choose(state, time)}
            on_key={move |press: KeyPress| option_key(state, minutes, press)}
        >|item: CompositeItemHandle| {
            face.call(TimeOptionHandle {
                time,
                label,
                selected,
                hovered: item.hovered,
                active: item.active,
                focused: item.focused,
            })
        }</CompositeItem>
    }
}

fn choose(state: State, time: Time) {
    state.selected.update(|selected| *selected = Some(time));
}

fn option_key(state: State, minutes: u32, press: KeyPress) -> bool {
    if press.modifiers.ctrl || press.modifiers.alt {
        return false;
    }
    let columns = state.columns;
    // Pages are the list's own: an hour in one column, four rows in a grid. Down from a time
    // with no time below it (the last row, short of a full one) stays put, as Up and Down do
    // in any grid of `Columns`, rather than going to the last time.
    if !matches!(press.key, Key::PageUp | Key::PageDown) {
        let layout = match columns {
            1 => RovingLayout::Column,
            _ => RovingLayout::Columns(columns),
        };
        return state
            .roving
            .navigate(&minutes, &press, Navigation::new(layout));
    }
    let times = state.times.get_untracked();
    let Some(index) = times.iter().position(|each| *each == minutes) else {
        return false;
    };
    let last = times.len() - 1;
    let page = match columns {
        1 => times
            .iter()
            .position(|each| *each >= minutes + PAGE_MINUTES)
            .map_or(last, |later| later - index)
            .max(1),
        _ => columns * PAGE_ROWS,
    };
    let next = match press.key {
        Key::PageUp => index.saturating_sub(page),
        _ => (index + page).min(last),
    };
    if press.pressed {
        state.roving.go(times[next]);
    }
    true
}

pub fn grid_columns(step_minutes: u32, max_columns: usize) -> usize {
    match step_minutes {
        step if step > 0 && step < 60 && 60 % step == 0 => (60 / step as usize).min(max_columns),
        _ => 1,
    }
    .max(1)
}

#[derive(Clone, Copy)]
pub struct TimeListApi(State);

impl TimeListApi {
    pub fn selected(&self) -> Option<Time> {
        self.0.selected.get_untracked()
    }
}
