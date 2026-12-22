use super::*;

use be_sdk_api::AccessLevel;
use be_type_example_counter::CounterContent;

/// An app grants or reveals access only if its manifest sets `sharing`: it cannot share the
/// block it shows, open it to anyone inside or close it, read who has it, or make or read its
/// links unasked. Any app still opens a block it just made to anyone inside, as the editor
/// framework does for a settings kind, but opens nothing else so, and names no one.
#[test]
fn an_app_grants_or_reveals_access_only_if_its_manifest_allows() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    knows(CounterContent::CONTENT_TYPE);
    let own = Uuid::new_v4();
    let made = Uuid::now_v7();
    let mut editor = Editor::open(own, CounterContent::CONTENT_TYPE);
    assert_eq!(
        editor.create(made, BlockLocation::Root, Vec::new()),
        Some(Ok(()))
    );
    // One the host refuses to make, under a block it cannot edit, is not the app's to open.
    let refused = Uuid::now_v7();
    let unknown = BlockLocation::Block(Uuid::new_v4().into_bytes());
    assert_eq!(
        editor.create(refused, unknown, Vec::new()),
        Some(Err(OpError::Denied))
    );

    let someone = Uuid::new_v4();
    let anyone = be_block_graph::ANYONE_INSIDE;
    let set = |editor: &mut Editor, block: Uuid, account: Uuid, access| {
        editor.denied(|| services::set_access(block.into_bytes(), account.into_bytes(), access))
    };
    for (block, account, access) in [
        (own, someone, AccessLevel::Edit),
        (own, anyone, AccessLevel::Edit),
        (own, anyone, AccessLevel::View),
        (own, anyone, AccessLevel::None),
        (Uuid::new_v4(), anyone, AccessLevel::View),
        (refused, anyone, AccessLevel::View),
        (made, someone, AccessLevel::View),
        (made, anyone, AccessLevel::Edit),
        (made, anyone, AccessLevel::None),
    ] {
        assert!(
            set(&mut editor, block, account, access),
            "gave {account} {access:?} of {block}, of its own {own} and the {made} it made"
        );
    }
    let id = own.into_bytes();
    let view = AccessLevel::View;
    let members = be_sdk_api::LinkAdmits::Members;
    assert!(editor.denied(|| services::list_access(id)));
    assert!(editor.denied(|| services::transfer_ownership(id, someone.into_bytes())));
    assert!(editor.denied(|| services::accept_ownership(id)));
    assert!(editor.denied(|| services::list_share_links(id)));
    assert!(editor.denied(|| services::make_share_link(id, view, members)));
    assert!(editor.denied(|| services::revoke_share_link(id, "link".to_owned())));
    assert!(editor.denied(|| services::make_contact_link(id, view)));

    assert!(
        !set(&mut editor, made, anyone, AccessLevel::View),
        "opening a block it just made to anyone inside was denied"
    );
    let sharing = AppManifest {
        sharing: true,
        ..app()
    };
    let mut editor = Editor::open_in(&sharing, own, CounterContent::CONTENT_TYPE);
    assert!(
        !set(&mut editor, own, someone, AccessLevel::Edit),
        "an app whose manifest sets sharing was denied"
    );
}
