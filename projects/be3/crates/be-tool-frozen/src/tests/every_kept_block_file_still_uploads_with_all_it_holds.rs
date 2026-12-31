use be_type_image::ImageContent;
use be_type_text::{TextBlock, TextContent};
use be_type_workspace::{FileContent, FolderContent};

use super::*;
use crate::block_file::{BLOCK_FILES, block_file};

/// As `be upload` puts one into a new server, and one made now.
#[tokio::test(flavor = "multi_thread")]
async fn every_kept_block_file_still_uploads_with_all_it_holds() {
    let now = block_file().await.unwrap();
    let files = BLOCK_FILES.iter().copied();
    for (bytes, with_tables) in files.chain([(now.as_slice(), true)]) {
        let server = start(None).await;
        let peer = Peer::connect(
            PeerConfig::new(
                be_block_client::socket_url(&server.url),
                be_block_keys::RecoveryPhrase::generate().secret(),
                Credentials::Token(server.register(scene::OWNER_EMAIL, scene::OWNER_NAME).await),
            ),
            MemoryStore::new(),
        )
        .await
        .unwrap();
        let tracker = Tracker::new(peer, sources());
        let blocks = be_block_client::transfer::decode(bytes).unwrap();
        let uploaded = tracker
            .upload(blocks, be_block_graph::BlockParent::Root)
            .await
            .unwrap();
        assert_eq!(uploaded.blocks, if with_tables { 11 } else { 4 });
        let entry = tracker.entry(uploaded.top).await.unwrap();
        assert_eq!(entry.label(), scene::NOTES);
        let peer = tracker.peer();
        let notes: FolderContent = peer.open(uploaded.top).await.unwrap().unwrap();
        let notes = notes.root().blocks();
        let [text, picture, file, tables @ ..] = &notes[..] else {
            panic!("the folder holds something else")
        };
        let (shopping, picture, file) = (*text, *picture, *file);
        let content: TextContent = peer.open(shopping).await.unwrap().unwrap();
        assert_eq!(TextBlock::text(&content), scene::SHOPPING[2]);
        let picture: ImageContent = peer.open(picture).await.unwrap().unwrap();
        assert_eq!(picture, crate::freeze::picture());
        let file: FileContent = peer.open(file).await.unwrap().unwrap();
        assert_eq!(file, crate::freeze::file());
        if with_tables {
            check_tables(peer, tables, shopping).await;
        }
        server.stop().await;
    }
}
