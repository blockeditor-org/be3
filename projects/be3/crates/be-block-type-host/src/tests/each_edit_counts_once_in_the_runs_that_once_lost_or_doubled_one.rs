use super::fleet::{
    Carries::Next,
    Step::*,
    Told::{Head, Seal},
    *,
};

/// Short runs that each lost an edit or counted one twice before a merge was a seal
/// (projects/be3/decisions/a_merge_is_a_seal.md): what each asks is hard to come by in a seeded
/// run.
#[test]
fn each_edit_counts_once_in_the_runs_that_once_lost_or_doubled_one() {
    let runs: [(&str, &[Step]); 8] = [
        (
            "a device away before and after another's merge",
            &[
                Away(1, true),
                Settle,
                Add(1),
                Away(1, false),
                Settle,
                Add(1),
                Settle,
                Add(2),
                Away(1, true),
            ],
        ),
        (
            "the holder stops and two devices away come back in turn",
            &[
                Add(2),
                Stop(0),
                Away(1, true),
                Away(2, true),
                Settle,
                Away(1, false),
                Add(2),
                Settle,
                Away(1, true),
                Away(2, false),
                Settle,
            ],
        ),
        (
            "an answer lost, then the holder stops with its seal on its way",
            &[
                Add(1),
                Carries(1, Next(2), Next(3)),
                Settle,
                Keep(1),
                Tell(0, Seal),
                Stop(0),
                Away(1, true),
                Settle,
                Tell(2, Seal),
                Add(2),
                Settle,
            ],
        ),
        (
            "the lease passes on and back",
            &[
                Add(2),
                Settle,
                Away(0, true),
                Add(2),
                Away(1, true),
                Settle,
                Away(1, false),
                Settle,
                Add(2),
                Settle,
            ],
        ),
        (
            "heads written elsewhere on both sides of a merge",
            &[
                Add(1),
                Settle,
                Away(1, true),
                PublishElsewhere,
                Away(1, false),
                Settle,
                Add(2),
                PublishElsewhere,
                PublishElsewhere,
            ],
        ),
        (
            "a head written elsewhere as a merge is on its way",
            &[
                PublishElsewhere,
                Add(0),
                Settle,
                Away(2, true),
                Settle,
                Add(2),
                Away(2, false),
                Settle,
                Add(2),
                PublishElsewhere,
            ],
        ),
        (
            "a commit kept on the head a replica shows",
            &[
                PublishElsewhere,
                Tell(0, Head),
                Settle,
                Away(2, true),
                Keep(2),
                PublishElsewhere,
                PublishElsewhere,
            ],
        ),
        (
            "a rejoin as heads move with nothing typed",
            &[
                Keep(2),
                PublishElsewhere,
                Settle,
                Away(2, true),
                Settle,
                Away(2, false),
                Settle,
                PublishElsewhere,
                PublishElsewhere,
                Add(2),
            ],
        ),
    ];
    for (what, steps) in runs {
        if let Err(why) = run(steps) {
            panic!("{what}:\n{why}");
        }
    }
}
