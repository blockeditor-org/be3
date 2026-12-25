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
    fixture.frame(REFRESH, None);
    assert_eq!((fixture.sent(), fixture.heard()), (1, Some(59)));

    // Written now and then, as by a key or a click, it goes at once.
    for line in 100..103 {
        fixture.frame(Duration::from_millis(100), Some(line));
        assert_eq!((fixture.sent(), fixture.heard()), (1, Some(line)));
    }
}
