use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::icons::Glyph;
use beui_view::types::{Align2, Color, Color32, TextAlign};

use crate::frame::{ColorRole, Frame, Radius};
use crate::text::{Icon, Text, TextColor, TextSize};
use crate::theme::use_theme;
use crate::tokens::Size;

/// As much of an icon's colour is behind it.
const TINT: f32 = 0.16;

/// As much of the colour of text is in the icon: on its own tint a colour alone is too faint in a light
/// theme.
const INK: f32 = 0.2;

/// An icon in a square tinted in its `color`, which stands for a kind of thing in tiles, rows and
/// cards: plain where it has none, and on e-paper, which would only dither it.
#[component]
pub fn IconTile(glyph: Prop<Option<Glyph>>, color: Prop<Option<Color32>>) -> NodeId {
    let theme = use_theme();
    let color = color.memo();
    let colored = create_memo(move || color.get().filter(|_| !theme.lined.get()));
    let fill = create_memo(move || match colored.get() {
        Some(color) => ColorRole::Custom(Color::from(color).scale_alpha(TINT)),
        None => ColorRole::Control,
    });
    let ink = create_memo(move || match (colored.get(), color.get()) {
        (Some(color), _) => TextColor::Custom(Color::from(color).mix(theme.text.get(), INK)),
        (None, Some(_)) => TextColor::Default,
        (None, None) => TextColor::Muted,
    });
    view! {
        <Frame
            width=Size::Touch
            height=Size::Touch
            radius=Radius::Group
            fill
            align={Align2::CENTER}
        >
            <Text size=TextSize::Name color={ink} align=TextAlign::Center>
                <Icon glyph />
            </Text>
        </Frame>
    }
}
