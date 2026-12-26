use super::*;

/// The edits of a block opened from what the device kept are numbered in a run of their own, which
/// is on the disk before the first of them goes to the server: a crash right after would have the
/// next start use its numbers again. An edit after it goes with nothing written.
#[test]
fn what_an_edit_is_numbered_by_is_on_the_disk_before_it_goes() {
    with_test_types(|peer, shared, replicas| async move {
        let block = peer
            .create::<be_type_example_counter::CounterContent>(BlockParent::Root)
            .await
            .expect("the counter is made");
        peer.save(
            block,
            &be_type_example_counter::CounterContent::default(),
            None,
        )
        .await
        .expect("the empty counter is published");
        // Opened and kept once, so the next opening goes on from what is kept.
        let mut replicas = opened_after_a_crash(&peer, &shared, replicas, block).await;
        replicas.keep_edits(&peer).await;
        peer.write_waiting().expect("the device writes");
        assert!(on_the_disk(&peer, block).is_some());
        let mut replicas = opened_after_a_crash(&peer, &shared, replicas, block).await;
        replicas.hold_kept_edits = true;

        let run = 1 << 32;
        for (by, written) in [(1, 1), (2, 1)] {
            let heard = heard_entries_of(&peer, block);
            add_to_counter(&mut replicas, block, 7, by);
            step_until_replicas(&peer, &shared, &mut replicas, "ordered it", |_, _| {
                heard_entries_of(&peer, block) > heard
            })
            .await;
            let disk = on_the_disk(&peer, block).expect("kept");
            assert_eq!(disk.numbering.number(1), run + 1, "its run is written");
            assert_eq!(disk.edits.len(), written, "only the first was written");
        }
    });
}
