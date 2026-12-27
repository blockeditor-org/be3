use super::*;

/// A run that ended by a fault and has no report yet keeps all it holds.
#[test]
fn what_a_run_left_waits_for_its_report() {
    let directory = holding("what_a_run_left_waits_for_its_report", &[("1-0-0", 1, 1)]);
    std::fs::write(directory.0.join("1.json"), b"{}").expect("a file");
    tidy(&directory.0, &BTreeSet::new(), 2, BTreeMap::new());
    assert_eq!(left(&directory), ["1-0-0"]);
    std::fs::remove_file(directory.0.join("1.json")).expect("it is there");
    tidy(&directory.0, &BTreeSet::new(), 2, BTreeMap::new());
    assert!(left(&directory).is_empty());
}
