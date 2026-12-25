use super::*;

const REFRESH: Duration = Duration::from_micros(16_667);

/// Each edit of a view block is written to the device and sent to the server, so a scroll that
/// says where it is on every frame would cost far more than drawing it.
#[test]
fn view_state_that_moves_goes_as_its_first_write_and_its_last() {
    let mut fixture = Fixture::new();
    fixture.frame(REFRESH, Some(1));
    assert_eq!((fixture.sent(), fixture.heard()), (1, Some(1)));
    for line in 2..30 {
        fixture.frame(REFRESH, Some(line));
        assert_eq!(fixture.sent(), 0, "it still moves at {line}");
        assert_eq!(
            fixture.kept(),
            Some(line),
            "the editor itself reads it at once"
        );
    }
    fixture.frame(REFRESH, None);
    assert_eq!((fixture.sent(), fixture.heard()), (1, Some(29)));

    // One that goes on is never far ahead of what is kept, should the app be killed.
    let sent: usize = (0..60)
        .map(|line| {
            fixture.frame(REFRESH, Some(line));
            fixture.sent()
        })
        .sum();
    assert_eq!(sent, 2);
    assert!(
        fixture.heard() >= Some(29),
        "it lacks at most half a second"
    );
    fixture.frame(REFRESH, None);
    assert_eq!((fixture.sent(), fixture.heard()), (1, Some(59)));

    // One write on its own, as a click's, goes at once, and one soon after it a frame later.
    fixture.frame(Duration::from_secs(1), Some(100));
    assert_eq!((fixture.sent(), fixture.heard()), (1, Some(100)));
    fixture.frame(Duration::from_millis(100), Some(101));
    assert_eq!(fixture.sent(), 0);
    fixture.frame(REFRESH, None);
    assert_eq!((fixture.sent(), fixture.heard()), (1, Some(101)));

    // A stopped clock says nothing of when a movement ends; frames do.
    fixture.frame(Duration::ZERO, Some(102));
    assert_eq!(fixture.sent(), 0);
    fixture.frame(Duration::ZERO, None);
    assert_eq!((fixture.sent(), fixture.heard()), (1, Some(102)));
}
