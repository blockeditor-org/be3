use accesskit::Role;
use beui_components_unstyled as unstyled;
pub use beui_components_unstyled::ToolbarRoom;
use beui_components_unstyled::actions::{Action, MenuNode};
use beui_components_unstyled::anchored::PopupArea;
use beui_components_unstyled::{MenuNodes, ToggleHandle, ToolbarActionsHandle};
use beui_view::primitives::Interactive;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::icons::ICON_ELLIPSIS_VERTICAL;

use crate::border::Separator;
use crate::button::{Button, ButtonFace, ButtonRole};
use crate::frame::Frame;
use crate::list::List;
use crate::material::BarCorners;
use crate::place::{Place, Placed};
use crate::text::use_text_room;
use crate::tokens::{CornerSet, Length, Padding, Size, Space};
use beui_view::types::MainPointer;
use beui_view::types::{Align, Align2, Direction};
use beui_view::types::{MenuAlign, Placement};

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
    let place = create_memo(move || match around.get() {
        around @ (Place::Row | Place::Title | Place::Slab | Place::Tools(_)) => around,
        _ => Place::Bar(direction.get()),
    });
    Placed::Changing(place, !around.never_pieces()).provide();
    let pointer = use_main_pointer();
    let control = use_text_room(Size::Control);
    // As thick upright as lying, so a bar carried from one edge of a page to another fits there.
    let across = move |along: Direction| {
        create_memo(move || match (place.get(), pointer.get()) {
            _ if direction.get() == along => Length::INTRINSIC,
            // Beside a page's name, in a bar with room of its own.
            _ if room.get() == ToolbarRoom::Named => Length::INTRINSIC,
            (Place::Bar(_), MainPointer::Coarse) => Length::AtLeast(Size::Touch),
            (Place::Bar(_), MainPointer::Fine) => Length::AtLeast(control.get()),
            _ => Length::INTRINSIC,
        })
    };
    let (width, height) = (across(Direction::Horizontal), across(Direction::Vertical));
    let align = create_memo(move || match direction.get() {
        Direction::Horizontal => Align2::new(Align::Stretch, Align::Center),
        Direction::Vertical => Align2::new(Align::Center, Align::Stretch),
    });
    // Every tool of an upright bar in pieces goes from one side of it to the other, as wide as the
    // widest of them is.
    let fill = create_memo(move || match place.get() {
        Place::Tools(Direction::Vertical) => Align::Stretch,
        _ => Align::Center,
    });
    view! {
        <Interactive press_focus=false>
            <unstyled::Toolbar label direction={direction}>
                <Frame width height align>
                    <List direction={direction} align={fill} spacing={spacing} wrap>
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
    // The last piece of a bar has the corners of its end.
    let ends = use_context::<BarCorners>();
    let end = move |last: Memo<bool>| {
        if let Some(BarCorners(radius, corners)) = ends.clone() {
            let corners = create_memo(move || match last.get() {
                true => corners.get(),
                false => CornerSet::NONE,
            });
            provide_context(BarCorners(radius, corners));
        }
    };
    let last_pin = create_memo(move || {
        let last = |actions: &Vec<Action>| actions.last().map(Action::key);
        match overflow.with(Vec::is_empty) {
            true => labelled.with(last).or_else(|| icons.with(last)),
            false => None,
        }
    });
    let (always, end_pin) = (create_memo(|| true), end.clone());
    let pin = move |actions, key, labelled| {
        end_pin(create_memo(move || last_pin.get() == Some(key)));
        pin(actions, key, labelled)
    };
    let icon_pin = pin.clone();
    let labelled_pin = pin;
    let never = create_memo(|| false);
    let menu_id = format!("{test_prefix}.menu");
    // In a bar made of pieces its buttons fill theirs between them.
    let place = Placed::here();
    let spacing = place.look(|place| match place {
        place if place.in_pieces() => Space::None,
        _ => SPACING,
    });
    let divider = place.look(|place| match place {
        place if place.in_pieces() => Padding::ZERO,
        _ => Padding::horizontal(DIVIDER_MARGIN),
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
                <Frame padding={divider.clone()}>
                    <Separator direction=Direction::Vertical length=DIVIDER_HEIGHT />
                </Frame>
            </Show>
            <ForEach value={label_keys}>|key: u64| { labelled_pin(labelled, key, named) }</ForEach>
            <Show value={move || overflow.with(|items| !items.is_empty())}>|| {
                end(always);
                if untrack(|| place.get().in_pieces()) && use_context::<PopupArea>().is_none() {
                    provide_context(PopupArea {
                        area: create_memo(|| None),
                        placement: create_memo(|| Placement::Menu(MenuAlign::End)),
                    });
                }
                let menu_id = menu_id.clone();
                view! {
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
                }
            }</Show>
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
    // A named one stands out, but in a title bar, which has room for more of them.
    let place = Placed::here();
    let role = create_memo(
        move || match labelled.get() && place.get() != Place::Title {
            true => ButtonRole::Primary,
            false => ButtonRole::Secondary,
        },
    );
    let icon_only = create_memo(move || !labelled.get());
    let padding = create_memo(move || match labelled.get() && !place.get().in_pieces() {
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
