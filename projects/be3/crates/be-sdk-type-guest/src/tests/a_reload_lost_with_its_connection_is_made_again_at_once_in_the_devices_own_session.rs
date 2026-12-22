use super::*;

/// The holder's merge with a newer head is on its way as its reload when the connection goes.
/// The device goes over to a session of its own, and what the merge brings in shows without
/// waiting for a timer, whichever the replica hears first, that session or that the reload never
/// reached the other.
#[test]
fn a_reload_lost_with_its_connection_is_made_again_at_once_in_the_devices_own_session() {
    for lease_first in [true, false] {
        let mut sim = Sim::<ProseContent>::new(1, prose_module);
        sim.open(0);
        sim.attach(0, 1, true);
        sim.type_at(0, 1, 0, "one\ntwo\nthree");
        sim.advance(crate::QUIET_INTERVAL);
        sim.stalled_submits = true;
        sim.publish_elsewhere(&prose_of("one\ntwo\nTHREE"));
        let lost = std::mem::take(&mut sim.held);
        assert_eq!(lost.len(), 1, "the merge's reload is on its way");

        sim.stalled_submits = false;
        sim.offline_submits = true;
        if lease_first {
            sim.lease_changed(None);
            sim.settle();
        }
        for (device, call) in lost {
            if let Call::Submit { reply, .. } = call {
                let failed =
                    be_sdk_type_api::host::Submitted::Failed("the connection is gone".into());
                sim.to(device, |host| reply.send(host, &failed));
            }
        }
        sim.settle();
        if !lease_first {
            sim.lease_changed(None);
            sim.settle();
        }
        assert_eq!(
            prose(&sim.content(0)),
            "one\ntwo\nTHREE",
            "the lease heard first: {lease_first}"
        );
        sim.type_at(0, 1, 0, "A");
        sim.settle();
        assert_eq!(prose(&sim.content(0)), "Aone\ntwo\nTHREE");
    }
}
