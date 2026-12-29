use be_block_client::transfer::SavedBlock;
use be_block_graph::BlockParent;
use be_type_workspace::FolderContent;

use super::*;

/// A block imported is renamed while a silent server is yet to take it: the stack stops, and both
/// are on the device after.
#[test]
fn what_waits_behind_an_import_as_the_stack_stops_is_kept() {
    let harness = Harness::relayed().on_manual_clock();
    harness.connect();
    flush_and_send();

    harness.relay().stall();
    let file = be_block_client::transfer::encode(vec![SavedBlock {
        id: Uuid::now_v7(),
        block_type: FolderContent::CONTENT_TYPE,
        parent: None,
        metadata: be_block_content::BlockMetadata::named("Imported"),
        references: Vec::new(),
        content: None,
        log: Vec::new(),
    }]);
    let (folder, _) = import(&file, BlockParent::Root, None).expect("the file imports");
    set_name(folder, Some("Renamed".to_owned()));
    wait_until("the name waits for the upload", |shared| {
        shared.importing == 0 && shared.uploading == 1 && shared.held_for_server == 1
    });
    stop_now();
    platform::wait_for_stopped();

    harness.connect();
    ask_for(vec![Query::Block(folder)]);
    wait_until("shows the folder by its new name", |shared| {
        let node = shared.graph.get(folder);
        node.and_then(|node| node.metadata.name()).as_deref() == Some("Renamed")
    });
}
