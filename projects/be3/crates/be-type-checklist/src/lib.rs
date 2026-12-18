mod checklist;

pub use checklist::{Checklist, ChecklistContent, ChecklistItem};

be_sdk_type_guest::be_block_types![ChecklistContent { undo }];

#[cfg(test)]
mod tests;
