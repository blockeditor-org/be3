use crate::card::Card;
use beui_view::types::icons::Glyph;

use crate::button::{ButtonSize, ButtonVariant};
use crate::list::List;
use crate::place::{Place, provide_place};
use crate::menu_button::PopupButtonFace;
use crate::sheet::AnchoredSheet;
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{Anchored, LayerPolicy, PopupHandle, PopupTriggerHandle};
use beui_view::reactive::*;
use beui_view::reactive::{NodeId, OverlayAnchor};

use crate::tokens::{Size, Space};
use beui_view::types::Placement;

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
    #[prop(default = Placement::BELOW_START)] placement: Prop<Placement>,
    leading: Option<Child>,
    #[prop(children)] content: RenderFn<PopupHandle, NodeId>,
) -> NodeId {
    let max_width = create_memo(move || Some(max_width.get()));
    view! {
        <unstyled::Popover label disabled open>||
            <List spacing=Space::None>
                <unstyled::PopoverTrigger glyph icon_only>|handle: PopupTriggerHandle|
                    <PopupButtonFace handle variant size leading />
                </unstyled::PopoverTrigger>
                <unstyled::PopoverPopup placement>|popup: PopupHandle|
                    <PopupFace popup max_width={max_width}>||
                        <unstyled::PopoverContent>{content.call(popup)}</unstyled::PopoverContent>
                    </PopupFace>
                </unstyled::PopoverPopup>
            </List>
        </unstyled::Popover>
    }
}

/// A popover with no button of its own, a dialog named by `label` over the middle of `over`. What is around it still takes
/// presses, and one closes it.
#[component]
pub fn PopoverPopup(
    label: Prop<String>,
    over: Prop<OverlayAnchor>,
    #[prop(default = PANEL_MAX_WIDTH)] max_width: Prop<Size>,
    open: Binding<bool>,
    #[prop(children)] content: RenderFn<PopupHandle, NodeId>,
) -> NodeId {
    let max_width = create_memo(move || Some(max_width.get()));
    view! {
        <unstyled::Popover label open>||
            <Anchored
                anchor=over
                placement=Placement::CenterOn
                policy=LayerPolicy::Pass
                open
            >|popup: PopupHandle|
                <PopupFace popup max_width={max_width}>||
                    <unstyled::PopoverContent>{content.call(popup)}</unstyled::PopoverContent>
                </PopupFace>
            </Anchored>
        </unstyled::Popover>
    }
}

/// The face of a popup holding a panel of anything: a card, or a sheet.
#[component]
pub(crate) fn PopupFace(
    popup: PopupHandle,
    #[prop(default = None)] max_width: Prop<Option<Size>>,
    #[prop(children)] content: BuildFn<NodeId>,
) -> NodeId {
    provide_place(Place::Body);
    match popup.sheet {
        true => view! {
            <AnchoredSheet popup padding=PANEL_PADDING content />
        },
        false => view! {
            <Card padding=PANEL_PADDING pointer={popup.pointer} max_width>{content.call()}</Card>
        },
    }
}
