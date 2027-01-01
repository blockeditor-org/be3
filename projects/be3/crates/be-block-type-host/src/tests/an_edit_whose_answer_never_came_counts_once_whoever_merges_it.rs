use be_block_commit::Unanswered;
use be_sdk_type_guest::wire::Submitted;

use super::fleet::{Step::*, *};

/// A device sent an edit, was never answered, and publishes it in a commit that says so. The
/// server's order holds the edit or does not, with others about it: whoever holds the lease
/// merges the commit into the order, and each edit counts once.
#[test]
fn an_edit_whose_answer_never_came_counts_once_whoever_merges_it() {
    // What the order holds before the edit sent, and after it. Earlier edits of the device that
    // sent it are in the head already, as they are in what a device seals.
    let runs: [(&[Step], &[Step]); 4] = [
        (&[], &[]),
        (
            &[Add(1), Settle, Add(0), Settle],
            &[Add(1), Settle, Add(2), Settle],
        ),
        (
            &[Add(2), Settle, Tell(0, Told::Seal), Settle],
            &[Add(2), Settle, Add(0), Settle],
        ),
        (
            &[Add(2), Settle, Tell(0, Told::Seal), Settle, Add(0), Settle],
            &[Add(1), Settle],
        ),
    ];
    for (before, after) in runs {
        for (held, apart_too) in [(true, false), (true, true), (false, false), (false, true)] {
            let mut fleet = Fleet::new(DEVICES);
            let mut edits = Edits::default();
            edits.take(&mut fleet, before);
            let by = 16_i64.pow(edits.made);
            let unanswered = match held {
                true => {
                    edits.take(&mut fleet, &[Add(2), Settle]);
                    let journal = fleet.journal(0);
                    let entry = journal.entries.last().expect("the order holds the edit");
                    let sent = Submitted::decode(&entry.payload).expect("the entry decodes");
                    Unanswered {
                        run: journal.run,
                        origin: entry.origin,
                        through: sent.through,
                    }
                }
                false => {
                    edits.made += 1;
                    Unanswered {
                        run: fleet.first_run(),
                        origin: 7,
                        through: 1,
                    }
                }
            };
            edits.take(&mut fleet, after);
            // Another device's own commit waits to be merged with what was published.
            let apart = [Away(1, true), Settle, Keep(1), Settle];
            edits.take(&mut fleet, if apart_too { &apart } else { &[] });

            assert!(fleet.publish_unanswered(by, Some(unanswered)));

            if let Err(why) = edits.end(&mut fleet) {
                panic!("after {before:?}, held {held}, then {after:?}, apart {apart_too}:\n{why}");
            }
        }
    }
}
