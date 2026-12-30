use super::*;

fn saved(id: Uuid, parent: Option<usize>) -> SavedBlock {
    SavedBlock {
        id,
        block_type: Uuid::nil(),
        parent,
        metadata: be_block_content::BlockMetadata::default(),
        references: Vec::new(),
        content: None,
        log: Vec::new(),
    }
}

fn edit(block: Uuid) -> Command {
    Command::Operate {
        block,
        operation: Vec::new(),
        at: std::time::Instant::now(),
    }
}

mod a_move_waits_until_everything_under_it_is_uploaded;
mod a_version_kept_for_the_replicas_order_still_waits_for_its_upload;
mod an_import_counts_as_made_until_all_of_it_is_kept;
