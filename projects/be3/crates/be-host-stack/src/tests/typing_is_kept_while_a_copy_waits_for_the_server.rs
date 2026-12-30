use super::*;

use thumbnails::ThumbnailAsk;

/// A copy may take long, and what is asked for meanwhile, such as a thumbnail, holds up no edit of
/// another block: this device keeps it while the copy still runs.
#[test]
fn typing_is_kept_while_a_copy_waits_for_the_server() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    let [copied, shown, typed] = [(); 3].map(|()| Uuid::new_v4());
    for block in [copied, shown, typed] {
        make(block, CounterContent::CONTENT_TYPE);
    }
    open(typed, CounterContent::CONTENT_TYPE);
    add(typed, 2);
    wait_for_count(typed, 2);
    flush_and_send();

    harness.relay().hold_requests(true);
    let copying = crate::copy_alone(copied, shown);
    thumbnails::request(shown, ThumbnailAsk::Read, |_| {});
    add(typed, 3);
    wait_for_count(typed, 5);
    let kept = background();
    wait_until("the device holds the edit", |_| kept());
    assert_eq!(copying.answer(), None, "it waits for the server");
    crash();

    harness.relay().offline(true);
    harness.connect();
    open(typed, CounterContent::CONTENT_TYPE);
    wait_for_count(typed, 5);
}
