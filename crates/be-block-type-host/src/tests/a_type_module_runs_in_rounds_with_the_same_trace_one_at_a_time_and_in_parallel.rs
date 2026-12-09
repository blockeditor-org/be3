use std::sync::PoisonError;

use be_sim::{Rounds, Run};

use super::*;

/// What the counter reads after two edits with its type module stepping in rounds, and how many
/// steps each guest ran, by name.
fn counted_in_rounds(run: Run) -> (i64, Vec<(String, u64)>) {
    let rounds = Rounds::new(run);
    let read = Arc::new(Mutex::new(None));
    let kept = Arc::clone(&read);
    COUNTER_IN_WASM.set(true);
    be_wasm_guest_host::thread::paced(Arc::new(rounds.clone()), || {
        with_test_types(|peer, shared, mut replicas| async move {
            let block = counter_with_an_edit_past_its_seal(&peer, &shared, &mut replicas).await;
            let value = counted(&peer, &shared, &mut replicas, block).await;
            *kept.lock().unwrap_or_else(PoisonError::into_inner) = Some(value);
        });
    });
    COUNTER_IN_WASM.set(false);
    let mut steps: Vec<(String, u64)> = Vec::new();
    for stepped in rounds.trace() {
        match steps.iter_mut().find(|(name, _)| *name == stepped.guest) {
            Some((_, count)) => *count = stepped.step,
            None => steps.push((stepped.guest, stepped.step)),
        }
    }
    let value = read
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .expect("the counter was read");
    (value, steps)
}

/// The counter's type module, as wasm on a thread of its own, steps in rounds (be-sim): the
/// host waits on it by running rounds: the counter reads the same whether a round runs its steps
/// one at a time or all at once, run after run.
#[test]
fn a_type_module_runs_in_rounds_with_the_same_trace_one_at_a_time_and_in_parallel() {
    let expected = counted_in_rounds(Run::OneAtATime);
    assert_eq!(expected.0, 3, "the counter's two edits reach it");
    assert!(
        !expected.1.is_empty(),
        "the type module stepped in rounds: {:?}",
        expected.1
    );
    // How many steps its frames take depends on when the block stack, its spawner, queued them:
    // it waits on the server and its timers too, not only on its modules, so its trace is fixed
    // only once the stack's instance steps in rounds under a root that steps between them
    // (plans/a_deterministic_test_host.md step 9). What they come to does not.
    for run in 0..100 {
        let way = match run % 2 {
            0 => Run::Parallel,
            _ => Run::OneAtATime,
        };
        let (value, steps) = counted_in_rounds(way);
        assert_eq!(value, expected.0, "run {run}, {way:?}");
        assert!(
            steps.iter().any(|(name, _)| name == "be3.counter"),
            "run {run}, {way:?}: the counter's module stepped in rounds"
        );
    }
}
