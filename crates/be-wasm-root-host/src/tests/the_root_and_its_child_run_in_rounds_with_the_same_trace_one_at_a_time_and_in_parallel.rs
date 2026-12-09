use be_sim::{Rounds, Run};

use super::*;

/// What a root and its child show over a run of frames in rounds, and how many steps each guest
/// ran, by name.
fn frames_in_rounds(run: Run) -> (Vec<Vec<LayerId>>, Vec<(String, u64)>) {
    let rounds = Rounds::new(run);
    let shown_frames = be_wasm_guest_host::thread::paced(Arc::new(rounds.clone()), || {
        let _driving = rounds.drive();
        let mut root = root();
        (1..=12)
            .map(|time| shown(&step(&mut root, time)))
            .collect::<Vec<_>>()
    });
    let mut steps: Vec<(String, u64)> = Vec::new();
    for stepped in rounds.trace() {
        match steps.iter_mut().find(|(name, _)| *name == stepped.guest) {
            Some((_, count)) => *count = stepped.step,
            None => steps.push((stepped.guest, stepped.step)),
        }
    }
    (shown_frames, steps)
}

/// The root runs inline, as be-host runs it, and the child it spawns steps in rounds
/// (be-sim): its frames show the same layers, and the child runs the same steps, whether a
/// round runs its steps one at a time or all at once, run after run.
#[test]
fn the_root_and_its_child_run_in_rounds_with_the_same_trace_one_at_a_time_and_in_parallel() {
    let expected = frames_in_rounds(Run::OneAtATime);
    assert!(
        expected
            .0
            .iter()
            .all(|layers| layers == &[ROOT_LAYER, CHILD_LAYER]),
        "each frame waited for its child in rounds and shows it: {:?}",
        expected.0
    );
    assert!(!expected.1.is_empty(), "the child stepped in rounds");
    for run in 0..100 {
        let way = match run % 2 {
            0 => Run::Parallel,
            _ => Run::OneAtATime,
        };
        assert_eq!(frames_in_rounds(way), expected, "run {run}, {way:?}");
    }
}
