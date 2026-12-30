use super::*;
use be_block_content::THUMBNAIL;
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

fn write(block: Uuid, source: Vec<u8>, picture: &[u8]) {
    let written = request(
        block,
        ThumbnailAsk::Write {
            source,
            app: "be3.text".to_owned(),
            light: false,
            width: 2,
            height: 1,
            picture: picture.to_vec(),
        },
    );
    assert!(
        matches!(written, ThumbnailAnswer::Written(Ok(()))),
        "the thumbnail is written: {written:?}"
    );
    flush_and_send();
}

/// A picture with bytes no compression shrinks, as large as a thumbnail's often is.
fn picture() -> Vec<u8> {
    let mut state = 0x9e37_79b9_u32;
    (0..64 * 1024)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state as u8
        })
        .collect()
}

/// A render whose picture's bytes the thumbnail holds already (content changed that the preview
/// does not show) commits only a new header, its picture the part already uploaded; and once the
/// block's keys rotate, which reseals that part, the thumbnail still reads, and is written again
/// the same way.
#[test]
fn a_thumbnail_drawn_again_with_the_same_picture_uploads_only_its_header_and_reads_after_a_rotation()
 {
    let harness = Harness::start();
    let guest = Someone::register(
        harness.server.directory(),
        &harness.url,
        "guest@example.com",
        "Guest",
    );
    let personal = harness.connect_personal();
    let block = Uuid::new_v4();
    written(block, "meet at noon");
    let picture = picture();
    write(block, b"first".to_vec(), &picture);
    let thumbnail = node(block)
        .and_then(|node| node.metadata.get(&THUMBNAIL).map(|named| named.0))
        .expect("the block names its thumbnail");

    let runtime = runtime();
    let outside = runtime.block_on(outside_peer(
        harness.outside_config().organization(Some(personal)),
    ));
    let objects = |peer: &be_block_client::Peer<be_block_store::MemoryStore>,
                   known: &std::collections::HashSet<be_lib_parts::Hash>| {
        runtime.block_on(async {
            let head = peer
                .remote_head(thumbnail)
                .await
                .unwrap()
                .expect("the thumbnail has a head");
            let manifest = peer.load_head(thumbnail, head).await.unwrap().manifest;
            peer.load_manifest(&manifest).await.unwrap();
            peer.commits()
                .vault()
                .objects_besides(&manifest, known)
                .unwrap()
        })
    };
    let first: std::collections::HashSet<_> =
        objects(&outside, &Default::default()).into_iter().collect();

    write(block, b"second".to_vec(), &picture);
    let added = objects(&outside, &first);
    assert_eq!(
        added.len(),
        2,
        "a new header over the same picture commits its header's chunk and the root alone"
    );
    let kept = read(block).kept.expect("the thumbnail is kept");
    assert_eq!(kept.header.source, b"second");
    assert_eq!(kept.picture, picture);

    // The guest is given the block and has it taken back, which rotates its scope's keys.
    let code = made_link(None);
    let peer = runtime.block_on(guest.peer(&harness.url, personal));
    runtime
        .block_on(be_block_client::contacts::accept_link(
            &peer.connection(),
            &guest.phrase.secret(),
            &guest.me().card(),
            &code,
            be_block_client::contacts::Expected::Contact,
            &Default::default(),
        ))
        .expect("the guest accepts");
    wait_until("confirmed the guest as a contact", |shared| {
        shared
            .contacts
            .iter()
            .any(|contact| contact.account == guest.session.account && contact.record.is_some())
    });
    set_access(
        block,
        guest.session.account,
        be_block_graph::Access::Edit,
        |_| {},
    );
    flush_and_send();
    set_access(
        block,
        guest.session.account,
        be_block_graph::Access::None,
        |_| {},
    );
    flush_and_send();
    assert_eq!(status().error, None);

    let kept = read(block)
        .kept
        .expect("the thumbnail reads after the rotation");
    assert_eq!(kept.picture, picture);
    write(block, b"third".to_vec(), &picture);
    let kept = read(block)
        .kept
        .expect("and after a write over the rotation");
    assert_eq!(kept.header.source, b"third");
    assert_eq!(kept.picture, picture);
}
