use super::*;

/// The head is read, but not the commit its journal's reload names: what the head alone holds
/// lacks the journal's edits, so no editor is shown it.
#[test]
fn a_replica_whose_journal_is_not_yet_to_be_had_tells_its_editors_nothing() {
    let (mut sim, _) = opened_on_a_form_of_its_own(2);
    sim.fail_publishes = usize::MAX;
    assert!(sim.change(
        0,
        Change::Replace {
            bytes: measured(4.5, 5.5),
            restores: false
        }
    ));
    sim.settle();
    let entries = &sim
        .journal
        .as_ref()
        .expect("the order has a journal")
        .entries;
    let reloads: Vec<CommitId> = entries
        .iter()
        .filter_map(|entry| match Submitted::decode(&entry.payload)?.entry {
            Entry::Reload { commit, .. } => Some(commit),
            _ => None,
        })
        .collect();
    let [reload] = reloads[..] else {
        panic!("the journal holds the reload: {reloads:?}");
    };

    sim.not_yet_commit = Some(reload);
    sim.open(1);
    sim.attach(1, 1, true);
    let sent = sim.take_received(1, 1);
    assert!(
        !sent
            .iter()
            .any(|message| matches!(message, ToEditor::Snapshot(_)))
    );

    sim.not_yet_commit = None;
    sim.crash(1);
    sim.open(1);
    sim.attach(1, 1, true);
    assert_eq!(snapshot_sent(&mut sim, 1, 1), measured(4.5, 5.5));
}
