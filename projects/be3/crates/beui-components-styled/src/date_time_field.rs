use crate::frame::{Border, ColorRole, Frame, Radius};
use beui_view::types::Overflow;

use crate::button::{Button, ButtonVariant};
use crate::calendar::{CALENDAR_WIDTH, Calendar};
use crate::focus_ring::FocusRing;
use crate::list::List;
use crate::popover::{PANEL_PADDING, PopupFace};
use crate::scroll::Scroll;
use crate::tabs::Tabs;
use crate::text::{Icon, Text, TextColor};
use crate::theme::field_border;
use crate::tokens::{Length, Padding, Size, Space, Stroke};
use crate::tooltip::Tooltip;
use be_lib_datetime::{Date, DateTime, HourCycle, Time, Weekday};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{
    ButtonHandle, ChoiceOption, DateSegmentHandle, DateTimeCalendarHandle, DateTimePage,
    DateTimePanelLayout, DateTimeParts, DateTimePickerFieldHandle, DateTimePickerPanelHandle,
    DateTimeTimesHandle, PopupHandle, PopupTriggerHandle, TimeListHandle, TimeOptionHandle,
    grid_columns, narrower_than,
};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::icons::{ICON_CALENDAR_DAYS, ICON_CLOCK};
use beui_view::types::{Align, Direction, Justify, TextAlign};
use beui_view::types::{Align2, Extent, Placement};

const HEIGHT: Size = Size::Field;
const PADDING_HORIZONTAL: Space = Space::Md;
const SEGMENT_PADDING: Space = Space::Xs2;
const SEGMENT_RADIUS: Radius = Radius::Sm;
const TRIGGER_PADDING: Space = Space::Xs;
const TRIGGER_GAP: Space = Space::Xs;
const PANEL_SPACING: Space = Space::Lg;
const TIME_LIST_WIDTH: f32 = 128.0;
const TIME_LIST_HEIGHT: f32 = 300.0;
const TIME_GRID_HEIGHT: f32 = 264.0;
const TIME_GRID_MIN_WIDTH: f32 = 280.0;
const TIME_GRID_SPACING: Space = Space::Xs;
const MAX_GRID_COLUMNS: usize = 4;
const CALENDAR_MAX_WIDTH: f32 = 420.0;
const TIME_ROW_HEIGHT: Size = Size::Lg;
const STACK_BREAKPOINT: f32 = 460.0;

#[component]
pub fn DateTimeField(
    value: Binding<Option<DateTime>>,
    #[prop(default = DateTimeParts::DateTime)] parts: DateTimeParts,
    #[prop(default = HourCycle::H24)] hour_cycle: HourCycle,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = false)] clearable: bool,
    #[prop(default = None)] min: Prop<Option<Date>>,
    #[prop(default = None)] max: Prop<Option<Date>>,
    #[prop(default = None)] today: Prop<Option<Date>>,
    #[prop(default = Weekday::Monday)] first_weekday: Weekday,
    #[prop(default = 15)] step_minutes: u32,
) -> NodeId {
    let narrow = narrower_than(STACK_BREAKPOINT);
    view! {
        <unstyled::DateTimePicker
            value
            parts
            hour_cycle
            label
            disabled
            min
            max
            today
            paged={narrow}
        >||
            <List spacing=Space::None>
                <PickerField
                    trigger={view! {
                        <unstyled::PopoverTrigger icon_only=true>|handle: PopupTriggerHandle|
                            <PickerTrigger handle parts />
                        </unstyled::PopoverTrigger>
                    }}
                />
                <unstyled::DateTimePickerPopup
                    placement={Placement::Over(PANEL_PADDING.px() as u16)}
                >|popup: PopupHandle|
                    <PopupFace popup>||
                        <unstyled::DateTimePickerPanel>|handle: DateTimePickerPanelHandle|
                            <PickerPanel handle clearable first_weekday step_minutes />
                        </unstyled::DateTimePickerPanel>
                    </PopupFace>
                </unstyled::DateTimePickerPopup>
            </List>
        </unstyled::DateTimePicker>
    }
}

/// The picker's field, with the button that opens it, or the one in its panel.
#[component]
fn PickerField(trigger: Option<NodeId>) -> NodeId {
    view! {
        <unstyled::DateTimePickerField>|handle: DateTimePickerFieldHandle|
            <FieldBox handle trigger />
        </unstyled::DateTimePickerField>
    }
}

#[component]
fn FieldBox(handle: DateTimePickerFieldHandle, trigger: Option<NodeId>) -> NodeId {
    let DateTimePickerFieldHandle {
        focused,
        hovered,
        disabled,
    } = handle;
    let border = create_memo(move || {
        Some(Border::new(field_border(
            disabled.get(),
            focused.get(),
            hovered.get(),
        )))
    });
    let fill = create_memo(move || match disabled.get() {
        true => ColorRole::Surface,
        false => ColorRole::Control,
    });
    let outer = trigger.is_some();
    view! {
        <FocusRing focused={move || outer && focused.get()} offset=Stroke::Focus>
            <Frame
                height=HEIGHT
                fill={fill}
                border={border}
                radius=Radius::Md
                padding={Padding::ZERO.right(TRIGGER_GAP)}
            >
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::None>
                    <ListItem grow=1.0>
                        <Frame height=HEIGHT padding={Padding::horizontal(PADDING_HORIZONTAL)}>
                            <unstyled::DateTimePickerSegments>|handle: DateSegmentHandle|
                                <SegmentFace handle />
                            </unstyled::DateTimePickerSegments>
                        </Frame>
                    </ListItem>
                    {trigger}
                </List>
            </Frame>
        </FocusRing>
    }
}

#[component]
fn SegmentFace(handle: DateSegmentHandle) -> NodeId {
    let DateSegmentHandle {
        separator,
        text,
        placeholder,
        focused,
        disabled,
        ..
    } = handle;
    let fill = create_memo(move || match focused.get() {
        true => ColorRole::AccentSoft,
        false => ColorRole::None,
    });
    let ink = create_memo(
        move || match (disabled.get(), placeholder.get(), focused.get()) {
            (true, _, _) | (false, true, false) => TextColor::Muted,
            _ => TextColor::Default,
        },
    );
    view! {
        <List direction=Direction::Horizontal spacing=Space::None>
            {(!separator.is_empty()).then(|| view! {
                <Text color=TextColor::Muted vertical_align=TextAlign::Center>{separator}</Text>
            })}
            <Frame height={Extent::fraction(1.0)} align={Align2::vertical(Align::Center)}>
                <Frame
                    fill={fill}
                    radius=SEGMENT_RADIUS
                    padding={Padding::horizontal(SEGMENT_PADDING)}
                >
                    <Text color={ink} align=TextAlign::Center>{text}</Text>
                </Frame>
            </Frame>
        </List>
    }
}

#[component]
fn PickerTrigger(handle: PopupTriggerHandle, parts: DateTimeParts) -> NodeId {
    let PopupTriggerHandle {
        open,
        button:
            ButtonHandle {
                hovered,
                active,
                focused,
                disabled,
                tooltip,
                ..
            },
    } = handle;
    let fill =
        create_memo(
            move || match (disabled.get(), active.get() || open.get(), hovered.get()) {
                (true, _, _) => ColorRole::None,
                (false, true, _) => ColorRole::Pressed,
                (false, false, true) => ColorRole::Hover,
                (false, false, false) => ColorRole::None,
            },
        );
    let ink = create_memo(move || match disabled.get() {
        true => TextColor::Muted,
        false => TextColor::Default,
    });
    let glyph = match parts {
        DateTimeParts::Time => ICON_CLOCK,
        DateTimeParts::Date | DateTimeParts::DateTime => ICON_CALENDAR_DAYS,
    };
    view! {
        <Tooltip label={tooltip}>
            <FocusRing focused radius=SEGMENT_RADIUS offset=Stroke::Hairline>
                <Frame fill={fill} radius=SEGMENT_RADIUS padding=TRIGGER_PADDING>
                    <Text color={ink} align=TextAlign::Center>
                        <Icon glyph={glyph} />
                    </Text>
                </Frame>
            </FocusRing>
        </Tooltip>
    }
}

#[component]
fn PickerPanel(
    handle: DateTimePickerPanelHandle,
    clearable: bool,
    first_weekday: Weekday,
    step_minutes: u32,
) -> NodeId {
    let DateTimePickerPanelHandle {
        field_width,
        layout,
        calendar,
        times,
        page,
        now,
        now_label,
        clear,
    } = handle;
    let spacing = PANEL_SPACING.px();
    let panel_width = create_memo(move || {
        let least = match layout.get() {
            DateTimePanelLayout::Date | DateTimePanelLayout::Paged => CALENDAR_WIDTH,
            DateTimePanelLayout::Time => TIME_GRID_MIN_WIDTH,
            DateTimePanelLayout::Beside => CALENDAR_WIDTH + spacing + TIME_LIST_WIDTH,
        };
        least.max(field_width.get())
    });
    view! {
        <Frame width={move || Length::Size(Size::Custom(panel_width.get()))}>
            <List spacing=PANEL_SPACING>
                <List direction=Direction::Horizontal spacing=Space::None>
                    <Frame width={move || Length::Size(Size::Custom(field_width.get()))}>
                        <PickerField />
                    </Frame>
                </List>
                <Dynamic value={layout}>|shape: DateTimePanelLayout|
                    <PanelBody
                        shape
                        calendar
                        times
                        page
                        width={panel_width}
                        first_weekday
                        step_minutes
                    />
                </Dynamic>
                <List
                    direction=Direction::Horizontal
                    align=Align::Center
                    justify=Justify::SpaceBetween
                    spacing=Space::Md
                >
                    <Button label=now_label variant=ButtonVariant::Secondary on_click={now} />
                    {clearable.then(|| view! {
                        <Button label="Clear" variant=ButtonVariant::Ghost on_click={clear} />
                    })}
                </List>
            </List>
        </Frame>
    }
}

#[component]
fn PanelBody(
    shape: DateTimePanelLayout,
    calendar: DateTimeCalendarHandle,
    times: DateTimeTimesHandle,
    page: Binding<DateTimePage>,
    width: Memo<f32>,
    first_weekday: Weekday,
    step_minutes: u32,
) -> NodeId {
    let spacing = PANEL_SPACING.px();
    let beside =
        create_memo(move || (width.get() - spacing - TIME_LIST_WIDTH).min(CALENDAR_MAX_WIDTH));
    let alone = create_memo(move || width.get().min(CALENDAR_MAX_WIDTH));
    let body = match shape {
        DateTimePanelLayout::Beside => view! {
            <List direction=Direction::Horizontal spacing=PANEL_SPACING>
                <CalendarPane handle={calendar} width={beside} first_weekday />
                <ListItem grow=1.0>
                    <TimePane handle={times} step_minutes max_columns=1 height=TIME_LIST_HEIGHT />
                </ListItem>
            </List>
        },
        DateTimePanelLayout::Date => view! {
            <Centred>
                <CalendarPane handle={calendar} width={alone} first_weekday />
            </Centred>
        },
        DateTimePanelLayout::Time => view! {
            <TimePane
                handle={times}
                step_minutes
                max_columns=MAX_GRID_COLUMNS
                height=TIME_GRID_HEIGHT
            />
        },
        DateTimePanelLayout::Paged => view! {
            <List spacing=PANEL_SPACING>
                <Tabs
                    options={view! {
                        <ChoiceOption value=DateTimePage::Date label="Date" />
                        <ChoiceOption value=DateTimePage::Time label="Time" />
                    }}
                    selected={page}
                />
                <Show
                    value={move || page.get() == DateTimePage::Date}
                    fallback={move || view! {
                        <TimePane
                            handle={times}
                            step_minutes
                            max_columns=MAX_GRID_COLUMNS
                            height=TIME_GRID_HEIGHT
                        />
                    }}
                >
                    <Centred>
                        <CalendarPane handle={calendar} width={alone} first_weekday />
                    </Centred>
                </Show>
            </List>
        },
    };
    view! {
        <List spacing=PANEL_SPACING>{body}</List>
    }
}

#[component]
fn Centred(children: Child) -> NodeId {
    view! {
        <Frame width={Extent::fraction(1.0)} align={Align2::horizontal(Align::Center)}>
            {children}
        </Frame>
    }
}

#[component]
fn CalendarPane(
    handle: DateTimeCalendarHandle,
    width: Memo<f32>,
    first_weekday: Weekday,
) -> NodeId {
    let DateTimeCalendarHandle {
        date,
        shown,
        min,
        max,
        today,
        focused,
        pick,
    } = handle;
    view! {
        <Calendar
            selected={Binding::new(date, move |date: Option<Date>| {
                if let Some(date) = date {
                    pick.call(date);
                }
            })}
            min
            max
            today
            first_weekday
            focused
            show={shown}
            width={move || Length::Size(Size::Custom(width.get()))}
        />
    }
}

#[component]
fn TimePane(
    handle: DateTimeTimesHandle,
    step_minutes: u32,
    max_columns: usize,
    height: f32,
) -> NodeId {
    let DateTimeTimesHandle {
        time,
        hour_cycle,
        focused,
        pick,
    } = handle;
    let centred = grid_columns(step_minutes, max_columns) > 1;
    view! {
        <Frame height={Size::Custom(height)}>
            <unstyled::TimeList
                value={Binding::new(time, move |time: Option<Time>| {
                    if let Some(time) = time {
                        pick.call(time);
                    }
                })}
                step_minutes
                hour_cycle
                focused
                max_columns
                label="Time"
            >|times: TimeListHandle|
                <TimeRows times centred />
            </unstyled::TimeList>
        </Frame>
    }
}

#[component]
fn TimeRows(times: TimeListHandle, centred: bool) -> NodeId {
    let spacing = match centred {
        true => TIME_GRID_SPACING,
        false => Space::None,
    };
    let row_height = TIME_ROW_HEIGHT.px() + spacing.px();
    view! {
        <Scroll offset={move || times.first.get() as f32 * row_height}>
            <List spacing>
                <ForEach value={times.rows}>|row: usize|
                    <List direction=Direction::Horizontal spacing>
                        <ForEach value={times.times_in(row)}>|time: Time|
                            <ListItem grow=1.0>
                                <unstyled::TimeOption time>|handle: TimeOptionHandle|
                                    <TimeOptionFace handle centred />
                                </unstyled::TimeOption>
                            </ListItem>
                        </ForEach>
                    </List>
                </ForEach>
            </List>
        </Scroll>
    }
}

#[component]
fn TimeOptionFace(handle: TimeOptionHandle, centred: bool) -> NodeId {
    let TimeOptionHandle {
        label,
        selected,
        hovered,
        active,
        focused,
        ..
    } = handle;
    let fill = create_memo(
        move || match (selected.get(), active.get(), hovered.get()) {
            (true, _, _) => ColorRole::Accent,
            (false, true, _) => ColorRole::Pressed,
            (false, false, true) => ColorRole::Hover,
            (false, false, false) => ColorRole::None,
        },
    );
    let ink = create_memo(move || match selected.get() {
        true => TextColor::OnAccent,
        false => TextColor::Default,
    });
    view! {
        <Frame
            height=TIME_ROW_HEIGHT
            fill={fill}
            radius=Radius::Md
            focus={focused}
            focus_offset=Stroke::Custom(-Stroke::Hairline.px())
            padding={Padding::horizontal(Space::Md)}
        >
            <Text
                overflow=Overflow::Ellipsis
                color={ink}
                align={if centred { TextAlign::Center } else { TextAlign::Start }}
                vertical_align=TextAlign::Center
            >
                {label}
            </Text>
        </Frame>
    }
}
