use be_type_workspace::FolderContent;

use super::*;

/// A child added waits behind a call about its folder. An undo now would take back what was done
/// before it, so none is made, and nothing sent after it waits.
#[test]
fn an_undo_while_a_move_waits_is_refused_and_told() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let [folder, first, second] = [(); 3].map(|()| Uuid::new_v4());
    make(folder, FolderContent::CONTENT_TYPE);
    open(folder, FolderContent::CONTENT_TYPE);
    let add_child = |child| {
        change_child(
            folder,
            FolderContent::CONTENT_TYPE,
            be_block_content::ChildChange::Add(child),
        )
    };
    let lists = |shared: &Shared, child| {
        let node = shared.graph.get(folder);
        node.is_some_and(|node| node.refers_to(child) == Some(true))
    };
    assert!(made(add_child(first)));
    flush_and_send();

    harness.relay().stall();
    let _listed = list_access(folder);
    wait_until("the lane holds the folder", |shared| shared.serving > 0);
    let _added = add_child(second);
    wait_until("the second waits", |shared| shared.held_for_server == 1);
    let undone = undo(folder);
    let answer = crate::wait_until("the undo is answered", |_| undone.answer());
    assert!(answer.is_none());
    wait_until("it is told", |_| {
        let mut shown = be_host_base::notices::shown().into_iter();
        shown.any(|notice| notice.message == "The move isn't done yet.")
    });
    assert!(with_shared(|shared| lists(shared, first)).unwrap());
    be_host_base::notices::clear();
}
