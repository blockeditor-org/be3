use super::*;

fn list(block: Uuid) -> Vec<be_sdk_api::Revision> {
    let listed = runtime().block_on(revisions::list(block));
    listed.expect("history is listed")
}

fn preview(block: Uuid, commit: [u8; 32]) -> Result<Uuid, String> {
    runtime().block_on(revisions::preview(block, commit))
}

#[test]
fn revision_history_previews_and_restores_saved_content() {
    let harness = Harness::start();
    // History keeps a state per minute, so each saved state below is a minute after the last.
    let start = be_block_commit::now_milliseconds();
    let minutes = |minutes: i64| {
        be_block_commit::pin_now(Some(start + minutes * be_block_commit::MINUTE));
    };
    minutes(0);
    harness.connect();
    let block = Uuid::new_v4();
    make(block, CounterContent::CONTENT_TYPE);
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 0);
    add(block, 5);
    wait_for_count(block, 5);
    flush_and_send();
    let first = node(block).unwrap().head.unwrap();
    minutes(1);
    add(block, 2);
    wait_for_count(block, 7);
    flush_and_send();
    let second = node(block).unwrap().head.unwrap();
    assert_ne!(first, second);
    let entries = list(block);
    assert!(
        entries
            .iter()
            .any(|entry| entry.commit == *first.hash().as_bytes())
    );
    assert!(
        entries
            .iter()
            .any(|entry| entry.commit == *second.hash().as_bytes() && entry.current)
    );
    assert!(entries.windows(2).all(|pair| pair[0].time >= pair[1].time));

    let previewed = preview(block, *first.hash().as_bytes()).expect("the revision previews");
    let old = content(previewed).expect("preview content exists");
    assert_eq!(
        CounterContent::decode(old.bytes()).unwrap().root().value(),
        5
    );
    assert!(!access(previewed).can_edit());
    minutes(2);
    add(block, 3);
    wait_for_count(block, 10);
    assert_eq!(
        content(previewed).unwrap().bytes().to_vec(),
        old.bytes().to_vec(),
        "live edits do not reach the preview"
    );
    let restored = runtime().block_on(revisions::restore(block, *first.hash().as_bytes()));
    assert_eq!(restored, Ok(()));
    wait_for_count(block, 5);
    // The restore lands as the order reaches it, and a seal follows it.
    flush_and_send();
    let restored = node(block).unwrap().head.unwrap();
    assert_ne!(restored, first);
    let entries = list(block);
    assert!(
        entries
            .iter()
            .any(|entry| entry.commit == *second.hash().as_bytes())
    );
    assert!(
        entries
            .iter()
            .any(|entry| entry.current && entry.commit == *restored.hash().as_bytes())
    );
    let mut saw_ten = false;
    for entry in entries {
        let id = preview(block, entry.commit).expect("retained history previews");
        saw_ten |= CounterContent::decode(content(id).unwrap().bytes())
            .unwrap()
            .root()
            .value()
            == 10;
        revisions::release(id);
    }
    assert!(saw_ten, "the unsaved edits were sealed before restoring");
    let other = Uuid::new_v4();
    make(other, CounterContent::CONTENT_TYPE);
    open(other, CounterContent::CONTENT_TYPE);
    wait_for_count(other, 0);
    assert!(
        preview(other, *first.hash().as_bytes()).is_err(),
        "a commit from another block is rejected"
    );
    revisions::release(previewed);
    revisions::collect_released(|_| {});
    assert!(content(previewed).is_none());
    assert!(!access(previewed).can_view());
}
