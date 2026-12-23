use accesskit::Role;
use beui_components_unstyled as unstyled;
pub use beui_components_unstyled::ToolbarRoom;
use beui_components_unstyled::actions::{Action, MenuNode};
use beui_components_unstyled::{MenuNodes, ToggleHandle, ToolbarActionsHandle};
use beui_view::primitives::Interactive;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::icons::ICON_ELLIPSIS_VERTICAL;

use crate::border::Separator;
use crate::button::{Button, ButtonFace, ButtonRole, ButtonSize};
use crate::frame::Frame;
use crate::list::List;
use crate::tokens::{Padding, Size, Space};
use beui_view::types::{Align, Direction};

const SPACING: Space = Space::Xs2;
const DIVIDER_HEIGHT: Size = Size::Custom(18.0);
const DIVIDER_MARGIN: Space = Space::Xs;
const LABEL_MARGIN: Space = Space::Xs2;

/// A line of tools: its `children`, then the `actions` pinned to it that it has `room` for and
/// the rest under More. A press on it leaves the focus where it was (a text field in it takes
/// it), so its tools act on what is being edited; arrow keys move the focus along it. What it
/// lies on is its place's to draw.
#[component]
pub fn Toolbar(
    #[prop(default = Direction::Horizontal)] direction: Prop<Direction>,
    #[prop(default = Space::Xs2)] spacing: Prop<Space>,
    children: Children<ListItem>,
    actions: Option<Prop<Vec<MenuNode>>>,
    #[prop(default = ToolbarRoom::Wide)] room: Prop<ToolbarRoom>,
    #[prop(default = String::from("actions"))] test_prefix: String,
) -> NodeId {
    let direction = create_memo(move || direction.get());
    let room = create_memo(move || room.get());
    let size = create_memo(move || match room.get() {
        ToolbarRoom::Phone => ButtonSize::Regular,
        ToolbarRoom::Wide | ToolbarRoom::Narrow => ButtonSize::Toolbar,
    });
    view! {
        <Interactive press_focus=false>
            <unstyled::Toolbar direction={direction}>
                <List direction={direction} align=Align::Center spacing={spacing}>
                    {children}
                    {actions.map(|actions| view! {
                        <unstyled::ToolbarActions
                            actions
                            direction={direction}
                            room={room}
                        >|handle: ToolbarActionsHandle|
                            <Dynamic value={size}>|size: ButtonSize|
                                <ToolbarActionsFace
                                    handle
                                    direction
                                    size
                                    test_prefix={test_prefix.clone()}
                                />
                            </Dynamic>
                        </unstyled::ToolbarActions>
                    })}
                </List>
            </unstyled::Toolbar>
        </Interactive>
    }
}

#[component]
fn ToolbarActionsFace(
    handle: ToolbarActionsHandle,
    direction: Memo<Direction>,
    size: ButtonSize,
    test_prefix: String,
) -> NodeId {
    let ToolbarActionsHandle {
        icons,
        labels: labelled,
        named,
        overflow,
    } = handle;
    let keys = |actions: Memo<Vec<Action>>| {
        create_memo(move || {
            actions.with(|actions| actions.iter().map(Action::key).collect::<Vec<_>>())
        })
    };
    let icon_keys = keys(icons);
    // Keyed by whether they show their labels too, so a bar whose labels change (a window
    // that narrows) builds its labelled pins again as icons, and back.
    let label_keys = create_memo(move || {
        let shown = named.get();
        labelled.with(|actions| {
            actions
                .iter()
                .map(|action| (action.key(), shown))
                .collect::<Vec<_>>()
        })
    });
    let prefix = test_prefix.clone();
    let pin = move |actions: Memo<Vec<Action>>, key: u64, shown: bool| {
        let action = actions
            .with_untracked(|actions| actions.iter().find(|action| action.key() == key).cloned());
        match action {
            Some(action) => view! {
                <ActionPin action labelled=shown size prefix={prefix.clone()} />
            },
            None => view! {
                <Frame />
            },
        }
    };
    let icon_pin = pin.clone();
    let labelled_pin = pin;
    let menu_id = format!("{test_prefix}.menu");
    view! {
        <List direction={direction} align=Align::Center spacing=SPACING>
            <ForEach value={icon_keys}>|key: u64| { icon_pin(icons, key, false) }</ForEach>
            <Show
                value={move || {
                    named.get()
                        && icons.with(|icons| !icons.is_empty())
                        && labelled.with(|labelled| !labelled.is_empty())
                }}
            >
                <Frame padding={Padding::horizontal(DIVIDER_MARGIN)}>
                    <Separator direction=Direction::Vertical length=DIVIDER_HEIGHT />
                </Frame>
            </Show>
            <ForEach value={label_keys}>|(key, shown): (u64, bool)| {
                labelled_pin(labelled, key, shown)
            }</ForEach>
            <Show value={move || overflow.with(|items| !items.is_empty())}>
                <Button
                    icon_only=true
                    role=ButtonRole::Quiet
                    @test_id={menu_id.clone()}
                    label="More"
                    glyph=ICON_ELLIPSIS_VERTICAL
                    size
                    menu={view! {
                        <MenuNodes nodes={overflow} test_prefix={menu_id.clone()} />
                    }}
                />
            </Show>
        </List>
    }
}

#[component]
fn ActionPin(action: Action, labelled: bool, size: ButtonSize, prefix: String) -> NodeId {
    let id = format!("{prefix}.pin.{}", action.id());
    let (role, size) = match labelled {
        true => (ButtonRole::Primary, ButtonSize::Compact),
        false => (ButtonRole::Quiet, size),
    };
    let button = match action.checked() {
        Some(_) => view! {
            <unstyled::Toggle
                @test_id={id}
                checked=false
                role=Role::Button
                icon_only={!labelled}
                action={action}
            >|handle: ToggleHandle| {
                let ToggleHandle {
                    checked,
                    hovered,
                    pointed,
                    active,
                    focused,
                    disabled,
                    label,
                    glyph,
                    icon_only,
                    tooltip,
                    ..
                } = handle;
                let face = unstyled::ButtonHandle {
                    hovered,
                    pointed,
                    active,
                    focused,
                    disabled,
                    label,
                    glyph,
                    icon_only,
                    tooltip,
                    open: None,
                };
                view! {
                    <ButtonFace handle={face} role size pressed={checked} />
                }
            }</unstyled::Toggle>
        },
        None => view! {
            <Button icon_only={!labelled} @test_id={id} action={action} role size />
        },
    };
    match labelled {
        true => view! {
            <Frame padding={Padding::horizontal(LABEL_MARGIN)}>{button}</Frame>
        },
        false => button,
    }
}
