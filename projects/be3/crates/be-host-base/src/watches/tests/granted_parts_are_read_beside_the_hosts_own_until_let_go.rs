use std::sync::atomic::{AtomicUsize, Ordering};

use be_sdk_api::{PowerAction, requested};

use super::*;

fn power(action: PowerAction) -> Started {
    Started::new(
        0,
        None,
        be_sdk_api::desktop::power::__args::POWER_REQUEST,
        be_sdk_api::ops::wire::encode::<be_sdk_api::ops::wire::Schema, _>(
            &be_sdk_api::desktop::power::__args::PowerRequestArgs { action },
        ),
    )
}

/// What an instance granted the platform's interfaces watches and calls (a `GrantedPart`) is
/// read beside the host's own: its open watches, how often it opened each, its calls (at most
/// `MAX_GRANTED_CALLS` of a method), and a change published wakes it while it holds that watch
/// open. Once its interface lets it go, it is forgotten. What it reads is what the thread that
/// made it publishes, so tests on other threads neither see it nor reach it.
#[test]
fn granted_parts_are_read_beside_the_hosts_own_until_let_go() {
    let part = granted_part(publishing_scope());
    let woken = Arc::new(AtomicUsize::new(0));
    part.lock().unwrap().wake_with({
        let woken = Arc::clone(&woken);
        Arc::new(move || {
            woken.fetch_add(1, Ordering::Relaxed);
        })
    });

    assert!(!watched::<be_sdk_api::PowerWatch>());
    part.lock().unwrap().open(be_sdk_api::PowerWatch::OPEN);
    part.lock().unwrap().open(be_sdk_api::PowerWatch::OPEN);
    assert!(watched::<be_sdk_api::PowerWatch>());
    assert_eq!(openings::<be_sdk_api::PowerWatch>(), 2);
    part.lock().unwrap().close(be_sdk_api::PowerWatch::OPEN);
    assert!(
        watched::<be_sdk_api::PowerWatch>(),
        "one watch still holds it"
    );

    publish_encoded(be_sdk_api::PowerWatch::OPEN, vec![1, 2, 3]);
    assert_eq!(
        woken.load(Ordering::Relaxed),
        1,
        "the change asks it for a step"
    );
    assert_eq!(
        part.lock()
            .unwrap()
            .value(be_sdk_api::PowerWatch::OPEN)
            .as_deref(),
        Some(&vec![1, 2, 3]),
        "readable from its thread"
    );
    publish_encoded(be_sdk_api::PowerWatch::OPEN, vec![1, 2, 3]);
    assert_eq!(
        woken.load(Ordering::Relaxed),
        1,
        "the same value again changes nothing"
    );

    for _ in 0..MAX_GRANTED_CALLS {
        assert!(call_granted(&part, power(PowerAction::Lock)));
    }
    assert!(
        !call_granted(&part, power(PowerAction::Lock)),
        "bounded by method"
    );
    assert_eq!(take_calls(requested::power).len(), MAX_GRANTED_CALLS);
    assert!(take_calls(requested::power).is_empty(), "taken once");

    drop(part);
    assert!(
        !watched::<be_sdk_api::PowerWatch>(),
        "let go, it is forgotten"
    );
    assert_eq!(openings::<be_sdk_api::PowerWatch>(), 0);
}
