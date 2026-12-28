use std::time::{Duration, Instant};

use super::framed;
use crate::root::between::{BUDGET, Between};

#[test]
fn the_root_steps_between_two_frames_within_one_budget_however_often_it_is_woken() {
    let ms = Duration::from_millis;
    let began = Instant::now();
    let mut between = Between::after(&framed(began), ms(16), ms(3));

    // Woken each tenth of a millisecond, and stepped each time for as long as it may be.
    let mut stepped = Duration::ZERO;
    for wake in 0..160 {
        let now = began + Duration::from_micros(100) * wake;
        if let Some(until) = between.until(now) {
            let took = (until - now).min(Duration::from_micros(700));
            between.spend(took);
            stepped += took;
        }
    }
    assert_eq!(stepped, BUDGET);
}
