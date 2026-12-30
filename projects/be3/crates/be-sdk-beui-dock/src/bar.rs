use std::cell::RefCell;
use std::rc::Rc;

use be_sdk_api::{ChildDocks, ChildId, DockTabPath};
use beui::dock::{BarDrawn, use_dock_bar};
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

impl BarBody {
    /// Whether a view of `view` points is one for it.
    pub fn is_for(&self, view: beui::Vec2) -> bool {
        let vertical = self.direction == Direction::Vertical;
        be_sdk_api::is_for_bar(view, self.size, vertical)
    }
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

type Fitted = Option<(Option<Direction>, beui::Vec2)>;

/// The room the bar `shown` of a child's dock takes, around `body`: the size it measured, none until
/// it did, turned while the dock shows it along the other direction and it has yet to be laid out for
/// that. Laid out for where it goes already while it still shows where it was
/// (`BarDrawn::Along`), it keeps the room it had there. The dock hears how the body is `drawn`,
/// where that is known.
#[component]
pub fn DockBarRoom(
    docks: Rc<RefCell<ChildDocks>>,
    heard: Trigger,
    shown: (ChildId, DockTabPath),
    body: NodeId,
    drawn: Option<Memo<Option<Direction>>>,
) -> NodeId {
    let (child, path) = shown;
    let bar = create_memo(move || {
        heard.track();
        let docks = untrack(|| docks.borrow().declared(child));
        docks.and_then(|declaration| declaration.bar(&path).cloned())
    });
    // The bar's size as it measured, the direction it did along, and whether something opened from it
    // shows.
    let declared = create_memo(move || {
        let bar = bar.get();
        let size = bar
            .as_ref()
            .map(|bar| bar.size)
            .filter(|size| size.x > 0.0 && size.y > 0.0);
        let direction = bar.as_ref().map(|bar| match bar.vertical {
            true => Direction::Vertical,
            false => Direction::Horizontal,
        });
        (size, direction, bar.is_some_and(|bar| bar.open))
    });
    // Where the dock shows it, which is not always the edge the child declared it at.
    let control = use_dock_bar();
    let placement = create_memo(move || Some(control.as_ref()?.placement()));
    let direction = create_memo(move || Some(control.as_ref()?.direction()));
    let measured = create_memo(move || declared.get().0.is_some());
    let lent = create_memo(move || bar.with(|bar| bar.as_ref().is_some_and(|bar| bar.lent)));
    create_effect(move || {
        let along = drawn.map(|drawn| drawn.get());
        let drawn = match (measured.get(), along) {
            (false, _) => Some(BarDrawn::Unmeasured),
            (true, Some(None)) => lent.get().then_some(BarDrawn::Lent),
            (true, along) => along.flatten().map(BarDrawn::Along),
        };
        if let Some(control) = control {
            untrack(|| control.body_drawn(drawn));
        }
    });
    // Its room, and the last that it was laid out for, with the direction that lay along.
    let room = create_memo(move |last: Option<&(beui::Vec2, Fitted)>| {
        let (size, measured, _) = declared.get();
        let size = size.unwrap_or(beui::Vec2::ZERO);
        let along = direction.get();
        if along.is_none() || measured.is_none() || along == measured {
            return (size, Some((along, size)));
        }
        let fitted = last.and_then(|(_, fitted)| *fitted);
        let before = fitted.filter(|(before, _)| *before == along);
        let turned = beui::vec2(size.y, size.x);
        (before.map_or(turned, |(_, size)| size), fitted)
    });
    let size = create_memo(move || room.get().0);
    // Along which of its sides the edge it is at runs, if it is at one.
    let along = create_memo(move || {
        let docked = placement
            .get()
            .is_some_and(|placement| !placement.is_window());
        direction.get().filter(|_| docked)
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
