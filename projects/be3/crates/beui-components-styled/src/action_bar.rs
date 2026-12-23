use crate::place::{Place, provide_place};
use accesskit::Role;
use beui_components_unstyled as unstyled;
pub use beui_components_unstyled::ActionLabels;
use beui_components_unstyled::actions::{Action, MenuNode};
use beui_components_unstyled::{ActionBarHandle, MenuNodes, ToggleHandle};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::icons::ICON_ELLIPSIS_VERTICAL;

use crate::border::Separator;
use crate::button::{Button, ButtonFace, ButtonSize, ButtonVariant};
use crate::frame::Frame;
use crate::list::List;
use crate::menu_button::MenuButton;
use crate::tokens::{Padding, Size, Space};
use beui_view::types::{Align, Direction};

const SPACING: Space = Space::Xs2;
const DIVIDER_HEIGHT: Size = Size::Custom(18.0);
const DIVIDER_MARGIN: Space = Space::Xs;
const LABEL_MARGIN: Space = Space::Xs2;

#[component]
pub fn ActionBar(
    menu: Prop<Vec<MenuNode>>,
    #[prop(default = ActionLabels::Shown)] labels: Prop<ActionLabels>,
    #[prop(default = false)] title: Prop<bool>,
    #[prop(default = Direction::Horizontal)] direction: Direction,
    #[prop(default = ButtonSize::Toolbar)] size: ButtonSize,
    #[prop(default = String::from("actions"))] test_prefix: String,
) -> NodeId {
    view! {
        <unstyled::ActionBar menu labels title>|handle: ActionBarHandle|
            <ActionBarFace handle labels direction size test_prefix />
        </unstyled::ActionBar>
    }
}

#[component]
fn ActionBarFace(
    handle: ActionBarHandle,
    labels: Prop<ActionLabels>,
    direction: Direction,
    size: ButtonSize,
    test_prefix: String,
) -> NodeId {
    provide_place(Place::Bar);
    let ActionBarHandle {
        icons,
        labels: labelled,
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
        let shown = labels.get() == ActionLabels::Shown;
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
        <List direction=direction align=Align::Center spacing=SPACING>
            <ForEach value={icon_keys}>|key: u64| { icon_pin(icons, key, false) }</ForEach>
            <Show
                value={move || {
                    labels.get() == ActionLabels::Shown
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
                <MenuButton
                    icon_only=true
                    variant=ButtonVariant::Ghost
                    @test_id={menu_id.clone()}
                    label="More"
                    glyph=ICON_ELLIPSIS_VERTICAL
                    size
                    items={view! {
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
    let (variant, size) = match labelled {
        true => (ButtonVariant::Primary, ButtonSize::Compact),
        false => (ButtonVariant::Ghost, size),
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
                };
                view! {
                    <ButtonFace handle={face} variant size pressed={checked} />
                }
            }</unstyled::Toggle>
        },
        None => view! {
            <Button icon_only={!labelled} @test_id={id} action={action} variant size />
        },
    };
    match labelled {
        true => view! {
            <Frame padding={Padding::horizontal(LABEL_MARGIN)}>{button}</Frame>
        },
        false => button,
    }
}
