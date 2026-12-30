use super::*;

/// The copy lies in the container before that names it. Where the original is gone from there by
/// then, the copy is in the trash; where it was gone from the start, none is made.
#[test]
fn a_copy_goes_to_the_trash_when_its_container_refuses_it() {
    let harness = be_host_testing::Harness::start();
    harness.connect();
    let kind = FolderContent::CONTENT_TYPE;
    let _app = says_of_children(kind, r#"{"add": true, "replace": true}"#);
    let (mut transfers, mut host) = (Transfers::default(), Typed::default());
    let files = folder("Files");
    host.remember_type(files, kind);
    let note = note_in(files, &mut transfers, &mut host);
    wait_listed(files, note, true);
    let deleted = be_host_stack::Query::Detached;
    be_host_stack::want(be_host_stack::Owner::Host, vec![deleted.clone()]);

    transfers.queue_copy(&mut host, note, files);
    let copying = |stages: &str| stages.contains("being made");
    step_until(&mut transfers, &mut host, "began to copy it", copying);
    let gone = ChildChange::Delete(note);
    be_host_stack::change_child(files, kind, gone).expect("the folder's type is known");
    step_until(&mut transfers, &mut host, "refused it", str::is_empty);
    assert!(
        refused("can't take its own copy of that block"),
        "{:?}",
        be_host_base::notices::shown()
    );
    let copy = be_host_stack::wait_until("the copy is in the trash", |_| {
        let found = be_host_stack::query(deleted.clone()).into_iter();
        found.map(|node| node.id).find(|block| *block != note)
    });
    assert_eq!(parent_now(copy), Some(BlockParent::Detached));

    wait_listed(files, note, false);
    transfers.queue_copy(&mut host, note, files);
    step_until(&mut transfers, &mut host, "refused it", str::is_empty);
    assert!(refused(
        "no longer links to that block, so it wasn't copied."
    ));
}
