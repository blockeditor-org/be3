use std::time::{Duration, Instant};

use beui::native::Refreshed;

use super::framed;
use crate::root::between::{BUDGET, Between};

/// The next frame keeps the time the root usually takes, and at rest nothing steps it however often
/// it is woken.
#[test]
fn the_root_steps_between_two_frames_only_until_the_display_refreshes() {
    let ms = Duration::from_millis;
    let (refresh, work) = (ms(16), ms(3));
    let began = Instant::now();
    let between = Between::after(&framed(began), refresh, work);
    assert_eq!(between.until(began + ms(5)), Some(began + ms(5) + BUDGET));
    assert_eq!(between.until(began + ms(11)), Some(began + refresh - work));
    for wake in 13..10_000 {
        assert_eq!(between.until(began + ms(wake)), None);
    }

    // The frame began 6 ms into the refresh it is for.
    let mut late = framed(began + ms(6));
    late.refreshed = Some(Refreshed {
        at: began,
        told: began,
        heard: began,
    });
    assert_eq!(Between::after(&late, refresh, work), between);

    // A root that takes longer than a refresh has none to spare.
    let between = Between::after(&framed(began), refresh, ms(20));
    assert_eq!(between.until(began), None);
}
