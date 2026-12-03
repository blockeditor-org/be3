use be_sdk_api::{MediaRequest, requested};

use super::*;

fn media(request: MediaRequest) -> Started {
    Started::new(
        0,
        None,
        be_sdk_api::desktop::media::__args::MEDIA_REQUEST,
        be_sdk_api::ops::wire::encode::<be_sdk_api::ops::wire::Schema, _>(
            &be_sdk_api::desktop::media::__args::MediaRequestArgs { request },
        ),
    )
}

/// What editors this process's `WatchHost` does not serve called and watch reaches the
/// platform's parts through the relayed part: calls taken in the order each source made them,
/// a source's watches in place of those it said before, and the openings it counted added to
/// this process's own.
#[test]
fn relayed_calls_and_watches_are_read_beside_the_hosts_own() {
    relay_calls(Relayed::Instance, [media(MediaRequest::ToggleMute)]);
    relay_calls(
        Relayed::Forwarded,
        [
            media(MediaRequest::SetVolume(0.5)),
            media(MediaRequest::StepVolume(0.1)),
        ],
    );
    assert_eq!(
        take_calls(requested::media),
        [
            MediaRequest::SetVolume(0.5),
            MediaRequest::StepVolume(0.1),
            MediaRequest::ToggleMute
        ],
        "each source's in order, a source at a time"
    );
    assert!(take_calls(requested::media).is_empty(), "taken once");

    assert!(!watched::<be_sdk_api::MediaWatch>());
    relay_watching(Relayed::Instance, [be_sdk_api::MediaWatch::OPEN], []);
    assert!(watched::<be_sdk_api::MediaWatch>());
    relay_watching(Relayed::Instance, [], []);
    assert!(
        !watched::<be_sdk_api::MediaWatch>(),
        "in place of what it said before"
    );

    opened(be_sdk_api::InputCaptureWatch::OPEN);
    relay_watching(
        Relayed::Instance,
        [],
        [(be_sdk_api::InputCaptureWatch::OPEN, 2)],
    );
    assert_eq!(openings::<be_sdk_api::InputCaptureWatch>(), 3);

    while RELAYED.with(|relayed| {
        relayed
            .borrow()
            .get(&Relayed::Forwarded)
            .is_none_or(|part| part.calls.len() < MAX_RELAYED_CALLS)
    }) {
        relay_calls(Relayed::Forwarded, [media(MediaRequest::ToggleMute)]);
    }
    relay_calls(Relayed::Forwarded, [media(MediaRequest::SetVolume(1.0))]);
    let taken = take_calls(requested::media);
    assert_eq!(taken.len(), MAX_RELAYED_CALLS, "held only up to a limit");
    assert_eq!(
        taken.last(),
        Some(&MediaRequest::SetVolume(1.0)),
        "the oldest dropped first"
    );
}
