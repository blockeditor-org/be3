use beui_view::types::icons::Glyph;

use crate::button::{ButtonFace, ButtonSize, ButtonVariant};
use crate::context_menu::MenuFace;
use crate::list::List;
use crate::tokens::Space;
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{MenuItem, PopupHandle, PopupTriggerHandle};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Image;
use beui_view::types::ScrollGesture;
use beui_view::types::icons::ICON_CHEVRON_DOWN;
use beui_view::types::{Placement, Pos2, Rect};

#[component]
pub fn MenuButton(
    label: Prop<String>,
    #[prop(default = ButtonVariant::Secondary)] variant: ButtonVariant,
    #[prop(default = ButtonSize::Regular)] size: ButtonSize,
    #[prop(default = None)] glyph: Prop<Option<Glyph>>,
    #[prop(default = None)] image: Prop<Option<Image>>,
    #[prop(default = false)] icon_only: Prop<bool>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = true)] arrow: Prop<bool>,
    #[prop(default = false)] placeholder: Prop<bool>,
    #[prop(default = true)] click_opens: Prop<bool>,
    #[prop(default = false)] secondary_opens: Prop<bool>,
    #[prop(default = false)] capture_presses: Prop<bool>,
    #[prop(default = false)] open: Binding<bool>,
    #[prop(default = None)] at: Binding<Option<Pos2>>,
    #[prop(default = Placement::Menu)] placement: Prop<Placement>,
    #[prop(default = None)] bounds: Prop<Option<Rect>>,
    leading: Option<Child>,
    items: Children<MenuItem>,
    on_click: Callback<()>,
    on_secondary_click: Callback<()>,
    on_middle_click: Callback<()>,
    on_scroll: Callback<ScrollGesture>,
) -> NodeId {
    let image = create_memo(move || image.get());
    let arrow = create_memo(move || arrow.get());
    view! {
        <unstyled::Menu items open at>||
            <List spacing=Space::None>
                <unstyled::MenuTrigger
                    label
                    glyph
                    icon_only
                    disabled
                    click_opens
                    secondary_opens
                    capture_presses
                    on_click={on_click}
                    on_secondary_click={on_secondary_click}
                    on_middle_click={on_middle_click}
                    on_scroll={on_scroll}
                >|handle: PopupTriggerHandle|
                    <PopupButtonFace
                        handle
                        variant
                        size
                        image={image}
                        arrow={arrow}
                        placeholder
                        leading
                    />
                </unstyled::MenuTrigger>
                <unstyled::MenuPopup placement bounds>|popup: PopupHandle|
                    <MenuFace popup />
                </unstyled::MenuPopup>
            </List>
        </unstyled::Menu>
    }
}

#[component]
pub(crate) fn PopupButtonFace(
    handle: PopupTriggerHandle,
    variant: ButtonVariant,
    size: ButtonSize,
    #[prop(default = None)] image: Prop<Option<Image>>,
    #[prop(default = false)] arrow: Prop<bool>,
    #[prop(default = false)] placeholder: Prop<bool>,
    leading: Option<Child>,
) -> NodeId {
    let PopupTriggerHandle { open, button } = handle;
    let icon_only = button.icon_only;
    let trailing = create_memo(move || match arrow.get() && !icon_only.get() {
        true => Some(ICON_CHEVRON_DOWN),
        false => None,
    });
    view! {
        <ButtonFace
            handle={button}
            variant
            size
            image
            trailing_glyph={trailing}
            pressed={open}
            placeholder
            leading
        />
    }
}
