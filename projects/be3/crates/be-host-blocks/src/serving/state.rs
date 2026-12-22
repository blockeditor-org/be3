//! What the host keeps of an instance apart from its screens and its blocks
//! (`InstanceState`), with no beui, so a forwarded instance is served without them.

use be_lib_geometry::Vec2;
use be_lib_stable_hash::{HashMap, HashSet};
use be_sdk_api::{
    BlockPick, ChildId, ChildStatus, DialogAnswer, EditorContext, EditorState, ViewId,
};

use be_host_grants::published::Watched;

/// What the host keeps of an instance apart from its screens and its blocks: whether it opened,
/// what it says of itself and what it was last told, how its dialog was answered, the artifact it
/// was opened on, and the interfaces it watches.
#[derive(Default)]
pub struct InstanceState {
    pub opened: bool,
    /// What it last said of itself, as its root relayed it.
    pub said: EditorState,
    /// What the host last said of it, none until it opened.
    pub context: Option<EditorContext>,
    /// How it asked to be closed as a dialog, once it did.
    pub answer: Option<DialogAnswer>,
    /// What it picked, once it did.
    pub picked: Option<BlockPick>,
    /// The exporter of the artifact it was opened on, and that artifact's settings as saved.
    pub exporter: String,
    pub settings: Vec<u8>,
    /// Whether it shows within an editor that presents.
    pub presented: bool,
    /// The size its root laid it out at, for one its placer sizes.
    pub size: Option<Vec2>,
    /// The statuses last reported of the children it placed in each view.
    pub statuses: HashMap<ViewId, HashMap<ChildId, ChildStatus>>,
    pub published: Watched,
    /// The requests for renders of copied representations still waiting for an answer.
    pub renders: HashSet<u64>,
    pub next_render: u64,
}
