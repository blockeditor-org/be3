use super::*;

/// The server refuses a peer's edit as its journal is full, and the holder's seal trims it. The
/// peer hears of the seal before the refusal: no later seal is to come, so the edit goes again
/// as the refusal is heard.
#[test]
fn an_edit_a_full_journal_refused_lands_though_the_refusal_came_after_the_seal() {
    let mut sim = Sim::<ChecklistContent>::new(2, checklist_module);
    for device in 0..2 {
        sim.open(device);
        sim.attach(device, 1, true);
    }
    sim.operate(0, 1, add("fills the journal"));
    sim.stalled_from = Some(1);
    sim.operate(1, 1, add("refused"));
    sim.settle();
    sim.stalled_from = None;
    sim.advance(crate::QUIET_INTERVAL);
    assert_eq!(texts(&sim.head_content()), ["fills the journal"]);

    for (device, call) in std::mem::take(&mut sim.held) {
        let Call::Submit { reply, .. } = call else {
            panic!("only the peer's submission waits");
        };
        let full = be_sdk_type_api::host::Submitted::NotTaken("the journal is full".into());
        sim.to(device, |host| reply.send(host, &full));
    }
    sim.settle();
    sim.advance(crate::QUIET_INTERVAL);
    assert_eq!(texts(&sim.head_content()), ["fills the journal", "refused"]);
}
