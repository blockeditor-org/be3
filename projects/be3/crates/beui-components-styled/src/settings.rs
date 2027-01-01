use crate::button::Button;
use crate::form::Labelled;
use crate::frame::{ColorRole, Frame, Radius};
use crate::place::{AtPlace, Place};
use beui_view::types::icons::ICON_ELLIPSIS;

use beui_components_unstyled as unstyled;
use beui_components_unstyled::MenuItem;
use beui_view::reactive::NodeId;

use crate::list::List;
use crate::tokens::{Padding, Size, Space};
use beui_view::reactive::*;
use beui_view::types::{Align, Align2, Direction, ItemSize, Justify, Sizing};

const ROW_PADDING_VERTICAL: Space = Space::Lg;
const CONTROL_SPACING: Space = Space::Md;
const STACK_BELOW: f32 = 400.0;
const MARKER_WIDTH: Size = Size::Custom(4.0);
const CONTENT_INSET: Space = Space::Lg;
/// Even around the row, whose mark is as wide as this, so that what it says is in line with what a
/// `SettingsRow` does.
const GROUPED_ROW_PADDING: Padding = Padding::vertical(Space::Xs).right(Space::Xs);
const MENU_INSET: Space = Space::Md;

/// A row of a grouped `Section` that sets one value, or tells of one thing and holds what can be
/// done with it (a member, a link): laid out as a `Field` is, with a mark while it is `modified`, a
/// `note` on where its value comes from, a `warning` and a `menu`.
#[component]
pub fn SettingsRow(
    label: Prop<String>,
    #[prop(default = String::new())] description: Prop<String>,
    #[prop(default = false)] compact: bool,
    #[prop(default = false)] modified: Prop<bool>,
    #[prop(default = false)] locked: Prop<bool>,
    #[prop(default = String::new())] note: Prop<String>,
    #[prop(default = String::new())] warning: Prop<String>,
    #[prop(default = String::new())] menu_test_id: Prop<String>,
    menu: Children<MenuItem>,
    #[prop(children)] children: Option<Build<Children<ListItem>>>,
) -> NodeId {
    Place::Line.provide();
    let has_menu = !menu.is_empty();
    let menu_button = has_menu.then(|| {
        view! {
            <Frame
                padding={Padding::vertical(ROW_PADDING_VERTICAL).right(MENU_INSET)}
                align={Align2::new(Align::Center, Align::Center)}
            >
                <AtPlace place=Place::Row>||
                    <Button
                        icon_only=true
                        label="More"
                        glyph=ICON_ELLIPSIS
                        disabled={locked}
                        @test_id={menu_test_id}
                        menu={menu}
                    />
                </AtPlace>
            </Frame>
        }
    });
    let controls = children.map_or_else(Children::default, Build::call);
    let controls = controls.map(|control| ListItem {
        data: control.data.map(yielding),
        ..control
    });
    let narrow = unstyled::narrower_than(STACK_BELOW);
    let stacked = create_memo(move || !compact && narrow.get());
    let weights = match compact {
        true => (1.0, 0.0),
        false => (0.55, 0.45),
    };
    view! {
        <Marked modified>
            <List direction=Direction::Horizontal spacing=Space::None>
                <ListItem grow=1.0>
                    <Frame padding={Padding::symmetric(CONTENT_INSET, ROW_PADDING_VERTICAL)}>
                        <Labelled label description note warning weights stacked={stacked}>
                            <List
                                direction=Direction::Horizontal
                                align=Align::Center
                                justify=Justify::End
                                spacing=CONTROL_SPACING
                            >
                                {controls}
                            </List>
                        </Labelled>
                    </Frame>
                </ListItem>
                {menu_button}
            </List>
        </Marked>
    }
}

/// A control of a row gives up width where the row has too little, as far as what it holds allows: a
/// field gets narrower, a button keeps its size.
fn yielding(control: Sizing) -> Sizing {
    match control.size {
        ItemSize::Intrinsic => Sizing {
            shrink: 1.0,
            whole: true,
            ..control
        },
        _ => control,
    }
}

/// The place of an [`ActionRow`](crate::action_row::ActionRow) among the rows of a grouped
/// `Section`, in line with its `SettingsRow`s, and with their mark while what it opens is
/// `modified`.
#[component]
pub fn GroupedRow(#[prop(default = false)] modified: Prop<bool>, children: Child) -> NodeId {
    view! {
        <Marked modified>
            <Frame padding=GROUPED_ROW_PADDING>{children}</Frame>
        </Marked>
    }
}

/// A row of a grouped `Section` after its mark.
#[component]
fn Marked(modified: Prop<bool>, children: Child) -> NodeId {
    let marker = create_memo(move || match modified.get() {
        true => ColorRole::Accent,
        false => ColorRole::None,
    });
    view! {
        <List direction=Direction::Horizontal spacing=Space::None>
            <Frame padding={Padding::vertical(ROW_PADDING_VERTICAL)}>
                <Frame width=MARKER_WIDTH fill={marker} radius=Radius::Full />
            </Frame>
            <ListItem grow=1.0>{children}</ListItem>
        </List>
    }
}
