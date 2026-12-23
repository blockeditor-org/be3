use std::time::Duration;

use super::fleet::{Fleet, Told};

/// Long enough for what a replica holds unsealed to come due.
const DUE: Duration = Duration::from_secs(120);

/// A device seals what the server numbered while it is away, and the seal waits in its outbox.
/// Another opens the block with a build that cannot read those entries, once a merge started
/// another run: it starts the order over from the head, and what it edits is taken. Its seals
/// go on from the same commit past the same numbers, and hold none of what waited: that is
/// merged as its device returns.
#[test]
fn a_build_that_starts_the_order_over_loses_no_seal_that_waits_on_a_device_away() {
    let mut fleet = Fleet::new(2);
    assert!(fleet.publish_elsewhere(1));
    fleet.settle();
    fleet.advance(DUE);
    fleet.tell(1, Told::Add(10));
    fleet.settle();
    fleet.crash(0);
    fleet.offline(1, true);
    fleet.advance(DUE);
    assert_eq!(fleet.on_the_server(), 1, "{}", fleet.statuses());

    fleet.devices[0].formats = Some("a later build's");
    fleet.start(0, false);
    fleet.settle();
    fleet.tell(0, Told::Connect);
    fleet.settle();
    for _ in 0..2 {
        fleet.tell(0, Told::Add(100));
        fleet.settle();
        fleet.advance(DUE);
    }
    assert_eq!(fleet.on_the_server(), 201, "{}", fleet.statuses());

    fleet.offline(1, false);
    fleet.tell(1, Told::Connect);
    for _ in 0..4 {
        fleet.advance(DUE);
    }
    assert_eq!(fleet.on_the_server(), 211, "{}", fleet.statuses());
}
