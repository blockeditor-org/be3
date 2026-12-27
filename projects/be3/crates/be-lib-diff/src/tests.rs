use super::*;

mod a_text_is_changed_between_characters;
mod lists_however_different_are_made_each_other;
mod random_lists_are_made_each_other_with_the_fewest_changes;
mod two_lists_are_compared_in_steps_in_proportion_to_their_lengths;

/// `old` with each region as `new` has it.
fn made<T: Clone>(old: &[T], new: &[T], regions: &[Region]) -> Vec<T> {
    let mut made = Vec::new();
    let mut at = 0;
    for (a, b) in regions {
        made.extend_from_slice(&old[at..a.start]);
        made.extend_from_slice(&new[b.clone()]);
        at = a.end;
    }
    made.extend_from_slice(&old[at..]);
    made
}

/// Numbers below a bound, the same in each run.
fn random() -> impl FnMut(u64) -> u64 {
    let mut state = 7_u64;
    move |bound| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % bound
    }
}
