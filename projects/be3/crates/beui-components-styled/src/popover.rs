use crate::card::Card;
use beui_view::types::icons::Glyph;

use crate::button::{ButtonSize, ButtonVariant};
use crate::list::List;
use crate::menu_button::PopupButtonFace;
use crate::sheet::AnchoredSheet;
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{PopupHandle, PopupTriggerHandle};
use beui_view::reactive::NodeId;
use beui_view::reactive::*;

use crate::theme::POINTER_REACH;
use crate::tokens::{Size, Space};
use beui_view::types::{Placement, Pos2, Rect};

pub const PANEL_PADDING: Space = Space::Lg;
pub const PANEL_MAX_WIDTH: Size = Size::Popover;

#[component]
pub fn Popover(
    label: Prop<String>,
    #[prop(default = ButtonVariant::Secondary)] variant: ButtonVariant,
    #[prop(default = ButtonSize::Regular)] size: ButtonSize,
    #[prop(default = None)] glyph: Prop<Option<Glyph>>,
    #[prop(default = false)] icon_only: Prop<bool>,
    #[prop(default = false)] disabled: Prop<bool>,
    #[prop(default = PANEL_MAX_WIDTH)] max_width: Prop<Size>,
    #[prop(default = false)] open: Binding<bool>,
    #[prop(default = None)] at: Binding<Option<Pos2>>,
    #[prop(default = Placement::BELOW_START)] placement: Prop<Placement>,
    #[prop(default = None)] bounds: Prop<Option<Rect>>,
    /// Points an arrow at what it opened from while it is above or below it; give the
    /// placement a gap for the arrow to fill.
    #[prop(default = false)]
    arrow: Prop<bool>,
    band: Option<NodeRef>,
    leading: Option<Child>,
    #[prop(children)] content: RenderFn<PopupHandle, NodeId>,
) -> NodeId {
    let max_width = create_memo(move || Some(max_width.get()));
    let beak = create_memo(move || match arrow.get() {
        true => POINTER_REACH,
        false => 0.0,
    });
    view! {
        <unstyled::Popover label disabled open at>||
            <List spacing=Space::None>
                <unstyled::PopoverTrigger glyph icon_only>|handle: PopupTriggerHandle|
                    <PopupButtonFace handle variant size leading />
                </unstyled::PopoverTrigger>
                <unstyled::PopoverPopup placement bounds beak={beak} band>|popup: PopupHandle|
                    <PopupFace popup max_width={max_width}>||
                        <unstyled::PopoverPanel>{content.call(popup)}</unstyled::PopoverPanel>
                    </PopupFace>
                </unstyled::PopoverPopup>
            </List>
        </unstyled::Popover>
    }
}

/// The face of a popup holding a panel of anything: a card, or a sheet.
#[component]
pub fn PopupFace(
    popup: PopupHandle,
    #[prop(default = None)] max_width: Prop<Option<Size>>,
    #[prop(children)] content: BuildFn<NodeId>,
) -> NodeId {
    match popup.sheet {
        true => view! {
            <AnchoredSheet popup padding=PANEL_PADDING content />
        },
        false => view! {
            <Card padding=PANEL_PADDING pointer={popup.pointer} max_width>{content.call()}</Card>
        },
    }
}
