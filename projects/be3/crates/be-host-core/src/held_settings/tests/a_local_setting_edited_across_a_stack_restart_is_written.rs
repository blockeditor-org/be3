use super::*;

#[test]
fn a_local_setting_edited_across_a_stack_restart_is_written() {
    let fast = showing(FAST);
    let write = slow_mode(&fast);
    let fast = Document::new(&fast);
    let edit = write.edit_over(&fast).expect("the write is made");
    let mut sync = HeldSettings::<DisplaySettings>::default();
    sync.outboxes[0].queue(write.clone());
    // The block is read, which the writes are sent over.
    sync.outboxes[0].overlay(4, fast.clone());
    assert_eq!(sync.outboxes[0].send(4), vec![edit.clone()]);

    // The stack restarts: the block opens again and its revisions count from one, so the
    // revision read next can be the one the edit was sent at without holding it.
    sync.heard(&be_host_stack::Changes::everything());
    assert_eq!(
        sync.outboxes[0].overlay(4, fast),
        (Document::new(&write.wanted), vec![edit]),
        "the edit is written again"
    );
}
