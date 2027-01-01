use super::*;

use be_type_text::{TextBlock, TextContent};

#[tokio::test]
async fn a_write_the_outbox_sends_at_the_same_time_is_taken_once() {
    let harness = Harness::start().await;
    let owner = harness.owner("owner@example.com").await;
    let phone = harness.second(&owner).await;
    let note = owner
        .create::<TextContent>(BlockParent::Root)
        .await
        .unwrap();
    let mut head = None;
    for (text, before) in [("sent before", true), ("sent beside", false)] {
        let content = TextBlock::of(text);
        let sealed = owner.seal(note, owner.content_write(&content, head)).await;
        let Sealed::Sealed(commit) = sealed.unwrap() else {
            panic!("the text changed");
        };
        let saved = match before {
            true => {
                owner.drain(|_| false).await.unwrap();
                owner.publish_sealed(note, commit).await
            }
            false => {
                let sent = owner.publish_sealed(note, commit);
                let (drained, saved) = tokio::join!(owner.drain(|_| false), sent);
                drained.unwrap();
                saved
            }
        };
        assert_eq!(saved.unwrap(), Saved::Published(commit), "{text}");
        assert!(owner.pending_commits(note).is_empty());
        head = Some(commit);
    }

    // Another device writes on it before the write hears that it was sent.
    let content = TextBlock::of("written on");
    let sealed = owner.seal(note, owner.content_write(&content, head)).await;
    let Sealed::Sealed(commit) = sealed.unwrap() else {
        panic!("the text changed");
    };
    owner.drain(|_| false).await.unwrap();
    let content = TextBlock::of("theirs");
    let theirs = phone.save(note, &content, Some(commit)).await.unwrap();
    owner.heard_head(note, theirs.published().unwrap()).unwrap();
    let saved = owner.publish_sealed(note, commit).await;
    assert_eq!(saved.unwrap(), Saved::Published(commit));
    harness.stop().await;
}
