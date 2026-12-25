use std::panic::{AssertUnwindSafe, catch_unwind};

/// Bytes of 0 to 3 only insert, remove and move, and send nothing until the end, so each
/// client rebases a hundred or so waiting edits: about one such input in 120 moves something into
/// what is then removed under an edit that undoes the move.
#[test]
fn many_waiting_inserts_moves_and_removals_rebase_as_they_replay() {
    for seed in 1..=400u64 {
        let mut state = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let len = 400 + (next() % 400) as usize;
        let data: Vec<u8> = (0..len).map(|_| next() as u8 & 3).collect();
        if catch_unwind(AssertUnwindSafe(|| crate::fuzz::lists(&data))).is_err() {
            panic!("seed {seed} failed; input {data:?}");
        }
    }
}
