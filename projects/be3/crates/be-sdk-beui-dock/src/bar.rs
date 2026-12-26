use std::rc::Rc;

use be_sdk_api::{ChildId, DockTabPath};
use beui::dock::use_dock_bar;
use beui::reactive::*;
use beui::styled::OverlaysWithin;
use beui::{Direction, NodeId};

use crate::HostsChildren;

/// What a dock says of the body it built for one of its bars.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BarBody {
    /// As it is with room for all of it.
    pub size: beui::Vec2,
    /// Whether a menu or panel opened from it shows.
    pub open: bool,
}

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
    // The bar's size as it measured, and whether something opened from it shows.
    let declared = create_memo(move || {
        heard.track();
        let bar = untrack(|| docks.declared(child))
            .and_then(|declaration| declaration.bar(&path).cloned());
        let size = bar
            .as_ref()
            .map(|bar| bar.size)
            .filter(|size| size.x > 0.0 && size.y > 0.0)
            .unwrap_or(EMPTY_BAR);
        (size, bar.is_some_and(|bar| bar.open))
    });
    // Whether it runs across (along a top or bottom edge) where the dock shows it at an edge,
    // which is not always the one the child declared it at.
    let control = use_dock_bar();
    let across = create_memo(move || {
        let placement = control.as_ref()?.placement();
        (!placement.is_window()).then(|| placement.direction() == Direction::Horizontal)
    });
    if let Some(within) = use_context::<OverlaysWithin>() {
        within.follow(create_memo(move || declared.get().1));
    }
    // Along the edge it docks at, the bar is at most as long as it measured, so a band shorter
    // than the bar (a phone's) squeezes it and its surface scrolls, rather than cutting it off;
    // across, and in a window of its own, it is the size it measured.
    let length = move |extent: f32, squeezed: bool| match squeezed {
        true => beui::styled::Length::Extent(beui::Extent::at_most(extent)),
        false => beui::styled::Length::Size(beui::styled::Size::Custom(extent)),
    };
    view! {
        <beui::styled::Frame
            width={move || length(declared.get().0.x, across.get() == Some(true))}
            height={move || length(declared.get().0.y, across.get() == Some(false))}
        >
            {body}
        </beui::styled::Frame>
    }
}
