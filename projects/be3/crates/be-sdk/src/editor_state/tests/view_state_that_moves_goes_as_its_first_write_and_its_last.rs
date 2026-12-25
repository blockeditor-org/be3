use super::*;

const REFRESH: Duration = Duration::from_micros(8_333);

/// Each edit of a view block is written to the device and sent to the server, so a scroll that
/// says where it is on every frame would cost far more than drawing it.
#[test]
fn view_state_that_moves_goes_as_its_first_write_and_its_last() {
    let mut fixture = Fixture::new();
    fixture.frame(REFRESH, Some(1));
    assert_eq!((fixture.sent(), fixture.heard()), (1, Some(1)));
    // A finger that reports itself every other frame moves it as much as one that does in each.
    for line in 2..30 {
        fixture.frame(REFRESH, Some(line));
        assert_eq!(
            fixture.kept(),
            Some(line),
            "the editor itself reads it at once"
        );
        fixture.frame(REFRESH, None);
        assert_eq!(fixture.sent(), 0, "it still moves at {line}");
    }
    fixture.rest();
    assert_eq!((fixture.sent(), fixture.heard()), (1, Some(29)));

    // One that goes on is never far ahead of what is kept, should the app be killed.
    let sent: usize = (0..120)
        .map(|line| {
            fixture.frame(REFRESH, Some(line));
            fixture.sent()
        })
        .sum();
    assert_eq!(sent, 2);
    assert!(
        fixture.heard() >= Some(59),
        "it lacks at most half a second"
    );
    fixture.rest();
    assert_eq!((fixture.sent(), fixture.heard()), (1, Some(119)));

    // A person typing moves the caret a word at a time: that waits for no frames of its own.
    for word in 120..130 {
        fixture.frame(REFRESH, Some(word));
        assert_eq!((fixture.sent(), fixture.heard()), (1, Some(word)));
        fixture.rest();
    }

    // One write on its own, as a click's, goes at once, and one soon after it a few frames later,
    // on a stopped clock too.
    fixture.frame(Duration::from_secs(1), Some(200));
    assert_eq!((fixture.sent(), fixture.heard()), (1, Some(200)));
    fixture.frame(Duration::ZERO, Some(201));
    assert_eq!(fixture.sent(), 0);
    fixture.rest();
    assert_eq!((fixture.sent(), fixture.heard()), (1, Some(201)));
}
