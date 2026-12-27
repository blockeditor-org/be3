//! `Probe`, a block type whose merge over parts reaches past what it was handed: it reads the
//! part its content names (any part, of any block) and makes a part writer (a call other than
//! `read-part`) under the request, and fails with what the host answered both, so a test sees the host
//! refuse them. Its searchable text breaks every rule a type should keep, for the host to
//! enforce: `PROBE_ANSWERS` says what it answers.

use be_wasm_schema::Schema;
use std::collections::HashSet;

use be_block_commit::MergeResult;
use be_block_content::{
    BlockContent, ContentError, LiveEdit, Loads, Merge, MergeParts, PartReader, PartRef,
    SearchDocument,
};
use be_sdk_type_api::host::guest as host;
use be_sdk_type_api::ops::guest as ops;
use uuid::Uuid;

#[derive(Clone, Debug, Default, Schema)]
#[schema(unfrozen)]
pub struct Probe {
    /// The part its merge reads.
    pub target: Option<PartRef>,
}

impl BlockContent for Probe {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x9e0b_e000_0000_4000_8000_7e57_0000_0011);

    const LOADS: Loads = Loads::FirstPart;

    fn encode(&self) -> Vec<u8> {
        be_wasm_schema::encode(self).unwrap_or_default()
    }

    fn decode(bytes: &[u8]) -> Result<Self, ContentError> {
        be_wasm_schema::decode(bytes).map_err(|_| ContentError::Malformed("probe"))
    }

    /// Whatever it is asked, `PROBE_ANSWERS` with what `reach` answered as the body of
    /// `REACHED` and its target as the source of `FOREIGN`, every body given in full.
    fn search_text(
        &self,
        _: Option<&HashSet<String>>,
        _: &HashSet<PartRef>,
        parts: PartReader,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<Vec<SearchDocument>, String>>>> {
        let target = self.target;
        let reached = reach(target, parts);
        Box::pin(async move {
            let reached = reached.await;
            Ok(PROBE_ANSWERS
                .iter()
                .map(|key| SearchDocument {
                    key: (*key).to_owned(),
                    source: (*key == FOREIGN).then_some(target).flatten(),
                    name: None,
                    body: Some(match *key {
                        REACHED => reached.clone(),
                        _ => "probed".to_owned(),
                    }),
                })
                .collect())
        })
    }
}

/// What a probe's `search_text` answers, by key: `REPEATED` twice.
pub const PROBE_ANSWERS: [&str; 4] = [REACHED, FOREIGN, REPEATED, REPEATED];
pub const REACHED: &str = "reached";
pub const FOREIGN: &str = "foreign";
pub const REPEATED: &str = "repeated";

impl LiveEdit for Probe {
    type Op = Option<PartRef>;

    be_block_content::names_no_positions!();

    fn locked(&self, _: &Option<PartRef>) -> be_block_content::Locked {
        be_block_content::Locked::Nothing
    }

    fn apply(&mut self, operation: &Option<PartRef>) {
        self.target = *operation;
    }
}

impl Merge for Probe {
    fn merge3(_: &Self, ours: &Self, _: &Self) -> MergeResult<Self> {
        MergeResult::Clean(ours.clone())
    }
}

/// What the host answered a probe's call other than `read-part` and its read of the target,
/// as `call: …; read: …`. Made while its request's future runs.
fn reach(target: Option<PartRef>, parts: PartReader) -> impl Future<Output = String> + 'static {
    let request = ops::request();
    async move {
        // A resource, whose methods have it as their parent rather than the request.
        let writer = match request {
            Some(request) => ops::with_parent(request, host::PartWriter::new),
            None => host::PartWriter::new(),
        };
        writer.write(b"a probe".to_vec()).detach();
        let called = writer.finish().await;
        drop(writer);
        let read = match target {
            Some(target) => parts.read_all(target).await.map(|bytes| bytes.len()),
            None => Err("no target".to_owned()),
        };
        format!("call: {called:?}; read: {read:?}")
    }
}

/// A probe's merge fails with what `reach` answers.
impl MergeParts for Probe {
    fn merge_parts(
        _: Self,
        ours: Self,
        _: Self,
        parts: PartReader,
    ) -> std::pin::Pin<Box<dyn Future<Output = Result<MergeResult<Self>, String>>>> {
        let reached = reach(ours.target, parts);
        Box::pin(async move { Err(reached.await) })
    }
}

be_sdk_type_guest::be_block_types![Probe { merge_parts }];
