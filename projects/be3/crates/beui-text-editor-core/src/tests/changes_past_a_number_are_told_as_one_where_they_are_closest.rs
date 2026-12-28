use super::*;
use crate::changes::APART;

/// Past the number kept apart, the two closest become one that holds what lies between them.
#[test]
fn changes_past_a_number_are_told_as_one_where_they_are_closest() {
    let old = "a line\n".repeat(1_000);
    let mut now = old.clone().into_bytes();
    let mut changes = TextChanges::NONE;
    // Each further from the one before than the last was.
    let places: Vec<usize> = (0..APART + 8).map(|at| 100 + at * (at + 7)).collect();
    for at in places.iter().rev() {
        now.splice(*at..*at, *b"\nx");
        changes.then(&TextChanges::replace(*at, 0, 2));
    }
    assert_eq!(changes.iter().count(), APART);
    let first = changes.iter().next().unwrap();
    assert_eq!(first.old, places[0]..places[8], "the closest nine are one");
    let last = changes.iter().last().unwrap();
    assert_eq!(last.old, places[APART + 7]..places[APART + 7]);
    assert_eq!(last.new.len(), 2);

    let mut made = old.clone().into_bytes();
    for change in changes.iter().rev() {
        made.splice(change.old.clone(), now[change.new.clone()].iter().copied());
    }
    assert_eq!(made, now);

    let lines = Lines::new(old.as_bytes(), TextLanguage::Markdown).after(&now, &changes);
    let fresh = Lines::new(&now, TextLanguage::Markdown);
    assert!(lines.ranges().eq(fresh.ranges()));
}
