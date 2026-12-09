use super::*;

/// The wall clock an instance reads follows its host's while the host pins it (a test's), and
/// runs on from there as its clock moves; let go, it reads the system's again.
#[test]
fn a_pinned_wall_clock_runs_on_as_the_clock_moves() {
    let clock = Clock::default();
    let start = Instant::now();
    clock.hold(Some(start));
    assert_eq!(clock.wall(), None, "unpinned, it reads the system's");
    let pinned = Duration::from_secs(1_772_444_460);
    clock.pin_wall(Some(pinned));
    assert_eq!(clock.wall(), Some(pinned.as_nanos() as u64));
    clock.hold(Some(start + Duration::from_secs(5)));
    assert_eq!(
        clock.wall(),
        Some((pinned + Duration::from_secs(5)).as_nanos() as u64)
    );
    clock.pin_wall(None);
    assert_eq!(clock.wall(), None);
}
