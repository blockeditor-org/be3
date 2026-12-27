use super::*;
use std::cell::Cell;

mod a_text_is_changed_between_characters;
mod random_lists_are_made_each_other_with_the_fewest_changes;
mod what_differs_is_found_in_steps_in_proportion_to_the_lengths;

thread_local! {
    static STEPS: Cell<u64> = const { Cell::new(0) };
}

/// Counts what `similar` goes through: for Hunt's each pair of places alike. Myers' may go
/// through each item with each other, so it is only for lists compared whole.
pub(super) fn taken(algorithm: Algorithm, old: &[usize], new: &[usize]) {
    if algorithm == Algorithm::Myers {
        assert!(old.len().max(new.len()) <= COMPARED_WHOLE);
        return;
    }
    let mut held: HashMap<usize, u64> = HashMap::new();
    for item in old {
        *held.entry(*item).or_default() += 1;
    }
    let pairs = new.iter().map(|item| held.get(item).unwrap_or(&0));
    let pairs: u64 = pairs.sum();
    STEPS.with(|steps| steps.set(steps.get() + pairs));
}

fn steps(run: impl FnOnce()) -> u64 {
    let before = STEPS.with(Cell::get);
    run();
    STEPS.with(Cell::get) - before
}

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
