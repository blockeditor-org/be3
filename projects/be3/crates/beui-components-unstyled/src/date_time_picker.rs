use std::time::Duration;

use crate::anchored::PopupHandle;
use crate::button::{Button, ButtonHandle, Opens};
use crate::popover::{Popover, PopoverContent, PopoverPopup};
use be_lib_datetime::{Date, DateTime, Time};
use beui_view::primitives::*;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{CursorIcon, Placement, PointerPress};

mod segments;

use segments::{DateDraft, DateSegment};
pub use segments::{DateTimePickerSegmentHandle, DateTimePickerSegments};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum DateTimeParts {
    Date,
    Time,
    #[default]
    DateTime,
}

impl DateTimeParts {
    pub fn has_date(self) -> bool {
        self != DateTimeParts::Time
    }

    pub fn has_time(self) -> bool {
        self != DateTimeParts::Date
    }
}

#[derive(Clone, Copy)]
pub struct DateTimePickerFieldHandle {
    /// Whether a segment in it has the focus.
    pub focused: Memo<bool>,
    pub hovered: ReadSignal<bool>,
    pub disabled: Memo<bool>,
}

#[derive(Clone, Copy)]
pub struct DateTimePickerCalendarHandle {
    pub date: Memo<Option<Date>>,
    pub shown: Memo<Option<Date>>,
    pub min: Memo<Option<Date>>,
    pub today: Memo<Option<Date>>,
    pub focused: Memo<bool>,
    pub pick: Callback<Date>,
}

#[derive(Clone, Copy)]
pub struct DateTimePickerTimesHandle {
    pub time: Memo<Option<Time>>,
    pub focused: ReadSignal<bool>,
    pub pick: Callback<Time>,
}

/// What a date and time panel picks: the date, then the time.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum DateTimePickerPage {
    #[default]
    Date,
    Time,
}

#[derive(Clone, Copy)]
pub struct DateTimePickerContentHandle {
    pub field_width: Memo<f32>,
    pub calendar: DateTimePickerCalendarHandle,
    pub times: DateTimePickerTimesHandle,
    /// The one of its two pages to show, where there is no room for both: picking a date moves on
    /// to the times.
    pub page: Binding<DateTimePickerPage>,
    pub now: Callback<()>,
    pub now_label: &'static str,
    pub clear: Callback<()>,
}

/// What the parts of one `DateTimePicker` share, found through context.
#[derive(Clone, Copy)]
struct DateTimePickerRoot {
    current: Binding<Option<DateTime>>,
    parts: DateTimeParts,
    label: Memo<String>,
    /// What its trigger and its popup are called.
    popup_label: Memo<String>,
    disabled: Memo<bool>,
    min: Memo<Option<Date>>,
    today: Memo<Option<Date>>,
    open: Binding<bool>,
    /// Whether it opened from its field, whose segments then keep the focus, in the panel's.
    from_field: ReadSignal<bool>,
    /// The panel's field's segment to focus as it opens.
    inner: Signal<Option<DateSegment>>,
    last_inner: Signal<Option<DateSegment>>,
    /// The field outside the panel.
    anchor: NodeRef,
    field_width: Signal<f32>,
}

impl DateTimePickerRoot {
    fn of(part: &str) -> Self {
        use_context::<Self>()
            .unwrap_or_else(|| panic!("a `{part}` is placed in a `DateTimePicker`"))
    }

    fn first(&self) -> DateSegment {
        match self.parts.has_date() {
            true => DateSegment::Year,
            false => DateSegment::Hour,
        }
    }
}

/// One field of a picker: the one its popup hangs from, or, within the panel, the panel's.
#[derive(Clone, Copy)]
struct DateTimePickerFieldRoot {
    node: NodeRef,
    /// The segment asked to take the focus, until one has it.
    requested: Signal<Option<DateSegment>>,
    focus: Signal<Option<DateSegment>>,
    draft: Signal<DateDraft>,
    on_open: Callback<DateSegment>,
}

impl DateTimePickerFieldRoot {
    fn of(part: &str) -> Self {
        use_context::<Self>()
            .unwrap_or_else(|| panic!("a `{part}` is placed in a `DateTimePicker`"))
    }
}

/// The root of a date, time or both picked from a popup or typed, which lays out nothing itself.
/// Among what it builds are a [`DateTimePickerField`] holding [`DateTimePickerSegments`] and a
/// [`DateTimePickerTrigger`], and after it a [`DateTimePickerPopup`] whose face places a
/// [`DateTimePickerContent`]. The panel holds a field of its own, which takes the typing while it is
/// open.
#[component]
pub fn DateTimePicker(
    value: Binding<Option<DateTime>>,
    #[prop(default = DateTimeParts::DateTime)] parts: DateTimeParts,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = None)] min: Prop<Option<Date>>,
    #[prop(default = None)] today: Prop<Option<Date>>,
    #[prop(children)] content: Build<NodeId>,
) -> NodeId {
    let min = create_memo(move || min.get());
    let label = create_memo(move || label.get());
    let popup_label = create_memo(move || {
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
    let disabled = create_memo(move || disabled.get());
    let current = Binding::new(value, move |next: Option<DateTime>| {
        value.set(next.map(|next| {
            let date = next.date.not_before(min.get_untracked());
            DateTime::new(date, next.time)
        }));
    });
    let shown = create_signal(false);
    let from_field = create_signal(false);
    let inner = create_signal(None::<DateSegment>);
    let outer = create_signal(None::<DateSegment>);
    let last_inner = create_signal(None::<DateSegment>);
    let field_width = create_signal(0.0f32);
    let anchor = NodeRef::new();
    let mut root = DateTimePickerRoot {
        current,
        parts,
        label,
        popup_label,
        disabled,
        min,
        today: create_memo(move || today.get()),
        open: shown.into(),
        from_field: from_field.read_only(),
        inner,
        last_inner,
        anchor,
        field_width,
    };
    let first = root.first();
    // Opened from the field, it moves the focus its layer gave back on to the segment last
    // focused inside it. It closes first: the field asks for a segment's focus through effects
    // that run after the layer has given the focus back to the segment it opened from, which
    // the field would then take as its focused segment instead.
    root.open = Binding::new(shown, move |now_open: bool| {
        shown.set(now_open);
        if now_open {
            return;
        }
        inner.set(None);
        if from_field.get_untracked() {
            from_field.set(false);
            outer.set(Some(last_inner.get_untracked().unwrap_or(first)));
        }
    });
    provide_context(root);
    provide_context(DateTimePickerFieldRoot {
        node: anchor,
        requested: outer,
        focus: create_signal(None),
        draft: create_signal(DateDraft::default()),
        on_open: Callback::new(move |segment: DateSegment| {
            if disabled.get_untracked() {
                return;
            }
            from_field.set(true);
            inner.set(Some(segment));
            shown.set(true);
        }),
    });
    let built = view! {
        <Popover label={popup_label} disabled={disabled} open={root.open}>|| {
            content.call()
        }</Popover>
    };
    let placed = measure(anchor.get());
    create_effect(move || {
        if let Some(placed) = placed.get() {
            field_width.set(placed.width());
        }
    });
    built
}

/// The box of the [`DateTimePickerSegments`] placed in it, for the [`DateTimePicker`] or, in its
/// panel, the [`DateTimePickerContent`] it is placed in. A press on the picker's opens its popup
/// with the focus on the same segment.
#[component]
pub fn DateTimePickerField(
    #[prop(children)] face: Render<DateTimePickerFieldHandle, NodeId>,
) -> NodeId {
    let root = DateTimePickerRoot::of("DateTimePickerField");
    let DateTimePickerFieldRoot {
        node,
        focus,
        on_open,
        ..
    } = DateTimePickerFieldRoot::of("DateTimePickerField");
    let hovered = create_signal(false);
    let pressed = create_timer(move || {
        on_open.call(focus.get_untracked().unwrap_or(root.first()));
        None
    });
    let press =
        crate::Press::new().on_click_at(move |_: PointerPress| pressed.restart(Duration::ZERO));
    let face = face.call(DateTimePickerFieldHandle {
        focused: create_memo(move || focus.with(Option::is_some)),
        hovered: hovered.read_only(),
        disabled: root.disabled,
    });
    view! {
        <Interactive
            @node_ref=&node
            cursor=CursorIcon::Text
            presses={press.presses()}
            on_pointer={press.on_pointer()}
            on_hover_change={hovered}
        >
            {face}
        </Interactive>
    }
}

/// The button of the [`DateTimePicker`] it is placed in: a press opens and closes its popup.
#[component]
pub fn DateTimePickerTrigger(
    #[prop(default = false)] icon_only: Prop<bool>,
    #[prop(children)] face: Render<ButtonHandle, NodeId>,
) -> NodeId {
    let DateTimePickerRoot {
        popup_label,
        disabled,
        ..
    } = DateTimePickerRoot::of("DateTimePickerTrigger");
    view! {
        <Button opens=Opens::Popover label={popup_label} disabled={disabled} icon_only face />
    }
}

/// What the [`DateTimePicker`] it is placed in opens, a `PopoverPopup` beside its field. Its face
/// places a [`DateTimePickerContent`].
#[component]
pub fn DateTimePickerPopup(
    #[prop(default = Placement::BELOW_START)] placement: Placement,
    #[prop(children)] face: RenderFn<PopupHandle, NodeId>,
) -> DynamicSegment<ListItem> {
    let anchor = DateTimePickerRoot::of("DateTimePickerPopup").anchor;
    view! {
        <PopoverPopup anchor placement face />
    }
}

/// What a [`DateTimePickerPopup`] holds: among what its face places are a
/// [`DateTimePickerField`] and what picks from the handle's `calendar` and `times`.
#[component]
pub fn DateTimePickerContent(
    #[prop(children)] face: Render<DateTimePickerContentHandle, NodeId>,
) -> NodeId {
    let DateTimePickerRoot {
        current,
        parts,
        min,
        today,
        open,
        from_field,
        inner: requested,
        last_inner,
        field_width,
        ..
    } = DateTimePickerRoot::of("DateTimePickerContent");
    let close = Callback::new(move |()| open.set(false));
    let focus = create_signal(None);
    let draft = create_signal(DateDraft::default());
    provide_context(DateTimePickerFieldRoot {
        node: NodeRef::new(),
        requested,
        focus,
        draft,
        on_open: Callback::default(),
    });
    create_effect(move || {
        if let Some(segment) = focus.get() {
            last_inner.set(Some(segment));
        }
    });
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
    let tab = create_signal(DateTimePickerPage::Date);
    // Whether a date was picked while it is open, after which the times take the focus.
    let picked = create_signal(false);
    create_effect(move || {
        if open.get() {
            picked.set(false);
            let timed = requested
                .get_untracked()
                .is_some_and(|segment| matches!(segment, DateSegment::Hour | DateSegment::Minute));
            tab.set(match timed {
                true => DateTimePickerPage::Time,
                false => DateTimePickerPage::Date,
            });
        }
    });
    let date = create_memo(move || current.get().map(|value| value.date));
    let time = create_memo(move || current.get().map(|value| value.time));
    let calendar_focused = create_memo(move || open.get() && !from_field.get() && parts.has_date());
    // A signal, as a date picked again, the list shown already, sends the focus to it again.
    let list_focused = create_signal(false);
    create_effect(move || {
        let timed = !parts.has_date() || tab.get() == DateTimePickerPage::Time;
        list_focused.set(open.get() && timed && (picked.get() || !from_field.get()));
    });
    let pick_date = Callback::new(move |date: Date| {
        let time = current
            .get_untracked()
            .map_or(Time::MIDNIGHT, |value| value.time);
        current.set(Some(DateTime::new(date, time)));
        match parts {
            DateTimeParts::Date => close.call(()),
            DateTimeParts::DateTime => {
                picked.set(true);
                tab.set(DateTimePickerPage::Time);
                list_focused.set_unconditionally(true);
            }
            DateTimeParts::Time => {}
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
    let now_label = match parts {
        DateTimeParts::Time => "Now",
        DateTimeParts::Date | DateTimeParts::DateTime => "Today",
    };
    let handle = DateTimePickerContentHandle {
        field_width: create_memo(move || field_width.get()),
        calendar: DateTimePickerCalendarHandle {
            date,
            shown,
            min,
            today,
            focused: calendar_focused,
            pick: pick_date,
        },
        times: DateTimePickerTimesHandle {
            time,
            focused: list_focused.read_only(),
            pick: pick_time,
        },
        page: tab.into(),
        now,
        now_label,
        clear,
    };
    view! {
        <PopoverContent>{face.call(handle)}</PopoverContent>
    }
}
