use be_lib_geometry::{pos2, vec2};
use be_sdk_api::{HostTransform, ViewEdge};

use super::*;

/// A view's anchor space with its origin at `x`,`y`, its points twice the host's.
fn space(x: f32, y: f32) -> AnchorSpace {
    AnchorSpace {
        to_host: HostTransform {
            origin: pos2(x, y),
            scale: vec2(2.0, 2.0),
        },
        bounds: Rect::from_min_max(pos2(0.0, 0.0), pos2(800.0, 600.0)),
        insets: Default::default(),
    }
}

/// A view anchored as `anchor` says.
fn placed(anchor: ViewAnchor) -> AnchoredPlacement {
    AnchoredPlacement {
        parent: ViewId(0),
        anchor,
        rect: Rect::from_min_max(pos2(10.0, 10.0), pos2(50.0, 30.0)),
        dismiss_on_outside_press: true,
        trigger: None,
        keyboard: false,
        blocks_owner: false,
    }
}

#[test]
fn a_view_anchored_to_a_rect_moves_as_far_as_its_views_space_moved() {
    // Laid out at (100, 40) at a raster of 3, its view since scrolled to (100, -80): the views
    // it anchored to a rect of it move up 120, and it is drawn at 1.5 pixels a point.
    let (shift, pixels_per_point) =
        anchor_shift(space(100.0, -80.0), Some((space(100.0, 40.0), 3.0)), 1.0);
    assert_eq!(shift, vec2(0.0, -120.0));
    assert_eq!(pixels_per_point, 1.5);
    let rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(4.0, 4.0));
    assert_eq!(shifted(&placed(ViewAnchor::Rect(rect)), shift), shift);
    // One held to an edge of its bounds stays.
    assert_eq!(
        shifted(&placed(ViewAnchor::Edge(ViewEdge::Bottom)), shift),
        Vec2::ZERO
    );
    // With no earlier space, nothing moved.
    assert_eq!(anchor_shift(space(5.0, 5.0), None, 2.0), (Vec2::ZERO, 1.0));
}
