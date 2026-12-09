use be_sim::{Rounds, Run, Schedule};

use super::*;

/// What a root shows over a run of frames under `sim`, and the rounds' whole trace.
fn frames_in_rounds(
    start: fn() -> Root,
    run: Run,
    schedule: Schedule,
) -> (Vec<Vec<LayerId>>, Vec<be_sim::Stepped>) {
    let rounds = Rounds::scheduled(run, schedule);
    let mut root = start().paced(Arc::new(rounds.clone()));
    let shown_frames = (1..=12)
        .map(|time| shown(&step(&mut root, time)))
        .collect::<Vec<_>>();
    (shown_frames, rounds.trace())
}

/// Under `sim` the root runs inline and steps between the rounds its instances step in
/// (be-sim): its frames show the same layers, run after run, whether a round runs its steps one
/// at a time or all at once; and the same frames under every seed, which only moves when its
/// instances' steps run.
#[test]
fn the_root_and_its_child_run_in_rounds_with_the_same_trace_one_at_a_time_and_in_parallel() {
    for start in [root_unpaced as fn() -> Root, embedding_unpaced] {
        let (frames, trace) = frames_in_rounds(start, Run::OneAtATime, Schedule::Canonical);
        assert!(!trace.is_empty(), "its instances stepped in rounds");
        for run in 0..40 {
            let way = match run % 2 {
                0 => Run::Parallel,
                _ => Run::OneAtATime,
            };
            assert_eq!(
                frames_in_rounds(start, way, Schedule::Canonical),
                (frames.clone(), trace.clone()),
                "run {run}, {way:?}"
            );
        }
        for seed in 1..=6 {
            let seeded = frames_in_rounds(start, Run::Parallel, Schedule::Seeded(seed));
            assert_eq!(seeded.0, frames, "seed {seed} shows the same frames");
            assert_eq!(
                seeded,
                frames_in_rounds(start, Run::OneAtATime, Schedule::Seeded(seed)),
                "seed {seed} gives the same trace one at a time and in parallel"
            );
        }
    }
}
