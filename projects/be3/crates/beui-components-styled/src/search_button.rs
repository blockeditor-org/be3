use beui_components_unstyled::{self as unstyled, ButtonHandle};
use beui_view::primitives::ListItem;
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::icons::ICON_SEARCH;
use beui_view::types::{Align, Direction, MainPointer, Overflow, TextAlign};

use crate::frame::{Border, ColorRole, Frame, Radius};
use crate::list::List;
use crate::state_shade::StateShade;
use crate::text::{Icon, Text, TextColor, TextSize, use_text_room};
use crate::tokens::{Padding, Size, Space};

const PADDING: Space = Space::Md;
const SPACING: Space = Space::Sm;

/// A button that looks as a [`SearchField`](crate::SearchField) does, for a search that opens
/// elsewhere. Beside a keyboard it shows the `shortcut` that opens it too.
#[component]
pub fn SearchButton(
    label: Prop<String>,
    #[prop(default = String::new())] shortcut: Prop<String>,
    on_click: Callback<()>,
) -> NodeId {
    let label = label.memo();
    let shortcut = shortcut.memo();
    let pointer = use_main_pointer();
    let hinted = create_memo(move || {
        pointer.get() == MainPointer::Fine && !shortcut.with(String::is_empty)
    });
    let height = use_text_room(Size::Control);
    view! {
        <unstyled::Button label={label} on_click={on_click}>|handle: ButtonHandle| {
            let fill = create_memo(move || {
                match (handle.held.get(), handle.hovered.get()) {
                    (true, _) => ColorRole::State(StateShade::Pressed),
                    (false, true) => ColorRole::State(StateShade::Hover),
                    (false, false) => ColorRole::Control,
                }
            });
            view! {
                <Frame
                    height
                    fill={fill}
                    border={Border::DEFAULT}
                    focus={handle.focused}
                    radius=Radius::Control
                    padding={Padding::horizontal(PADDING)}
                >
                    <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                        <Text color=TextColor::Muted align=TextAlign::Center>
                            <Icon glyph=ICON_SEARCH />
                        </Text>
                        <ListItem grow=1.0>
                            <Text color=TextColor::Muted overflow=Overflow::Ellipsis>{label}</Text>
                        </ListItem>
                        <Show value={hinted}>
                            <Text size=TextSize::Detail color=TextColor::Muted>{shortcut}</Text>
                        </Show>
                    </List>
                </Frame>
            }
        }</unstyled::Button>
    }
}
