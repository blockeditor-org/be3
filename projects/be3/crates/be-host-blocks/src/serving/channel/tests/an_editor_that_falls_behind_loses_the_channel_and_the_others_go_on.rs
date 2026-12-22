use super::*;

/// Of two editors on one host channel, the one that takes nothing hears all that fit, then that
/// the channel closed, and nothing more until it took that and the channel opened again; the
/// other hears everything.
#[test]
fn an_editor_that_falls_behind_loses_the_channel_and_the_others_go_on() {
    let said = |at: usize| ChannelEvent::Said(at.to_le_bytes().to_vec());
    let open = ChannelEvent::Open([1; 16]);
    let (mut stuck, mut reading) = (ChannelNews::default(), ChannelNews::default());
    for at in 0..EVENTS_KEPT + 10 {
        stuck.hear(said(at));
        reading.hear(said(at));
        assert_eq!(reading.take(), (vec![said(at)], false));
    }
    // Opened by itself meanwhile (another device hosts), it is still behind.
    stuck.hear(open.clone());

    let kept: Vec<ChannelEvent> = (0..EVENTS_KEPT)
        .map(said)
        .chain([ChannelEvent::Closed])
        .collect();
    assert!(
        stuck.take() == (kept, true),
        "what fit, then that it closed"
    );
    stuck.hear(said(0));
    stuck.hear(ChannelEvent::Closed);
    assert_eq!(stuck.take(), (Vec::new(), false), "asked for again once");
    stuck.hear(open.clone());
    stuck.hear(said(1));
    assert_eq!(stuck.take(), (vec![open, said(1)], false));
}
