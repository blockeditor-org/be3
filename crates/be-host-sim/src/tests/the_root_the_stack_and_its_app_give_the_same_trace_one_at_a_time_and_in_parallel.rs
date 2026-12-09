use super::*;

/// Under the test host the root steps inline while the stack's instance and the triangle it
/// embeds step in rounds: whether a round runs its steps one at a time or all at once, the root
/// says what it says in the same frames and the rounds' whole trace is the same, the stack's
/// steps in it.
#[test]
fn the_root_the_stack_and_its_app_give_the_same_trace_one_at_a_time_and_in_parallel() {
    let trace = |run| {
        let (host, frames) = stack_started(Setup {
            run,
            ..Setup::default()
        });
        (frames, host.trace())
    };
    let (frames, one_at_a_time) = trace(Run::OneAtATime);
    assert!(
        one_at_a_time
            .iter()
            .any(|stepped| stepped.guest == be_sdk_root_testing::STACK_APP),
        "the stack's instance stepped in the rounds"
    );
    for _ in 0..3 {
        assert_eq!(
            trace(Run::Parallel),
            (frames, one_at_a_time.clone()),
            "in parallel, the same frames and trace"
        );
    }
}
