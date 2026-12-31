//! What the editor drawing a picture was given of other blocks than its own (`Given`): the picture
//! may show any of it. One given nothing is shared with whoever reads its block; any other stays on
//! the device that drew it, stale once something it was given stands otherwise (`now`), and gone
//! once some of it cannot be read any more (projects/be3/guides/blocks/host.md, "Thumbnails").

use std::collections::BTreeMap;

use be_block_content::THUMBNAIL;
use be_lib_parts::Hash;
use be_sdk_api::{BlockInfo, BlockQuery, Failure};
use be_wasm_stack_api::{Given, GivenOf};
use uuid::Uuid;

/// What one editor was given so far, each as it stood when it was first: what changed while it drew
/// leaves its picture stale rather than wrongly current.
#[derive(Clone, Debug, Default)]
pub struct Counted(BTreeMap<GivenOf, Vec<u8>>);

/// The most blocks listed for one editor whose access is followed: what a longer list says is
/// followed all the same (`GivenOf::Listing`).
const MOST_FOLLOWED: usize = 1024;

impl Counted {
    /// It asked for `block`'s content.
    pub fn content(&mut self, block: Uuid) {
        self.of(GivenOf::Content(block));
    }

    /// It was given `listed`, the answer to `query`, being an editor of `own`.
    pub fn listed(
        &mut self,
        own: Uuid,
        query: BlockQuery,
        listed: &Result<Vec<BlockInfo>, Failure>,
    ) {
        let own_alone = match query {
            BlockQuery::Block(block) => block == own,
            // What its own content says, which is not all if some of them are not listed.
            // Its thumbnail, which its metadata names, is not of its content.
            BlockQuery::References(block) if block == own => crate::node(own)
                .is_some_and(|node| node.references.is_some() && node.contents().is_empty()),
            _ => false,
        };
        if own_alone {
            return;
        }
        let was = match listed {
            Ok(blocks) => hash(blocks),
            Err(_) => UNKNOWN.to_vec(),
        };
        let held = self.0.entry(GivenOf::Listing(be_wasm_ops::encode(&query)));
        let held = held.or_insert_with(|| UNKNOWN.to_vec());
        if *held == UNKNOWN {
            *held = was;
        }
        for block in listed.iter().flatten() {
            if self.0.len() >= MOST_FOLLOWED {
                return;
            }
            if block.block_id != own {
                self.of(GivenOf::Access(block.block_id));
            }
        }
    }

    /// It was given something else, which is not told apart.
    pub fn other(&mut self) {
        self.of(GivenOf::Other);
    }

    fn of(&mut self, of: GivenOf) {
        if !self.0.contains_key(&of) {
            let was = now(&of).unwrap_or_default();
            self.0.insert(of, was);
        }
    }

    /// What it was given. A block not listed as it was asked for is as it stands now.
    pub fn given(&self) -> Vec<Given> {
        let given = self.0.iter();
        given
            .map(|(of, was)| Given {
                of: of.clone(),
                was: match was.is_empty() {
                    true => now(of).unwrap_or_default(),
                    false => was.clone(),
                },
            })
            .collect()
    }
}

/// How something stands that is as it never stood: no hash or head is a byte long.
pub(crate) const UNKNOWN: &[u8] = &[1];

/// How a readable block with no content stands.
pub(crate) const NO_CONTENT: &[u8] = &[0];

/// How `of` stands now, empty for a block this account may not read, or that is gone. None for what
/// is not known, as not listed here, or not followed.
pub fn now(of: &GivenOf) -> Option<Vec<u8>> {
    let readable = |block: Uuid, listed: bool| match crate::node(block) {
        Some(node) => Some(Some(node).filter(|node| node.access.can_view())),
        None => listed.then_some(None),
    };
    match of {
        GivenOf::Content(block) => {
            let listed = crate::ready(crate::Query::Block(*block));
            Some(match readable(*block, listed)? {
                Some(node) => node.head.map_or_else(|| NO_CONTENT.to_vec(), head_bytes),
                None => Vec::new(),
            })
        }
        GivenOf::Access(block) => Some(match readable(*block, false)? {
            Some(_) => NO_CONTENT.to_vec(),
            None => Vec::new(),
        }),
        GivenOf::Listing(query) => {
            let query = query_in(query)?;
            crate::ready(crate::app_graph::query_of(query))
                .then(|| hash(&crate::app_graph::answer(query)))
        }
        GivenOf::Other => None,
    }
}

/// What the stack is to list for how `of` stands to be known: a block whose access alone matters
/// is listed with others.
pub(crate) fn listed_by(of: &GivenOf) -> Option<crate::Query> {
    match of {
        GivenOf::Content(block) => Some(crate::Query::Block(*block)),
        GivenOf::Listing(query) => query_in(query).map(crate::app_graph::query_of),
        GivenOf::Access(_) | GivenOf::Other => None,
    }
}

/// The query that `GivenOf::Listing` names.
fn query_in(encoded: &[u8]) -> Option<BlockQuery> {
    be_wasm_ops::decode(encoded)
}

pub(crate) fn head_bytes(head: be_block_commit::CommitId) -> Vec<u8> {
    head.hash().as_bytes().to_vec()
}

/// What `blocks` say but for their thumbnails, which each drawing would change, and for whether
/// they are out of reach, which goes with the connection.
fn hash(blocks: &[BlockInfo]) -> Vec<u8> {
    let mut blocks = blocks.to_vec();
    for block in &mut blocks {
        block.metadata.defined.remove(&THUMBNAIL.id);
        block.out_of_reach = false;
    }
    Hash::of(&be_wasm_ops::encode(&blocks)).as_bytes().to_vec()
}
