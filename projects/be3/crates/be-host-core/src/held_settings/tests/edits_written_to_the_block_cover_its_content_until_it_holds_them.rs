use super::*;

#[test]
fn edits_written_to_the_block_cover_its_content_until_it_holds_them() {
    let fast = showing(FAST);
    let write = slow_mode(&fast);
    let fast = Document::new(&fast);
    let (slow, edit) = (
        Document::new(&write.wanted),
        write.edit_over(&fast).expect("the write is made"),
    );
    let mut outbox = Outbox::default();
    outbox.queue(write);
    // The block is read, which the writes are sent over.
    outbox.overlay(4, fast.clone());
    assert_eq!(outbox.send(4), vec![edit.clone()]);
    assert_eq!(outbox.send(4), Vec::new(), "an edit is sent once");

    assert_eq!(
        outbox.overlay(4, fast.clone()),
        (slow.clone(), Vec::new()),
        "the revision the edit was sent at is read with the edit on top"
    );
    assert_eq!(
        outbox.overlay(5, fast.clone()),
        (slow.clone(), vec![edit.clone()]),
        "a later revision without the edit is read with it on top, and it is sent again"
    );
    assert_eq!(
        outbox.overlay(6, slow.clone()),
        (slow, Vec::new()),
        "a revision holding the edit is read as it is"
    );
    assert_eq!(
        outbox.overlay(7, fast.clone()),
        (fast, Vec::new()),
        "after that, later changes in the block win"
    );
}
