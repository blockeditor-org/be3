use super::*;
use crate::datetime::{Date, DateTime, Time};
use crate::reactive::*;
use crate::styled::*;
use crate::unstyled::Container;

#[test]
fn picking_a_date_beside_the_times_moves_the_focus_on_to_them() {
    let _root = crate::reactive::RootScope::new();
    let reported = create_signal(Vec::new());
    let document = build_node(move || {
        view! {
            <Container>|_size|
                <DateTimePicker
                    value={Binding::new(Some(DateTime::new(Date::new(2026, 2, 27), Time::new(8, 45))), move |value| reported.update(|reported| reported.push(value)))}
                    today={Some(Date::new(2026, 1, 1))}
                />
            </Container>
        }
    });
    let mut harness = Harness::sized(document, TALL_VIEWPORT);
    harness.frame(Vec::new());

    for _ in 0..6 {
        harness.key(Key::Tab, Modifiers::NONE);
    }
    harness.key(Key::Enter, Modifiers::NONE);
    harness.frame(Vec::new());
    harness.key(Key::ArrowDown, Modifiers::NONE);
    harness.key(Key::Enter, Modifiers::NONE);
    harness.frame(Vec::new());
    harness.key(Key::Tab, Modifiers::SHIFT);
    harness.key(Key::ArrowDown, Modifiers::NONE);
    harness.key(Key::Enter, Modifiers::NONE);
    harness.frame(Vec::new());
    harness.key(Key::ArrowDown, Modifiers::NONE);
    harness.key(Key::Enter, Modifiers::NONE);
    harness.frame(Vec::new());

    assert_eq!(
        reported.get_untracked(),
        [
            Some(DateTime::new(Date::new(2026, 3, 6), Time::new(8, 45))),
            Some(DateTime::new(Date::new(2026, 3, 13), Time::new(8, 45))),
            Some(DateTime::new(Date::new(2026, 3, 13), Time::new(9, 0))),
        ],
        "each pick moves the focus on, the second of the calendar gone back to as well"
    );
}
