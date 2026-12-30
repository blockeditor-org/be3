use super::*;

/// What lies in a past version shown is read from the server beside the loop: a silent one holds
/// up no edit.
#[test]
fn typing_goes_on_while_a_past_versions_child_is_read() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let [shown, child] = [(); 2].map(|()| Uuid::new_v4());
    let kind = CounterContent::CONTENT_TYPE;
    make(shown, kind);
    let mut outside = Outside::open(harness.outside_config(), child, true);
    outside.add(1);
    open(shown, kind);
    add(shown, 1);
    wait_for_count(shown, 1);
    flush_and_send();
    let listed = runtime().block_on(revisions::list(shown));
    let commit = listed.expect("its versions are listed")[0].commit;
    let past = runtime().block_on(revisions::preview(shown, commit));
    let past = past.expect("it is shown");

    harness.relay().hold_requests(true);
    let alias = revisions::alias(past, child);
    revisions::load(alias, child, kind);
    add(shown, 2);
    wait_for_count(shown, 3);
}
