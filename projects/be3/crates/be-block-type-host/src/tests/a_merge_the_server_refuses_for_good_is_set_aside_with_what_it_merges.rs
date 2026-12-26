use be_block_client::{Aside, Drained, Saved};
use be_block_content::{ICON, NAME};

use super::*;

/// Each side's metadata is within the server's limit and their merge's is over it, so the server
/// never takes the merge. It is set aside for the person with the commit it merges, which would
/// only be merged the same way again, and what is made since is sent.
#[test]
fn a_merge_the_server_refuses_for_good_is_set_aside_with_what_it_merges() {
    with_another_device(|peer, phone, shared, mut replicas| async move {
        let block = block(&peer).await;
        let Ok(Saved::Published(head)) = peer.save(block, &base(), None).await else {
            panic!("the base publishes");
        };
        let long = "n".repeat(40 * 1024);
        peer.keep_definition(block, |metadata| metadata.insert(&NAME, &long))
            .await
            .expect("the name is kept here");
        phone
            .define(block, |metadata| metadata.insert(&ICON, &long))
            .await
            .expect("the server takes the other device's icon");
        let theirs = phone.remote_head(block).await.expect("the head is read");
        assert_ne!(theirs, Some(head));

        let mut outcomes = Vec::new();
        for _ in 0..4 {
            for outcome in peer.drain(|_| false).await.expect("the outbox drains") {
                if let Drained::Diverged { remote, .. } = outcome {
                    replicas
                        .merge_diverged((&peer, &shared), block, remote)
                        .await
                        .expect("a refusal for good is settled as the outbox drains");
                }
                outcomes.push(outcome);
            }
        }
        let why = Aside::Refused(be_block_protocol::ErrorCode::InvalidRequest);
        assert!(
            outcomes.contains(&Drained::SetAside { block, why }),
            "{outcomes:?}"
        );
        assert_eq!(peer.pending_commits(block), []);
        let aside = peer.unsent();
        assert_eq!(aside.len(), 1);
        assert_eq!(aside[0].commits.len(), 2, "the name and one merge");
        assert_eq!(peer.local_head(block), theirs);

        let mut edited = base();
        edited.set(5, "FIVE");
        assert!(matches!(
            peer.save(block, &edited, theirs).await,
            Ok(Saved::Published(_))
        ));
    });
}
