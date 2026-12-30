use super::*;
use thumbnails::{ThumbnailAnswer, ThumbnailAsk};

fn request(block: Uuid, request: ThumbnailAsk) -> ThumbnailAnswer {
    let (send, receive) = std::sync::mpsc::channel();
    thumbnails::request(block, request, move |reply| {
        send.send(reply).unwrap();
    });
    receive.recv().expect("thumbnail request answers")
}

fn read(block: Uuid) -> thumbnails::Read {
    match request(block, ThumbnailAsk::Read) {
        ThumbnailAnswer::Read(Ok(read)) => read,
        other => panic!("the thumbnail is read: {other:?}"),
    }
}

fn write(block: Uuid, source: Vec<u8>, picture: &[u8]) -> Result<(), String> {
    let ThumbnailAnswer::Written(written) = request(
        block,
        ThumbnailAsk::Write {
            source,
            app: "be3.counter".to_owned(),
            light: false,
            width: 2,
            height: 1,
            picture: picture.to_vec(),
        },
    ) else {
        panic!("the thumbnail is written");
    };
    written
}

/// One who may read a block but not edit it draws its thumbnail as anyone does, and keeps it
/// for this device alone (projects/be3/guides/blocks/host.md, "Thumbnails"): no thumbnail
/// block is made and the block's metadata names none, so what every reader sees of the block
/// stays its editors' to change.
#[test]
fn a_reader_without_edit_keeps_its_thumbnail_on_this_device_alone() {
    let harness = Harness::relayed();
    let sharer = Someone::register(
        harness.server.directory(),
        &harness.url,
        "sharer@example.com",
        "Sharer",
    );
    let personal = harness.connect_personal();
    let code = made_link(None);
    let runtime = runtime();
    let peer = runtime.block_on(sharer.peer(&harness.url, personal));
    runtime
        .block_on(be_block_client::contacts::accept_link(
            &peer.connection(),
            &sharer.phrase.secret(),
            &sharer.me().card(),
            &code,
            be_block_client::contacts::Expected::Contact,
            &Default::default(),
        ))
        .expect("the sharer accepts the link");
    runtime
        .block_on(peer.refresh_contacts())
        .expect("the sharer lists its contacts");
    let public = peer
        .verified_identity(harness.account)
        .expect("the sharer verified this account through the link");
    let block = runtime.block_on(async {
        let block = peer
            .create::<CounterContent>(be_block_graph::BlockParent::Root)
            .await
            .unwrap();
        let mut counter = CounterContent::default();
        counter.apply(&Counter::add(3));
        peer.save(block, &counter, None).await.unwrap();
        peer.share(
            block,
            harness.account,
            be_block_graph::Access::View,
            &public,
        )
        .await
        .unwrap();
        block
    });

    ask_for(vec![Query::Shared]);
    wait_until("listed the shared block", |held| {
        held.graph
            .get(block)
            .is_some_and(|node| node.access.can_view() && !node.access.can_edit())
    });
    open(block, CounterContent::CONTENT_TYPE);
    wait_for_count(block, 3);
    let source = read(block)
        .source
        .expect("a block with content has a source");

    let picture = b"a picture".to_vec();
    assert_eq!(write(block, source.clone(), &picture), Ok(()));
    flush_and_send();
    let kept = read(block)
        .kept
        .expect("the thumbnail is kept on this device");
    assert!(kept.current);
    assert_eq!(kept.picture, picture);
    assert_eq!(kept.header.source, source);
    assert!(
        node(block).is_some_and(|node| !node.metadata.contains(&be_block_content::THUMBNAIL)),
        "the block's metadata names no thumbnail"
    );
    let summary = runtime
        .block_on(peer.summary(block))
        .expect("the sharer reads the block");
    let metadata = peer
        .metadata(&summary)
        .expect("the sharer opens its metadata");
    assert!(
        !metadata.contains(&be_block_content::THUMBNAIL),
        "no thumbnail is named where the sharer reads"
    );
    let under = runtime
        .block_on(peer.children(be_block_graph::BlockParent::Block(block)))
        .expect("the sharer lists what is under the block");
    assert!(under.is_empty(), "no thumbnail block is made under it");

    // Drawn from other content, it is kept in place of the first and is not current.
    assert_eq!(write(block, b"other content".to_vec(), b"another"), Ok(()));
    let stale = read(block).kept.expect("still kept");
    assert!(!stale.current);
    assert_eq!(stale.picture, b"another");

    let scope = be_block_client::Scope {
        server: harness
            .config(harness.directory.join("personal"))
            .socket_url(),
        account: harness.account,
        organization: personal,
    };
    let refs = crate::refs_in(&harness.directory.join("personal")).expect("the refs open");
    let held = || {
        refs.holds_local_thumbnail(&scope, block)
            .expect("the refs are read")
    };
    assert!(held(), "the picture is kept in this device's refs");

    // The mirror says this account may no longer read the block, though this device still
    // holds its head, its key and the picture's row, and the server has not said so yet: the
    // picture is not shown, and is forgotten. The change stays pending, as one made here waits
    // for the server, so no listing answered meanwhile puts the server's access back.
    crate::with_shared_mut(|shared| {
        shared.graph.update(block, |node| {
            node.access = be_block_graph::Access::None;
        });
    });
    assert_eq!(
        read(block).kept,
        None,
        "a reader the mirror says may not read the block still sees the picture"
    );
    assert!(
        !held(),
        "the picture a reader who may no longer read the block kept is forgotten"
    );
    crate::with_shared_mut(|shared| {
        shared.graph.update(block, |node| {
            node.access = be_block_graph::Access::View;
        });
        shared.graph.settle(block);
        shared.graph.settle(block);
    });

    // Kept again and its share taken back on the server: the block leaves the mirror, and no
    // picture of it is shown.
    assert_eq!(write(block, source.clone(), &picture), Ok(()));
    assert!(held());
    runtime
        .block_on(peer.grant(block, harness.account, be_block_graph::Access::None))
        .expect("the sharer takes the share back");
    wait_until("let go of the block", |held| {
        held.graph.get(block).is_none()
    });
    assert_eq!(
        read(block).kept,
        None,
        "a revoked reader still sees the picture"
    );
}
