use std::time::{Duration, Instant};

use crate::root::between::{BUDGET, Between};

/// What the root asks of an app between two frames is drawn for the time of the last, so that is
/// never older than a refresh, and the next frame keeps the time the root usually takes.
#[test]
fn the_root_steps_only_within_a_refresh_of_its_last_frame_and_not_at_rest() {
    let ms = Duration::from_millis;
    let (refresh, work) = (ms(16), ms(3));
    let began = Instant::now();
    let between = Between::after(began, refresh, work);
    assert_eq!(between.until(began + ms(5)), Some(began + ms(5) + BUDGET));
    assert_eq!(between.until(began + ms(11)), Some(began + refresh - work));

    // Ten seconds of wakes with no frame, none of which steps it, as nothing spends the budget.
    for wake in 13..10_000 {
        assert_eq!(between.until(began + ms(wake)), None);
    }
    // A root that takes longer than a refresh has none to spare.
    let between = Between::after(began, refresh, ms(20));
    assert_eq!(between.until(began), None);
}
