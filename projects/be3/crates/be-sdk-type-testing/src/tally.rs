//! `Tally`, a counter whose session state can be made as large as a test needs, so the order
//! restarts once it is sealed (`RESTART_STATE_BYTES`): a test of what a restart does to edits
//! on their way.

use be_block_commit::MergeResult;
use be_block_content::{BlockContent, ContentError, LiveEdit, Merge};
use be_wasm_schema::Schema;
use uuid::Uuid;

#[derive(Clone, Debug, Default, Schema)]
#[schema(unfrozen)]
pub struct Tally {
    pub count: i64,
    /// How many bytes its session state holds: only the session keeps them, so a restart,
    /// which loads the content from a commit, drops them.
    #[schema(with = u64)]
    pub state: usize,
}

#[derive(Clone, Debug, Schema)]
#[schema(unfrozen, closed)]
pub enum TallyOp {
    Add(i64),
    /// Grows the session state by this many bytes.
    Grow(#[schema(with = u64)] usize),
}

impl BlockContent for Tally {
    const CONTENT_TYPE: Uuid = Uuid::from_u128(0x9e0b_e000_0000_4000_8000_7e57_0000_0021);

    fn encode(&self) -> Vec<u8> {
        be_wasm_schema::encode(self).unwrap_or_default()
    }

    fn decode(bytes: &[u8]) -> Result<Self, ContentError> {
        be_wasm_schema::decode(bytes).map_err(|_| ContentError::Malformed("tally"))
    }
}

impl LiveEdit for Tally {
    type Op = TallyOp;

    fn locked(&self, _: &TallyOp) -> be_block_content::Locked {
        be_block_content::Locked::Nothing
    }

    fn apply(&mut self, operation: &TallyOp) {
        match operation {
            TallyOp::Add(by) => self.count += by,
            TallyOp::Grow(by) => self.state += by,
        }
    }

    fn follow(&mut self, other: &Self) {
        self.clone_from(other);
    }

    fn carry_over(operation: &TallyOp, _: &Self, _: &Self, _: u64) -> Option<TallyOp> {
        Some(operation.clone())
    }

    fn lands(&self, _: &TallyOp) -> bool {
        true
    }

    fn holds(&self, _: &TallyOp) -> bool {
        true
    }

    fn names_positions() -> bool {
        true
    }

    fn session_state(&self) -> Vec<u8> {
        vec![0; self.state]
    }

    fn session_schema() -> String {
        "a byte for each grown".to_owned()
    }

    fn adopt_session_state(&mut self, state: &[u8]) -> Result<(), ContentError> {
        self.state = state.len();
        Ok(())
    }
}

impl Merge for Tally {
    fn merge3(base: &Self, ours: &Self, theirs: &Self) -> MergeResult<Self> {
        MergeResult::Clean(Self {
            count: ours.count + theirs.count - base.count,
            state: ours.state,
        })
    }
}

be_sdk_type_guest::be_block_types![Tally];
