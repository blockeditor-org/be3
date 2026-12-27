use be_sdk_api::BlockCommand;
use be_sdk_api::BlockIdRole;
use be_sdk_api::ReplicaFrame;
use be_sdk_api::blocks::BlockHistory;
use be_sdk_api::blocks::BlockValue;
use be_sdk_api::blocks::OpenRequest;
use be_sdk_api::blocks::ShowRequest;
use be_sdk_api::blocks::embed::Call;
use be_sdk_api::ops::OpError;
use be_sdk_api::ops::OpId;
use be_sdk_app_host::blocks::{
    self as dispatch, BlockStore, Created, CreatedOfFile, EditorBlocks, Subject, Written,
};
use uuid::Uuid;

use crate::transfers::{Changes, Redefinition};

use super::{
    ContentLink, EditorInstanceId, InstanceBlocks, InstanceRole, ServedEvent, Serving, ServingHost,
    editable,
};

pub type Translate<'a> = dyn FnMut(BlockIdRole, &mut [u8; 16]) + 'a;

impl InstanceBlocks {
    fn artifact_blocks(&self) -> Vec<Uuid> {
        let mut blocks: Vec<Uuid> = self
            .held
            .watching()
            .filter_map(|watched| match watched {
                Subject::Artifact(block) => Some(block),
                _ => None,
            })
            .collect();
        blocks.sort();
        blocks.dedup();
        blocks
    }

    pub(super) fn history(&self, block: Uuid) -> BlockHistory {
        let history = be_host_stack::history(block);
        BlockHistory {
            head: be_host_stack::node(block)
                .and_then(|node| node.head)
                .map(|head| *head.hash().as_bytes()),
            can_undo: history.can_undo,
            can_redo: history.can_redo,
            restarted_at: history.restarted_at.map(|commit| *commit.hash().as_bytes()),
            lost_edits: history.lost_edits,
        }
    }
}

impl Serving {
    /// What the host records as having made a block this runtime's app creates, imports or
    /// copies (`CREATED_BY`): its manifest id, never what the app says.
    pub(super) fn created_by(&self) -> Option<String> {
        (!self.app_id.is_empty()).then(|| self.app_id.clone())
    }

    pub fn scope(&self, instance: EditorInstanceId) -> Option<be_host_stack::Scope> {
        let block = self.blocks.get(&instance)?.role.block()?.id;
        let source = be_host_stack::revisions::source(block).unwrap_or(block);
        be_host_stack::with_graph(|graph| graph.scope_of(source)).flatten()
    }

    pub fn translated(
        scope: Option<be_host_stack::Scope>,
        inward: bool,
        visit: impl FnOnce(&mut Translate<'_>),
    ) {
        let Some(scope) = scope else {
            return;
        };
        be_host_stack::with_graph(|graph| {
            visit(&mut |role, id| {
                let block = Uuid::from_bytes(*id);
                let translated = match inward {
                    true => graph.to_real(scope, block, role),
                    false => graph.to_local(scope, block),
                };
                *id = translated.into_bytes();
            });
        });
    }

    /// One `be3:blocks` call, through the library's dispatcher (`be_sdk_app_host::blocks`) over
    /// this runtime's `BlockStore`. Whether it changed what the host shows.
    pub fn blocks_call(
        &mut self,
        host: &mut impl ServingHost,
        instance: EditorInstanceId,
        call: Call,
    ) -> bool {
        let dispatched = dispatch::call(
            &mut Store {
                serving: self,
                host,
            },
            instance,
            call,
        );
        match dispatched.reply {
            Some(dispatch::Reply::Answer(op, outcome)) => self.services.answers.push((op, outcome)),
            Some(dispatch::Reply::Accepted(op)) => self.accepted.push(op),
            None => {}
        }
        dispatched.changed
    }

    pub fn ended(&mut self, host: &mut impl ServingHost, op: OpId) {
        if self.fetch_ended(op) || self.preview_ended(op) {
            return;
        }
        dispatch::ended(
            &mut Store {
                serving: self,
                host,
            },
            op,
        );
        self.owners.remove(&op);
    }

    pub fn answers(
        &mut self,
        host: &mut impl ServingHost,
        waiting: &[OpId],
    ) -> Vec<(OpId, Vec<u8>)> {
        dispatch::answers(
            &mut Store {
                serving: self,
                host,
            },
            waiting,
        )
    }

    pub fn relay(&mut self, mut send: impl FnMut(OpId, &ReplicaFrame) -> bool) {
        for instance in &self.relaying {
            if let Some(entry) = self.blocks.get_mut(instance) {
                entry.relay_frames(*instance, &mut send);
            }
        }
    }

    pub fn take_accepted(&mut self) -> Vec<OpId> {
        std::mem::take(&mut self.accepted)
    }

    /// Asks a shell to show a block's version history, at `commit` when named.
    pub fn show_history(
        &mut self,
        instance: EditorInstanceId,
        block: Uuid,
        commit: Option<[u8; 32]>,
    ) {
        if let Some(entry) = self.blocks.get_mut(&instance) {
            ShowRequest::queue(
                &mut entry.shows,
                ShowRequest::History(be_sdk_api::blocks::HistoryRequest {
                    block_id: block.into_bytes(),
                    commit,
                }),
            );
        }
    }

    pub fn show_panel(&mut self, instance: EditorInstanceId, panel: be_sdk_api::HostPanel) {
        if let Some(entry) = self.blocks.get_mut(&instance) {
            ShowRequest::queue(&mut entry.shows, ShowRequest::Panel(panel));
        }
    }

    pub fn show_block(
        &mut self,
        instance: EditorInstanceId,
        request: be_sdk_api::blocks::ShowBlock,
    ) {
        let request = ShowRequest::Block(request);
        match self.blocks.get_mut(&instance) {
            Some(entry) => ShowRequest::queue(&mut entry.shows, request),
            None if !self.gone.contains(&instance) => {
                ShowRequest::queue(self.early_shows.entry(instance).or_default(), request);
            }
            None => {}
        }
    }

    pub fn set_artifact_states(
        &mut self,
        instance: EditorInstanceId,
        states: Vec<be_sdk_api::ArtifactState>,
    ) {
        let scope = self.scope(instance);
        let Some(entry) = self.blocks.get_mut(&instance) else {
            return;
        };
        for block in entry.artifact_blocks() {
            let mut state = states
                .iter()
                .find(|state| state.block_id == block.into_bytes())
                .cloned();
            if let Some(state) = &mut state {
                Self::translated(scope, false, |visit| state.visit_block_ids(visit));
            }
            entry
                .held
                .offer(Subject::Artifact(block), &BlockValue::Artifact(state));
        }
    }
}

/// What the dispatcher reaches of `Serving`, with the host that runs it.
struct Store<'a, H> {
    serving: &'a mut Serving,
    host: &'a mut H,
}

/// be-host's blocks, to the library's dispatcher: its scope, permission and event policy, over
/// be-host-stack.
impl<H: ServingHost> Store<'_, H> {
    /// One `blocks.act`, of a command the account's access lets it make (the dispatcher's
    /// `may`): version control, a parent and metadata are done here, but for what the editor
    /// itself may not; the rest go to be-host, which checks what it does.
    fn act_on(
        &mut self,
        instance: EditorInstanceId,
        block: Uuid,
        command: BlockCommand,
    ) -> Result<bool, OpError> {
        match command {
            BlockCommand::Version(command) => {
                let own = self
                    .serving
                    .blocks
                    .get(&instance)
                    .and_then(|entry| entry.role.block())
                    .is_some_and(|own| own.id == block);
                if !own {
                    return Err(OpError::Denied);
                }
                be_host_stack::version(block, command);
                Ok(true)
            }
            BlockCommand::SetParent(parent) => {
                let Some(parent) = be_host_stack::app_graph::parent_of(parent) else {
                    return Err(OpError::Denied);
                };
                be_host_stack::set_parent(block, parent);
                Ok(true)
            }
            BlockCommand::Define { change, key, value } => {
                let key = definable(Uuid::from_bytes(key))?;
                if let Some(change) = change {
                    let defined = Redefinition {
                        block,
                        key,
                        was: be_host_stack::node(block)
                            .and_then(|node| node.metadata.defined.get(&key).cloned()),
                        now: value.clone(),
                    };
                    self.host.emit(
                        &self.serving.app_id,
                        instance,
                        ServedEvent::Changes(Changes::Defined(Uuid::from_bytes(change), defined)),
                    );
                }
                be_host_stack::define(block, vec![(key, value)]);
                Ok(true)
            }
            BlockCommand::TellMember(said) => {
                let hosting = self.serving.blocks.get(&instance).is_some_and(
                    |entry| matches!(entry.role, InstanceRole::Host(_, own) if own.id == block),
                );
                if !hosting {
                    return Err(OpError::Denied);
                }
                be_host_stack::tell_member(block, said.member, said.payload);
                Ok(false)
            }
            BlockCommand::TellHost(payload) => {
                let joined = self.serving.blocks.get(&instance).is_some_and(|entry| {
                    entry.joined
                        && matches!(entry.role, InstanceRole::Editor(_, own) if own.id == block)
                });
                // An empty one is the platform's, which asks for the block's state.
                if !joined || payload.is_empty() {
                    return Err(OpError::Denied);
                }
                be_host_stack::tell_host(block, payload);
                Ok(false)
            }
            command => {
                if !self.serving.blocks.contains_key(&instance) {
                    return Err(OpError::Denied);
                }
                self.host.emit(
                    &self.serving.app_id,
                    instance,
                    ServedEvent::Command { block, command },
                );
                Ok(true)
            }
        }
    }
}

impl<H: ServingHost> BlockStore for Store<'_, H> {
    fn held(&mut self, instance: EditorInstanceId) -> Option<&mut EditorBlocks> {
        self.serving
            .blocks
            .get_mut(&instance)
            .map(|entry| &mut entry.held)
    }

    fn holder(&self, op: OpId) -> Option<EditorInstanceId> {
        self.serving.owners.get(&op).copied()
    }

    fn admit(&mut self, instance: EditorInstanceId, call: &mut Call) -> Result<(), OpError> {
        let mut carries = false;
        call.visit_block_ids(&mut |_, _| carries = true);
        if carries {
            let scope = self.serving.scope(instance);
            Serving::translated(scope, true, |visit| call.visit_block_ids(visit));
        }
        let preview = self
            .serving
            .blocks
            .get(&instance)
            .and_then(|entry| entry.role.block())
            .is_some_and(|block| be_host_stack::revisions::source(block.id).is_some());
        if preview && call.changes() {
            return Err(OpError::Denied);
        }
        if let Some(own) = self.serving.hosting(instance) {
            // A host component runs unattended: it reaches only its own block and the blocks
            // below it, and shows nothing (projects/be3/guides/apps/host_services.md, "Host components").
            let mut outside = !call.may_be_made_by_a_host();
            call.visit_block_ids(&mut |role, id| {
                let block = Uuid::from_bytes(*id);
                outside |= role == BlockIdRole::Existing
                    && block != own
                    && !be_host_stack::with_graph(|graph| graph.is_within(block, own))
                        .unwrap_or(false);
            });
            if outside {
                return Err(OpError::Denied);
            }
        }
        Ok(())
    }

    fn may_edit(&self, _: EditorInstanceId, block: Uuid) -> bool {
        editable(block)
    }

    fn may_place_in(&self, _: EditorInstanceId, parent: be_sdk_api::BlockLocation) -> bool {
        be_host_stack::app_graph::parent_of(parent)
            .is_some_and(|parent| parent.block().is_none_or(editable))
    }

    fn lists(&self, block: Uuid) -> bool {
        be_host_stack::node(block).is_some()
    }

    fn open_block(
        &mut self,
        instance: EditorInstanceId,
        request: OpenRequest,
    ) -> Result<bool, OpError> {
        if !self.serving.blocks.contains_key(&instance) {
            return Err(OpError::Denied);
        }
        self.host.emit(
            &self.serving.app_id,
            instance,
            ServedEvent::OpenBlock(request),
        );
        Ok(true)
    }

    fn act(
        &mut self,
        instance: EditorInstanceId,
        block: Uuid,
        command: BlockCommand,
    ) -> Result<bool, OpError> {
        self.act_on(instance, block, command)
    }

    fn create_block(
        &mut self,
        instance: EditorInstanceId,
        created: Created,
    ) -> Result<bool, OpError> {
        let Created {
            block,
            block_type,
            parent,
            defined,
            content,
            owner_only,
        } = created;
        let Some(parent) = be_host_stack::app_graph::parent_of(parent) else {
            return Err(OpError::Denied);
        };
        if owner_only && !own_settings(parent) {
            return Err(OpError::Denied);
        }
        let mut defined = be_host_stack::app_graph::entries_of(defined);
        defined.remove(&be_block_content::LOCAL_ID.id);
        let mut metadata = be_block_content::BlockMetadata {
            defined,
            ..be_block_content::BlockMetadata::default()
        };
        metadata.put(
            &be_block_content::CREATED_BY,
            self.serving.created_by().as_ref(),
        );
        be_host_stack::create(block, block_type, parent, metadata, content, owner_only);
        if let Some(entry) = self.serving.blocks.get_mut(&instance) {
            entry.made.insert(block);
        }
        Ok(true)
    }

    /// Makes a block of a file the host stored for the editor, as `create_block` makes one, of
    /// the type the host's types say takes it (`be_host_stack::import_stored`), once they said:
    /// a file no type takes makes no block.
    fn create_block_of_file(
        &mut self,
        instance: EditorInstanceId,
        created: CreatedOfFile,
    ) -> Result<bool, OpError> {
        let CreatedOfFile {
            block,
            parent,
            name,
            stored,
        } = created;
        let Some(parent) = be_host_stack::app_graph::parent_of(parent) else {
            return Err(OpError::Denied);
        };
        let created_by = self.serving.created_by();
        be_host_stack::import_stored(
            block,
            name,
            &stored,
            parent,
            created_by.as_deref(),
            |made| {
                if let Err(why) = made {
                    eprintln!("be-host: a dropped file made no block: {why}");
                }
            },
        );
        if let Some(entry) = self.serving.blocks.get_mut(&instance) {
            entry.made.insert(block);
        }
        Ok(true)
    }

    fn write_content(
        &mut self,
        instance: EditorInstanceId,
        written: Written,
    ) -> Result<bool, OpError> {
        let Written {
            block,
            content_type,
            content,
            replace,
        } = written;
        // First content is only for a block the editor made or shows.
        let holds = || {
            let entry = self.serving.blocks.get(&instance);
            entry.is_some_and(|entry| entry.holds(block))
        };
        if !(replace || holds()) || !be_host_stack::is_known(content_type) {
            return Err(OpError::Denied);
        }
        match replace {
            true => be_host_stack::replace(block, content_type, content),
            false => be_host_stack::seed(block, content_type, content),
        }
        Ok(false)
    }

    fn replica_opened(
        &mut self,
        instance: EditorInstanceId,
        op: OpId,
        block: Uuid,
        content_type: Uuid,
    ) -> bool {
        let allowed = be_host_stack::provided(content_type) && be_host_stack::may_load(block);
        let Some(entry) = self.serving.blocks.get_mut(&instance) else {
            return false;
        };
        self.serving.owners.insert(op, instance);
        if entry.role.block().is_some_and(|own| own.id == block) || !allowed {
            return true;
        }
        let kept = entry
            .watched
            .get(&block)
            .is_some_and(|link| link.content_type == content_type);
        if !kept {
            if let Some(mut link) = entry.watched.remove(&block) {
                let shown = entry.shown_on(block);
                link.detach(instance, &self.serving.app_id, block, &shown);
                entry.shown.retain(|(on, _)| *on != block);
            }
            entry.watched.insert(block, ContentLink::new(content_type));
        }
        entry.stale = true;
        true
    }

    fn replica_sent(&mut self, instance: EditorInstanceId, block: Uuid, frame: &[u8]) -> bool {
        self.serving.replica_frame(instance, block, frame)
    }

    fn replica_resumed(
        &mut self,
        instance: EditorInstanceId,
        op: OpId,
        block: Uuid,
        content_type: Uuid,
    ) {
        // What the stack queued went to the replica that ended.
        let kept = be_host_stack::take_editor_frames(instance.0)
            .into_iter()
            .filter(|(of, _)| *of != block)
            .collect();
        be_host_stack::keep_editor_frames(instance.0, kept);
        let Some(entry) = self.serving.blocks.get_mut(&instance) else {
            return;
        };
        let own = entry.role.block().is_some_and(|own| own.id == block);
        let same = entry
            .link_mut(block)
            .is_some_and(|link| own || link.content_type == content_type);
        if !same {
            if !(be_host_stack::provided(content_type) && be_host_stack::may_load(block)) {
                // Its content type is not one the host links: the later replica's link goes, as
                // it would have had the earlier one been alone, so nothing of another type
                // reaches it.
                self.replica_ended(instance, block);
                return;
            }
            // Linked for the later replica's content type: linked afresh for this one's, as a
            // replica opened anew is.
            self.replica_opened(instance, op, block, content_type);
        }
        if let Some(link) = self
            .serving
            .blocks
            .get_mut(&instance)
            .and_then(|entry| entry.link_mut(block))
        {
            link.resuming = true;
        }
        // The replica answers a resend with a snapshot, as it does an editor that lacks its
        // content, and a link not attached yet is attached, which sends one.
        self.serving
            .replica_frame(instance, block, &super::FromEditor::Resend.encode());
    }

    fn replica_ended(&mut self, instance: EditorInstanceId, block: Uuid) {
        let Some(entry) = self.serving.blocks.get_mut(&instance) else {
            return;
        };
        if let Some(mut link) = entry.watched.remove(&block) {
            let shown = entry.shown_on(block);
            link.detach(instance, &self.serving.app_id, block, &shown);
            entry.shown.retain(|(on, _)| *on != block);
        }
    }

    fn watch_opened(&mut self, instance: EditorInstanceId, op: OpId, subject: Subject) -> bool {
        let Some(entry) = self.serving.blocks.get_mut(&instance) else {
            return false;
        };
        self.serving.owners.insert(op, instance);
        match subject {
            Subject::Blocks(_) | Subject::Sizes(_) => entry.blocks_due = true,
            Subject::Search(_) => entry.searches_due = true,
            Subject::Head(block) => entry.heads.watch(block),
            Subject::Artifact(_) => self.host.emit(
                &self.serving.app_id,
                instance,
                ServedEvent::ArtifactWatch(entry.artifact_blocks()),
            ),
            Subject::Version => entry.version_sent = None,
            Subject::History(_) | Subject::Members | Subject::Shows => {}
        }
        entry.stale = true;
        true
    }

    fn search_opened(
        &mut self,
        instance: EditorInstanceId,
        op: OpId,
        text: String,
        within: Option<Uuid>,
    ) -> bool {
        if let Some(entry) = self.serving.blocks.get_mut(&instance) {
            entry
                .searches
                .insert(op, be_host_stack::SearchAsk { text, within });
        }
        self.watch_opened(instance, op, Subject::Search(op))
    }

    fn watch_ended(&mut self, instance: EditorInstanceId, subject: Subject) {
        let Some(entry) = self.serving.blocks.get_mut(&instance) else {
            return;
        };
        match subject {
            Subject::Head(block) => {
                if !entry
                    .held
                    .watching()
                    .any(|watched| watched == Subject::Head(block))
                {
                    entry.heads.unwatch(block);
                }
            }
            Subject::Artifact(_) => self.host.emit(
                &self.serving.app_id,
                instance,
                ServedEvent::ArtifactWatch(entry.artifact_blocks()),
            ),
            Subject::Search(op) => {
                entry.searches.remove(&op);
            }
            Subject::Blocks(_)
            | Subject::Sizes(_)
            | Subject::History(_)
            | Subject::Version
            | Subject::Members
            | Subject::Shows => {}
        }
    }

    fn take_shows(&mut self, instance: EditorInstanceId) -> Vec<ShowRequest> {
        if self
            .serving
            .blocks
            .get(&instance)
            .is_none_or(|entry| entry.shows.is_empty())
        {
            return Vec::new();
        }
        let scope = self.serving.scope(instance);
        let Some(entry) = self.serving.blocks.get_mut(&instance) else {
            return Vec::new();
        };
        let mut shows = std::mem::take(&mut entry.shows);
        Serving::translated(scope, false, |visit| {
            for show in &mut shows {
                match show {
                    ShowRequest::Block(request) => request.visit_block_ids(visit),
                    ShowRequest::History(request) => {
                        visit(BlockIdRole::Existing, &mut request.block_id)
                    }
                    ShowRequest::Panel(_) => {}
                }
            }
        });
        shows
    }
}

/// `key`, unless it is metadata the host alone defines.
fn definable(key: Uuid) -> Result<Uuid, OpError> {
    match key == be_block_content::LOCAL_ID.id || key == be_block_content::CREATED_BY.id {
        true => Err(OpError::Denied),
        false => Ok(key),
    }
}

/// Whether `parent` is a block of this account's own settings, the only place an owner-only
/// block is made (projects/be3/guides/settings.md, Owner only).
fn own_settings(parent: be_block_graph::BlockParent) -> bool {
    let account = be_host_stack::account();
    parent
        .block()
        .and_then(be_host_stack::node)
        .is_some_and(|node| {
            node.author.is_some()
                && node.author == account
                && be_block::holds_owner_only(node.content_type)
        })
}
