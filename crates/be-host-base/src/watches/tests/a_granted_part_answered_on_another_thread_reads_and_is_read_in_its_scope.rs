use std::sync::atomic::{AtomicUsize, Ordering};

use be_sdk_api::{WifiRequest, requested};

use super::*;

fn wifi(request: WifiRequest) -> Started {
    Started::new(
        0,
        None,
        be_sdk_api::desktop::wifi::__args::WIFI_REQUEST,
        be_sdk_api::ops::wire::encode::<be_sdk_api::ops::wire::Schema, _>(
            &be_sdk_api::desktop::wifi::__args::WifiRequestArgs { request },
        ),
    )
}

/// A part made with the scope of the thread that publishes (`publishing_scope`, captured there)
/// is answered on another thread, as an instance's interface is on the instance's: there it
/// reads what its scope published and queues calls, and its scope's thread reads its watches and
/// takes its calls, and wakes it as what it watches changes.
#[test]
fn a_granted_part_answered_on_another_thread_reads_and_is_read_in_its_scope() {
    let part = granted_part(publishing_scope());
    let woken = Arc::new(AtomicUsize::new(0));
    part.lock().unwrap().wake_with({
        let woken = Arc::clone(&woken);
        Arc::new(move || {
            woken.fetch_add(1, Ordering::Relaxed);
        })
    });
    publish_encoded(be_sdk_api::WifiWatch::OPEN, vec![7]);

    let read = std::thread::scope(|threads| {
        threads
            .spawn(|| {
                part.lock().unwrap().open(be_sdk_api::WifiWatch::OPEN);
                assert!(call_granted(&part, wifi(WifiRequest::Scan)));
                part.lock().unwrap().value(be_sdk_api::WifiWatch::OPEN)
            })
            .join()
            .unwrap()
    });
    assert_eq!(read.as_deref(), Some(&vec![7]), "it read its scope's store");

    assert!(
        watched::<be_sdk_api::WifiWatch>(),
        "its scope sees its watch"
    );
    assert_eq!(take_calls(requested::wifi), [WifiRequest::Scan]);
    publish_encoded(be_sdk_api::WifiWatch::OPEN, vec![8]);
    assert_eq!(woken.load(Ordering::Relaxed), 1, "a change wakes it");

    let unseen = std::thread::scope(|threads| {
        threads
            .spawn(|| watched::<be_sdk_api::WifiWatch>())
            .join()
            .unwrap()
    });
    assert!(!unseen, "another scope does not see it");
}
