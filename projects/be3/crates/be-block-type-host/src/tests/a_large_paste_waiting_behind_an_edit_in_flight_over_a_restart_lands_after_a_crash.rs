use super::*;

/// As `a_text_edit_waiting_behind_one_in_flight_over_a_restart_lands_after_a_crash`, but what
/// waits behind "a" is a paste too large to go inline, which goes by a part. The replica keeps
/// its carried form all the same, holding its bytes, so opened again after the crash it goes
/// as that and not as typed, on content the restart replaced: both land, once each.
#[test]
fn a_large_paste_waiting_behind_an_edit_in_flight_over_a_restart_lands_after_a_crash() {
    use be_type_text::{TextBlock, TextContent};

    with_test_types(|peer, shared, mut replicas| async move {
        let block = peer
            .create::<TextContent>(BlockParent::Root)
            .await
            .expect("the text is made");
        peer.save(block, &TextBlock::of(""), None)
            .await
            .expect("the empty text is published");
        replicas.restart_limits.lower(block, RESTART_LIMIT);
        replicas
            .open((&peer, &shared), block, TextContent::CONTENT_TYPE, true)
            .await
            .expect("the block opens");
        while replicas.joining() {
            replicas.woken().await;
            replicas.pump((&peer, &shared)).await;
        }
        let editor = 7;
        let mut mirror =
            attach_mirror::<TextContent>(&peer, &shared, &mut replicas, block, editor).await;
        // Kept once the edit was carried over, not by an idle pass before.
        replicas.hold_kept_edits = true;
        let type_at = |replicas: &mut Replicas<Quiet>,
                       mirror: &mut be_sdk_type_guest::editor::EditorMirror<TextContent>,
                       at: usize,
                       text: &[u8]| {
            let shown = mirror.content().expect("the editor was shown the text");
            let typed = TextBlock::insert(shown, 3, at, text).expect("there is somewhere to type");
            let message = mirror.operate(None, typed).expect("the editor has content");
            replicas.relay_from_editor(block, editor, message.encode(), std::time::Instant::now());
        };

        // Session state past what a seal restarts the order at: every other byte of a long run
        // deleted leaves a fragment for each.
        let typed = 2_000;
        let kept = typed / 2;
        type_at(&mut replicas, &mut mirror, 0, &vec![b'x'; typed]);
        replicas.pump((&peer, &shared)).await;
        receive_frames(&shared, &mut replicas, block, editor, &mut mirror);
        let shown = mirror.content().expect("the editor was shown the text");
        let delete = |at: usize| {
            TextBlock::delete(shown, 2 * at + 1..2 * at + 2).expect("there is a byte to delete")
        };
        // In edits of a few hundred deletes each.
        let mut deletes = Vec::new();
        for from in (0..kept).step_by(250) {
            let mut deleted = delete(from);
            for at in from + 1..(from + 250).min(kept) {
                deleted.0.extend(delete(at).0);
            }
            deletes.push(deleted);
        }
        let mut fragmented = shown.clone();
        for deleted in &deletes {
            fragmented.apply(deleted);
        }
        let state = fragmented.session_state().len();
        assert!(
            state > RESTART_LIMIT as usize,
            "the deletes leave {state} bytes of session state"
        );
        for deleted in deletes {
            let message = mirror
                .operate(None, deleted)
                .expect("the editor has content");
            replicas.relay_from_editor(block, editor, message.encode(), std::time::Instant::now());
        }
        replicas.pump((&peer, &shared)).await;
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "had the fragments ordered",
            |replicas, _| {
                replicas
                    .status(block)
                    .is_some_and(|status| status.journaled)
                    && replicas
                        .submissions_of(block)
                        .is_some_and(|(submitting, ..)| submitting == 0)
            },
        )
        .await;
        receive_frames(&shared, &mut replicas, block, editor, &mut mirror);

        // The seal restarts the order; "a" goes before the replica hears the restart, and the
        // paste waits behind it.
        replicas.seal((&peer, &shared), block, false).await;
        pump_until(
            &peer,
            &shared,
            &mut replicas,
            "submitted the restart",
            |replicas| {
                replicas
                    .submissions_of(block)
                    .is_some_and(|(submitting, ..)| submitting == 1)
            },
        )
        .await;
        let before = last_submitted(&replicas, block);
        type_at(&mut replicas, &mut mirror, 0, b"a");
        pump_until(&peer, &shared, &mut replicas, "submitted a", |replicas| {
            last_submitted(replicas, block) > before
        })
        .await;
        // Past the most an entry carries inline (1 MiB).
        let pasted = 1024 * 1024 + 1;
        type_at(&mut replicas, &mut mirror, 1, &vec![b'y'; pasted]);
        replicas.pump((&peer, &shared)).await;
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "heard the restart and submitted a carried over",
            |replicas, _| {
                replicas
                    .submissions_of(block)
                    .is_some_and(|(submitting, ..)| submitting >= 1)
                    && replicas
                        .carried_of(block)
                        .is_some_and(|(restarts, carried)| restarts >= 1 && !carried.is_empty())
            },
        )
        .await;
        replicas.keep_edits(&peer).await;

        // A crash: only what the device wrote survives.
        drop(replicas);
        let mut replicas = Replicas::new(test_modules(be_block_client::Clock::real()).await);
        replicas
            .open((&peer, &shared), block, TextContent::CONTENT_TYPE, true)
            .await
            .expect("the block opens");
        while replicas.joining() {
            replicas.woken().await;
            replicas.pump((&peer, &shared)).await;
        }
        step_until_replicas(
            &peer,
            &shared,
            &mut replicas,
            "settled both edits",
            |replicas, _| {
                // Loaded (it has an undo state), with every edit it was given in the order.
                replicas
                    .status(block)
                    .is_some_and(|status| status.undo.is_some() && status.journaled)
                    && replicas
                        .submissions_of(block)
                        .is_some_and(|(submitting, ..)| submitting == 0)
            },
        )
        .await;
        let text = text_of(&peer, &shared, &mut replicas, block).await;
        let landed = format!("a{}x", "y".repeat(pasted));
        assert!(
            text.starts_with(&landed) && text.len() == kept + 1 + pasted,
            "both edits landed, once each: {} bytes, starting {:?}",
            text.len(),
            &text[..text.len().min(8)]
        );
        let errors = std::mem::take(&mut shared.lock().unwrap().errors);
        assert!(errors.is_empty(), "{errors:?}");
    });
}
