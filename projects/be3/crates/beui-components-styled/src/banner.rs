use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::icons::Glyph;
use beui_view::types::{Align, Direction};

use crate::frame::{ColorRole, Frame};
use crate::list::List;
use crate::text::{Icon, Text, TextStyle, Weight};
use crate::tokens::{Padding, Space};

/// A bar across the top of what it speaks of, for as long as what it says is so: `title`, a
/// `caption` said more quietly after it, and what can be done about it (`actions`), beneath them
/// where there is no room. One that is a `warning` stands out. Its fill runs on beneath a bar that
/// floats over it.
#[component]
pub fn Banner(
    glyph: Glyph,
    title: Prop<String>,
    #[prop(default = String::new())] caption: Prop<String>,
    #[prop(default = false)] warning: bool,
    #[prop(children)] actions: Children<ListItem>,
) -> NodeId {
    let fill = match warning {
        true => ColorRole::WarningSoft,
        false => ColorRole::Surface,
    };
    let caption = caption.memo();
    let captioned = create_memo(move || !caption.with(String::is_empty));
    view! {
        <Frame fill fill_insets=true padding={Padding::symmetric(Space::Md, Space::Xs)}>
            <List direction=Direction::Horizontal wrap=true align=Align::Center spacing=Space::Md>
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::Sm>
                    <Text>
                        <Icon glyph />
                    </Text>
                    <ListItem shrink=1.0>
                        <List
                            direction=Direction::Horizontal
                            wrap=true
                            align=Align::Center
                            spacing=Space::Md
                        >
                            <Text weight=Weight::Medium>{title}</Text>
                            <Show value={captioned}>
                                <Text style=TextStyle::CAPTION>{caption}</Text>
                            </Show>
                        </List>
                    </ListItem>
                </List>
                <List direction=Direction::Horizontal align=Align::Center spacing=Space::Md>
                    {actions}
                </List>
            </List>
        </Frame>
    }
}
