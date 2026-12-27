use be_block_model::{Document, Edit, List, Model};
use uuid::Uuid;

use crate::folder::{self, FolderEntry};
use be_block_content::{ChildChange, Root};

#[derive(Clone, Debug, Default, Model, PartialEq)]
#[schema(unfrozen)]
pub struct Workspace {
    pub entries: List<FolderEntry>,
}

impl Workspace {
    pub fn blocks(&self) -> Vec<Uuid> {
        folder::blocks(&self.entries)
    }

    pub fn add(&self, block: Uuid) -> Edit {
        folder::add(&self.entries, Self::ENTRIES, block)
    }

    pub fn remove(&self, block: Uuid) -> Edit {
        folder::remove(&self.entries, block)
    }

    pub fn reorder(&self, block: Uuid, after: Option<Uuid>) -> Edit {
        folder::reorder(&self.entries, Self::ENTRIES, block, after)
    }
}

impl Root for Workspace {
    const CONTENT_TYPE: Uuid = be_block_graph::WORKSPACE_TYPE;

    fn references(document: &Document<Self>, _: Option<Uuid>) -> Vec<Uuid> {
        let held = document.root();
        held.blocks()
    }

    fn child_edit(document: &Document<Self>, change: ChildChange, _: u64) -> Option<Edit> {
        let held = document.root();
        Some(folder::child_edit(&held.entries, Self::ENTRIES, change))
    }
}

pub type WorkspaceContent = Document<Workspace>;
