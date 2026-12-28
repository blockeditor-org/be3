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
use crate::button::{Button, ButtonFace, ButtonRole};
use crate::frame::Frame;
use crate::list::List;
use crate::place::{Place, Placed, Upright};
use crate::text::use_text_room;
use crate::tokens::{Length, Padding, Size, Space};
use beui_view::types::MainPointer;
use beui_view::types::{Align, Align2, Direction};

const SPACING: Space = Space::Xs2;
const DIVIDER_HEIGHT: Size = Size::Custom(18.0);
const DIVIDER_MARGIN: Space = Space::Xs;
const LABEL_MARGIN: Space = Space::Xs2;

/// A line of tools: its `children`, then the `actions` pinned to it that it has `room` for and
/// the rest under More. A press on it leaves the focus where it was (a text field in it takes
/// it), so its tools act on what is being edited; arrow keys move the focus along it. What it
/// lies on is its place's to draw. All in it, fields too, is as high as one another
/// (`Placed::row`); under a finger it is as wide as one needs, which beside a tool presses it.
#[component]
pub fn Toolbar(
    /// What its tools are for, which every one that is a set of tools says; as on
    /// `unstyled::Toolbar`, it is nothing to assistive technology without.
    #[prop(default = String::new())]
    label: Prop<String>,
    #[prop(default = Direction::Horizontal)] direction: Prop<Direction>,
    #[prop(default = Space::Xs2)] spacing: Prop<Space>,
    #[prop(default = false)] wrap: Prop<bool>,
    #[prop(children)] children: Option<Build<Children<ListItem>>>,
    actions: Option<Prop<Vec<MenuNode>>>,
    #[prop(default = ToolbarRoom::Wide)] room: Prop<ToolbarRoom>,
    #[prop(default = String::from("actions"))] test_prefix: String,
) -> NodeId {
    let direction = direction.memo();
    let room = room.memo();
    // A line of tools in a row is no taller than the row lets its buttons be.
    let around = Placed::here();
    let place = create_memo(move || match (around.get(), room.get()) {
        (around @ (Place::Row | Place::Title), _) => around,
        (_, ToolbarRoom::Phone | ToolbarRoom::Named) => Place::Line,
        (_, ToolbarRoom::Wide | ToolbarRoom::Narrow) => Place::Bar,
    });
    Placed::Changing(place).provide();
    provide_context(Upright(create_memo(move || {
        direction.get() == Direction::Vertical
    })));
    let pointer = use_main_pointer();
    let control = use_text_room(Size::Control);
    // As thick upright as lying, so a bar carried from one edge of a page to another fits there.
    let across = move |along: Direction| {
        create_memo(move || match (place.get(), pointer.get()) {
            _ if direction.get() == along => Length::INTRINSIC,
            (Place::Bar, MainPointer::Coarse) => Length::AtLeast(Size::Touch),
            (Place::Bar, MainPointer::Fine) => Length::AtLeast(control.get()),
            _ => Length::INTRINSIC,
        })
    };
    let (width, height) = (across(Direction::Horizontal), across(Direction::Vertical));
    let align = create_memo(move || match direction.get() {
        Direction::Horizontal => Align2::new(Align::Stretch, Align::Center),
        Direction::Vertical => Align2::new(Align::Center, Align::Stretch),
    });
    view! {
        <Interactive press_focus=false>
            <unstyled::Toolbar label direction={direction}>
                <Frame width height align>
                    <List direction={direction} align=Align::Center spacing={spacing} wrap>
                        {children.map_or_else(Children::default, Build::call)}
                        {actions.map(|actions| view! {
                            <unstyled::ToolbarActions
                                actions
                                direction={direction}
                                room={room}
                            >|handle: ToolbarActionsHandle|
                                <ToolbarActionsFace
                                    handle
                                    direction
                                    test_prefix={test_prefix.clone()}
                                />
                            </unstyled::ToolbarActions>
                        })}
                    </List>
                </Frame>
            </unstyled::Toolbar>
        </Interactive>
    }
}

#[component]
fn ToolbarActionsFace(
    handle: ToolbarActionsHandle,
    direction: Memo<Direction>,
    test_prefix: String,
) -> NodeId {
    let ToolbarActionsHandle {
        icons,
        labels: labelled,
        named,
        overflow,
        inherits_focus,
    } = handle;
    let keys = |actions: Memo<Vec<Action>>| {
        create_memo(move || {
            actions.with(|actions| actions.iter().map(Action::key).collect::<Vec<_>>())
        })
    };
    let icon_keys = keys(icons);
    let label_keys = keys(labelled);
    let prefix = test_prefix.clone();
    let pin = move |actions: Memo<Vec<Action>>, key: u64, labelled: Memo<bool>| {
        let action = actions
            .with_untracked(|actions| actions.iter().find(|action| action.key() == key).cloned());
        match action {
            Some(action) => view! {
                <ActionPin toolbar=handle action labelled prefix={prefix.clone()} />
            },
            None => view! {
                <Frame />
            },
        }
    };
    let icon_pin = pin.clone();
    let labelled_pin = pin;
    let never = create_memo(|| false);
    let menu_id = format!("{test_prefix}.menu");
    // In a title bar its buttons fill their piece between them.
    let spacing = Placed::here().look(|place| match place {
        Place::Title => Space::None,
        _ => SPACING,
    });
    view! {
        <List direction={direction} align=Align::Center spacing>
            <ForEach value={icon_keys}>|key: u64| { icon_pin(icons, key, never) }</ForEach>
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
            <ForEach value={label_keys}>|key: u64| { labelled_pin(labelled, key, named) }</ForEach>
            <Show value={move || overflow.with(|items| !items.is_empty())}>
                <Button
                    icon_only=true
                    @test_id={menu_id.clone()}
                    label="More"
                    glyph=ICON_ELLIPSIS_VERTICAL
                    focus_request={inherits_focus}
                    on_focus_change={move |focused: bool| {
                        if !focused {
                            inherits_focus.set(false);
                        }
                    }}
                    menu={view! {
                        <MenuNodes nodes={overflow} test_prefix={menu_id.clone()} />
                    }}
                />
            </Show>
        </List>
    }
}

#[component]
fn ActionPin(
    toolbar: ToolbarActionsHandle,
    action: Action,
    labelled: Memo<bool>,
    prefix: String,
) -> NodeId {
    let id = format!("{prefix}.pin.{}", action.id());
    let key = action.key();
    // A named one is filled, but in a title bar, where every tool is a piece of the bar.
    let place = Placed::here();
    let role = create_memo(
        move || match labelled.get() && place.get() != Place::Title {
            true => ButtonRole::Primary,
            false => ButtonRole::Secondary,
        },
    );
    let icon_only = create_memo(move || !labelled.get());
    let padding = create_memo(move || match labelled.get() {
        true => Padding::horizontal(LABEL_MARGIN),
        false => Padding::ZERO,
    });
    let button = match action.checked() {
        Some(_) => view! {
            <unstyled::Toggle
                @test_id={id}
                checked=false
                role=Role::Button
                icon_only={icon_only}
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
                    <ButtonFace handle={face} role={role} pressed={checked} />
                }
            }</unstyled::Toggle>
        },
        None => view! {
            <Button icon_only={icon_only} @test_id={id} action={action} role={role} />
        },
    };
    view! {
        <unstyled::ToolbarPin toolbar action={key}>
            <Frame padding={padding}>{button}</Frame>
        </unstyled::ToolbarPin>
    }
}
