use std::time::Duration;

use super::*;

/// An instance that ran a while is spawned again once it stops; one that stopped soon after it
/// started is not, so one that stops on its first steps is not spawned over and over.
#[test]
fn an_instance_that_stops_soon_after_it_started_is_not_spawned_again() {
    let started = Duration::from_secs(5);
    assert!(respawns(started, started + RESPAWN_AFTER));
    assert!(respawns(started, started + Duration::from_secs(3600)));
    assert!(!respawns(started, started));
    assert!(!respawns(
        started,
        started + RESPAWN_AFTER - Duration::from_millis(1)
    ));
}
