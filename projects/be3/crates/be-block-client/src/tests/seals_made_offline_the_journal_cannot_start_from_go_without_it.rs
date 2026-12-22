use be_type_text::{TextBlock, TextContent};

use super::*;

/// While a device is offline with two seals in its outbox, the order numbers a replacement
/// neither holds. The server's journal starts from no such seal, so each goes without: both land
/// in one drain, or in one `reconcile`, and the journal keeps every entry.
#[tokio::test]
async fn seals_made_offline_the_journal_cannot_start_from_go_without_it() {
    let harness = Harness::start().await;
    for drains in [true, false] {
        let phone = harness
            .owner(&format!("phone{drains}@example.com"))
            .await;
        let note = phone
            .create::<TextContent>(BlockParent::Root)
            .await
            .unwrap();
        let head = phone
            .save(note, &TextBlock::of("first"), None)
            .await
            .unwrap()
            .published()
            .unwrap();
        let laptop = harness.second(&phone).await;
        for peer in [&phone, &laptop] {
            peer.connection()
                .join_session(peer.organization(), note, BUILD)
                .await
                .unwrap();
        }
        submitted(&phone, note, 1).await;
        submitted(&phone, note, 2).await;

        let token = phone.token();
        phone.detach();
        let mut on = head;
        for through in 1..=2 {
            let content = TextBlock::of(&format!("sealed through {through}"));
            let sealed = phone
                .write(note, sealing(&phone, &content, on, through))
                .await
                .unwrap();
            let Saved::Kept(kept) = sealed else {
                panic!("a seal made offline is kept: {sealed:?}");
            };
            on = kept;
        }
        let replacement = be_block_session::Submission {
            id: be_block_session::OpId {
                origin: 2,
                counter: 1,
            },
            base: 2,
            barrier: true,
            payload: b"a replacement".to_vec(),
        };
        let Ok(peer::Submitted::Server(answer)) =
            laptop.submit(note, BUILD, replacement, true).await
        else {
            panic!("an online submission goes to the server");
        };
        answer.await.unwrap();

        harness.reconnect(&phone, token).await;
        match drains {
            true => {
                let drained = phone.drain(|_| false).await.unwrap();
                assert!(
                    drained
                        .iter()
                        .all(|outcome| matches!(outcome, Drained::Published { .. })),
                    "{drained:?}"
                );
            }
            false => {
                let reconciled = phone.reconcile(note, Some(head)).await.unwrap();
                assert_eq!(reconciled, Reconciled::Done);
            }
        }
        assert_eq!(phone.pending().operations, 0);
        assert_eq!(phone.remote_head(note).await.unwrap(), Some(on));
        assert_eq!(
            server_journal(&laptop, note).await,
            Some((Some(head), 0, vec![1, 2, 3])),
            "the journal lost entries to a seal that lacks the replacement"
        );
    }
    harness.stop().await;
}
