use super::*;

/// A submission the order has not numbered says nothing more while it waits as long as an answer
/// usually takes; once it has waited `STUCK`, the replica wakes and its status names its last
/// events and where its order stands (`Unjournaled::recent`), which drive's busy reason prints,
/// so a stuck `synced` says what it waited on without a log in its path.
#[test]
fn a_submission_stuck_unnumbered_says_what_its_replica_heard() {
    let mut sim = Sim::<ProseContent>::new(1, prose_module);
    sim.open(0);
    sim.attach(0, 1, true);
    sim.settle();
    sim.stalled_submits = true;
    sim.type_at(0, 1, 0, "soup");
    sim.settle();
    let recent = |sim: &Sim<ProseContent>| {
        sim.devices[0]
            .status
            .unjournaled
            .as_ref()
            .map(|held| held.recent.clone())
            .unwrap_or_default()
    };
    assert_eq!(
        sim.devices[0]
            .status
            .unjournaled
            .as_ref()
            .map(|held| held.pending),
        Some(1),
        "the edit waits for its number"
    );
    assert!(recent(&sim).is_empty(), "not yet stuck: {:?}", recent(&sim));

    sim.advance(crate::replica::STUCK);
    let said = recent(&sim);
    assert!(
        said.iter().any(|line| line.contains("submitted")),
        "the stuck submission names its submit: {said:?}"
    );
    assert!(
        said.last().is_some_and(|line| line.contains("pending [")),
        "and where its order stands: {said:?}"
    );
}
