use crate::Action;
use crate::frame::{Border, ColorRole, Frame};
use crate::state_shade::StateShade;
use accesskit::{Node, Role};
use beui_view::types::icons::Glyph;

use crate::button::{ButtonRole, Face, piece_material};
use crate::material::{Material, unavailable};
use crate::text::{Icon, Text, TextColor};
use crate::tooltip::Tooltip;
use beui_components_unstyled::{Toggle, ToggleHandle};
use beui_view::reactive::NodeId;
use beui_view::types::{Overflow, TextAlign};

use crate::frame::Radius;
use crate::list::List;
use crate::place::{Place, Placed};
use crate::tokens::{Padding, Space, Stroke};
use beui_view::reactive::*;
use beui_view::types::{Align, Direction};

#[component]
pub fn ToggleButton(
    #[prop(default = ComponentRef::new())] api: ComponentRef<crate::ToggleApi>,

    #[prop(default = String::new())] label: Prop<String>,
    #[prop(default = false)] pressed: Binding<bool>,
    #[prop(default = None)] glyph: Prop<Option<Glyph>>,
    #[prop(default = false)] icon_only: Prop<bool>,
    #[prop(default = false)] disabled: Prop<bool>,
    action: Option<Action>,
    /// What assistive technology hears, when the label alone would not say it (a count
    /// beside an icon); its role should be `Role::Button`.
    accessibility: Option<Prop<Node>>,
) -> NodeId {
    let accessibility = accessibility.unwrap_or_else(|| Prop::Static(Node::new(Role::Button)));
    view! {
        <Toggle
            api
            checked={pressed}
            label
            glyph
            icon_only
            role=Role::Button
            action
            disabled
            accessibility={accessibility}
        >|handle: ToggleHandle|
            <ToggleButtonFace handle />
        </Toggle>
    }
}

#[component]
fn ToggleButtonFace(handle: ToggleHandle) -> NodeId {
    let ToggleHandle {
        checked,
        hovered,
        active,
        focused,
        disabled,
        label,
        glyph,
        icon_only,
        tooltip,
        ..
    } = handle;
    let place = Placed::here();
    let padding = create_memo(move || match (place.get(), icon_only.get()) {
        (Place::Page, false) => Padding::symmetric(Space::Lg, Space::Md),
        (place, icon_only) => place.padding(icon_only),
    });
    let row = place.row();
    let width = create_memo(move || place.get().width(icon_only.get(), row.get()));
    let text = create_memo(move || place.get().text(icon_only.get()));
    let height = create_memo(move || place.get().height(icon_only.get(), row.get()));
    // In a bar of pieces it looks as a button that is held does.
    let (piece_color, strength) = unavailable(create_memo(move || {
        place.get().in_pieces() && disabled.get()
    }));
    let text_color = create_memo(move || match (place.get().in_pieces(), disabled.get()) {
        (true, _) => piece_color.get(),
        (false, true) => TextColor::Muted,
        (false, false) => TextColor::Default,
    });
    let fill = create_memo(move || match place.get().in_pieces() {
        true => ColorRole::None,
        false => fill_for(place.get(), checked.get(), hovered.get()),
    });
    let material = Prop::dynamic(move || match place.get().in_pieces() {
        true => {
            let held = checked.get() || active.get();
            piece_material(ButtonRole::Secondary, disabled.get(), hovered.get(), held)
        }
        false => Material::None,
    });
    let border = create_memo(move || match (checked.get(), place.get().plain()) {
        _ if place.get().in_pieces() => None,
        (true, _) => Some(Border::new(ColorRole::Accent)),
        (false, true) => None,
        (false, false) => Some(Border::DEFAULT),
    });
    let content = view! {
        <List direction=Direction::Horizontal align=Align::Center spacing=Space::Sm>
            <Show value={move || glyph.with(Option::is_some)}>
                <Text size={text} color={text_color} align=TextAlign::Center>
                    <Icon glyph={glyph} />
                </Text>
            </Show>
            <Show value={move || !icon_only.get()}>
                <Text size={text} overflow=Overflow::Ellipsis color={text_color}>{label}</Text>
            </Show>
        </List>
    };
    let content = match place.never_pieces() {
        true => content,
        false => view! {
            <Frame opacity={strength}>{content}</Frame>
        },
    };

    view! {
        <Tooltip label={tooltip}>
            <Face
                place
                material
                fill
                border
                hovered
                focused
                width
                height
                padding
                ring_radius=Radius::Md
                ring_offset=Stroke::Focus
            >
                {content}
            </Face>
        </Tooltip>
    }
}

fn fill_for(place: Place, pressed: bool, hovered: bool) -> ColorRole {
    if pressed {
        ColorRole::AccentSoft
    } else if hovered {
        ColorRole::State(StateShade::Hover)
    } else if place.plain() {
        ColorRole::None
    } else {
        ColorRole::Surface
    }
}
