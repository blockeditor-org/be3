use std::time::Duration;

use super::fleet::{
    Carries::{Everything, Next},
    Step::*,
    *,
};

/// How many of the holder's writes to the server go before the rest wait, over its seal.
const WRITES: u64 = 2;

/// How many of the server's writes reach the others from then on, over the restart: with the seal
/// after it, their journals start past both.
const HEARD: u64 = 12;

/// Long enough for what a replica holds unsealed to come due.
const DUE: Duration = Duration::from_secs(120);

/// How two devices come to seal the restart's run apart.
const ENDS: [(&str, &[Step]); 3] = [
    (
        "one edit each",
        &[
            Away(1, true),
            Settle,
            Add(1),
            Settle,
            Away(2, true),
            Settle,
            Add(2),
            Settle,
            Add(0),
            Settle,
            Wait(DUE),
        ],
    ),
    (
        "one commit each, beside its replica",
        &[
            Away(1, true),
            Settle,
            Keep(1),
            Settle,
            Away(2, true),
            Settle,
            Keep(2),
            Settle,
            Add(0),
            Settle,
            Wait(DUE),
        ],
    ),
    // The second of `TWO_SEALS`.
    (
        "seals through different numbers, each beside an edit kept apart",
        &[
            Away(0, true),
            Add(2),
            Settle,
            Away(1, true),
            Add(2),
            Settle,
            Keep(1),
            Away(2, true),
            Keep(1),
            Settle,
        ],
    ),
];

/// The holder's seal restarts the order, and an edit is numbered between the two: the commit the
/// restart names, which its run starts on, lacks the edit, which every replica carries onto it. Two
/// devices that hear no later seal seal the run apart, each with the edit, and it counts once in
/// what comes of the two.
#[test]
fn an_edit_numbered_between_a_seal_and_its_restart_counts_once() {
    let (mut short, mut failed) = (0, Vec::new());
    for (writes, heard) in (0..WRITES).flat_map(|up| (0..HEARD).map(move |down| (up, down))) {
        for (what, apart) in ENDS {
            let mut fleet = Fleet::new(DEVICES);
            let mut edits = Edits::default();
            edits.take(
                &mut fleet,
                &[
                    Tell(0, Told::Claim),
                    Settle,
                    Add(0),
                    Tell(0, Told::Grow),
                    Settle,
                    Carries(0, Next(writes), Everything),
                    Tell(0, Told::Seal),
                    Settle,
                    Add(1),
                    Settle,
                    Carries(1, Everything, Next(heard)),
                    Carries(2, Everything, Next(heard)),
                    Carries(0, Everything, Everything),
                    Settle,
                ],
            );
            short += usize::from(fleet.devices[1].shown.lock().unwrap().before_a_restart > 0);
            edits.take(&mut fleet, apart);
            if let Err(why) = edits.end(&mut fleet) {
                failed.push(format!(
                    "after {writes} writes and {heard} heard, {what}:\n{why}"
                ));
            }
        }
    }
    assert!(
        short > 0,
        "no edit was numbered between a seal and its restart"
    );
    assert!(failed.is_empty(), "{}", failed.join("\n\n"));
}
