use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::place::{AtPlace, Place};
use crate::state_shade::StateShade;

use crate::button::Button;
use crate::button::ButtonFace;
use crate::focus_ring::FocusRing;
use crate::list::List;
use crate::text::{Text, TextColor, TextSize, use_text_room};
use crate::theme::use_tap_room;
use crate::tokens::{Length, Size, Space, Stroke};
use be_lib_datetime::{Date, Weekday};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{CalendarCellHandle, CalendarHandle, CalendarMode};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::icons::{
    ICON_CHEVRON_DOWN, ICON_CHEVRON_LEFT, ICON_CHEVRON_RIGHT, ICON_CHEVRON_UP,
};
use beui_view::types::{Align, Direction, Justify, TextAlign};

const CALENDAR_WIDTH: Size = Size::Custom(7.0 * DAY_SIZE + 6.0 * SPACING.px());
const DAY_SIZE: f32 = 38.0;
const MONTH_HEIGHT: f32 = 56.0;
const YEAR_HEIGHT: f32 = 44.0;
const WEEKDAY_HEIGHT: Size = Size::Md;
const SPACING: Space = Space::Xs2;

/// How wide a calendar is where nothing else says so.
pub fn use_calendar_width() -> Memo<Size> {
    use_text_room(CALENDAR_WIDTH)
}

#[component]
pub fn Calendar(
    selected: Binding<Option<Date>>,
    #[prop(default = None)] min: Prop<Option<Date>>,
    #[prop(default = None)] today: Prop<Option<Date>>,
    #[prop(default = false)] focused: Prop<bool>,
    #[prop(default = None)] show: Prop<Option<Date>>,
    width: Option<Prop<Length>>,
) -> NodeId {
    let usual = use_calendar_width();
    let width = create_memo(move || match &width {
        Some(width) => width.get(),
        None => Length::AtMost(usual.get()),
    });
    view! {
        <Frame width=width>
            <unstyled::Calendar selected min today focused show>|handle: CalendarHandle| {
                let CalendarHandle { mode, weekdays, .. } = handle;
                view! {
                    <List spacing=SPACING>
                        <CalendarHeader handle />
                        <Match value={mode}>
                            <Case is={CalendarMode::Days}>
                                <CalendarPage mode=CalendarMode::Days weekdays />
                            </Case>
                            <Case is={CalendarMode::Months}>
                                <CalendarPage mode=CalendarMode::Months weekdays />
                            </Case>
                            <Case is={CalendarMode::Years}>
                                <CalendarPage mode=CalendarMode::Years weekdays />
                            </Case>
                        </Match>
                    </List>
                }
            }</unstyled::Calendar>
        </Frame>
    }
}

#[component]
fn CalendarPage(mode: CalendarMode, weekdays: [Weekday; 7]) -> NodeId {
    let columns = mode.columns();
    view! {
        <unstyled::CalendarGrid mode>||
            <List spacing=SPACING>
                {(mode == CalendarMode::Days).then(|| view! {
                    <List direction=Direction::Horizontal spacing=SPACING>
                        <ForEach value={weekdays.to_vec()}>|weekday: Weekday|
                            <ListItem grow=1.0>
                                <unstyled::CalendarWeekday weekday>
                                    <WeekdayLabel weekday />
                                </unstyled::CalendarWeekday>
                            </ListItem>
                        </ForEach>
                    </List>
                })}
                <ForEach value={(0..mode.rows()).collect::<Vec<_>>()}>|row: usize|
                    <unstyled::CalendarRow>
                        <List direction=Direction::Horizontal spacing=SPACING>
                            <ForEach
                                value={(row * columns..(row + 1) * columns).collect::<Vec<_>>()}
                            >|at: usize|
                                <ListItem grow=1.0>
                                    <unstyled::CalendarCell at>|handle: CalendarCellHandle|
                                        <CellFace handle />
                                    </unstyled::CalendarCell>
                                </ListItem>
                            </ForEach>
                        </List>
                    </unstyled::CalendarRow>
                </ForEach>
            </List>
        </unstyled::CalendarGrid>
    }
}

#[component]
fn CalendarHeader(handle: CalendarHandle) -> NodeId {
    let CalendarHandle {
        month_label,
        year_label,
        previous,
        next,
        show_months,
        show_years,
        can_previous,
        can_next,
        previous_label,
        next_label,
        months_open,
        years_open,
        month_toggle_name,
        year_toggle_name,
        ..
    } = handle;
    view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Xs>
            <AtPlace place=Place::Row>||
                <Button
                    icon_only=true
                    glyph=ICON_CHEVRON_LEFT
                    label={previous_label}
                    disabled={move || !can_previous.get()}
                    on_click={move || previous.call(())}
                />
            </AtPlace>
            <ListItem grow=1.0>
                <List direction=Direction::Horizontal justify=Justify::Center spacing=Space::None>
                    <Show value={move || !years_open.get()}>
                        <HeaderToggle
                            label={month_label}
                            name={month_toggle_name}
                            open={months_open}
                            on_click={move || show_months.call(())}
                        />
                    </Show>
                    <HeaderToggle
                        label={year_label}
                        name={year_toggle_name}
                        open={years_open}
                        on_click={move || show_years.call(())}
                    />
                </List>
            </ListItem>
            <AtPlace place=Place::Row>||
                <Button
                    icon_only=true
                    glyph=ICON_CHEVRON_RIGHT
                    label={next_label}
                    disabled={move || !can_next.get()}
                    on_click={move || next.call(())}
                />
            </AtPlace>
        </List>
    }
}

#[component]
fn HeaderToggle(
    label: Memo<String>,
    name: Memo<String>,
    open: Memo<bool>,
    on_click: Callback<()>,
) -> NodeId {
    view! {
        <unstyled::Button
            label={name}
            expanded={open}
            on_click={on_click}
        >|button: unstyled::ButtonHandle|
            <AtPlace place=Place::Line>||
                <ButtonFace
                    handle={unstyled::ButtonHandle { label, ..button }}
                    trailing_glyph={move || match open.get() {
                        true => ICON_CHEVRON_UP,
                        false => ICON_CHEVRON_DOWN,
                    }}
                />
            </AtPlace>
        </unstyled::Button>
    }
}

#[component]
fn WeekdayLabel(weekday: Weekday) -> NodeId {
    view! {
        <Frame height={use_text_room(WEEKDAY_HEIGHT)}>
            <Text
                size=TextSize::Small
                color=TextColor::Muted
                align=TextAlign::Center
                vertical_align=TextAlign::Center
            >
                {weekday.narrow_name().to_owned()}
            </Text>
        </Frame>
    }
}

#[component]
fn CellFace(handle: CalendarCellHandle) -> NodeId {
    let CalendarCellHandle {
        kind,
        label,
        selected,
        marked,
        outside,
        disabled,
        hovered,
        active,
        focused,
    } = handle;
    let height = use_tap_room(Size::Custom(match kind {
        CalendarMode::Days => DAY_SIZE,
        CalendarMode::Months => MONTH_HEIGHT,
        CalendarMode::Years => YEAR_HEIGHT,
    }));
    let fill =
        create_memo(move || cell_fill(selected.get(), disabled.get(), hovered.get(), active.get()));
    let ink = create_memo(move || cell_ink(selected.get(), disabled.get(), outside.get()));
    view! {
        <FocusRing focused radius=Radius::Row offset=Stroke::Hairline>
            <Frame
                height=height
                fill={fill}
                border={move || (marked.get() && !selected.get()).then_some(Border::new(ColorRole::Accent))}
                radius=Radius::Row
            >
                <Text color={ink} align=TextAlign::Center vertical_align=TextAlign::Center>
                    {label}
                </Text>
            </Frame>
        </FocusRing>
    }
}

fn cell_fill(selected: bool, disabled: bool, hovered: bool, active: bool) -> ColorRole {
    match (selected, disabled, active, hovered) {
        (true, true, _, _) => ColorRole::Track,
        (true, false, _, _) => ColorRole::AccentFill,
        (false, true, _, _) => ColorRole::None,
        (false, false, true, _) => ColorRole::State(StateShade::Pressed),
        (false, false, false, true) => ColorRole::State(StateShade::Hover),
        (false, false, false, false) => ColorRole::None,
    }
}

fn cell_ink(selected: bool, disabled: bool, quiet: bool) -> TextColor {
    match (selected, disabled, quiet) {
        (true, true, _) => TextColor::Muted,
        (true, false, _) => TextColor::OnAccent,
        (false, true, _) => TextColor::Faint,
        (false, false, true) => TextColor::Muted,
        (false, false, false) => TextColor::Default,
    }
}
