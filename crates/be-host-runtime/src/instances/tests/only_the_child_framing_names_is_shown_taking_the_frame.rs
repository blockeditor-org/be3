use super::*;
use be_sdk_api::{ChildId, ChildLayer, ChildMode, ChildPlacement, ChildPlacements, Rect};

pub(super) fn block(child: u64, mode: ChildMode, own_frame: bool) -> ChildPlacement {
    ChildPlacement {
        child: ChildId(child),
        content: ChildContent::Block {
            block_id: [child as u8; 16],
            block_type: [0; 16],
            view_block: None,
            editor: None,
        },
        rect: Rect::from_min_size(Pos2::new(0.0, 20.0 * child as f32), Vec2::new(20.0, 20.0)),
        clip: Rect::from_min_size(Pos2::ZERO, SIZE),
        own_frame,
        top_bar: be_sdk_api::TopBar::Hidden,
        corner_radius: 0.0,
        layer: ChildLayer::Below,
        mode,
        intrinsic: None,
        fit: None,
        rotation: 0.0,
        opacity: 1.0,
        follows_view: false,
        dialog: None,
        docks: None,
        anchor: None,
        fullscreen: false,
        keyboard_ask: 0,
    }
}

/// The children taking the frame and lying over their placer, by id.
pub(super) fn over(instances: &Instances) -> Vec<(u64, bool, bool)> {
    let rect = Rect::from_min_size(pos2(10.0, 10.0), SIZE);
    let (children, _) = instances.host_children(INSTANCE, REGION, rect, rect, None);
    children
        .iter()
        .map(|child| (child.child.0, child.takes_frame, child.is_over_placer()))
        .collect()
}

/// be-host lays a child over its placer by the same rule that sizes it to the frame: the first
/// active or live block without a frame of its own, not taken back, in a view with a frame.
#[test]
fn only_the_child_framing_names_is_shown_taking_the_frame() {
    let mut instances = placed();
    let screens = instances.next_screens(PASS).screens;
    instances.announce(screens);
    instances.set_children(ChildPlacements {
        instance: INSTANCE,
        view: REGION,
        children: vec![
            block(1, ChildMode::Passive, false),
            block(2, ChildMode::Active, true),
            block(3, ChildMode::Active, false),
            block(4, ChildMode::Live, false),
        ],
        occluders: Vec::new(),
    });
    assert_eq!(
        instances.frame_child(INSTANCE).map(|(_, child, _)| child),
        Some(ChildId(3))
    );
    assert_eq!(
        over(&instances),
        vec![
            (1, false, false),
            (2, false, false),
            (3, true, true),
            (4, false, false)
        ],
        "only the first active block without a frame of its own takes the frame and lies over"
    );

    instances.revoke_frame_child(INSTANCE);
    assert!(
        over(&instances)
            .iter()
            .all(|(_, takes, over)| !takes && !over),
        "once the frame is taken back, every child lies under its placer"
    );
}
