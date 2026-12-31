use be_block_commit::Unanswered;

use super::fleet::{Step::*, *};

/// A device kept an edit the server never answered and merged it. Then the server got the edit after
/// all, as every replica passed over. A device that was away since merges on what the order held,
/// the copy among it: the edit counts once.
#[test]
fn a_copy_that_comes_after_its_edit_was_merged_counts_in_no_later_merge() {
    for trimmed in [false, true] {
        let mut fleet = Fleet::new(DEVICES);
        let mut edits = Edits::default();
        edits.take(&mut fleet, &[Add(2), Settle, Tell(0, Told::Seal), Settle]);
        edits.take(&mut fleet, &[Away(1, true), Settle]);
        let by = 16_i64.pow(edits.made);
        edits.made += 1;
        let edit = Unanswered {
            run: fleet.first_run(),
            origin: 7,
            through: 1,
        };
        fleet.tell(1, Told::KeepUnanswered(by, edit));
        fleet.settle();
        edits.take(&mut fleet, &[Away(1, false), Tell(1, Told::Drain), Settle]);
        fleet.tell(0, Told::SendLate(by, edit));
        fleet.settle();
        edits.take(&mut fleet, &[Add(0), Settle]);
        let held = fleet.journal(1).entries;
        assert!(
            held.iter().any(|entry| entry.origin == edit.origin),
            "the order holds the copy"
        );

        edits.take(&mut fleet, &[Away(1, true), Add(1), Settle, Add(0), Settle]);
        if trimmed {
            edits.take(&mut fleet, &[Tell(0, Told::Seal), Settle, Add(0), Settle]);
        }
        edits.take(&mut fleet, &[Away(1, false), Settle]);
        if let Err(why) = edits.end(&mut fleet) {
            panic!("trimmed {trimmed}:\n{why}");
        }
        assert_eq!(fleet.set_aside(), 0, "trimmed {trimmed}");
    }
}
