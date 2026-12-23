use std::time::Duration;

use super::fleet::{
    Carries::{Everything, Next},
    Step::*,
    *,
};

/// How many of the holder's writes to the server go before the rest wait, over its merge.
const WRITES: u64 = 16;

/// Long enough for what a replica holds unsealed to come due.
const DUE: Duration = Duration::from_secs(120);

/// The holder merges what another device wrote to the block's head, and an edit is numbered
/// while that is on its way: the merge starts a run and lacks the edit, which is of the run
/// before. The device that made the edit seals it without having heard the merge. The edit counts
/// once in what comes of the two, though no commit both hold has it.
#[test]
fn an_edit_numbered_as_a_merge_landed_without_it_counts_once() {
    let (mut short, mut failed) = (0, Vec::new());
    for writes in 0..WRITES {
        for (then, last) in [
            ("the holder stops", vec![Stop(0)]),
            ("the holder goes on", vec![Add(0), Settle, Wait(DUE)]),
        ] {
            let mut fleet = Fleet::new(DEVICES);
            let mut edits = Edits::default();
            edits.take(
                &mut fleet,
                &[
                    Tell(0, Told::Claim),
                    Settle,
                    Add(0),
                    Settle,
                    Away(2, true),
                    PublishElsewhere,
                    Carries(0, Next(writes), Everything),
                    Tell(0, Told::Head),
                    Settle,
                    Tell(0, Told::Seal),
                    Settle,
                    Add(1),
                    Settle,
                    Away(1, true),
                    Settle,
                    Tell(1, Told::Seal),
                    Settle,
                ],
            );
            let past = |fleet: &Fleet| fleet.devices[0].shown.lock().unwrap().past_a_merge;
            let before = past(&fleet);
            edits.take(&mut fleet, &[Carries(0, Everything, Everything), Settle]);
            let landed = before == 0 && past(&fleet) > 0;
            short += usize::from(landed);
            edits.take(&mut fleet, &last);
            if let Err(why) = edits.end(&mut fleet) {
                failed.push(format!("after {writes} writes, {then}:\n{why}"));
            }
        }
    }
    assert!(short > 0, "no merge landed without the edit");
    assert!(failed.is_empty(), "{}", failed.join("\n\n"));
}
