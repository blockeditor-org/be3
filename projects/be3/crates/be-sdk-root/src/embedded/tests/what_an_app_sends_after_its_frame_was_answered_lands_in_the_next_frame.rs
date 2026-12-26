use super::*;

fn frame(byte: u8) -> Vec<u8> {
    vec![byte]
}

/// While the root's host has its clock stopped, what an app sends after the frame the root
/// asked of it was answered is held as it came, and taken in first as the next frame starts,
/// before anything it sends then. A running clock holds nothing.
#[test]
fn what_an_app_sends_after_its_frame_was_answered_lands_in_the_next_frame() {
    let mut deferred = Deferred::default();
    assert_eq!(
        deferred.came(vec![frame(1)], true),
        Some(vec![frame(1)]),
        "before its frame is answered, what it sends is taken in at once"
    );

    deferred.answered(true);
    assert_eq!(deferred.came(vec![frame(2)], true), None);
    assert_eq!(deferred.came(vec![frame(3), frame(4)], true), None);
    assert!(
        deferred.holds(),
        "the root owes the frame that takes them in"
    );
    assert_eq!(
        deferred.next_frame(),
        vec![frame(2), frame(3), frame(4)],
        "the next frame takes them in first, in the order they came"
    );
    assert_eq!(
        deferred.came(vec![frame(5)], true),
        Some(vec![frame(5)]),
        "and what comes before its next frame is answered is taken in at once"
    );

    deferred.answered(false);
    assert_eq!(
        deferred.came(vec![frame(8)], false),
        Some(vec![frame(8)]),
        "a running clock holds nothing"
    );

    deferred.answered(true);
    deferred.came(vec![frame(9)], true);
    deferred.clear();
    assert!(
        deferred.next_frame().is_empty(),
        "an app that stopped leaves nothing to take in"
    );
}
