use std::rc::Rc;

use be_sdk_api as api;
use be_sdk_api::{ChildId, DockTabPath};
use beui::NodeId;
use beui::reactive::*;

use crate::HostsChildren;

const EMPTY_BAR: beui::Vec2 = beui::vec2(1.0, 1.0);

/// The room the bar `shown` of a child's dock takes, around `body`: the size it measured.
#[component]
pub fn DockBarRoom(
    docks: Rc<dyn HostsChildren>,
    heard: Trigger,
    shown: (ChildId, DockTabPath),
    body: NodeId,
) -> NodeId {
    let (child, path) = shown;
    // The bar's size as it measured, and whether it runs across (along a top or bottom edge) where
    // it docks at an edge.
    let declared = create_memo(move || {
        heard.track();
        let bar = untrack(|| docks.declared(child))
            .and_then(|declaration| declaration.bar(&path).cloned());
        let size = bar
            .as_ref()
            .map(|bar| bar.size)
            .filter(|size| size.x > 0.0 && size.y > 0.0)
            .unwrap_or(EMPTY_BAR);
        let across = bar.and_then(|bar| match bar.placement {
            api::DockBarPlacement::Over(at) | api::DockBarPlacement::Beside(at) => Some(matches!(
                at.edge,
                api::DockEdge::Top | api::DockEdge::Bottom
            )),
            api::DockBarPlacement::Window(_) => None,
        });
        (size, across)
    });
    // Along the edge it docks at, the bar is at most as long as it measured, so a band shorter
    // than the bar (a phone's) squeezes it and its surface scrolls, rather than cutting it off;
    // across, and in a window of its own, it is the size it measured.
    let length = move |extent: f32, squeezed: bool| match squeezed {
        true => beui::styled::Length::Extent(beui::Extent::at_most(extent)),
        false => beui::styled::Length::Size(beui::styled::Size::Custom(extent)),
    };
    view! {
        <beui::styled::Frame
            width={move || {
                let (size, across) = declared.get();
                length(size.x, across == Some(true))
            }}
            height={move || {
                let (size, across) = declared.get();
                length(size.y, across == Some(false))
            }}
        >
            {body}
        </beui::styled::Frame>
    }
}
