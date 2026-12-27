use super::*;

/// A device opens a block on the commit it has while its join is out, with no journal and so with
/// positions counted from that commit, and edits. The join answers the order's journal, whose
/// session state counts the same text otherwise, and may hold what another device typed since:
/// the edits given again land where they were made. So does one typed before the editor is
/// shown the replica opened again, and one the device kept as it stopped before it joined.
#[test]
fn edits_made_before_a_join_land_where_they_were_made() {
    for deletes in [true, false] {
        for typed_since in [true, false] {
            for stops in [true, false] {
                edited_before_a_join(deletes, typed_since, stops);
            }
        }
    }
}

fn edited_before_a_join(deletes: bool, typed_since: bool, stops: bool) {
    let case = format!("deletes {deletes}, typed since {typed_since}, stops {stops}");
    let mut sim = Sim::<ProseContent>::new(2, prose_with_undo_module);
    sim.publish_elsewhere(&prose_of("one two three four"));
    sim.open(0);
    sim.attach(0, 1, true);
    sim.type_at(0, 1, 0, "zero ");
    sim.settle();
    sim.break_step(0, 1);
    sim.erase(0, 1, 5..9);
    sim.settle();
    sim.advance(crate::QUIET_INTERVAL);
    assert_eq!(prose(&sim.head_content()), "zero two three four");

    let journal = sim.journal.take();
    assert!(journal.is_some(), "the order goes on from the seal");
    sim.keeps_edits = true;
    sim.stalled_from = Some(1);
    sim.open(1);
    sim.attach(1, 1, true);
    assert_eq!(sim.typed(1, 1), "zero two three four");
    match deletes {
        true => sim.erase(1, 1, 5..9),
        false => sim.type_at(1, 1, 9, "and "),
    }
    sim.settle();
    let made = match deletes {
        true => "zero three four",
        false => "zero two and three four",
    };
    assert_eq!(sim.typed(1, 1), made, "{case}");
    sim.held.clear();
    sim.stalled_from = None;
    sim.journal = journal;
    if typed_since {
        sim.type_at(0, 1, 0, "from ");
        sim.settle();
    }
    let edited = made.replace("zero ", "zero") + "!";
    let since = match typed_since {
        true => "from ",
        false => "",
    };
    match stops {
        true => {
            let made_on = sim.devices[1].status.positions;
            let kept = sim.devices[1].kept.clone();
            sim.crash(1);
            sim.kept_opening = Some((made_on, kept.len() as u64));
            sim.open(1);
            sim.given_again = kept;
            sim.attach(1, 1, true);
            sim.type_at(1, 1, sim.typed(1, 1).len(), "!");
            let at = since.len() + "zero".len();
            sim.erase(1, 1, at..at + 1);
        }
        false => {
            // The editor goes on typing on what it shows until it is shown the replica opened
            // again.
            sim.deafen(1, 1);
            sim.reopen(1);
            sim.type_at(1, 1, made.len(), "!");
            sim.erase(1, 1, 4..5);
            sim.settle();
            sim.hear(1, 1);
        }
    }
    sim.settle();
    let edited = format!("{since}{edited}");
    assert_eq!(prose(&sim.content(1)), edited, "{case}");
    assert_eq!(prose(&sim.content(0)), edited, "{case}");
    assert_eq!(sim.typed(1, 1), edited, "{case}");
    sim.advance(crate::QUIET_INTERVAL);
    assert_eq!(prose(&sim.head_content()), edited, "{case}");
    let told = (1, crate::replica::STALE_EDIT.to_owned());
    assert!(!sim.errors.contains(&told), "{case}");
}
