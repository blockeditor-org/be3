//! What a host and an app say to each other, in the host's terms: on the app's wire (`Wire`),
//! `AppCall` and `Heard`; on an editor's (`EditorWire`), `Outbound` and `EditorHeard`; and
//! visiting the block ids that cross the protocol (`BlockIds`).
use be_sdk_api::BlockIdRole;
use be_sdk_api::BlockLocation;
use be_sdk_api::Catalog;
use be_sdk_api::ChildStatus;
use be_sdk_api::EditorContext;
use be_sdk_api::EditorInstanceId;
use be_sdk_api::EditorState;
use be_sdk_api::Failure;
use be_sdk_api::Fonts;
use be_sdk_api::Hello;
use be_sdk_api::InputBatch;
use be_sdk_api::LayoutCommit;
use be_sdk_api::Opening;
use be_sdk_api::PickedBlock;
use be_sdk_api::Preferences;
use be_sdk_api::Rect;
use be_sdk_api::ScreenId;
use be_sdk_api::ScreenLayout;
use be_sdk_api::ScreenRequest;
use be_sdk_api::ViewRef;
use be_sdk_api::debug::debug::embed::Call as DebugCall;
use be_sdk_api::shell_types::ChildCreation;
use be_sdk_api::shell_types::DragStart;
use be_sdk_api::shell_types::EditorEvent;
use be_sdk_api::shell_types::ShellMessage;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq)]
pub enum Outbound {
    Open(Box<Opening>),
    /// What the app holds of an editor ends, before an `Open` it opens anew as.
    Anew(EditorInstanceId),
    /// What happened around an editor, for it to read in order (`editor-events-watch`).
    Event(EditorInstanceId, EditorEvent),
    Editor(EditorInstanceId, EditorCall),
}

#[derive(Clone, Debug, PartialEq)]
pub enum AppCall {
    Preferences(Preferences),
    UtcOffset(i32),
    Fonts(Fonts),
    Screens(Vec<ScreenRequest>),
    Configure(u64),
    Input(InputBatch),
    Draw {
        now_micros: u64,
        wall_micros: u64,
        seen: bool,
    },
    BlockTypes(Catalog),
    DebugTemplates(Vec<be_sdk_api::DebugTemplate>),
    Describe(bool),
    RunAction {
        view: ViewRef,
        id: String,
        anchor: Option<Rect>,
    },
    NodeAction {
        screen: ScreenId,
        request: be_sdk_api::accessibility::ActionRequest,
    },
    Paintings,
}

#[derive(Clone, Debug, PartialEq)]
pub enum EditorCall {
    ChildStatuses(Vec<ChildStatus>),
    /// What the host says of the editor now, which its context watch answers.
    Context(Box<EditorContext>),
    Watched {
        open: be_sdk_api::ops::MethodId,
        value: std::sync::Arc<Vec<u8>>,
    },
    Dock(be_sdk_api::DockUpdate),
}

#[derive(Clone, Debug, PartialEq)]
pub enum EditorAnswer {
    Created(Result<[u8; 16], Failure>),
    Regenerated(Result<(), Failure>),
}

impl Outbound {
    pub fn instance(&self) -> EditorInstanceId {
        match self {
            Self::Open(opening) => opening.instance,
            Self::Anew(instance) | Self::Event(instance, _) | Self::Editor(instance, _) => {
                *instance
            }
        }
    }
}

impl AppCall {
    /// Whether the app answers it with a frame that the host asks for (`Run::queue`), so the
    /// app asks none of its own: input and an action. be-sdk's
    /// `Delivery::comes_with_frame` is the app's side of the same rule.
    pub fn comes_with_frame(&self) -> bool {
        // No wildcard: a call added to the protocol says here whether it comes with one.
        match self {
            Self::Input(_) | Self::RunAction { .. } | Self::NodeAction { .. } => true,
            Self::Preferences(_)
            | Self::UtcOffset(_)
            | Self::Fonts(_)
            | Self::Screens(_)
            | Self::Configure(_)
            | Self::Draw { .. }
            | Self::BlockTypes(_)
            | Self::DebugTemplates(_)
            | Self::Describe(_)
            | Self::Paintings => false,
        }
    }
}

#[derive(Debug)]
pub enum Heard {
    Hello(Hello),
    Layout(ScreenLayout),
    FrameNeeded,
    MissingCharacters(Vec<char>),
    LaidOut(Box<LayoutCommit>),
    Presented(be_sdk_api::PresentCommit),
    ShutDown,
    Unanswered(String),
    /// What an editor told the shell.
    Told(EditorInstanceId, Vec<ShellMessage>),
    /// The app closed an editor, having sent the last of what it had to say.
    Closed(EditorInstanceId),
    Paintings(Vec<u8>),
}

/// What an app asks for an editor, and what it answers for it.
#[derive(Debug)]
pub enum EditorHeard {
    Answer(EditorAnswer),
    Blocks(be_sdk_api::blocks::embed::Call),
    /// The app opened a published watch: what opens it, and the watch's own op.
    Watch(be_sdk_api::ops::MethodId, be_sdk_api::ops::OpId),
    Unwatch(be_sdk_api::ops::MethodId),
    Published(be_sdk_api::ops::Started),
    Debug(DebugCall),
    Ended(be_sdk_api::ops::OpId),
    Service(be_sdk_api::host_services::embed::Call),
    Network(be_sdk_api::network::embed::Call),
    Withdrawn(be_sdk_api::ops::OpId),
}

pub type Visit<'a> = dyn FnMut(EditorInstanceId, BlockIdRole, &mut [u8; 16]) + 'a;

pub trait BlockIds {
    fn visit_block_ids(&mut self, visit: &mut Visit<'_>);
}

impl BlockIds for LayoutCommit {
    fn visit_block_ids(&mut self, visit: &mut Visit<'_>) {
        LayoutCommit::visit_block_ids(self, visit);
    }
}

/// Visits the blocks a clip item names, which cross the protocol in its
/// `refs` whatever its format: copied, dragged, rendered or pasted.
pub fn visit_refs(instance: EditorInstanceId, refs: &mut [Uuid], visit: &mut Visit<'_>) {
    for block in refs {
        let mut id = block.into_bytes();
        visit(instance, BlockIdRole::Existing, &mut id);
        *block = Uuid::from_bytes(id);
    }
}

/// The items pasted into an instance's screen, whose refs cross into it.
pub struct Pasted<'a> {
    pub instance: EditorInstanceId,
    pub items: Vec<&'a mut be_sdk_api::ClipItem>,
}

impl BlockIds for Pasted<'_> {
    fn visit_block_ids(&mut self, visit: &mut Visit<'_>) {
        for item in &mut self.items {
            visit_refs(self.instance, &mut item.refs, visit);
        }
    }
}

impl BlockIds for Outbound {
    fn visit_block_ids(&mut self, visit: &mut Visit<'_>) {
        match self {
            Self::Open(opening) => opening.visit_block_ids(visit),
            Self::Editor(instance, EditorCall::Context(context)) => {
                context.visit_block_ids(&mut |id| visit(*instance, BlockIdRole::Existing, id));
            }
            Self::Editor(instance, EditorCall::ChildStatuses(statuses)) => {
                for status in statuses {
                    status
                        .state
                        .visit_block_ids(&mut |id| visit(*instance, BlockIdRole::Existing, id));
                }
            }
            Self::Event(instance, EditorEvent::Drag(Some(drag))) => {
                for item in &mut drag.items {
                    visit_refs(*instance, &mut item.refs, visit);
                }
            }
            Self::Anew(_) | Self::Event(..) | Self::Editor(..) => {}
        }
    }
}

impl BlockIds for (EditorInstanceId, DebugCall) {
    fn visit_block_ids(&mut self, visit: &mut Visit<'_>) {
        if let (instance, DebugCall::SimulateAccess { block, .. }) = self {
            visit(*instance, BlockIdRole::Existing, block);
        }
    }
}

/// What the editor `instance` told the shell, as its root relays it (`be3:stack`'s
/// `tell-shell`): the block ids it names cross as a `Tell`'s do.
impl BlockIds for (EditorInstanceId, Vec<ShellMessage>) {
    fn visit_block_ids(&mut self, visit: &mut Visit<'_>) {
        let (instance, messages) = self;
        for message in messages {
            match message {
                ShellMessage::DragBlock(DragStart { block_id, .. }) => {
                    visit(*instance, BlockIdRole::Existing, block_id)
                }
                ShellMessage::CommitChild(ChildCreation {
                    parent: BlockLocation::Block(block_id),
                    ..
                })
                | ShellMessage::Picked(Ok(Some(PickedBlock { block_id, .. }))) => {
                    visit(*instance, BlockIdRole::Existing, block_id)
                }
                ShellMessage::Copy(copied) => {
                    for item in &mut copied.items {
                        visit_refs(*instance, &mut item.refs, visit);
                    }
                }
                _ => {}
            }
        }
    }
}

/// What the editor `instance` said of itself, as its root relays it (`be3:stack`'s
/// `report-editor`).
impl BlockIds for (EditorInstanceId, EditorState) {
    fn visit_block_ids(&mut self, visit: &mut Visit<'_>) {
        let (instance, state) = self;
        state.visit_block_ids(&mut |id| visit(*instance, BlockIdRole::Existing, id));
    }
}

impl BlockIds for (EditorInstanceId, EditorAnswer) {
    fn visit_block_ids(&mut self, visit: &mut Visit<'_>) {
        if let (instance, EditorAnswer::Created(Ok(block_id))) = self {
            visit(*instance, BlockIdRole::Existing, block_id);
        }
    }
}
