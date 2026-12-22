use std::time::Duration;

use crate::anchored::{PopupContent, PopupHandle};
use crate::date_time_field::{
    DateDraft, DateSegment, DateSegmentHandle, DateTimeField, DateTimeParts,
};
use crate::popover::{Popover, PopoverPanel, PopoverPopup, PopoverTrigger};
use crate::popup_trigger::PopupTriggerHandle;
use be_lib_datetime::{Date, DateTime, HourCycle, Time};
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{CursorIcon, Placement, PointerPress};

pub struct DateTimeBoxHandle {
    pub field: NodeId,
    pub trigger: Option<NodeId>,
    pub focused: ReadSignal<bool>,
    pub hovered: ReadSignal<bool>,
    pub disabled: Memo<bool>,
}

pub struct DateTimeTriggerHandle {
    pub popover: PopupTriggerHandle,
    pub label: Memo<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DateTimePanelLayout {
    Beside,
    Date,
    Time,
    Paged,
}

#[derive(Clone, Copy)]
pub struct DateTimeCalendarHandle {
    pub date: Memo<Option<Date>>,
    pub shown: Memo<Option<Date>>,
    pub min: Memo<Option<Date>>,
    pub max: Memo<Option<Date>>,
    pub today: Memo<Option<Date>>,
    pub focused: Memo<bool>,
    pub pick: Callback<Date>,
}

#[derive(Clone, Copy)]
pub struct DateTimeTimesHandle {
    pub time: Memo<Option<Time>>,
    pub hour_cycle: HourCycle,
    pub focused: Memo<bool>,
    pub pick: Callback<Time>,
}

/// The page a paged date and time panel shows.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum DateTimePage {
    #[default]
    Date,
    Time,
}

pub struct DateTimePanelHandle {
    pub field: NodeId,
    pub field_width: Memo<f32>,
    pub layout: Memo<DateTimePanelLayout>,
    pub calendar: DateTimeCalendarHandle,
    pub times: DateTimeTimesHandle,
    pub page: ReadSignal<DateTimePage>,
    pub show_page: Callback<DateTimePage>,
    pub now: Callback<()>,
    pub now_label: &'static str,
    pub clear: Callback<()>,
}

#[derive(Clone, Copy)]
struct Field {
    current: Binding<Option<DateTime>>,
    parts: DateTimeParts,
    hour_cycle: HourCycle,
    label: Memo<String>,
    disabled: Memo<bool>,
    segment: RenderFn<DateSegmentHandle, NodeId>,
    literal: RenderFn<String, NodeId>,
    segments: RenderFn<NodeId, NodeId>,
    frame: RenderFn<DateTimeBoxHandle, NodeId>,
}

#[component]
pub fn DateTimePicker(
    value: Binding<Option<DateTime>>,
    #[prop(default = DateTimeParts::DateTime)] parts: DateTimeParts,
    #[prop(default = HourCycle::H24)] hour_cycle: HourCycle,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = None)] min: Prop<Option<Date>>,
    #[prop(default = None)] max: Prop<Option<Date>>,
    #[prop(default = None)] today: Prop<Option<Date>>,
    #[prop(default = false)] paged: Prop<bool>,
    #[prop(default = Placement::BELOW_START)] placement: Placement,
    segment: RenderFn<DateSegmentHandle, NodeId>,
    literal: RenderFn<String, NodeId>,
    segments: RenderFn<NodeId, NodeId>,
    field: RenderFn<DateTimeBoxHandle, NodeId>,
    trigger: Render<DateTimeTriggerHandle, NodeId>,
    popup: RenderFn<PopupContent, NodeId>,
    panel: RenderFn<DateTimePanelHandle, NodeId>,
) -> NodeId {
    let min = create_memo(move || min.get());
    let max = create_memo(move || max.get());
    let today = create_memo(move || today.get());
    let label = create_memo(move || label.get());
    let disabled = create_memo(move || disabled.get());
    let paged = create_memo(move || paged.get());
    let current = Binding::new(value, move |next: Option<DateTime>| {
        value.set(next.map(|next| {
            let date = next.date.clamp_to(min.get_untracked(), max.get_untracked());
            DateTime::new(date, next.time)
        }));
    });
    let measured = create_signal(0.0f32);
    let width = create_memo(move || measured.get());
    let field = Field {
        current,
        parts,
        hour_cycle,
        label,
        disabled,
        segment,
        literal,
        segments,
        frame: field,
    };
    let open = create_signal(false);
    let from_field = create_signal(false);
    let inner_focus = create_signal(None::<DateSegment>);
    let outer_focus = create_signal(None::<DateSegment>);
    let last_inner = create_signal(None::<DateSegment>);
    let outer_segment = create_signal(None::<DateSegment>);
    let first = match parts.has_date() {
        true => DateSegment::Year,
        false => DateSegment::Hour,
    };
    let open_at = Callback::new(move |segment: DateSegment| {
        if disabled.get_untracked() {
            return;
        }
        from_field.set(true);
        inner_focus.set(Some(segment));
        open.set(true);
    });
    let pressed = create_timer(move || {
        open_at.call(outer_segment.get_untracked().unwrap_or(first));
        None
    });
    let shown = open;
    // Opened from the field, it moves the focus its layer gave back on to the segment last
    // focused inside it. It closes first: the field asks for a segment's focus through effects
    // that run after the layer has given the focus back to the segment it opened from, which
    // the field would then take as its focused segment instead.
    let open = Binding::new(shown, move |now_open: bool| {
        shown.set(now_open);
        if now_open {
            return;
        }
        inner_focus.set(None);
        if from_field.get_untracked() {
            from_field.set(false);
            outer_focus.set(Some(last_inner.get_untracked().unwrap_or(first)));
        }
    });
    let picker_label = create_memo(move || {
        let what = match parts {
            DateTimeParts::Time => "Choose a time",
            DateTimeParts::Date => "Choose a date",
            DateTimeParts::DateTime => "Choose a date and time",
        };
        match label.get() {
            label if label.is_empty() => what.to_owned(),
            label => format!("{what} for {label}"),
        }
    });
    let anchor = NodeRef::new();
    let built = view! {
        <Frame @node_ref=&anchor>
            <FieldBox
                field
                focus={outer_focus}
                trigger={view! {
                    <Popover label={picker_label} disabled={disabled} open={open}>||
                        <List spacing=0.0>
                            <PopoverTrigger icon_only=true>|handle: PopupTriggerHandle| {
                                trigger.call(DateTimeTriggerHandle {
                                    popover: handle,
                                    label: picker_label,
                                })
                            }</PopoverTrigger>
                            <PopoverPopup anchor=anchor placement>|handle: PopupHandle| {
                                let content = BuildFn::new(move || view! {
                                    <PopoverPanel>
                                        <PickerPanel
                                            popup={handle}
                                            field={field}
                                            width
                                            from_field={from_field.read_only()}
                                            inner_focus
                                            last_inner
                                            paged
                                            min
                                            max
                                            today
                                            panel
                                        />
                                    </PopoverPanel>
                                });
                                popup.call(PopupContent { popup: handle, content })
                            }</PopoverPopup>
                        </List>
                    </Popover>
                }}
                on_segment_focus={move |segment: Option<DateSegment>| {
                    outer_segment.set(segment);
                    if segment.is_some() {
                        outer_focus.set(None);
                    }
                }}
                on_open={open_at}
                on_press={move || pressed.restart(Duration::ZERO)}
            />
        </Frame>
    };
    let placed = measure(anchor.get());
    create_effect(move || {
        if let Some(placed) = placed.get() {
            measured.set(placed.size.x);
        }
    });
    built
}

#[component]
fn FieldBox(
    field: Field,
    focus: Prop<Option<DateSegment>>,
    trigger: Option<NodeId>,
    on_segment_focus: Callback<Option<DateSegment>>,
    on_open: Callback<DateSegment>,
    on_draft: Callback<DateDraft>,
    on_press: Callback<()>,
) -> NodeId {
    let Field {
        current,
        parts,
        hour_cycle,
        label,
        disabled,
        segment,
        literal,
        segments,
        frame,
    } = field;
    let within = create_signal(false);
    let hovered = create_signal(false);
    let press = crate::Press::new().on_click_at(move |_: PointerPress| on_press.call(()));
    view! {
        <Interactive on_hover_change={hovered}>
            {frame.call(DateTimeBoxHandle {
                field: view! {
                    <Interactive
                        cursor=CursorIcon::Text
                        presses={press.presses()}
                        on_pointer={press.on_pointer()}
                    >
                        {segments.call(view! {
                            <DateTimeField
                                value={current}
                                parts
                                hour_cycle
                                label
                                disabled={disabled}
                                focus_segment={focus}
                                on_focus_change={within}
                                on_segment_focus={on_segment_focus}
                                on_draft={on_draft}
                                on_open={on_open}
                                segment
                                literal
                            />
                        })}
                    </Interactive>
                },
                trigger,
                focused: within.read_only(),
                hovered: hovered.read_only(),
                disabled,
            })}
        </Interactive>
    }
}

#[component]
fn PickerPanel(
    popup: PopupHandle,
    field: Field,
    width: Memo<f32>,
    from_field: ReadSignal<bool>,
    inner_focus: Signal<Option<DateSegment>>,
    last_inner: Signal<Option<DateSegment>>,
    paged: Memo<bool>,
    min: Memo<Option<Date>>,
    max: Memo<Option<Date>>,
    today: Memo<Option<Date>>,
    panel: RenderFn<DateTimePanelHandle, NodeId>,
) -> NodeId {
    let PopupHandle {
        shown: open, close, ..
    } = popup;
    let Field {
        current,
        parts,
        hour_cycle,
        ..
    } = field;
    let draft = create_signal(DateDraft::default());
    let shown = create_memo(move || {
        let draft = draft.get();
        let held = current
            .get()
            .map(|value| value.date)
            .or_else(|| today.get())
            .unwrap_or_else(crate::today);
        match (draft.year, draft.month) {
            (None, None) => None,
            (year, month) => Some(Date::new(
                year.unwrap_or(held.year),
                month.unwrap_or(held.month),
                draft.day.unwrap_or(1),
            )),
        }
    });
    let tab = create_signal(DateTimePage::Date);
    create_effect(move || {
        if open.get() {
            let timed = inner_focus.get_untracked().is_some_and(|segment| {
                matches!(
                    segment,
                    DateSegment::Hour | DateSegment::Minute | DateSegment::Period
                )
            });
            tab.set(match timed {
                true => DateTimePage::Time,
                false => DateTimePage::Date,
            });
        }
    });
    let date = create_memo(move || current.get().map(|value| value.date));
    let time = create_memo(move || current.get().map(|value| value.time));
    let calendar_focused = create_memo(move || open.get() && !from_field.get() && parts.has_date());
    let list_focused = create_memo(move || {
        open.get() && !from_field.get() && (!parts.has_date() || tab.get() == DateTimePage::Time)
    });
    let pick_date = Callback::new(move |date: Date| {
        let time = current
            .get_untracked()
            .map_or(Time::MIDNIGHT, |value| value.time);
        current.set(Some(DateTime::new(date, time)));
        match parts {
            DateTimeParts::Date => close.call(()),
            DateTimeParts::DateTime if paged.get_untracked() => tab.set(DateTimePage::Time),
            DateTimeParts::DateTime | DateTimeParts::Time => {}
        }
    });
    let pick_time = Callback::new(move |time: Time| {
        let date = current
            .get_untracked()
            .map(|value| value.date)
            .or_else(|| today.get_untracked())
            .unwrap_or_else(crate::today);
        current.set(Some(DateTime::new(date, time)));
        close.call(());
    });
    let now = Callback::new(move |()| {
        let now = crate::now();
        let kept = current.get_untracked();
        let next = match parts {
            DateTimeParts::Date => {
                DateTime::new(now.date, kept.map_or(Time::MIDNIGHT, |kept| kept.time))
            }
            DateTimeParts::Time => DateTime::new(kept.map_or(now.date, |kept| kept.date), now.time),
            DateTimeParts::DateTime => now,
        };
        current.set(Some(next));
        close.call(());
    });
    let clear = Callback::new(move |()| {
        current.set(None);
        close.call(());
    });
    let layout = create_memo(move || match parts {
        DateTimeParts::Date => DateTimePanelLayout::Date,
        DateTimeParts::Time => DateTimePanelLayout::Time,
        DateTimeParts::DateTime if paged.get() => DateTimePanelLayout::Paged,
        DateTimeParts::DateTime => DateTimePanelLayout::Beside,
    });
    let now_label = match parts {
        DateTimeParts::Time => "Now",
        DateTimeParts::Date | DateTimeParts::DateTime => "Today",
    };
    view! {
        <Frame>
            {panel.call(DateTimePanelHandle {
                field: view! {
                    <FieldBox
                        field
                        focus={inner_focus}
                        on_segment_focus={move |segment: Option<DateSegment>| {
                            if segment.is_some() {
                                last_inner.set(segment);
                                inner_focus.set(None);
                            }
                        }}
                        on_draft={draft}
                    />
                },
                field_width: width,
                layout,
                calendar: DateTimeCalendarHandle {
                    date,
                    shown,
                    min,
                    max,
                    today,
                    focused: calendar_focused,
                    pick: pick_date,
                },
                times: DateTimeTimesHandle {
                    time,
                    hour_cycle,
                    focused: list_focused,
                    pick: pick_time,
                },
                page: tab.read_only(),
                show_page: Callback::from(tab),
                now,
                now_label,
                clear,
            })}
        </Frame>
    }
}
