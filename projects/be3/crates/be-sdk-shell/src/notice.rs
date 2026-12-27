use be_sdk_beui::beui::TextAlign;
use be_sdk_beui::beui::icons::Glyph;
use be_sdk_beui::beui::reactive::*;
use be_sdk_beui::beui::styled::*;

use beui::{Align, Direction, Overflow};

const PADDING_HORIZONTAL: Space = Space::Md;
const PADDING_VERTICAL: Space = Space::Xs;
const SPACING: Space = Space::Md;

/// A bar above a block saying something of it (that it is deleted, linked elsewhere, or cannot
/// be read), with what can be done about it after it, or below it where there is no room.
#[component]
pub(crate) fn NoticeBar(
    glyph: Glyph,
    title: String,
    caption: Prop<String>,
    #[prop(children)] actions: Children<ListItem>,
) -> NodeId {
    view! {
        <Frame
            fill=ColorRole::Surface
            fill_insets=true
            padding={Padding::symmetric(PADDING_HORIZONTAL, PADDING_VERTICAL)}
        >
            <List direction=Direction::Horizontal wrap=true align=Align::Center spacing=SPACING>
                <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                    <Text size=TextSize::Xs align=TextAlign::Center>
                        <Icon glyph />
                    </Text>
                    <Text>{title}</Text>
                    <ListItem shrink=1.0>
                        <Text style=TextStyle::CAPTION overflow=Overflow::Ellipsis>{caption}</Text>
                    </ListItem>
                </List>
                <List direction=Direction::Horizontal align=Align::Center spacing=SPACING>
                    {actions}
                </List>
            </List>
        </Frame>
    }
}
