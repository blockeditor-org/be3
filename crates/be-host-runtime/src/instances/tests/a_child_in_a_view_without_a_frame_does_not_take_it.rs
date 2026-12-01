use super::*;
use super::only_the_child_framing_names_is_shown_taking_the_frame::{block, over};
use be_sdk_api::{ChildMode, ChildPlacements, Rect};

#[test]
fn a_child_in_a_view_without_a_frame_does_not_take_it() {
    let mut instances = Instances::default();
    let rect = Rect::from_min_size(pos2(10.0, 10.0), SIZE);
    let role = InstanceRole::Editor(
        Uuid::nil(),
        crate::EditorBlock {
            id: Uuid::nil(),
            block_type: Uuid::nil(),
            view_block: None,
        },
    );
    instances.report(
        INSTANCE,
        View::MAIN,
        Uuid::nil(),
        role,
        &Arc::new(crate::AppCatalog::default()),
        None,
        SIZE,
        Rect::from_min_size(Pos2::ZERO, SIZE),
        1.0,
        PASS,
    );
    instances.place(INSTANCE, REGION, Placement { rect, clip: rect });
    let screens = instances.next_screens(PASS).screens;
    instances.announce(screens);
    instances.set_children(ChildPlacements {
        instance: INSTANCE,
        view: REGION,
        children: vec![block(1, ChildMode::Active, false)],
        occluders: Vec::new(),
    });
    assert!(instances.frame_child(INSTANCE).is_none());
    assert_eq!(
        over(&instances),
        vec![(1, false, false)],
        "a view without a frame has none to take over"
    );
}
