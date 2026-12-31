use be_sdk_beui::beui::NodeId;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::calendar::use_calendar_width;
use be_sdk_beui::beui::styled::popover::PANEL_PADDING;
use be_sdk_beui::beui::styled::*;

use be_sdk_shell::Workspace;

use super::calendar::DesktopCalendar;
use super::notifications::{DesktopNotifications, LIST_HEIGHT, NotificationList};
use beui::{Align, Direction};

const SPACING: Space = Space::Xl;
const COUNT_SPACING: Space = Space::Sm;
const COUNT_PADDING: Padding = Padding::symmetric(Space::Sm, Space::None);
const HISTORY: Size = Size::Popover;
const AROUND: f32 = SPACING.px() + 2.0 * PANEL_PADDING.px();
const HISTORY_SHARE: f32 = 0.6;

fn hour_and_minute(shown: &str) -> (&str, &str) {
    shown.split_once(':').unwrap_or((shown, ""))
}

#[component]
pub(crate) fn ClockButton(
    workspace: Workspace,
    notifications: DesktopNotifications,
    clock: ReadSignal<String>,
    #[prop(default = Direction::Horizontal)] direction: Prop<Direction>,
) -> NodeId {
    let direction = direction.memo();
    let hours = create_memo(move || clock.with(|shown| hour_and_minute(shown).0.to_owned()));
    let minutes = create_memo(move || clock.with(|shown| hour_and_minute(shown).1.to_owned()));
    let unread = notifications.unread();
    let offered = notifications.offered;
    let count = create_memo(move || match offered.get() {
        true => unread.get(),
        false => 0,
    });
    let counted = create_memo(move || count.get().to_string());
    let screen = container_size();
    let room = create_memo(move || screen.as_ref().map(|screen| screen.get()));
    let (calendar, history) = (use_calendar_width(), use_text_room(HISTORY));
    let beside_width = create_memo(move || calendar.get().px() + history.get().px() + AROUND);
    let beside = create_memo(move || {
        room.get()
            .is_none_or(|room| room.x <= 0.0 || room.x >= beside_width.get() + 2.0 * SPACING.px())
    });
    view! {
        <Button
            label={move || match count.get() {
                0 => clock.get(),
                1 => format!("{}, 1 new notification", clock.get()),
                count => format!("{}, {count} new notifications", clock.get()),
            }}
            icon_only=true
            popover_width={move || match offered.get() && beside.get() {
                true => Size::Custom(beside_width.get()),
                false => calendar.get(),
            }}
            @test_id={"desktop.clock"}
            open={notifications.browsing()}
            leading={view! {
                <List direction align=Align::Center spacing=COUNT_SPACING>
                    <Show
                        value={move || direction.get() == Direction::Horizontal}
                        fallback={move || view! {
                            <List align=Align::Center spacing=Space::None>
                                <Text>{hours}</Text>
                                <Text @test_id={"desktop.clock.minutes"}>{minutes}</Text>
                            </List>
                        }}
                    >
                        <Text>{clock}</Text>
                    </Show>
                    <Show value={move || count.get() > 0}>
                        <Frame
                            fill=ColorRole::AccentFill
                            radius=Radius::Full
                            padding=COUNT_PADDING
                            @test_id={"desktop.clock.unread"}
                        >
                            <Text
                                size=TextSize::Small
                                weight=Weight::Semibold
                                color=TextColor::OnAccent
                            >
                                {counted}
                            </Text>
                        </Frame>
                    </Show>
                </List>
            }}
        >|handle: PopupHandle|
            <ClockPanel
                workspace={workspace}
                notifications={notifications}
                beside={beside}
                room={room}
                popover={handle}
            />
        </Button>
    }
}

#[component]
fn ClockPanel(
    workspace: Workspace,
    notifications: DesktopNotifications,
    beside: Memo<bool>,
    room: Memo<Option<beui::Vec2>>,
    popover: PopupHandle,
) -> NodeId {
    let offered = notifications.offered;
    let listed = notifications.listed();
    let height = create_memo(move || {
        let tall = room.get().map_or(0.0, |room| room.y);
        match tall > 0.0 {
            true => LIST_HEIGHT.min(tall * HISTORY_SHARE),
            false => LIST_HEIGHT,
        }
    });
    view! {
        <List
            direction={move || match beside.get() {
                true => Direction::Horizontal,
                false => Direction::Vertical,
            }}
            align=Align::Start
            spacing=SPACING
        >
            <DesktopCalendar workspace={workspace} popover={popover} />
            <Show value={offered}>
                <Frame
                    width={move || match beside.get() {
                        true => Length::Size(HISTORY),
                        false => Length::FILL,
                    }}
                >
                    <NotificationList
                        notifications={notifications}
                        listed={listed}
                        height={height}
                        popover={popover}
                    />
                </Frame>
            </Show>
        </List>
    }
}
