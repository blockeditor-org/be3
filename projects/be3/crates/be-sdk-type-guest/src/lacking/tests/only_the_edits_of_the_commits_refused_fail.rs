use super::*;

/// The server refused one of the commits edits were kept in: those of the other are still
/// sending. A commit nothing is known of may hold what an earlier replica left, which fails.
#[test]
fn only_the_edits_of_the_commits_refused_fail() {
    let mut lacking = Lacking::default();
    for (at, name) in [(1, "first"), (2, "second")] {
        lacking.add(name.into());
        lacking.submitted(at, 1);
        lacking.numbered(at, at);
        lacking.sealed(at, false, commit(at as u8));
    }
    lacking.drained(true, &[commit(2)]);
    let failed = |lacking: &Lacking| -> Vec<bool> {
        lacking.entries.iter().map(|entry| entry.failed).collect()
    };
    assert_eq!(failed(&lacking), [false, true]);
    lacking.drained(false, &[commit(1)]);
    assert_eq!(failed(&lacking), [true]);

    let mut next = Lacking::default();
    lacking.add("carried".into());
    next.adopt(lacking.carry());
    next.drained(true, &[commit(2)]);
    assert_eq!(failed(&next), [true, false]);
    next.drained(true, &[commit(9)]);
    assert_eq!(failed(&next), [true, true]);
}
