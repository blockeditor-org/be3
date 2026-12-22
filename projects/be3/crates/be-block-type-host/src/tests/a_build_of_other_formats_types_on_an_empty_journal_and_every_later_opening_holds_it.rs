use super::*;

/// A text is typed and sealed, so its journal holds no entry, and the session state the typing left.
/// A build of other formats opens it, which cannot read that state, and types more: the edit names
/// what this opening made of the text. Opened again before the next seal, by the same build, the
/// text holds the edit: the journal it is in starts from what the edit was made on. So it is with
/// the server's journal, and offline with this device's own.
#[test]
fn a_build_of_other_formats_types_on_an_empty_journal_and_every_later_opening_holds_it() {
    use be_type_text::TextContent;

    for online in [true, false] {
        with_test_types_on(
            be_block_client::Clock::manual(),
            |peer, shared, mut replicas| async move {
                let block = peer
                    .create::<TextContent>(BlockParent::Root)
                    .await
                    .expect("the text is made");
                let build = |formats| async move {
                    Replicas::<Quiet>::new(
                        test_modules_of(be_block_client::Clock::manual(), formats).await,
                    )
                };
                for (formats, word) in [(None, "one "), (Some("a later build's"), "two ")] {
                    if let Some(formats) = formats {
                        if !online {
                            peer.detach();
                        }
                        drop(replicas);
                        replicas = build(Some(formats)).await;
                    }
                    replicas
                        .open((&peer, &shared), block, TextContent::CONTENT_TYPE, true)
                        .await
                        .expect("the text opens");
                    let editor = 7;
                    let mut mirror =
                        attach_mirror::<TextContent>(&peer, &shared, &mut replicas, block, editor)
                            .await;
                    // Its journal alone holds the edit: the device stops before it keeps it apart.
                    replicas.hold_kept_edits = true;
                    for part in word.split_inclusive(['n', 'w']) {
                        let end = text_of(&peer, &shared, &mut replicas, block).await.len();
                        let shown = mirror.content().expect("the editor was shown the text");
                        let typed = be_type_text::TextBlock::insert(shown, 3, end, part.as_bytes())
                            .expect("there is somewhere to type");
                        let message = mirror.operate(None, typed).expect("the editor has content");
                        replicas.relay_from_editor(
                            block,
                            editor,
                            message.encode(),
                            std::time::Instant::now(),
                        );
                        step_until_replicas(
                            &peer,
                            &shared,
                            &mut replicas,
                            "journaled the typing",
                            |replicas, _| {
                                replicas
                                    .status(block)
                                    .is_some_and(|status| status.taken > 0 && status.journaled)
                            },
                        )
                        .await;
                        receive_frames(&shared, &mut replicas, block, editor, &mut mirror);
                    }
                    if formats.is_none() {
                        replicas.seal((&peer, &shared), block, false).await;
                        step_until_replicas(
                            &peer,
                            &shared,
                            &mut replicas,
                            "sealed the typing",
                            |replicas, _| {
                                replicas
                                    .status(block)
                                    .is_some_and(|status| status.clean && !status.owes_seal)
                            },
                        )
                        .await;
                        assert_eq!(heard_entries_of(&peer, block), 0, "the journal is empty");
                    }
                }
                assert_eq!(
                    text_of(&peer, &shared, &mut replicas, block).await,
                    "one two "
                );

                drop(replicas);
                let mut replicas = build(Some("a later build's")).await;
                replicas
                    .open((&peer, &shared), block, TextContent::CONTENT_TYPE, true)
                    .await
                    .expect("the text opens again");
                while replicas.joining() {
                    replicas.woken().await;
                    replicas.pump((&peer, &shared)).await;
                }
                assert_eq!(
                    text_of(&peer, &shared, &mut replicas, block).await,
                    "one two ",
                    "online: {online}"
                );
            },
        );
    }
}
