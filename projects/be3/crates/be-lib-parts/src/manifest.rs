use uuid::Uuid;

use crate::PartRef;

/// One object of a manifest tree: the parts under it in order, whose bytes concatenated are
/// its bytes, and the blocks the content said this part references (`Part::Node`), which a
/// commit that reuses the node keeps without reading its bytes.
#[derive(Clone, Debug, Default, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, gains_critical)]
pub struct Node {
    pub parts: Vec<PartRef>,
    pub references: Vec<Uuid>,
}

/// What a commit holds of its content: the root of a tree of sealed nodes over the chunks of
/// the stored form. A commit that changes one part costs that part's chunks and the nodes on
/// the path to it; every other subtree is shared with the commit it was loaded from.
#[derive(Clone, Debug, Default, Eq, PartialEq, be_wasm_schema::Schema)]
#[schema(unfrozen, gains_critical)]
pub struct Manifest {
    pub content_type: Uuid,
    pub root: Option<PartRef>,
}

impl Manifest {
    pub fn length(&self) -> u64 {
        self.root.map_or(0, PartRef::length)
    }

    pub fn is_empty(&self) -> bool {
        self.root.is_none()
    }
}
