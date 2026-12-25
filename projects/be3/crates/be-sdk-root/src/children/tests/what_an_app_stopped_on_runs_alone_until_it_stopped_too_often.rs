use super::*;

/// A board and a text the canvas showed as the app stopped each open again in an instance of
/// their own, so the board stopping its own twice more leaves the text's running: the board alone is
/// given up on, until the person tries it again. One that stopped nothing for a while shares the
/// app's instance again.
#[test]
fn what_an_app_stopped_on_runs_alone_until_it_stopped_too_often() {
    let [board, beside, other] = [1, 2, 3].map(|id| thing(&up(id, ChildMode::Live).shown));
    let at = Duration::from_secs;
    let stopped = |thing: &stops::Thing, instance, now| {
        let why = "the app ran out of memory\n(at canvas.rs:1:1)";
        stops::stopped(thing.clone(), instance, "Canvas", why, now)
    };
    assert_eq!(stops::apart(board.clone(), at(0)), None);
    assert_eq!(stopped(&board, 1, at(10)), None);
    assert_eq!(stopped(&beside, 1, at(10)), None);
    assert_eq!(stops::apart(board.clone(), at(11)), Some(board.clone()));
    assert_eq!(stops::apart(beside.clone(), at(11)), Some(beside.clone()));
    assert_eq!(stops::apart(other.clone(), at(11)), None);

    assert_eq!(stopped(&board, 2, at(100)), None);
    // Heard by another place showing it in the same instance, that is one stop.
    assert_eq!(stopped(&board, 2, at(100)), None);
    let said = "Canvas stopped 3 times showing this: the app ran out of memory";
    let closed = stopped(&board, 3, at(200)).expect("given up on");
    assert_eq!(&*closed, said);
    assert_eq!(stops::given_up(&beside, at(200)), None);

    assert_eq!(stops::apart(beside.clone(), at(1000)), None);
    assert_eq!(stops::given_up(&board, at(1000)).as_deref(), Some(said));
    stops::try_again(&board, at(1000));
    assert_eq!(stops::given_up(&board, at(1000)), None);
    // Tried again long after it stopped last, it opens alone still.
    assert_eq!(stops::apart(board.clone(), at(1500)), Some(board.clone()));
    assert_eq!(stopped(&board, 4, at(1501)), None);
}
