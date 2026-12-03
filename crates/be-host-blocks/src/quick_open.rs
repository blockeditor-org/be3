//! Quick open's blocks, as a host finds them for what a person types: those the graph holds
//! that an editor shows, ranked by name (be-lib-rank's fuzzy score), then the search index's
//! hits (guides/blocks/host.md, "Search"). be-host's own palette and the stack's instance, which
//! answers a root's `find-blocks`, both find them here. A block type's name comes from whoever
//! asks (`type_name`), which knows the apps' block types.

use uuid::Uuid;

/// A block quick open offers.
#[derive(Clone, Debug, PartialEq)]
pub struct OpenableBlock {
    pub id: Uuid,
    pub block_type: Uuid,
    pub name: String,
    /// What the row says under the name: where the block is (the name of the block holding
    /// it), or a search hit's matched text.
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
    })
}

/// Whether quick open can answer what is `typed` now, as `quick_open` would: at once for
/// nothing typed, else once the search index answered it.
pub fn ready(typed: &str) -> bool {
    search_ask(typed).is_none_or(|ask| be_host_stack::searched(&ask).is_some())
}

/// Quick open's blocks for what is `typed`, for an ask that cannot watch them: those of
/// `blocks` whose names match (`named`), then the search index's hits once it answered
/// (`ready`).
pub fn quick_open(
    blocks: &[OpenableBlock],
    typed: &str,
    type_name: impl Fn(Uuid) -> Option<String>,
) -> Vec<OpenableBlock> {
    let named = named(blocks, typed);
    match search_ask(typed).and_then(|ask| be_host_stack::searched(&ask)) {
        Some(found) => with_hits(named, found.hits, type_name),
        None => named,
    }
}

/// `blocks` fuzzily matched against what is `typed`, the best first; all of them, in order, for
/// nothing typed.
pub fn named(blocks: &[OpenableBlock], typed: &str) -> Vec<OpenableBlock> {
    if typed.trim().is_empty() {
        return blocks.to_vec();
    }
    let mut scored: Vec<(u32, &OpenableBlock)> = blocks
        .iter()
        .filter_map(|block| {
            let score = be_lib_rank::fuzzy_score(&block.name, &[], &block.detail, typed)?;
            Some((score, block))
        })
        .collect();
    scored.sort_by(|(a, _), (b, _)| b.cmp(a));
    scored.into_iter().map(|(_, block)| block.clone()).collect()
}

/// `blocks`, then the search index's `hits` that are not among them, in the index's order, each
/// named after its block (else its type) with the text around its match as its detail.
pub fn with_hits(
    mut blocks: Vec<OpenableBlock>,
    hits: Vec<be_host_stack::SearchHit>,
    type_name: impl Fn(Uuid) -> Option<String>,
) -> Vec<OpenableBlock> {
    for hit in hits {
        if blocks.iter().any(|block| block.id == hit.block) {
            continue;
        }
        let Some(node) = be_host_stack::node(hit.block) else {
            continue;
        };
        let Some(type_name) = type_name(node.content_type) else {
            continue;
        };
        blocks.push(OpenableBlock {
            id: node.id,
            block_type: node.content_type,
            name: node.metadata.name().unwrap_or(type_name),
            at: hit.matches.first().map(|range| be_sdk_api::SearchLocation {
                key: hit.key.clone(),
                text: hit.snippet[range.clone()].to_owned(),
            }),
            detail: hit.snippet,
        });
    }
    blocks
}

/// The blocks the graph holds that quick open offers by name: those in a folder or at the top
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
