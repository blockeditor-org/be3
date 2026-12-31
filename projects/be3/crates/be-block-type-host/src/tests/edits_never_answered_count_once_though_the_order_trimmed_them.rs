use be_block_commit::Unanswered;
use be_sdk_type_guest::wire::Submitted;

use super::fleet::{Step::*, *};

/// A device kept two edits the server never answered, each sealed by itself. The order took
/// none, one or both of them, and a seal trimmed those it took, or it did not. What it had not
/// taken reaches it after all, before, while or after the commits are merged. Each counts once.
#[test]
fn edits_never_answered_count_once_though_the_order_trimmed_them() {
    let seal = [Tell(0, Told::Seal), Settle];
    for taken in 0..=2 {
        for trimmed in [false, true] {
            // How much of the device's network's traffic goes before the copies come: none with
            // the commits not merged, all with them merged.
            let ways = [(0, true)].into_iter().chain(
                (0..24)
                    .step_by(3)
                    .chain([u64::MAX])
                    .map(|carried| (carried, false)),
            );
            for (carried, past_the_seal) in ways {
                let told = format!(
                    "taken {taken}, trimmed {trimmed}, after {carried} writes, past the seal \
                     {past_the_seal}"
                );
                let mut fleet = Fleet::new(DEVICES);
                let mut edits = Edits::default();
                // The one the commits are made on holds the origin's earlier edits.
                edits.take(&mut fleet, &[Add(2), Settle]);
                edits.take(&mut fleet, &seal);
                let sent = |fleet: &Fleet| {
                    let journal = fleet.journal(0);
                    let entry = journal.entries.last().expect("the order holds the edit");
                    let sent = Submitted::decode(&entry.payload).expect("the entry decodes");
                    Unanswered {
                        run: journal.run,
                        origin: entry.origin,
                        through: sent.through,
                    }
                };
                edits.take(&mut fleet, &[Away(1, true), Settle]);
                let mut kept: Vec<(i64, Unanswered)> = Vec::new();
                for edit in 0..2 {
                    let by = 16_i64.pow(edits.made);
                    let next = match edit < taken {
                        true => {
                            edits.take(&mut fleet, &[Add(2), Settle]);
                            sent(&fleet)
                        }
                        false => {
                            edits.made += 1;
                            let last = kept.last().map(|(_, last)| *last);
                            last.map_or(
                                Unanswered {
                                    run: fleet.first_run(),
                                    origin: 7,
                                    through: 1,
                                },
                                |last| Unanswered {
                                    through: last.through + 1,
                                    ..last
                                },
                            )
                        }
                    };
                    kept.push((by, next));
                }
                edits.take(&mut fleet, &[Add(0), Settle]);
                if trimmed {
                    edits.take(&mut fleet, &seal);
                    let journal = fleet.journal(0);
                    assert!(journal.entries.is_empty(), "{told}: a seal trims the order");
                }
                // One the order takes after what the other device sealed is not in that.
                if past_the_seal {
                    for (by, edit) in &kept[taken..] {
                        fleet.tell(0, Told::SendLate(*by, *edit));
                        fleet.settle();
                    }
                    // Nobody is there to seal it.
                    edits.take(&mut fleet, &[Away(2, true), Settle, Away(0, true), Settle]);
                }
                for (by, edit) in &kept {
                    fleet.tell(1, Told::KeepUnanswered(*by, *edit));
                    fleet.settle();
                }

                edits.take(
                    &mut fleet,
                    &[
                        Carries(
                            1,
                            super::fleet::Carries::Next(carried),
                            super::fleet::Carries::Everything,
                        ),
                        Away(1, false),
                        Tell(1, Told::Drain),
                        Settle,
                    ],
                );
                for (by, edit) in kept[taken..].iter().filter(|_| !past_the_seal) {
                    fleet.tell(0, Told::SendLate(*by, *edit));
                    fleet.settle();
                }

                if let Err(why) = edits.end(&mut fleet) {
                    panic!("{told}:\n{why}");
                }
                assert_eq!(fleet.set_aside(), 0, "{told}");
            }
        }
    }
}
