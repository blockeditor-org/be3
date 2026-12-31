use be_block_commit::Unanswered;
use be_sdk_type_guest::wire::Submitted;

use super::fleet::{Step::*, *};

/// A device kept an edit the server never answered, which the order took and a seal trimmed. Two
/// commits were saved beside the session since, within a minute, so the server keeps the second
/// alone, and nothing it has says that goes on from the seal.
#[test]
fn an_edit_the_order_took_counts_once_though_what_was_saved_on_it_is_thinned() {
    let mut fleet = Fleet::new(DEVICES);
    let mut edits = Edits::default();
    let seal = [Tell(0, Told::Seal), Settle];
    edits.take(&mut fleet, &[Add(2), Settle]);
    edits.take(&mut fleet, &seal);
    edits.take(&mut fleet, &[Away(1, true), Settle]);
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
    edits.take(&mut fleet, &seal);
    for device in [0, 2] {
        edits.take(&mut fleet, &[Away(device, true), Settle]);
    }
    for _ in 0..2 {
        edits.made += 1;
        assert!(fleet.publish_elsewhere(16_i64.pow(edits.made - 1)));
    }
    fleet.tell(1, Told::KeepUnanswered(by, kept));
    fleet.settle();
    edits.take(&mut fleet, &[Away(1, false), Tell(1, Told::Drain), Settle]);
    round(&mut fleet);
    for device in [0, 2] {
        edits.take(&mut fleet, &[Away(device, false), Settle]);
    }
    if let Err(why) = edits.end(&mut fleet) {
        panic!("{why}");
    }
    assert_eq!(fleet.set_aside(), 0);
}
