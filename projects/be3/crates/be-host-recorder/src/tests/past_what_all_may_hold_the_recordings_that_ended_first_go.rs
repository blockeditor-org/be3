use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    time::{Duration, SystemTime},
};

use super::*;
use crate::logs::{Tidied, found, tidy};

/// One nobody names goes in any case, one of a guest that runs in none. A large frame goes with the
/// last recording of its run.
#[test]
fn past_what_all_may_hold_the_recordings_that_ended_first_go() {
    let directory = Directory::new("past_what_all_may_hold_the_recordings_that_ended_first_go");
    let start = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
    let named = ["1-0-0", "1-1-0", "1-1-1", "2-0-0", "2-1-0"];
    for (ended, name) in named.iter().chain(&["1-2-0"]).enumerate() {
        let file = File::create(directory.0.join(name)).expect("a file");
        file.set_len(80 << 20).expect("it holds nothing yet");
        // The guest that runs wrote its last first.
        let after = Duration::from_secs(10 - ended as u64);
        file.set_modified(start + after).expect("it has a time");
    }
    let ours = BTreeMap::from([
        ("2-0".to_owned(), (true, 0)),
        ("2-1".to_owned(), (false, 0)),
    ]);
    let kept: BTreeSet<String> = named[..3].iter().map(|name| (*name).to_owned()).collect();
    for large in ["1-large-0a", "2-large-0a", "3-large-0a"] {
        std::fs::write(directory.0.join(large), b"0123456789").expect("a file");
    }
    let mut kept = kept;
    kept.insert("1-large-0a".to_owned());
    let tidied = tidy(&directory.0, &kept, 2, &ours);
    let lost = ["1-1-0", "1-1-1"].map(str::to_owned).into();
    let left = (160 << 20) + 20;
    assert_eq!(tidied, Tidied { left, lost });
    let left = found(&directory.0).into_iter();
    let left: Vec<String> = left.map(|file| file.name.file()).collect();
    assert_eq!(left, ["1-0-0", "2-0-0"]);
    assert!(directory.0.join("1-large-0a").exists());
    assert!(!directory.0.join("3-large-0a").exists(), "nobody names it");
}
