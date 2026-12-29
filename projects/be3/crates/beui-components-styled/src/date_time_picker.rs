use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::state_shade::StateShade;
use beui_view::types::Overflow;

use crate::button::Button;
use crate::calendar::{Calendar, use_calendar_width};
use crate::focus_ring::FocusRing;
use crate::list::List;
use crate::place::{FIELD_INSET, Place, Placed};
use crate::popover::{PANEL_PADDING, PopupFace};
use crate::scroll::Scroll;
use crate::segmented_control::SegmentedControl;
use crate::text::{Icon, Text, TextColor, use_text_room};
use crate::theme::{field_border, use_tap_room, use_theme};
use crate::tokens::{Length, Padding, Size, Space, Stroke};
use crate::tooltip::Tooltip;
use be_lib_datetime::{Date, DateTime, Time};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{
    ButtonHandle, ChoiceItem, DateTimeParts, DateTimePickerCalendarHandle,
    DateTimePickerContentHandle, DateTimePickerFieldHandle, DateTimePickerPage,
    DateTimePickerSegmentHandle, DateTimePickerTimesHandle, PopupHandle, TimeListHandle,
    TimeListOptionHandle, narrower_than,
};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::icons::{ICON_CALENDAR_DAYS, ICON_CLOCK};
use beui_view::types::{Align, Direction, Justify, TextAlign};
use beui_view::types::{Align2, Extent, Placement};

const PADDING_HORIZONTAL: Space = Space::Md;
const SEGMENT_PADDING: Space = Space::Xs2;
const SEGMENT_RADIUS: Radius = Radius::Sm;
const TRIGGER_PADDING: Space = Space::Xs;
const TRIGGER_GAP: Space = Space::Xs;
const PANEL_SPACING: Space = Space::Lg;
const TIME_LIST_WIDTH: Size = Size::Custom(128.0);
const TIME_LIST_HEIGHT: f32 = 300.0;
const TIME_GRID_HEIGHT: f32 = 264.0;
const TIME_GRID_MIN_WIDTH: Size = Size::Custom(280.0);
const TIME_GRID_SPACING: Space = Space::Xs;
const GRID_COLUMNS: usize = 4;
const CALENDAR_MAX_WIDTH: Size = Size::Custom(420.0);
const TIME_ROW_HEIGHT: Size = Size::Lg;
const STACK_BREAKPOINT: Size = Size::Custom(460.0);

#[component]
pub fn DateTimePicker(
    value: Binding<Option<DateTime>>,
    #[prop(default = DateTimeParts::DateTime)] parts: DateTimeParts,
    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = None)] min: Prop<Option<Date>>,
    #[prop(default = None)] today: Prop<Option<Date>>,
) -> NodeId {
    let breakpoint = use_text_room(STACK_BREAKPOINT);
    let narrow = narrower_than(create_memo(move || breakpoint.get().px()));
    view! {
        <unstyled::DateTimePicker value parts label disabled min today>||
            <List spacing=Space::None>
                <PickerField
                    trigger={view! {
                        <unstyled::DateTimePickerTrigger icon_only=true>|handle: ButtonHandle|
                            <PickerTrigger handle parts />
                        </unstyled::DateTimePickerTrigger>
                    }}
                />
                <unstyled::DateTimePickerPopup
                    placement={Placement::Over(PANEL_PADDING.px() as u16)}
                >|popup: PopupHandle|
                    <PopupFace popup>||
                        <unstyled::DateTimePickerContent>|handle: DateTimePickerContentHandle|
                            <PickerPanel handle parts narrow />
                        </unstyled::DateTimePickerContent>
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
    let theme = use_theme();
    let border = create_memo(move || {
        Some(Border::new(field_border(
            &theme,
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
                height={use_text_room(Size::Control)}
                fill={fill}
                border={border}
                radius=Radius::Md
                padding={Padding::ZERO.right(TRIGGER_GAP)}
            >
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::None>
                    <ListItem grow=1.0>
                        <Frame
                            height={use_text_room(Size::Control)}
                            padding={Padding::horizontal(PADDING_HORIZONTAL)}
                        >
                            <unstyled::DateTimePickerSegments>|handle: DateTimePickerSegmentHandle|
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
fn SegmentFace(handle: DateTimePickerSegmentHandle) -> NodeId {
    let DateTimePickerSegmentHandle {
        separator,
        text,
        placeholder,
        focused,
        disabled,
        ..
    } = handle;
    let fill = create_memo(move || match focused.get() {
        true => ColorRole::Picked,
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
fn PickerTrigger(handle: ButtonHandle, parts: DateTimeParts) -> NodeId {
    let ButtonHandle {
        hovered,
        active,
        focused,
        disabled,
        tooltip,
        ..
    } = handle;
    let fill = create_memo(move || {
        match (
            disabled.get(),
            active.get() || handle.is_open(),
            hovered.get(),
        ) {
            (true, _, _) => ColorRole::None,
            (false, true, _) => ColorRole::State(StateShade::Pressed),
            (false, false, true) => ColorRole::State(StateShade::Hover),
            (false, false, false) => ColorRole::None,
        }
    });
    let ink = create_memo(move || match disabled.get() {
        true => TextColor::Muted,
        false => TextColor::Default,
    });
    let glyph = match parts {
        DateTimeParts::Time => ICON_CLOCK,
        DateTimeParts::Date | DateTimeParts::DateTime => ICON_CALENDAR_DAYS,
    };
    let control = Placed::Fixed(Place::Field).row();
    let room = create_memo(move || Length::AtLeast(control.get()));
    view! {
        <Tooltip label={tooltip}>
            <Frame padding=FIELD_INSET>
                <FocusRing focused radius=SEGMENT_RADIUS offset=Stroke::Hairline>
                    <Frame
                        width=room
                        height=room
                        align=Align2::CENTER
                        fill={fill}
                        radius=SEGMENT_RADIUS
                        padding=TRIGGER_PADDING
                    >
                        <Text color={ink} align=TextAlign::Center>
                            <Icon glyph={glyph} />
                        </Text>
                    </Frame>
                </FocusRing>
            </Frame>
        </Tooltip>
    }
}

#[component]
fn PickerPanel(
    handle: DateTimePickerContentHandle,
    parts: DateTimeParts,
    narrow: Memo<bool>,
) -> NodeId {
    let DateTimePickerContentHandle {
        field_width,
        calendar,
        times,
        page,
        now,
        now_label,
        ..
    } = handle;
    let calendar_width = use_calendar_width();
    let (list_width, grid_width) = (
        use_text_room(TIME_LIST_WIDTH),
        use_text_room(TIME_GRID_MIN_WIDTH),
    );
    let panel_width = create_memo(move || {
        let calendar = calendar_width.get().px();
        let least = match parts {
            DateTimeParts::Date => calendar,
            DateTimeParts::Time => grid_width.get().px(),
            DateTimeParts::DateTime if narrow.get() => calendar,
            DateTimeParts::DateTime => calendar + PANEL_SPACING.px() + list_width.get().px(),
        };
        least.max(field_width.get())
    });
    view! {
        <Frame width={move || Length::AtMost(Size::Custom(panel_width.get()))}>
            <List spacing=PANEL_SPACING>
                <List direction=Direction::Horizontal spacing=Space::None>
                    <Frame width={move || Length::Size(Size::Custom(field_width.get()))}>
                        <PickerField />
                    </Frame>
                </List>
                <Dynamic value={narrow}>|narrow: bool|
                    <PanelBody parts narrow calendar times page width={panel_width} />
                </Dynamic>
                <List
                    direction=Direction::Horizontal
                    align=Align::Center
                    justify=Justify::SpaceBetween
                    spacing=Space::Md
                >
                    <Button label=now_label on_click={now} />
                </List>
            </List>
        </Frame>
    }
}

#[component]
fn PanelBody(
    parts: DateTimeParts,
    narrow: bool,
    calendar: DateTimePickerCalendarHandle,
    times: DateTimePickerTimesHandle,
    page: Binding<DateTimePickerPage>,
    width: Memo<f32>,
) -> NodeId {
    let spacing = PANEL_SPACING.px();
    let (list_width, most) = (
        use_text_room(TIME_LIST_WIDTH),
        use_text_room(CALENDAR_MAX_WIDTH),
    );
    let beside =
        create_memo(move || (width.get() - spacing - list_width.get().px()).min(most.get().px()));
    let alone = create_memo(move || width.get().min(most.get().px()));
    let body = match parts {
        DateTimeParts::DateTime if !narrow => view! {
            <List direction=Direction::Horizontal spacing=PANEL_SPACING>
                <CalendarPane handle={calendar} width={beside} />
                <ListItem grow=1.0>
                    <TimePane handle={times} columns=1 height=TIME_LIST_HEIGHT />
                </ListItem>
            </List>
        },
        DateTimeParts::Date => view! {
            <Centred>
                <CalendarPane handle={calendar} width={alone} />
            </Centred>
        },
        DateTimeParts::Time => view! {
            <TimePane handle={times} columns=GRID_COLUMNS height=TIME_GRID_HEIGHT />
        },
        DateTimeParts::DateTime => view! {
            <List spacing=PANEL_SPACING>
                <SegmentedControl
                    options={view! {
                        <ChoiceItem value=DateTimePickerPage::Date label="Date" />
                        <ChoiceItem value=DateTimePickerPage::Time label="Time" />
                    }}
                    selected={page}
                    label="Date or time"
                />
                <Show
                    value={move || page.get() == DateTimePickerPage::Date}
                    fallback={move || view! {
                        <TimePane handle={times} columns=GRID_COLUMNS height=TIME_GRID_HEIGHT />
                    }}
                >
                    <Centred>
                        <CalendarPane handle={calendar} width={alone} />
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
fn CalendarPane(handle: DateTimePickerCalendarHandle, width: Memo<f32>) -> NodeId {
    let DateTimePickerCalendarHandle {
        date,
        shown,
        min,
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
            today
            focused
            show={shown}
            width={move || Length::AtMost(Size::Custom(width.get()))}
        />
    }
}

#[component]
fn TimePane(handle: DateTimePickerTimesHandle, columns: usize, height: f32) -> NodeId {
    let DateTimePickerTimesHandle {
        time,
        focused,
        pick,
    } = handle;
    let centred = columns > 1;
    view! {
        <Frame height={Size::Custom(height)}>
            <unstyled::TimeList
                value={Binding::new(time, move |time: Option<Time>| {
                    if let Some(time) = time {
                        pick.call(time);
                    }
                })}
                focused
                columns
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
    let row = use_tap_room(TIME_ROW_HEIGHT);
    view! {
        <Scroll offset={move || times.first.get() as f32 * (row.get().px() + spacing.px())}>
            <List spacing>
                <ForEach value={times.rows}>|row: usize|
                    <List direction=Direction::Horizontal spacing>
                        <ForEach value={times.times_in(row)}>|time: Time|
                            <ListItem grow=1.0>
                                <unstyled::TimeListOption time>|handle: TimeListOptionHandle|
                                    <TimeListOptionFace handle centred />
                                </unstyled::TimeListOption>
                            </ListItem>
                        </ForEach>
                    </List>
                </ForEach>
            </List>
        </Scroll>
    }
}

#[component]
fn TimeListOptionFace(handle: TimeListOptionHandle, centred: bool) -> NodeId {
    let TimeListOptionHandle {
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
            (false, true, _) => ColorRole::State(StateShade::Pressed),
            (false, false, true) => ColorRole::State(StateShade::Hover),
            (false, false, false) => ColorRole::None,
        },
    );
    let ink = create_memo(move || match selected.get() {
        true => TextColor::OnAccent,
        false => TextColor::Default,
    });
    view! {
        <Frame
            height={use_tap_room(TIME_ROW_HEIGHT)}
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
