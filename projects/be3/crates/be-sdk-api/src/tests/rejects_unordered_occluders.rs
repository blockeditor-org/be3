use super::*;

fn placements(occluders: Vec<Occluder>) -> LayoutCommit {
    committed(ChildPlacements {
        instance: EditorInstanceId(1),
        view: ViewId::MAIN,
        children: vec![ChildPlacement {
            child: ChildId(1),
            content: ChildContent::Block {
                block_id: Uuid::from_bytes([1; 16]),
                block_type: Uuid::from_bytes([2; 16]),
                view_block: None,
                editor: None,
            },
            rect: Rect::ZERO,
            clip: Rect::ZERO,
            own_frame: false,
            top_bar: TopBar::Hidden,
            corner_radii: [0.0; 4],
            layer: ChildLayer::Below,
            mode: ChildMode::Preview,
            intrinsic: None,
            fit: None,
            rotation: 0.0,
            opacity: 1.0,
            follows_view: false,
            dialog: None,
            docks: None,
            anchor: None,
            fullscreen: false,
            stands: 0,
            keyboard_ask: 0,
            insets: Default::default(),
        }],
        occluders,
        after: None,
    })
}

#[test]
fn rejects_unordered_occluders() {
    let occluder = |after| Occluder {
        after,
        rect: Rect::ZERO,
    };
    assert_eq!(
        placements(vec![occluder(2)]).validate(),
        Err(DecodeError::MalformedPayload)
    );
    assert_eq!(
        placements(vec![occluder(1), occluder(0)]).validate(),
        Err(DecodeError::MalformedPayload)
    );
    assert!(
        placements(vec![occluder(0), occluder(1)])
            .validate()
            .is_ok()
    );
}
