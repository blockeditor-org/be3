use std::cell::RefCell;
use std::rc::Rc;

use be_sdk_api::{ChildDocks, ChildId, DockTabPath};
use beui::dock::{DockBarPlacement, use_dock_bar};
use beui::reactive::*;
use beui::styled::OverlaysWithin;
use beui::{Direction, NodeId};

/// What a dock says of the body it built for one of its bars.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarBody {
    /// As it is with room for all of it, laid out along `direction`.
    pub size: beui::Vec2,
    pub direction: Direction,
    /// Whether a menu or panel opened from it shows.
    pub open: bool,
}

impl Default for BarBody {
    fn default() -> Self {
        Self {
            size: beui::Vec2::ZERO,
            direction: Direction::Horizontal,
            open: false,
        }
    }
}

const EMPTY_BAR: beui::Vec2 = beui::vec2(1.0, 1.0);

/// The room the bar `shown` of a child's dock takes, around `body`: the size it measured, turned while
/// the dock shows it along the other direction and it has yet to be laid out for that.
#[component]
pub fn DockBarRoom(
    docks: Rc<RefCell<ChildDocks>>,
    heard: Trigger,
    shown: (ChildId, DockTabPath),
    body: NodeId,
) -> NodeId {
    let (child, path) = shown;
    // The bar's size as it measured, the direction it did along, and whether something opened from it
    // shows.
    let declared = create_memo(move || {
        heard.track();
        let bar = untrack(|| docks.borrow().declared(child))
            .and_then(|declaration| declaration.bar(&path).cloned());
        let size = bar
            .as_ref()
            .map(|bar| bar.size)
            .filter(|size| size.x > 0.0 && size.y > 0.0)
            .unwrap_or(EMPTY_BAR);
        let direction = bar.as_ref().map(|bar| match bar.vertical {
            true => Direction::Vertical,
            false => Direction::Horizontal,
        });
        (size, direction, bar.is_some_and(|bar| bar.open))
    });
    // Where the dock shows it, which is not always the edge the child declared it at.
    let control = use_dock_bar();
    let placement = create_memo(move || Some(control.as_ref()?.placement()));
    let size = create_memo(move || {
        let (size, measured, _) = declared.get();
        let along = placement.get().map(DockBarPlacement::direction);
        match along.is_some() && measured.is_some() && along != measured {
            true => beui::vec2(size.y, size.x),
            false => size,
        }
    });
    // Along which of its sides the edge it is at runs, if it is at one.
    let along = create_memo(move || {
        let placement = placement.get().filter(|placement| !placement.is_window());
        placement.map(DockBarPlacement::direction)
    });
    if let Some(within) = use_context::<OverlaysWithin>() {
        within.follow(create_memo(move || declared.get().2));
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
            width={move || length(size.get().x, along.get() == Some(Direction::Horizontal))}
            height={move || length(size.get().y, along.get() == Some(Direction::Vertical))}
        >
            {body}
        </beui::styled::Frame>
    }
}
