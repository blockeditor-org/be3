use super::only_the_child_framing_names_is_shown_taking_the_frame::{block, over};
use super::*;
use be_sdk_api::{ChildMode, ChildPlacements};

/// Mounting a view again (its node moved, or shown in a second place) keeps the frame it was
/// placed with, so the child that took that frame keeps it and stays over its placer until the
/// view is placed again.
#[test]
fn a_view_mounted_again_keeps_its_frame_for_the_child_taking_it() {
    let mut instances = placed();
    let screens = instances.next_screens(PASS).screens;
    instances.announce(screens);
    instances.set_children(ChildPlacements {
        instance: INSTANCE,
        view: REGION,
        children: vec![block(1, ChildMode::Active, false)],
        occluders: Vec::new(),
    });
    assert_eq!(over(&instances), vec![(1, true, true)]);

    let role = InstanceRole::Editor(
        Uuid::nil(),
        EditorBlock {
            id: Uuid::nil(),
            block_type: Uuid::nil(),
            view_block: None,
        },
    );
    instances.mount(
        INSTANCE,
        View::MAIN,
        Uuid::nil(),
        role,
        &Arc::new(crate::AppCatalog::default()),
    );
    assert_eq!(
        instances.frame_child(INSTANCE).map(|(_, child, _)| child),
        Some(ChildId(1)),
        "the view mounted again still has its frame for the child to take"
    );
    assert_eq!(over(&instances), vec![(1, true, true)]);
}
