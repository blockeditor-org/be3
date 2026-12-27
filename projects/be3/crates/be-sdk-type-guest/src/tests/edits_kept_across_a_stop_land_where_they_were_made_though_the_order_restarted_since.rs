use super::*;

/// A device types an edit the server never takes, and stops. Meanwhile the session restarts
/// from its saved content elsewhere, which counts positions anew. Opened again, the device is
/// given the edit it kept, which lands where it was made. One made in text no commit it can read
/// holds names nothing any more: it is dropped, and its editor is told it was not sent.
#[test]
fn edits_kept_across_a_stop_land_where_they_were_made_though_the_order_restarted_since() {
    for in_unsaved in [false, true] {
        crate::replica::RESTART_LIMIT.with(|limit| limit.set(8));
        let mut sim = Sim::<ProseContent>::new(2, prose_with_undo_module);
        sim.publish_elsewhere(&prose_of("start\n"));
        sim.open(0);
        sim.open(1);
        sim.attach(0, 1, true);
        sim.attach(1, 1, true);
        if in_unsaved {
            sim.type_at(0, 1, 5, " unsaved");
            sim.settle();
        }

        sim.stalled_submits = true;
        let (at, after) = match in_unsaved {
            true => ("start uns".len(), "start unsaved\n"),
            false => ("start".len(), "start kept\n"),
        };
        sim.type_at(1, 1, at, " kept");
        sim.settle();
        let kept = sim.sent_from(1, 1).last().cloned().expect("it typed");
        let made_on = sim.devices[1].status.positions;
        sim.held.clear();
        sim.stalled_submits = false;
        sim.crash(1);

        for round in 0..20 {
            sim.type_at(0, 1, 0, &format!("scratch {round} "));
            let typed = sim.typed(0, 1).find("start").unwrap();
            sim.erase(0, 1, 0..typed);
        }
        sim.settle();
        sim.advance(crate::QUIET_INTERVAL);
        sim.settle();
        assert!(
            sim.devices[0].status.positions.restarts > made_on.restarts,
            "the session restarted while the device was away"
        );

        sim.kept_opening = Some((made_on, 1));
        sim.open(1);
        sim.given_again = vec![(1, kept)];
        sim.attach(1, 1, true);
        sim.follow_lacking(1, 1);
        assert_eq!(prose(&sim.content(1)), after);
        assert_eq!(prose(&sim.content(0)), after);
        assert_eq!(sim.lacking(1, 1), usize::from(in_unsaved));
        let told = sim
            .errors
            .iter()
            .any(|(device, error)| *device == 1 && error == crate::replica::STALE_EDIT);
        assert_eq!(told, in_unsaved, "{:?}", sim.errors);
    }
}
