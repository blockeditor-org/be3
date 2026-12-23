use crate::button::ButtonVariant;
use crate::form::Labelled;
use crate::frame::{ColorRole, Frame, Radius};
use crate::row::{RowFace, RowSize, RowTrailing};
use beui_view::types::icons::ICON_ELLIPSIS;

use crate::border::Separator;
use crate::button::ButtonSize;
use crate::menu_button::MenuButton;
use crate::place::{Place, provide_place};
use beui_components_unstyled as unstyled;
use beui_components_unstyled::MenuItem;
use beui_view::reactive::NodeId;

use crate::list::List;
use crate::tokens::{Padding, Size, Space};
use beui_view::reactive::*;
use beui_view::types::{Align, Align2, Direction, Justify};

const ROW_PADDING_HORIZONTAL: Space = Space::Xl;
const ROW_PADDING_VERTICAL: Space = Space::Lg;
const CONTROL_SPACING: Space = Space::Md;
const STACK_BELOW: f32 = 400.0;
const MARKER_WIDTH: Size = Size::Custom(4.0);
const CONTENT_INSET: Space = Space::Lg;
const LINK_INSET: Space = Space::Xs;
const MENU_INSET: Space = Space::Md;

/// A row of a grouped `Section` that sets one value: laid out as a `Field` is, beside what
/// only a setting has, a mark while it is `modified`, a `note` on where its value comes from
/// and a `menu` of what can be done with it.
#[component]
pub fn SettingsRow(
    label: Prop<String>,
    #[prop(default = String::new())] description: Prop<String>,
    #[prop(default = false)] separated: Prop<bool>,
    #[prop(default = false)] compact: bool,
    #[prop(default = false)] modified: Prop<bool>,
    #[prop(default = false)] locked: Prop<bool>,
    #[prop(default = String::new())] note: Prop<String>,
    #[prop(default = String::new())] menu_test_id: Prop<String>,
    menu: Children<MenuItem>,
    #[prop(children)] children: Option<Build<Children<ListItem>>>,
) -> NodeId {
    provide_place(Place::Row);
    let has_menu = !menu.is_empty();
    let marker = create_memo(move || match modified.get() {
        true => ColorRole::Accent,
        false => ColorRole::None,
    });
    let menu_button = has_menu.then(|| {
        view! {
            <Frame
                padding={Padding::vertical(ROW_PADDING_VERTICAL).right(MENU_INSET)}
                align={Align2::new(Align::Center, Align::Center)}
            >
                <MenuButton
                    icon_only=true
                    variant=ButtonVariant::Ghost
                    label="More"
                    glyph=ICON_ELLIPSIS
                    size=ButtonSize::Small
                    disabled={locked}
                    @test_id={menu_test_id}
                    items={menu}
                />
            </Frame>
        }
    });
    let narrow = unstyled::narrower_than(STACK_BELOW);
    let stacked = create_memo(move || !compact && narrow.get());
    let weights = match compact {
        true => (1.0, 0.0),
        false => (0.55, 0.45),
    };
    view! {
        <List spacing=Space::None>
            <Show value={separated}>
                <Frame padding={Padding::horizontal(ROW_PADDING_HORIZONTAL)}>
                    <Separator />
                </Frame>
            </Show>
            <List direction=Direction::Horizontal spacing=Space::None>
                <Frame padding={Padding::vertical(ROW_PADDING_VERTICAL)}>
                    <Frame width=MARKER_WIDTH fill={marker} radius=Radius::Full />
                </Frame>
                <ListItem grow=1.0>
                    <Frame padding={Padding::symmetric(CONTENT_INSET, ROW_PADDING_VERTICAL)}>
                        <Labelled label description note weights stacked={stacked}>
                            <List
                                direction=Direction::Horizontal
                                align=Align::Center
                                justify=Justify::End
                                spacing=CONTROL_SPACING
                            >
                                {children.map_or_else(Children::default, Build::call)}
                            </List>
                        </Labelled>
                    </Frame>
                </ListItem>
                {menu_button}
            </List>
        </List>
    }
}

#[component]
pub fn SettingsLink(
    label: Prop<String>,
    #[prop(default = String::new())] description: Prop<String>,
    #[prop(default = false)] separated: Prop<bool>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = false)] modified: Prop<bool>,
    on_click: Callback<()>,
) -> NodeId {
    let marker = create_memo(move || match modified.get() {
        true => ColorRole::Accent,
        false => ColorRole::None,
    });
    view! {
        <List spacing=Space::None>
            <Show value={separated}>
                <Frame padding={Padding::horizontal(ROW_PADDING_HORIZONTAL)}>
                    <Separator />
                </Frame>
            </Show>
            <List direction=Direction::Horizontal spacing=Space::None>
                <Frame padding={Padding::vertical(ROW_PADDING_VERTICAL)}>
                    <Frame width=MARKER_WIDTH fill={marker} radius=Radius::Full />
                </Frame>
                <ListItem grow=1.0>
                    <Frame padding={Padding::all(LINK_INSET).left(Space::None)}>
                        <unstyled::Button
                            label
                            disabled
                            on_click={on_click}
                        >|handle: unstyled::ButtonHandle|
                            <RowFace
                                hovered={handle.hovered}
                                active={handle.active}
                                focused={handle.focused}
                                disabled={handle.disabled}
                                size=RowSize::Regular
                                label={handle.label}
                                detail={description}
                                trailing=RowTrailing::Chevron
                            />
                        </unstyled::Button>
                    </Frame>
                </ListItem>
            </List>
        </List>
    }
}
