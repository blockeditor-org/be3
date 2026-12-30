use crate::back_slide::Ground;
use crate::frame::{Border, ColorRole, Frame, Radius};

use beui_view::reactive::NodeId;
use beui_view::reactive::*;
use beui_view::types::Extent;

use crate::tokens::{Length, Padding, Size, Space};

const PADDING: Space = Space::Xl;

/// A card's corners.
pub const RADIUS: Radius = Radius::Lg;
/// A card's border.
pub const BORDER: Border = Border::DEFAULT;
/// What keeps a child filling a card (a child frame a dialog holds) inside the card's border.
pub const INSIDE_BORDER: Padding = Padding::all(Space::Custom(BORDER.width.px()));
/// The corners inside a card's border, which such a child is rounded by.
pub const INNER_RADIUS: Radius = Radius::Custom(RADIUS.px() - BORDER.width.px());

/// A raised surface on a page: the surface fill, the default border and a large radius. `max_width`
/// caps it, and otherwise it is as wide as its content. What opens over a page lies on a
/// `Material::Panel` instead.
#[component]
pub fn Card(
    #[prop(default = Padding::all(PADDING))] padding: Prop<Padding>,
    #[prop(default = None)] max_width: Prop<Option<Size>>,
    #[prop(children)] content: Build<NodeId>,
) -> NodeId {
    Ground::Filled(ColorRole::Surface).provide();
    view! {
        <Frame
            fill=ColorRole::Surface
            border={BORDER}
            radius=RADIUS
            padding
            width={max_width.map(|max| max.map_or(Length::INTRINSIC, at_most))}
        >
            {content.call()}
        </Frame>
    }
}

fn at_most(size: Size) -> Length {
    Length::Extent(Extent::at_most(size.px()))
}
