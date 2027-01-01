use crate::{
    ArtifactState, BlockCommand, BlockFilter, BlockInfo, BlockParent, BlockQuery, BlockSize,
    ChildContent, ChildPlacements, EditorContext, EditorInstanceId, EditorState, Focus,
    LayoutCommit, Opening, OpeningKind, PickPurpose, SearchResults, VersionCommand,
    blocks::OpenRequest,
};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BlockIdRole {
    Existing,
    Created,
}

type Visit<'a> = dyn FnMut(EditorInstanceId, BlockIdRole, &mut Uuid) + 'a;

impl LayoutCommit {
    pub fn visit_block_ids(&mut self, visit: &mut Visit<'_>) {
        for placements in &mut self.children {
            placements.visit_block_ids(visit);
        }
        for editor in &mut self.editors {
            let instance = editor.instance;
            editor
                .state
                .visit_block_ids(&mut |id| visit(instance, BlockIdRole::Existing, id));
        }
    }
}

impl ChildPlacements {
    fn visit_block_ids(&mut self, visit: &mut Visit<'_>) {
        for child in &mut self.children {
            match &mut child.content {
                ChildContent::Block {
                    block_id,
                    view_block,
                    ..
                } => {
                    visit(self.instance, BlockIdRole::Existing, block_id);
                    if let Some(view_block) = view_block {
                        visit(self.instance, BlockIdRole::Existing, view_block);
                    }
                }
                ChildContent::Host(_)
                | ChildContent::Window(_)
                | ChildContent::Creation { .. }
                | ChildContent::DockTab(_) => {}
                ChildContent::ArtifactSettings { block_id }
                | ChildContent::Rename(block_id)
                | ChildContent::Export { block_id, .. } => {
                    visit(self.instance, BlockIdRole::Existing, block_id);
                }
                ChildContent::Picker { filter, parent, .. } => {
                    let instance = self.instance;
                    let mut existing = |id: &mut Uuid| visit(instance, BlockIdRole::Existing, id);
                    picked(filter, &mut existing);
                    location(parent, &mut existing);
                }
            }
        }
    }
}

impl Opening {
    pub fn visit_block_ids(&mut self, visit: &mut Visit<'_>) {
        let instance = self.instance;
        let mut existing = |id: &mut Uuid| visit(instance, BlockIdRole::Existing, id);
        self.context.visit_block_ids(&mut existing);
        (self.settings.iter_mut()).for_each(|(block, _)| existing(block));
        match &mut self.kind {
            OpeningKind::Block(open) => {
                existing(&mut open.block_id);
                open.view_block.iter_mut().for_each(existing);
            }
            OpeningKind::Artifact(open) | OpeningKind::ArtifactSettings(open) => {
                existing(&mut open.block_id);
                existing(&mut open.source);
            }
            OpeningKind::Picker(open) => {
                picked(&mut open.filter, &mut existing);
                location(&mut open.parent, &mut existing);
            }
            OpeningKind::Rename(open) => existing(&mut open.block_id),
            OpeningKind::Export(open) => existing(&mut open.block_id),
            OpeningKind::Host(open) => existing(&mut open.block_id),
            OpeningKind::Join(open) => existing(&mut open.block_id),
            OpeningKind::Creation(_) => {}
        }
    }
}

impl EditorContext {
    pub fn visit_block_ids(&mut self, visit: &mut impl FnMut(&mut Uuid)) {
        self.focus
            .iter_mut()
            .for_each(|focus| focused(focus, visit));
    }
}

impl EditorState {
    pub fn visit_block_ids(&mut self, visit: &mut impl FnMut(&mut Uuid)) {
        self.focus
            .iter_mut()
            .for_each(|focus| focused(focus, visit));
    }
}

fn focused(focus: &mut Focus, visit: &mut impl FnMut(&mut Uuid)) {
    focus.block_id.iter_mut().for_each(&mut *visit);
    focus.via.iter_mut().for_each(visit);
}

fn picked(filter: &mut BlockFilter, visit: &mut impl FnMut(&mut Uuid)) {
    filter.excluded.iter_mut().for_each(&mut *visit);
    match &mut filter.purpose {
        PickPurpose::Put => {}
        PickPurpose::New(place) => location(place, visit),
        PickPurpose::GoTo { place, recent } => {
            location(place, visit);
            recent.iter_mut().for_each(visit);
        }
        PickPurpose::Move(moved) => {
            for block in moved {
                visit(&mut block.block_id);
                location(&mut block.from, visit);
            }
        }
    }
}

fn location(location: &mut BlockParent, visit: &mut impl FnMut(&mut Uuid)) {
    if let BlockParent::Block(block_id) = location {
        visit(block_id);
    }
}

impl crate::host_services::embed::Call {
    pub fn visit_block_ids(&mut self, visit: &mut impl FnMut(&mut Uuid)) {
        match self {
            Self::ListRevisions { block, .. }
            | Self::RevisionPreviewNew { block, .. }
            | Self::RestoreRevision { block, .. }
            | Self::ExportBlock { block, .. }
            | Self::ReadPlainFile { block, .. }
            | Self::ListAccess { block, .. }
            | Self::SetAccess { block, .. }
            | Self::TransferOwnership { block, .. }
            | Self::AcceptOwnership { block, .. }
            | Self::MakeContactLink { block, .. }
            | Self::ListShareLinks { block, .. }
            | Self::MakeShareLink { block, .. }
            | Self::RevokeShareLink { block, .. }
            | Self::CreateBlockAgent { block, .. }
            | Self::SetMute { block, .. } => visit(block),
            Self::ImportBlocks { parent, .. } => location(parent, visit),
            Self::CutBlocks { blocks, holder, .. } => {
                blocks.iter_mut().for_each(&mut *visit);
                visit(holder);
            }
            Self::CountGaining { blocks, place, .. } => {
                blocks.iter_mut().for_each(&mut *visit);
                visit(place);
            }
            Self::PasteBlocks { blocks, parent, .. } => {
                blocks.iter_mut().for_each(&mut *visit);
                location(parent, visit);
            }
            Self::CopyBlocks { source, parent, .. } => {
                visit(source);
                location(parent, visit);
            }
            Self::PickFile { .. }
            | Self::StepChanges { .. }
            | Self::ChangesMade { .. }
            | Self::RevisionPreviewOpened { .. }
            | Self::SaveFile { .. }
            | Self::FileOfContent { .. }
            | Self::RotateAgentToken { .. }
            | Self::RemoveAgent { .. }
            | Self::TerminalHostBinary { .. }
            | Self::TerminalHostBuild { .. }
            | Self::ListData { .. }
            | Self::SetPushDevice { .. }
            | Self::KeepStorage { .. }
            | Self::SetPhoneLayout { .. }
            | Self::ReadData { .. }
            | Self::LookUp { .. } => {}
        }
    }
}

type Ids<'a> = dyn FnMut(BlockIdRole, &mut Uuid) + 'a;

impl BlockParent {
    pub fn visit_block_ids(&mut self, visit: &mut Ids<'_>) {
        if let Self::Block(block_id) = self {
            visit(BlockIdRole::Existing, block_id);
        }
    }
}

impl BlockQuery {
    pub fn visit_block_ids(&mut self, visit: &mut Ids<'_>) {
        match self {
            Self::Children(block_id)
            | Self::References(block_id)
            | Self::Backrefs(block_id)
            | Self::Parents(block_id)
            | Self::Block(block_id)
            | Self::OpenSettings(block_id) => visit(BlockIdRole::Existing, block_id),
            Self::Roots | Self::Detached | Self::Shared | Self::Unfiled | Self::OwnerOffers => {}
        }
    }
}

impl BlockInfo {
    pub fn visit_block_ids(&mut self, visit: &mut Ids<'_>) {
        visit(BlockIdRole::Existing, &mut self.block_id);
        if let Some(parent) = &mut self.parent {
            parent.visit_block_ids(visit);
        }
        for reference in &mut self.references {
            visit(BlockIdRole::Existing, reference);
        }
    }
}

impl BlockSize {
    pub fn visit_block_ids(&mut self, visit: &mut Ids<'_>) {
        visit(BlockIdRole::Existing, &mut self.block_id);
    }
}

impl SearchResults {
    pub fn visit_block_ids(&mut self, visit: &mut Ids<'_>) {
        for named in &mut self.names {
            visit(BlockIdRole::Existing, &mut named.block_id);
            if let Some(parent) = &mut named.parent {
                parent.visit_block_ids(visit);
            }
        }
        for hit in &mut self.hits {
            visit(BlockIdRole::Existing, &mut hit.block_id);
        }
    }
}

impl ArtifactState {
    pub fn visit_block_ids(&mut self, visit: &mut Ids<'_>) {
        visit(BlockIdRole::Existing, &mut self.block_id);
        visit(BlockIdRole::Existing, &mut self.source);
    }
}

impl crate::AccessListing {
    pub fn visit_block_ids(&mut self, visit: &mut Ids<'_>) {
        for grant in &mut self.grants {
            if let Some(source) = &mut grant.source {
                visit(BlockIdRole::Existing, source);
            }
        }
    }
}

impl OpenRequest {
    pub fn of(block_id: Uuid, block_type: Uuid) -> Self {
        Self {
            block_id,
            block_type,
            via: None,
            editor: None,
            at: None,
            keyboard: false,
            page: None,
            lifted: None,
            from: None,
        }
    }

    pub fn visit_block_ids(&mut self, visit: &mut Ids<'_>) {
        visit(BlockIdRole::Existing, &mut self.block_id);
        if let Some(via) = &mut self.via {
            visit(BlockIdRole::Existing, via);
        }
    }
}

impl BlockCommand {
    pub fn visit_block_ids(&mut self, visit: &mut Ids<'_>) {
        match self {
            Self::Unlink { container } => visit(BlockIdRole::Existing, container),
            Self::Delete { source, .. } => source.visit_block_ids(visit),
            Self::Move {
                source,
                destination,
                ..
            } => {
                source.visit_block_ids(visit);
                visit(BlockIdRole::Existing, destination);
            }
            Self::Reorder {
                parent,
                from,
                after,
                ..
            } => {
                visit(BlockIdRole::Existing, parent);
                for sibling in [from, after].into_iter().flatten() {
                    visit(BlockIdRole::Existing, sibling);
                }
            }
            Self::Place { parent, .. } => parent.visit_block_ids(visit),
            Self::Version(command) => command.visit_block_ids(visit),
            Self::SetParent(parent) => parent.visit_block_ids(visit),
            Self::Undo
            | Self::Redo
            | Self::History(_)
            | Self::Artifact { .. }
            | Self::Restore { .. }
            | Self::Share
            | Self::Export(_)
            | Self::Leave
            | Self::CloseEditor
            | Self::Define { .. }
            | Self::TellMember(_)
            | Self::TellHost(_)
            | Self::KeepHosting(_) => {}
        }
    }
}

impl BlockCommand {
    /// Whether a host component may act so on a block in its reach
    /// (`Call::may_be_made_by_a_host`): never to leave or share it, close an editor, regenerate
    /// artifacts, or reach anything the command finds or places itself.
    fn may_be_made_by_a_host(&self) -> bool {
        let block = |location: &BlockParent| matches!(location, BlockParent::Block(_));
        match self {
            Self::Undo
            | Self::Redo
            | Self::History(_)
            | Self::Unlink { .. }
            | Self::Reorder { .. }
            | Self::Restore { .. }
            | Self::Define { .. }
            | Self::TellMember(_) => true,
            Self::Delete { source, .. } | Self::Move { source, .. } => block(source),
            Self::SetParent(parent) | Self::Place { parent, .. } => block(parent),
            Self::Version(command) => command.may_be_made_by_a_host(),
            // An account-wide membership change, a person's dialog or editor, artifacts made
            // where the service places them, and a Join member's side of the channel.
            Self::Leave
            | Self::Share
            | Self::Export(_)
            | Self::CloseEditor
            | Self::Artifact { .. }
            | Self::TellHost(_)
            | Self::KeepHosting(_) => false,
        }
    }
}

impl VersionCommand {
    /// Within a checkout the host reaches; never a new block the service places (a fork, a
    /// checkout, a branch) nor the upstream repository.
    fn may_be_made_by_a_host(&self) -> bool {
        match self {
            Self::Adopt { .. }
            | Self::Resolve { .. }
            | Self::Finish { .. }
            | Self::Update
            | Self::Switch { .. }
            | Self::Discard { .. }
            | Self::Merge { .. }
            | Self::Undo { .. } => true,
            Self::CreateBranch { .. }
            | Self::NewCheckout { .. }
            | Self::Fork
            | Self::PullUpstream
            | Self::PushUpstream => false,
        }
    }

    pub fn visit_block_ids(&mut self, visit: &mut Ids<'_>) {
        match self {
            Self::Adopt { block_id } | Self::Resolve { block_id, .. } => {
                visit(BlockIdRole::Existing, block_id);
            }
            Self::Finish { .. }
            | Self::Update
            | Self::Switch { .. }
            | Self::CreateBranch { .. }
            | Self::Discard { .. }
            | Self::Merge { .. }
            | Self::Undo { .. }
            | Self::NewCheckout { .. }
            | Self::Fork
            | Self::PullUpstream
            | Self::PushUpstream => {}
        }
    }
}

impl crate::blocks::embed::Call {
    pub fn visit_block_ids(&mut self, visit: &mut Ids<'_>) {
        let existing = BlockIdRole::Existing;
        match self {
            Self::CreateBlock { block, parent, .. }
            | Self::CreateBlockOfFile { block, parent, .. } => {
                parent.visit_block_ids(visit);
                visit(BlockIdRole::Created, block);
            }
            Self::WriteContent { block, .. } | Self::ReplicaNew { block, .. } => {
                visit(existing, block)
            }
            Self::Act { block, command, .. } => {
                visit(existing, block);
                command.visit_block_ids(visit);
            }
            Self::OpenBlock { request, .. } => request.visit_block_ids(visit),
            Self::Watch { subject, .. } => match subject {
                crate::blocks::BlockSubject::Blocks(query)
                | crate::blocks::BlockSubject::Sizes(query) => query.visit_block_ids(visit),
                crate::blocks::BlockSubject::History(block)
                | crate::blocks::BlockSubject::Head(block)
                | crate::blocks::BlockSubject::Artifact(block) => visit(existing, block),
                crate::blocks::BlockSubject::Version | crate::blocks::BlockSubject::Members => {}
            },
            Self::Search { asked, .. } => {
                let ids = asked.within.iter_mut().chain(&mut asked.except);
                ids.for_each(|id| visit(existing, id));
                if let Some(BlockParent::Block(outside)) = &mut asked.outside {
                    visit(existing, outside);
                }
            }
            Self::ReplicaFrames { .. } | Self::ReplicaSend { .. } | Self::ShowRequests { .. } => {}
        }
    }

    /// Whether a host component, which reaches only its own block and the blocks below it and
    /// has no person before it, may make the call (projects/be3/guides/apps/host_services.md, "Host
    /// components"); the block ids it names are checked against that reach apart. Every variant
    /// is decided here, with no wildcard, so a new one is refused until someone decides.
    pub fn may_be_made_by_a_host(&self) -> bool {
        let block = |location: &BlockParent| matches!(location, BlockParent::Block(_));
        match self {
            Self::CreateBlock { parent, .. } | Self::CreateBlockOfFile { parent, .. } => {
                block(parent)
            }
            Self::Act { command, .. } => command.may_be_made_by_a_host(),
            Self::Watch { subject, .. } => match subject {
                crate::blocks::BlockSubject::Blocks(query)
                | crate::blocks::BlockSubject::Sizes(query) => match query {
                    BlockQuery::Children(_)
                    | BlockQuery::References(_)
                    | BlockQuery::Backrefs(_)
                    | BlockQuery::Parents(_)
                    | BlockQuery::Block(_)
                    | BlockQuery::OpenSettings(_) => true,
                    BlockQuery::Roots
                    | BlockQuery::Detached
                    | BlockQuery::Shared
                    | BlockQuery::Unfiled
                    | BlockQuery::OwnerOffers => false,
                },
                crate::blocks::BlockSubject::History(_)
                | crate::blocks::BlockSubject::Head(_)
                | crate::blocks::BlockSubject::Artifact(_)
                | crate::blocks::BlockSubject::Version => true,
                // Names are for a person to read, and a host has none before it.
                crate::blocks::BlockSubject::Members => false,
            },
            Self::Search { asked, .. } => asked.within.is_some(),
            Self::WriteContent { .. }
            | Self::ReplicaNew { .. }
            | Self::ReplicaFrames { .. }
            | Self::ReplicaSend { .. }
            | Self::ShowRequests { .. } => true,
            // Shows a block to a person.
            Self::OpenBlock { .. } => false,
        }
    }

    pub fn changes(&self) -> bool {
        matches!(
            self,
            Self::CreateBlock { .. }
                | Self::CreateBlockOfFile { .. }
                | Self::WriteContent { .. }
                | Self::Act { .. }
                | Self::OpenBlock { .. }
        )
    }
}
