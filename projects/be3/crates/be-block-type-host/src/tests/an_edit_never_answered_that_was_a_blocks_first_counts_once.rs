use be_block_commit::Unanswered;

use super::fleet::{Carries, DEVICES, Edits, Fleet, Step::*, Told, bring_back, round, times};

/// A device typed into a block nobody wrote yet, and the server never answered: the commit that
/// keeps the edit goes on from none. It is merged with the first head another device made, and
/// the connection stops there, wherever it does. The order takes the edit late, and a seal trims
/// it: the next merge starts from a commit that holds the edit, made of one with nothing before it.
#[test]
fn an_edit_never_answered_that_was_a_blocks_first_counts_once() {
    let mut merges = 0;
    for sent in (0..).step_by(2) {
        let mut fleet = Fleet::of(DEVICES, false);
        let mut edits = Edits::default();
        let kept = Unanswered {
            run: fleet.first_run(),
            origin: 777,
            through: 1,
        };
        edits.take(&mut fleet, &[Away(1, true), Settle, Add(0), Settle]);
        edits.take(&mut fleet, &[Tell(0, Told::Seal), Settle]);
        fleet.tell(1, Told::KeepUnanswered(16, kept));
        edits.made += 1;
        fleet.settle();
        fleet.carries(1, Carries::Next(sent), Carries::Everything);
        edits.take(&mut fleet, &[Away(1, false), Settle, Away(1, true), Settle]);
        let waiting = fleet.devices[1].shown.lock().unwrap().waiting;
        merges += usize::from(waiting == 2);

        fleet.tell(0, Told::SendLate(16, kept));
        fleet.settle();
        edits.take(&mut fleet, &[Tell(0, Told::Seal), Settle]);
        bring_back(&mut fleet);
        for _ in 0..4 {
            round(&mut fleet);
        }
        assert_eq!(
            times(fleet.on_the_server(), edits.made),
            vec![1; edits.made as usize],
            "{sent} messages sent: {}",
            fleet.statuses()
        );
        assert_eq!(fleet.set_aside(), 0, "{sent} messages sent");
        if waiting == 0 {
            break;
        }
    }
    assert!(merges > 0, "the connection never stopped as a merge waited");
}
