use be_block_commit::Unanswered;
use be_sdk_type_guest::wire::{BaseState, Submitted};

use super::fleet::{Step::*, *};

/// A device kept an edit the server never answered, which the order took, and a seal trimmed it.
/// Where the device had made another commit before, the edit is merged by itself into what a merge
/// starts from. Where the order heard from more origins since than a seal names, nothing tells what
/// that is: what the device kept is set aside. Nothing counts twice.
#[test]
fn edits_never_answered_are_set_aside_where_no_base_can_be_told() {
    for beside_another in [true, false] {
        let mut fleet = Fleet::new(DEVICES);
        let mut edits = Edits::default();
        edits.take(&mut fleet, &[Add(2), Settle, Tell(0, Told::Seal), Settle]);
        edits.take(&mut fleet, &[Away(1, true), Settle]);
        if beside_another {
            edits.may_be_gone.push(edits.made);
            edits.take(&mut fleet, &[Keep(1), Settle]);
        }
        let by = 16_i64.pow(edits.made);
        edits.take(&mut fleet, &[Add(2), Settle]);
        let journal = fleet.journal(0);
        let entry = journal.entries.last().expect("the order holds the edit");
        let sent = Submitted::decode(&entry.payload).expect("the entry decodes");
        let kept = Unanswered {
            run: journal.run,
            origin: entry.origin,
            through: sent.through,
        };
        if !beside_another {
            for origin in 0..BaseState::KEPT_ORIGINS as u64 {
                let other = Unanswered {
                    origin: 1000 + origin,
                    through: 1,
                    ..kept
                };
                fleet.tell(0, Told::SendLate(0, other));
                fleet.settle();
            }
        }
        edits.take(&mut fleet, &[Tell(0, Told::Seal), Settle]);
        assert!(
            fleet.journal(0).entries.is_empty(),
            "a seal trims the order"
        );
        fleet.tell(1, Told::KeepUnanswered(by, kept));
        fleet.settle();
        edits.take(&mut fleet, &[Away(1, false), Tell(1, Told::Drain), Settle]);
        if let Err(why) = edits.end(&mut fleet) {
            panic!("beside another {beside_another}:\n{why}");
        }
        let kept = usize::from(!beside_another);
        assert_eq!(fleet.set_aside(), kept, "beside another {beside_another}");
    }
}
