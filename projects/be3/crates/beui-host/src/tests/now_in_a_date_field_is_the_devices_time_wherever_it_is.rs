use std::time::Duration;

use super::*;
use crate::datetime::DateTime;
use crate::reactive::*;
use crate::styled::*;
use crate::unstyled::Container;

/// An arrow in an empty part fills in what it is now. Late in the day by UTC, where it is the next day already.
#[test]
fn now_in_a_date_field_is_the_devices_time_wherever_it_is() {
    let _root = crate::reactive::RootScope::new();
    let picked = create_signal(None::<DateTime>);
    let document = build_node(move || {
        view! {
            <Container>|_size|
                <DateTimePicker value={picked} label="Starts" />
            </Container>
        }
    });
    let mut harness = Harness::sized(document, TALL_VIEWPORT);
    let at = DateTime::parse_iso("2026-03-04 22:30").unwrap();
    let wall = Duration::from_secs(u64::try_from(at.to_minutes() * 60).unwrap());
    pin_wall_clock(Some((now(), wall)));
    (harness.simulation().expect("the dummy platform's window")).set_utc_offset(3 * 3600);
    harness.frame(Vec::new());

    harness.key(Key::Tab, Modifiers::NONE);
    for _segment in 0..5 {
        harness.key(Key::ArrowUp, Modifiers::NONE);
        harness.key(Key::ArrowRight, Modifiers::NONE);
    }

    pin_wall_clock(None);
    assert_eq!(
        picked.get_untracked(),
        DateTime::parse_iso("2026-03-05 01:30")
    );
}
