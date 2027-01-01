use super::*;

const SEEDS: u64 = 4;

/// Notes are worked on, added and taken out over three branches of one checkout, while another
/// checkout saves to one of them, what is typed meets a move to another branch, and the device
/// stops amid one. Whatever is done on a branch, the others read as they were left when they are
/// shown again, or without changes as their newest version does.
#[test]
fn a_branch_reads_as_it_was_left_whatever_was_done_on_the_others() {
    for seed in 0..SEEDS {
        walk::branches::Walk::start(seed).go();
    }
}
