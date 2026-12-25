use super::*;

#[test]
fn frames_past_the_ring_replace_the_oldest() {
    let (mut report, started) = report();
    let room = report.frames.capacity();
    let drawn = FRAMES + 5;
    for at in 0..drawn {
        report.begins();
        report.framed(&timing(started + REFRESH * at as u32));
    }
    assert_eq!(report.frames.len(), FRAMES);
    assert_eq!(report.frames.capacity(), room, "made once");
    let seconds = report.seconds(REFRESH * drawn as u32);
    let kept: Vec<Duration> = seconds
        .iter()
        .flat_map(|(_, frames)| frames.iter().map(|frame| frame.at))
        .collect();
    assert_eq!(kept.first(), Some(&(REFRESH * 5)), "the oldest went");
    assert_eq!(kept.last(), Some(&(REFRESH * (drawn as u32 - 1))));
    assert!(kept.is_sorted(), "and they stay in order");
}
