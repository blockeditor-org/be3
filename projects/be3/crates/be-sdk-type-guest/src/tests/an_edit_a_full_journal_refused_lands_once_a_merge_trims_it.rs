use super::*;

/// The server's journal is full while the holder's merge of a head written elsewhere fails, so
/// it refuses what is typed: the edit stays shown and lacking, kept on the device. The merge is
/// made again and trims the journal, and the edit goes again and is sealed.
#[test]
fn an_edit_a_full_journal_refused_lands_once_a_merge_trims_it() {
    let mut sim = Sim::<ProseContent>::new(1, prose_module);
    sim.open(0);
    sim.attach(0, 1, true);
    sim.type_at(0, 1, 0, "one\ntwo\nthree\nfour");
    sim.advance(crate::QUIET_INTERVAL);

    sim.type_at(0, 1, 0, "A");
    sim.settle();
    sim.fail_publishes = 1;
    sim.publish_elsewhere(&prose_of("one\ntwo\nTHREE\nfour"));
    sim.settle();
    let room = std::mem::replace(&mut sim.largest_submission, 0);
    sim.type_at(0, 1, 0, "B");
    sim.settle();
    assert_eq!(
        prose(&sim.content(0)),
        "BAone\ntwo\nthree\nfour",
        "still shown"
    );
    sim.follow_lacking(0, 1);
    sim.settle();
    assert_eq!(sim.lacking(0, 1), 1, "and told to be on this device alone");

    sim.largest_submission = room;
    sim.advance(crate::replica::RETRY_CEILING);
    sim.advance(crate::QUIET_INTERVAL);
    assert_eq!(prose(&sim.content(0)), "BAone\ntwo\nTHREE\nfour");
    assert_eq!(prose(&sim.head_content()), "BAone\ntwo\nTHREE\nfour");
    assert_eq!(sim.lacking(0, 1), 0);
}
