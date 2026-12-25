use super::fleet::{Step::*, *};

/// Two devices seal one run of the order from an older commit than the newest both hold: what
/// both sealed counts once in their merge, and so does an edit that only the newer commit holds.
/// So it does when a device stops with its seal waiting to be sent: what a merge of the seal
/// needs is kept until the server took it.
#[test]
fn each_edit_counts_once_where_two_seals_of_one_run_meet() {
    let mut failed = Vec::new();
    for (what, steps) in TWO_SEALS {
        for stops in [None, Some(0), Some(1), Some(2)] {
            let mut steps = steps.to_vec();
            steps.extend(stops.map(Stop));
            if let Err(why) = run(&steps) {
                failed.push(format!("{what}, stopping {stops:?}:\n{why}"));
            }
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n\n"));
}
