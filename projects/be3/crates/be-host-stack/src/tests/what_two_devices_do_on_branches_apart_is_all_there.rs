use super::*;

const SEEDS: u64 = 6;

/// Two devices apart each type, move to another branch or make one in the same checkout, and
/// meet. All that was typed is on some branch, and a branch neither showed reads as it was left.
#[test]
fn what_two_devices_do_on_branches_apart_is_all_there() {
    for seed in 0..SEEDS {
        walk::branches::Walk::start(seed).goes_apart();
    }
}
