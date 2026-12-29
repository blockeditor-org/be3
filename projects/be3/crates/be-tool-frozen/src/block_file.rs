use be_block_client::{Credentials, Peer, PeerConfig};
use be_block_content::BlockContent as _;
use be_block_graph::BlockParent;
use be_block_store::MemoryStore;
use be_tool_cli::tracker::Tracker;
use be_type_text::{TextBlock, TextContent};
use be_type_workspace::FolderContent;
use uuid::Uuid;

use crate::{
    freeze::{blob, file, fill, folder, picture, text},
    scene,
};

/// The block files `be download` once wrote of `scene::NOTES`, by the `block-file` example. One is
/// never changed: a new one is added.
#[cfg(test)]
pub const BLOCK_FILES: &[&[u8]] = &[include_bytes!("fixtures/2026_12_29.block")];

/// A block file made now: a folder with a text, an image and a file in it.
pub async fn block_file() -> Result<Vec<u8>, String> {
    let server = be_server::Running::start(be_server::ServerConfig::OPEN).await;
    let owner = Peer::connect(
        PeerConfig::new(
            be_block_client::socket_url(&server.url),
            be_block_keys::RecoveryPhrase::generate().secret(),
            Credentials::Token(server.register(scene::OWNER_EMAIL, scene::OWNER_NAME).await),
        ),
        MemoryStore::new(),
    )
    .await
    .map_err(text)?;
    let notes = folder(
        &owner,
        BlockParent::Root,
        scene::NOTES,
        FolderContent::CONTENT_TYPE,
        None,
    )
    .await?;
    let children: [Uuid; 3] = [
        blob::<TextContent>(&owner, notes, &TextBlock::of(scene::SHOPPING[2])).await?,
        blob(&owner, notes, &picture()).await?,
        blob(&owner, notes, &file()).await?,
    ];
    fill(&owner, notes, &children).await?;
    let tracker = Tracker::new(owner, Box::new(be_type_bundle::sources));
    let entry = tracker.entry(notes).await?;
    let (_, blocks) = tracker.download(&entry).await?;
    drop(tracker);
    server.stop().await;
    Ok(be_block_client::transfer::encode(blocks))
}
