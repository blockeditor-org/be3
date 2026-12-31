use be_block_commit::Unanswered;

use super::fleet::{Step::*, *};

/// A device kept an edit the server never answered and merges it. The server gets the edit after
/// all as that is on its way, or once it is done: every replica passes it over. So does a device
/// that was away since and merges on what the order held, the copy among it.
#[test]
fn a_copy_that_comes_after_its_edit_was_merged_counts_in_no_later_merge() {
    for trimmed in [false, true] {
        for carried in (0..40).step_by(3).chain([u64::MAX]) {
            let told = format!("trimmed {trimmed}, after {carried} writes");
            let mut fleet = Fleet::new(DEVICES);
            let mut edits = Edits::default();
            edits.take(
                &mut fleet,
                &[Add(2), Settle, Tell(0, Told::Seal), Settle, Away(1, true)],
            );
            fleet.settle();
            let by = 16_i64.pow(edits.made);
            edits.made += 1;
            let edit = Unanswered {
                run: fleet.first_run(),
                origin: 7,
                through: 1,
            };
            fleet.tell(1, Told::KeepUnanswered(by, edit));
            fleet.settle();
            let everything = super::fleet::Carries::Everything;
            let up = super::fleet::Carries::Next(carried);
            edits.take(
                &mut fleet,
                &[
                    Carries(1, up, everything),
                    Away(1, false),
                    Tell(1, Told::Drain),
                    Settle,
                ],
            );
            round(&mut fleet);
            if carried == u64::MAX {
                assert_eq!(fleet.journal(0).run.number, 1, "the merge landed");
            }
            fleet.tell(0, Told::SendLate(by, edit));
            fleet.settle();
            // Nobody seals the copy yet.
            let steps = [Carries(1, everything, everything), Add(0), Settle];
            edits.take(&mut fleet, &steps);
            edits.take(
                &mut fleet,
                &[
                    Away(1, true),
                    Add(1),
                    Tell(1, Told::Seal),
                    Settle,
                    Add(0),
                    Settle,
                ],
            );
            if trimmed {
                edits.take(&mut fleet, &[Tell(0, Told::Seal), Settle, Add(0), Settle]);
            }
            edits.take(&mut fleet, &[Away(1, false), Settle]);
            if let Err(why) = edits.end(&mut fleet) {
                panic!("{told}:\n{why}");
            }
            assert_eq!(fleet.set_aside(), 0, "{told}");
        }
    }
}
