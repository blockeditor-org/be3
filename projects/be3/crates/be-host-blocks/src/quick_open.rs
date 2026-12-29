//! Quick open's blocks, as a host finds them for what a person types: those the stack's table
//! of names finds (`named`), or with nothing typed those the graph holds, then the search index's
//! hits (projects/be3/guides/blocks/host.md, "Search"). The stack's instance, which answers a root's
//! `find-blocks`, finds them here. A block type's name comes from whoever asks (`type_name`),
//! which knows the apps' block types.

use uuid::Uuid;

/// A block quick open offers.
#[derive(Clone, Debug, PartialEq)]
pub struct OpenableBlock {
    pub id: Uuid,
    pub block_type: Uuid,
    pub name: String,
    /// What the row says under the name: where the block is (the names of the blocks it
    /// lies in), or a search hit's matched text.
    pub detail: String,
    /// Where in the block its search hit is, which opening it shows.
    pub at: Option<be_sdk_api::SearchLocation>,
}

/// The search index's ask for what is `typed` into quick open, none for nothing typed.
pub fn search_ask(typed: &str) -> Option<be_host_stack::SearchAsk> {
    let text = typed.trim();
    (!text.is_empty()).then(|| be_host_stack::SearchAsk {
        text: text.to_owned(),
        within: None,
        types: Vec::new(),
    })
}

/// A block found by its name (`SearchResults::names`), as quick open offers it.
pub fn named(block: be_sdk_api::NamedBlock) -> OpenableBlock {
    OpenableBlock {
        id: block.block_id,
        block_type: block.block_type,
        name: block.name,
        detail: block.folders.join(" / "),
        at: None,
    }
}

/// `blocks`, then the search index's `hits` that are not among them, in the index's order, each
/// named after its block (else its type) with the text around its match as its detail.
pub fn with_hits(
    mut blocks: Vec<OpenableBlock>,
    hits: Vec<be_sdk_api::SearchHit>,
    type_name: impl Fn(Uuid) -> Option<String>,
) -> Vec<OpenableBlock> {
    for hit in hits {
        if blocks.iter().any(|block| block.id == hit.block_id) {
            continue;
        }
        let Some(node) = be_host_stack::node(hit.block_id) else {
            continue;
        };
        let Some(type_name) = type_name(node.content_type) else {
            continue;
        };
        let at = hit
            .matched()
            .next()
            .map(|range| be_sdk_api::SearchLocation {
                key: hit.key.clone(),
                text: hit.snippet[range].to_owned(),
            });
        blocks.push(OpenableBlock {
            id: node.id,
            block_type: node.content_type,
            name: node.metadata.name().unwrap_or(type_name),
            at,
            detail: hit.snippet,
        });
    }
    blocks
}

/// The blocks the graph holds that quick open offers for nothing typed: those in a folder or at the top
/// (not detached) that may be viewed and whose type an editor shows (`type_name`), named after
/// themselves, else their type, those `open` in an editor first.
pub fn graph_blocks(
    open: &[Uuid],
    type_name: impl Fn(Uuid) -> Option<String>,
) -> Vec<OpenableBlock> {
    let mut blocks: Vec<OpenableBlock> = be_host_stack::with_graph(|graph| {
        graph
            .nodes()
            .filter(|node| node.access.can_view())
            .filter_map(|node| {
                let detail = match node.parent? {
                    be_block_graph::BlockParent::Block(parent) => graph
                        .get(parent)
                        .and_then(|parent| parent.metadata.name())
                        .unwrap_or_default(),
                    be_block_graph::BlockParent::Root => String::new(),
                    be_block_graph::BlockParent::Detached => return None,
                };
                let type_name = type_name(node.content_type)?;
                let name = node.metadata.name().unwrap_or(type_name);
                Some(OpenableBlock {
                    id: node.id,
                    block_type: node.content_type,
                    name,
                    detail,
                    at: None,
                })
            })
            .collect()
    })
    .unwrap_or_default();
    blocks.sort_by(|a, b| {
        (!open.contains(&a.id), &a.name, a.id).cmp(&(!open.contains(&b.id), &b.name, b.id))
    });
    blocks
}
