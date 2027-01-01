use crate::frame::Frame;
use crate::list::List;
use crate::material::PanelFace;
use crate::place::Place;
use crate::scroll::Scroll;
use crate::sheet::AnchoredSheet;
use beui_components_unstyled as unstyled;
use beui_components_unstyled::{Anchored, LayerPolicy, PopupHandle};
use beui_view::reactive::*;
use beui_view::reactive::{NodeId, OverlayAnchor};

use crate::tokens::{Length, Size, Space};
use beui_view::types::{Extent, Placement};

pub const PANEL_PADDING: Space = Space::Lg;
pub const PANEL_MAX_WIDTH: Size = Size::Popover;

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
            <List spacing=Space::None>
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
            </List>
        </unstyled::Popover>
    }
}

/// The face of a popup holding a panel of anything: a panel, or a sheet, which
/// scrolls where there is no room for all of it.
#[component]
pub(crate) fn PopupFace(
    popup: PopupHandle,
    #[prop(default = None)] max_width: Prop<Option<Size>>,
    /// As high as a panel gets, where the window has room for more.
    #[prop(default = None)]
    max_height: Prop<Option<Size>>,
    #[prop(children)] content: BuildFn<NodeId>,
) -> NodeId {
    Place::Page.provide();
    match popup.sheet {
        true => view! {
            <AnchoredSheet popup padding=PANEL_PADDING content />
        },
        false => view! {
            <PanelFace
                pointer={popup.pointer}
                width={max_width.map(|max| max.map_or(Length::INTRINSIC, |max| {
                    Length::Extent(Extent::at_most(max.px()))
                }))}
            >
                <Scroll fit=true max_length={max_height}>
                    <Frame padding=PANEL_PADDING>{content.call()}</Frame>
                </Scroll>
            </PanelFace>
        },
    }
}
