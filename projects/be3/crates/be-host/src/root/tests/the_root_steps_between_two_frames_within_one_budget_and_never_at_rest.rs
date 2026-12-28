use std::time::{Duration, Instant};

use crate::root::between::Between;

#[test]
fn the_root_steps_between_two_frames_within_one_budget_and_never_at_rest() {
    let ms = Duration::from_millis;
    let began = Instant::now();
    let mut between = Between::after(began, ms(16), ms(3));

    // Two wakes share the budget.
    assert_eq!(between.until(began + ms(5)), Some(began + ms(9)));
    between.spend(ms(3));
    assert_eq!(between.until(began + ms(9)), Some(began + ms(10)));
    between.spend(ms(3));
    assert_eq!(between.until(began + ms(10)), None);

    // The next frame keeps the room the root usually takes.
    let between = Between::after(began, ms(16), ms(3));
    assert_eq!(between.until(began + ms(11)), Some(began + ms(13)));
    assert_eq!(between.until(began + ms(13)), None);
    // Woken long after, as where the frame asked for never came.
    assert_eq!(between.until(began + ms(10_000)), None);
    // A root that takes longer than a refresh has none to spare.
    let between = Between::after(began, ms(16), ms(20));
    assert_eq!(between.until(began + ms(1)), None);
}
