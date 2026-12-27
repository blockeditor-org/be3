use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    time::{Duration, SystemTime},
};

use super::*;
use crate::logs::{Ours, Tidied, found, larges, tidy};

/// A directory of `files`, each with how many MB it has and how long after the first it was
/// written last.
fn holding(name: &str, files: &[(&str, u64, u64)]) -> Directory {
    let directory = Directory::new(name);
    let start = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    for (name, megabytes, after) in files {
        let file = File::create(directory.0.join(name)).expect("a file");
        file.set_len(megabytes << 20).expect("it holds nothing yet");
        let at = start + Duration::from_secs(*after);
        file.set_modified(at).expect("it has a time");
    }
    directory
}

fn left(directory: &Directory) -> Vec<String> {
    let files = found(&directory.0).into_iter().map(|file| file.name.file());
    let larges = larges(&directory.0).into_iter().map(|(_, file, _)| file);
    let mut left: Vec<_> = files.chain(larges).collect();
    left.sort_unstable();
    left
}

fn names<const N: usize>(names: [&str; N]) -> BTreeSet<String> {
    names.map(str::to_owned).into()
}

fn ours(runs: bool, larges: &[&str]) -> Ours {
    Ours {
        runs,
        larges: larges.iter().map(|large| (*large).to_owned()).collect(),
    }
}

/// One nobody names goes in any case, one of a guest that runs in none before those that ended. A
/// large frame goes with the last recording of its run.
#[test]
fn past_what_all_may_hold_the_recordings_that_ended_first_go() {
    let directory = holding(
        "past_what_all_may_hold_the_recordings_that_ended_first_go",
        &[
            ("1-0-0", 80, 10),
            ("1-1-0", 80, 8),
            ("1-1-1", 80, 7),
            ("1-2-0", 80, 9),
            ("1-large-0a", 1, 7),
            ("2-0-0", 80, 1),
            ("2-1-0", 80, 6),
            ("2-large-0a", 1, 1),
            ("3-large-0a", 1, 1),
        ],
    );
    let named = names(["1-0-0", "1-1-0", "1-1-1", "1-large-0a"]);
    let ours = BTreeMap::from([
        ("2-0".to_owned(), ours(true, &["2-large-0a"])),
        ("2-1".to_owned(), ours(false, &["2-large-0a"])),
    ]);
    let tidied = tidy(&directory.0, &named, ours);
    let expected = Tidied {
        left: 162 << 20,
        lost: names(["1-1-0", "1-1-1"]),
        crowded: names(["2-1"]),
    };
    assert_eq!(tidied, expected);
    let kept = ["1-0-0", "1-large-0a", "2-0-0", "2-large-0a"];
    assert_eq!(left(&directory), kept);
}

/// Of the guests that run the one that was given nothing the longest goes first, with the large
/// frames it alone was given.
#[test]
fn guests_that_run_hold_no_more_than_all_may() {
    let directory = holding(
        "guests_that_run_hold_no_more_than_all_may",
        &[
            ("1-0-0", 10, 1),
            ("1-1-0", 10, 2),
            ("1-2-0", 10, 3),
            ("1-large-0a", 100, 1),
            ("1-large-0b", 100, 1),
            ("1-large-0c", 100, 1),
        ],
    );
    let ours = BTreeMap::from([
        ("1-0".to_owned(), ours(true, &["1-large-0a", "1-large-0b"])),
        ("1-1".to_owned(), ours(true, &["1-large-0b"])),
        ("1-2".to_owned(), ours(true, &["1-large-0b", "1-large-0c"])),
    ]);
    let tidied = tidy(&directory.0, &BTreeSet::new(), ours);
    assert_eq!(tidied.left, 220 << 20);
    assert_eq!(tidied.crowded, names(["1-0"]));
    let kept = ["1-1-0", "1-2-0", "1-large-0b", "1-large-0c"];
    assert_eq!(left(&directory), kept);
}

/// A run that ended by a fault and has no report yet keeps all it holds.
#[test]
fn what_a_run_left_waits_for_its_report() {
    let directory = holding("what_a_run_left_waits_for_its_report", &[("1-0-0", 1, 1)]);
    std::fs::write(directory.0.join("1.json"), b"{}").expect("a file");
    tidy(&directory.0, &BTreeSet::new(), BTreeMap::new());
    assert_eq!(left(&directory), ["1-0-0"]);
    std::fs::remove_file(directory.0.join("1.json")).expect("it is there");
    tidy(&directory.0, &BTreeSet::new(), BTreeMap::new());
    assert!(left(&directory).is_empty());
}
