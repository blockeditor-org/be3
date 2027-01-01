use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::{Align, Color, Direction, Overflow, TextAlign};

use crate::frame::{ColorRole, Frame, Radius};
use crate::list::List;
use crate::text::{Text, TextColor, TextSize};
use crate::theme::use_theme;
use crate::tokens::{Padding, Space};

const PADDING: Padding = Padding::symmetric(Space::Md, Space::Xs2);

/// As much of a chip's colour is behind it.
const TINT: f32 = 0.16;
/// How much of what is written on a chip of a colour is the colour of text: as much as has it read
/// 4.5:1 on the tint, over whatever a chip stands on.
const INK: f32 = 0.3;

/// A word or two that say something of what they stand on, after the mark its `children` show, if
/// anything. One of a `color` is tinted in it and written in it, but on e-paper, which would only
/// dither it.
#[component]
pub fn Chip(
    label: Prop<String>,
    #[prop(default = None)] color: Prop<Option<Color>>,
    children: Children<ListItem>,
) -> NodeId {
    let label_text = label.memo();
    let theme = use_theme();
    let color = color.memo();
    let colored = create_memo(move || color.get().filter(|_| !theme.lined.get()));
    let fill = create_memo(move || match colored.get() {
        Some(color) => ColorRole::Custom(color.scale_alpha(TINT)),
        None => ColorRole::Control,
    });
    let ink = create_memo(move || match colored.get() {
        Some(color) => TextColor::Custom(color.mix(theme.text.get(), INK)),
        None => TextColor::Default,
    });
    view! {
        <Frame fill radius=Radius::Row padding=PADDING>
            <List direction=Direction::Horizontal align=Align::Center spacing=Space::Xs>
                {children}
                <ListItem shrink=1.0>
                    <Text
                        overflow=Overflow::Ellipsis
                        size=TextSize::Small
                        color={ink}
                        align=TextAlign::Center
                    >
                        {label_text}
                    </Text>
                </ListItem>
            </List>
        </Frame>
    }
}
