use super::*;

/// Undo steps name text by positions, which no commit holds: a replica opened again on the order
/// they were made in, with its session state, goes on with them, and one that lacks it, or is
/// about to start the order over, forgets them rather than edit other text.
#[test]
fn undo_steps_name_no_text_of_a_replica_opened_without_its_session_state() {
    for (keeps_journal, starts_over) in [(true, false), (false, false), (true, true)] {
        let mut sim = Sim::<ProseContent>::new(1, prose_with_undo_module);
        sim.publish_elsewhere(&prose_of("one two three"));
        sim.open(0);
        sim.attach(0, 1, true);
        sim.type_at(0, 1, 0, "zero ");
        sim.settle();
        sim.break_step(0, 1);
        sim.erase(0, 1, 9..13);
        sim.settle();
        sim.advance(crate::QUIET_INTERVAL);
        assert_eq!(prose(&sim.head_content()), "zero one three");

        if !keeps_journal {
            sim.journal = None;
        }
        if starts_over {
            // What no seal holds is lost with the journal.
            sim.type_at(0, 1, 0, "lost ");
            sim.settle();
            sim.journal_tag = SessionTag([9; 32]);
        }
        sim.reopen(0);
        let goes_on = keeps_journal && !starts_over;
        let case = format!("journal {keeps_journal}, starts over {starts_over}");
        assert_eq!(sim.change(0, Change::Undo), goes_on, "{case}");
        sim.settle();
        let undone = if goes_on {
            "zero one two three"
        } else {
            "zero one three"
        };
        assert_eq!(prose(&sim.content(0)), undone, "{case}");
        assert_eq!(sim.change(0, Change::Redo), goes_on, "{case}");
        sim.settle();
        assert_eq!(prose(&sim.content(0)), "zero one three", "{case}");
    }
}
