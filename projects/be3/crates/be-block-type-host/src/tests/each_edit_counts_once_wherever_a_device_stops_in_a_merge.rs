use super::fleet::{
    Carries::{Everything, Next},
    Step::*,
    Told::{Head, Seal},
    *,
};

/// A device that comes back with a merge to make has sent its part and heard the answers after
/// this many writes; one in six of them stops it at several steps of that, and the
/// seeded runs at the rest.
const WRITES: u64 = 38;

/// A device comes back with edits of its own while the block's head moved, and its process stops
/// after each number of the writes that take its merge to the server, or of those that answer
/// it, the head having moved once more: started again, it counts each edit once, as every
/// other device and the server do.
#[test]
fn each_edit_counts_once_wherever_a_device_stops_in_a_merge() {
    // The head moved beside the session.
    let head_moved = [
        Add(1), Settle, Away(1, true), Add(1), Settle, Tell(1, Seal), Settle, PublishElsewhere,
    ];
    // And another device's merge of it landed, so the seal this one made offline is refused.
    let merge_landed = [
        Add(1), Settle, Away(1, true), Add(1), Settle, Tell(1, Seal), Settle, Add(0), Settle,
        PublishElsewhere, Tell(0, Head), Settle, Add(2), Settle,
    ];
    for before in [&head_moved[..], &merge_landed[..]] {
        for (writes, up) in (0..WRITES)
            .step_by(6)
            .flat_map(|writes| [(writes, true), (writes, false)])
        {
            let carries = match up {
                true => Carries(1, Next(writes), Everything),
                false => Carries(1, Everything, Next(writes)),
            };
            let mut steps = before.to_vec();
            steps.extend([carries, Away(1, false), Settle, PublishElsewhere, Settle]);
            steps.extend([Stop(1), Start(1), Settle, Add(1), Settle]);
            if let Err(why) = run(&steps) {
                panic!("stopped after {writes} writes, {steps:?}:\n{why}");
            }
        }
    }
}
