use super::*;

/// Space shows every window it opens: one asked offscreen, which only a root asks of its host,
/// is refused as closed at once, and no panel opens for it.
#[test]
fn a_window_asked_offscreen_is_refused_as_closed() {
    let (mut space, now) = space();
    let (window, sent) = open(&mut space, now, WindowPlacement::Offscreen);
    assert_eq!(reports(&sent), [WindowReport::Closed(window)]);
    assert!(space.panel(window).is_none(), "no panel shows it");
}
