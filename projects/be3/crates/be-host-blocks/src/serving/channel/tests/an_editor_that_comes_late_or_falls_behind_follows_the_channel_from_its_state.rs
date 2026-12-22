use super::*;

/// Of two editors on one host channel, the one that takes nothing hears all that fit, then that
/// the channel closed, and nothing more until it took that; the other hears everything. Then the
/// channel opens for it, as for an editor opened while it is open, and its host is asked for the
/// state once.
#[test]
fn an_editor_that_comes_late_or_falls_behind_follows_the_channel_from_its_state() {
    let host = Uuid::from_u128(1);
    let said = |at: usize| ChannelEvent::Said(at.to_le_bytes().to_vec());
    let open = ChannelEvent::Open(host.into_bytes());
    let (mut stuck, mut reading) = (ChannelNews::default(), ChannelNews::default());
    stuck.hear(open.clone());
    assert_eq!(stuck.take(), std::slice::from_ref(&open));
    assert!(!stuck.follow(host), "it follows from the start");

    reading.hear(said(0));
    assert!(reading.take().is_empty(), "it has not heard it open");
    assert!(reading.follow(host), "it came late");
    assert!(!reading.follow(host), "once");
    assert_eq!(reading.take(), std::slice::from_ref(&open));

    for at in 0..EVENTS_KEPT + 10 {
        stuck.hear(said(at));
        reading.hear(said(at));
        assert_eq!(reading.take(), [said(at)]);
    }
    assert!(!stuck.follow(host), "it has yet to take what it heard");
    let kept: Vec<ChannelEvent> = (0..EVENTS_KEPT)
        .map(said)
        .chain([ChannelEvent::Closed])
        .collect();
    assert!(stuck.take() == kept, "what fit, then that it closed");
    assert!(stuck.follow(host));
    stuck.hear(said(1));
    assert_eq!(stuck.take(), [open, said(1)]);
}
