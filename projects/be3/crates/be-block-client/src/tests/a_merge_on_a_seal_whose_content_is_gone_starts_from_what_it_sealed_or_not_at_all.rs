use super::*;

use be_block_store::{FileStore, ObjectStore};
use be_type_text::{TextBlock, TextContent};

/// The laptop's offline edit goes on a seal of the order whose content is gone everywhere. The
/// merge starts from what the seal sealed, replayed on the commit it goes on from; where that is
/// gone too, or the seal held an edit the server never answered, which no entry says, nothing tells
/// what both sides hold, and nothing is merged.
#[tokio::test]
async fn a_merge_on_a_seal_whose_content_is_gone_starts_from_what_it_sealed_or_not_at_all() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let phone = harness.second(&owner).await;
    let team = workspace(&owner, "Team").await;
    for (from_gone, unanswered) in [(false, false), (true, false), (false, true)] {
        let refs = refs::RefsDb::memory();
        let store = MemoryStore::new();
        let laptop = harness.device(&owner, &refs, &store).await;
        let note = laptop
            .create::<TextContent>(BlockParent::Block(team))
            .await
            .unwrap();
        let written = async |peer: &Peer<MemoryStore>, text: &str, on, seal: bool| {
            let run = peer.first_run();
            let text = TextBlock::of(text);
            let write = Write::encoded(TextContent::CONTENT_TYPE, text.parts(), on)
                .sealed_through(seal.then_some(be_block_commit::SealedThrough {
                    run,
                    sequence: 1,
                    offline: false,
                }))
                .unanswered((seal && unanswered).then_some(be_block_commit::Unanswered {
                    run,
                    origin: 7,
                    through: 1,
                }));
            peer.write(note, write).await.unwrap().published().unwrap()
        };
        let from = written(&laptop, "one", None, false).await;
        let seal = written(&laptop, "one\ntwo", Some(from), true).await;
        let mut gone = Vec::new();
        for commit in [seal, from] {
            if commit == seal || from_gone {
                let manifest = laptop.load_reached(commit).await.unwrap().manifest;
                gone.extend(laptop.objects_of(&manifest).await.unwrap());
            }
        }
        drop(laptop);

        let offline = harness.offline(&owner, &refs, &store);
        let edit = TextBlock::of("one\ntwo\nthree, from the laptop");
        let kept = offline.save(note, &edit, Some(seal)).await;
        assert!(kept.is_ok_and(|saved| matches!(saved, Saved::Kept(_))));
        let ours = offline.local_head(note).unwrap();
        let first = written(&phone, "zero\none\ntwo", Some(seal), false).await;
        let theirs = written(&phone, "zero, from the phone\none\ntwo", Some(first), false).await;
        let objects = FileStore::open(harness.server.directory.join("objects")).unwrap();
        for part in gone {
            store.remove(part).unwrap();
            objects.remove(part).unwrap();
        }

        harness.reconnect(&offline, owner.token()).await;
        let reconciled = offline.reconcile(note, Some(theirs)).await.unwrap();
        let told = match reconciled {
            Reconciled::Merge {
                base,
                shared: Some(shared),
                ours: mine,
                theirs: other,
            } => {
                assert_eq!((mine, other), (ours, theirs));
                assert_eq!(
                    (base, shared.after, shared.through),
                    (Some(from), None, (0, 1))
                );
                true
            }
            other => {
                assert_eq!(other, Reconciled::Uncombined);
                false
            }
        };
        let tells = !from_gone && !unanswered;
        assert_eq!(
            told, tells,
            "from gone {from_gone}, unanswered {unanswered}"
        );
    }

    harness.stop().await;
}
