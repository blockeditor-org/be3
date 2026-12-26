use super::*;
use be_block_content::LiveEdit;

/// A replica that ends as the only one starts its order over, for whoever opens the block next.
/// An edit made as the block opens again is kept before the next replica says so, and is still
/// kept as one made since: after a crash before the server has it, it is made rather than
/// dropped as from before that restart.
#[test]
fn an_edit_of_a_block_opened_again_survives_a_crash_before_the_order_holds_it() {
    with_test_types(|peer, shared, mut replicas| async move {
        let block = peer
            .create::<Tally>(BlockParent::Root)
            .await
            .expect("the tally is made");
        peer.save(block, &Tally::default(), None)
            .await
            .expect("the empty tally is published");
        open_joined(&peer, &shared, &mut replicas, block).await;
        step_until_replicas(&peer, &shared, &mut replicas, "loaded", |replicas, _| {
            replicas
                .status(block)
                .is_some_and(|status| status.undo.is_some())
        })
        .await;
        replicas.close(block);
        step_until_replicas(&peer, &shared, &mut replicas, "closed", |replicas, _| {
            !replicas.is_open(block)
        })
        .await;

        replicas.loads_held.send_replace(true);
        replicas.hold_calls(crate::replicas::HeldCall::Submit, 1);
        open_joined(&peer, &shared, &mut replicas, block).await;
        let editor = 7;
        replicas.attach(block, editor, true);
        let add = be_sdk_type_guest::editor::FromEditor::Operate {
            gesture: None,
            operation: Tally::encode_operation(&TallyOp::Add(1)),
        };
        replicas.relay_from_editor(block, editor, add.encode(), std::time::Instant::now());
        pump_until(&peer, &shared, &mut replicas, "kept the edit", |_| {
            peer.open_edits(block)
                .is_some_and(|(kept, _)| kept.edits.len() == 1)
        })
        .await;
        replicas.loads_held.send_replace(false);
        pump_until(&peer, &shared, &mut replicas, "made it", |replicas| {
            replicas.held_calls() == 1
                && replicas
                    .status(block)
                    .is_some_and(|status| status.restarts == 1)
        })
        .await;

        drop(replicas);
        let mut replicas = Replicas::new(test_modules(be_block_client::Clock::real()).await);
        open_joined(&peer, &shared, &mut replicas, block).await;
        step_until_replicas(&peer, &shared, &mut replicas, "settled", |replicas, _| {
            replicas.status(block).is_some_and(|status| {
                status.undo.is_some() && status.journaled && status.taken == 1
            })
        })
        .await;
        let bytes = replicas
            .content((&peer, &shared), block)
            .await
            .expect("the tally is open");
        let tally = Tally::decode(&bytes).expect("the tally decodes");
        assert_eq!(tally.count, 1, "the edit landed");
        let errors = std::mem::take(&mut shared.lock().unwrap().errors);
        assert!(errors.is_empty(), "{errors:?}");
    });
}

async fn open_joined(
    peer: &Arc<Peer<MemoryStore>>,
    shared: &Arc<Mutex<Quiet>>,
    replicas: &mut Replicas<Quiet>,
    block: Uuid,
) {
    replicas
        .open((peer, shared), block, Tally::CONTENT_TYPE, true)
        .await
        .expect("the block opens");
    while replicas.joining() {
        replicas.woken().await;
        replicas.pump((peer, shared)).await;
    }
}
