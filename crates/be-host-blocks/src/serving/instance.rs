//! What the host keeps of each instance apart from its screens, read and changed for the host
//! (`InstanceState`'s dialog, card, pick, artifact, menu pick, renders, presence and published
//! interfaces), and the answers an instance gives the host.

use be_lib_geometry::Vec2;
use be_sdk_api::app::DialogRequest;
use be_sdk_api::app::EditorEvent;
use be_sdk_api::debug::debug::embed::Call as DebugCall;
use be_sdk_api::ops::{OpError, Outcome};
use be_sdk_api::shell::embed::Call as ShellCall;
use be_sdk_api::{
    ArtifactDescription, BlockPick, DialogStatus, EditorInstanceId, PerformanceMeasurement,
    WebViewEvent,
};
use be_sdk_app_host::calls::{EditorAnswer, EditorCall, Outbound};
use std::sync::Arc;
use uuid::Uuid;

use super::{EditorView, Focus, InstanceBlocks, InstanceRole, ServedEvent, Serving, ServingHost};

/// How many of the app's layout commits a frame menu pick lets it open the host's palette
/// for: the pick runs in the app's next frame, which asks in that frame's answers.
pub const MENU_PICK_COMMITS: u32 = 2;

impl Serving {
    /// Whether `instance` asked to be shown as a card.
    pub fn card(&self, instance: EditorInstanceId) -> bool {
        self.blocks
            .get(&instance)
            .is_some_and(|entry| entry.state.card)
    }

    /// What the picker `instance` picked, once it did.
    pub fn picked(&self, instance: EditorInstanceId) -> Option<BlockPick> {
        self.blocks.get(&instance)?.state.picked.clone()
    }

    /// Whether the dialog `instance` takes Escape itself, and how it answered, if it did.
    pub fn dialog_status(&self, instance: EditorInstanceId) -> Option<DialogStatus> {
        self.blocks.get(&instance).map(|entry| entry.state.dialog)
    }

    /// Forgets how the dialog `instance` answered, once the host acted on it.
    pub fn forget_dialog_answer(&mut self, instance: EditorInstanceId) {
        if let Some(entry) = self.blocks.get_mut(&instance) {
            entry.state.dialog.answer = None;
        }
    }

    /// The settings the artifact `instance` was edited to, if it was.
    pub fn artifact_draft(&self, instance: EditorInstanceId) -> Option<Vec<u8>> {
        self.blocks.get(&instance)?.state.artifact.draft.clone()
    }

    /// Gives the instance `instance`, opened as an artifact, the exporter that makes it and the
    /// settings it was made with, which it opens with (`OpeningKind::Artifact`).
    pub fn seed_artifact(&mut self, instance: EditorInstanceId, exporter: &str, data: &[u8]) {
        if let Some(entry) = self.blocks.get_mut(&instance) {
            entry.state.artifact.exporter = exporter.to_owned();
            entry.state.artifact.data = data.to_vec();
        }
    }

    /// Hands the artifact `instance` the settings `data` it is made with, once they changed or
    /// with `resync` (an exporter that may have missed them): told once it opened, else seeded
    /// for its opening.
    pub fn artifact_settings(
        &mut self,
        instance: EditorInstanceId,
        data: &[u8],
        resync: bool,
    ) -> Vec<Outbound> {
        let Some(entry) = self.blocks.get_mut(&instance) else {
            return Vec::new();
        };
        if entry.state.artifact.data == data && !resync {
            return Vec::new();
        }
        entry.state.artifact.data = data.to_vec();
        entry.state.artifact.draft = None;
        if !entry.state.opened {
            return Vec::new();
        }
        vec![Outbound::Event(
            instance,
            EditorEvent::ArtifactSettings(data.to_vec()),
        )]
    }

    /// Asks the artifact `instance` to make it again with the settings `data`.
    pub fn regenerate_artifact(&self, instance: EditorInstanceId, data: &[u8]) -> Vec<Outbound> {
        if !self.blocks.contains_key(&instance) {
            return Vec::new();
        }
        vec![Outbound::Editor(
            instance,
            EditorCall::RegenerateArtifact(data.to_vec()),
        )]
    }

    /// What the artifact `instance` last said it makes.
    pub fn artifact_description(&self, instance: EditorInstanceId) -> Option<ArtifactDescription> {
        self.blocks
            .get(&instance)?
            .state
            .artifact
            .description
            .clone()
    }

    /// Why the artifact `instance` last said it could not make the artifact again.
    pub fn artifact_failure(&self, instance: EditorInstanceId) -> Option<String> {
        self.blocks.get(&instance)?.state.artifact.failure.clone()
    }

    /// The person picked from the instance's frame menu (`editor.menu-pick`).
    pub fn note_menu_pick(&mut self, instance: EditorInstanceId) {
        if let Some(entry) = self.blocks.get_mut(&instance) {
            entry.state.menu_picked = Some(MENU_PICK_COMMITS);
        }
    }

    /// Whether the instance `instance` opened in its app.
    pub fn is_open(&self, instance: EditorInstanceId) -> bool {
        self.blocks
            .get(&instance)
            .is_some_and(|entry| entry.state.opened)
    }

    /// Tells `instance` whether it is visible to others (`editor-event.presence`), once it
    /// changes.
    pub fn set_presence_visible(
        &mut self,
        instance: EditorInstanceId,
        visible: bool,
    ) -> Vec<Outbound> {
        let Some(entry) = self.blocks.get_mut(&instance) else {
            return Vec::new();
        };
        if entry.state.presence_visible == Some(visible) {
            return Vec::new();
        }
        entry.state.presence_visible = Some(visible);
        vec![Outbound::Event(instance, EditorEvent::Presence(visible))]
    }

    /// Asks the instance to render representation `format` of its copy
    /// `serial`; a `ServedEvent::Rendered` with the request answers.
    pub fn render_clip(
        &mut self,
        instance: EditorInstanceId,
        serial: u64,
        format: String,
    ) -> (Vec<Outbound>, Option<u64>) {
        let Some(entry) = self.blocks.get_mut(&instance) else {
            return (Vec::new(), None);
        };
        entry.state.next_render += 1;
        let request_id = entry.state.next_render;
        entry.state.renders.insert(request_id);
        (
            vec![Outbound::Editor(
                instance,
                EditorCall::RenderClip {
                    request_id,
                    serial,
                    format,
                },
            )],
            Some(request_id),
        )
    }

    /// Hands each published call an instance made, in instance order, to `accept`.
    pub fn take_calls(&mut self, accept: &mut dyn FnMut(&be_sdk_api::ops::Started) -> bool) {
        let mut instances: Vec<_> = self.blocks.keys().copied().collect();
        instances.sort_by_key(|instance| instance.0);
        for instance in instances {
            if let Some(entry) = self.blocks.get_mut(&instance) {
                entry.state.published.take_calls(accept);
            }
        }
    }

    /// `instance` watches the published interface `open`, and is offered what it holds now.
    /// False for an instance not open.
    pub fn watch_published(
        &mut self,
        instance: EditorInstanceId,
        open: be_sdk_api::ops::MethodId,
    ) -> bool {
        let Some(entry) = self.blocks.get_mut(&instance) else {
            return false;
        };
        be_host_base::watches::opened(open);
        entry.state.published.watch(open, self.published.get(&open));
        true
    }

    /// `instance` stops watching the published interface `open`.
    pub fn unwatch_published(
        &mut self,
        instance: EditorInstanceId,
        open: be_sdk_api::ops::MethodId,
    ) {
        if let Some(entry) = self.blocks.get_mut(&instance) {
            entry.state.published.unwatch(open);
        }
    }

    /// `instance` calls a published interface: queued unless it is a revision preview or may
    /// not call it, and answered either way. Whether it was queued.
    pub fn published_call(
        &mut self,
        instance: EditorInstanceId,
        started: be_sdk_api::ops::Started,
    ) -> bool {
        let op = started.op;
        let shell = self.is_shell(instance);
        let role = self.role(instance);
        let queued = self.blocks.get_mut(&instance).is_some_and(|entry| {
            let preview = role
                .and_then(InstanceRole::block)
                .is_some_and(|block| be_host_stack::revisions::source(block.id).is_some());
            !preview && entry.state.published.call(started, shell)
        });
        let outcome = match queued {
            true => Outcome::returned_as::<be_sdk_api::ops::wire::Schema, _>(&()),
            false => Outcome::Err(OpError::Denied),
        };
        self.services.answers.push((op, outcome));
        queued
    }

    /// Whether any instance watches the published interface `open`.
    pub fn watches_published(&self, open: be_sdk_api::ops::MethodId) -> bool {
        self.blocks.iter().any(|(instance, entry)| {
            entry
                .state
                .published
                .watches(open, self.shell == Some(*instance))
        })
    }

    /// Every published call its instances made, oldest first by instance, each with whether its
    /// instance is the shell, handed on as they are: what a host that serves these editors
    /// outside its runtimes relays to whatever takes the calls (`watches::relay_calls`).
    pub fn take_published_calls(&mut self) -> Vec<(bool, be_sdk_api::ops::Started)> {
        let mut instances: Vec<_> = self.blocks.keys().copied().collect();
        instances.sort_by_key(|instance| instance.0);
        let mut calls = Vec::new();
        for instance in instances {
            let shell = self.shell == Some(instance);
            if let Some(entry) = self.blocks.get_mut(&instance) {
                calls.extend(
                    entry
                        .state
                        .published
                        .drain_calls()
                        .into_iter()
                        .map(|started| (shell, started)),
                );
            }
        }
        calls
    }

    /// The published interfaces' watches its instances keep open, each once.
    pub fn published_opens(&self) -> Vec<be_sdk_api::ops::MethodId> {
        let mut opens: Vec<_> = self
            .blocks
            .iter()
            .flat_map(|(instance, entry)| {
                entry.state.published.opens(self.shell == Some(*instance))
            })
            .collect();
        opens.sort_unstable();
        opens.dedup();
        opens
    }

    /// Whether an editor served for a root (`Forwarded`) waits for a block's content: the root
    /// mounts its views, so it waits whether or not this side saw one mounted.
    pub fn awaiting_forwarded_content(&self) -> bool {
        self.blocks.values().any(InstanceBlocks::awaits_content)
    }

    /// What `instance` answered the host: a creation, a regenerated artifact or a render,
    /// raised as a `ServedEvent`. False only for an instance not open.
    pub fn answered(
        &mut self,
        host: &impl ServingHost,
        instance: EditorInstanceId,
        answer: EditorAnswer,
    ) -> bool {
        let Some(entry) = self.blocks.get_mut(&instance) else {
            return false;
        };
        match answer {
            EditorAnswer::Created(created) => {
                let created = created
                    .map(Uuid::from_bytes)
                    .map_err(|failure| failure.to_string());
                host.emit(&self.app_id, instance, ServedEvent::Created(created));
            }
            EditorAnswer::Regenerated(outcome) => {
                let outcome = outcome.map_err(|failure| failure.to_string());
                host.emit(
                    &self.app_id,
                    instance,
                    ServedEvent::ArtifactOutcome(outcome),
                );
            }
            EditorAnswer::Rendered { request_id, body } => {
                if entry.state.renders.remove(&request_id) {
                    host.emit(
                        &self.app_id,
                        instance,
                        ServedEvent::Rendered {
                            request: request_id,
                            body,
                        },
                    );
                }
            }
        }
        true
    }

    /// Asks `instance` to show a dialog of the host's on `block`, named in its local ids.
    pub fn show_dialog(
        &self,
        instance: EditorInstanceId,
        block: Uuid,
        dialog: be_sdk_api::ShellDialog,
    ) -> Vec<Outbound> {
        if !self.blocks.contains_key(&instance) {
            return Vec::new();
        }
        let block = self.local(instance, block.into_bytes());
        vec![Outbound::Event(
            instance,
            EditorEvent::ShowDialog(DialogRequest { block, dialog }),
        )]
    }

    /// Asks the creation dialog `instance` to make its block.
    pub fn commit_creation(&self, instance: EditorInstanceId) -> Vec<Outbound> {
        if !self.blocks.contains_key(&instance) {
            return Vec::new();
        }
        vec![Outbound::Editor(instance, EditorCall::CommitCreation)]
    }

    /// Tells the instance where in its block it was opened (`editor-event.reveal`).
    pub fn reveal(
        &self,
        instance: EditorInstanceId,
        at: be_sdk_api::SearchLocation,
    ) -> Vec<Outbound> {
        match self.blocks.contains_key(&instance) {
            true => vec![Outbound::Event(instance, EditorEvent::Reveal(at))],
            false => Vec::new(),
        }
    }

    /// Where the person's focus is now: whether it moved.
    pub fn set_focus(&mut self, focus: Focus) -> bool {
        if self.focus == focus {
            return false;
        }
        self.focus = focus;
        true
    }

    /// The host publishes `value` on `open`: whether any instance watches it.
    pub fn publish(&mut self, open: be_sdk_api::ops::MethodId, value: Arc<Vec<u8>>) -> bool {
        self.published.insert(open, value);
        self.watches_published(open)
    }

    /// Answers each web view an instance asked for that it cannot be shown one yet.
    pub fn drive_web_views(&mut self) -> Vec<Outbound> {
        let mut messages = Vec::new();
        for (instance, entry) in &mut self.blocks {
            for web_view in entry.state.unshown_web_views.drain(..) {
                messages.push(Outbound::Editor(
                    *instance,
                    EditorCall::WebViewEvent {
                        web_view,
                        event: WebViewEvent::Failed("be-host can't show web pages yet.".to_owned()),
                    },
                ));
            }
        }
        messages
    }

    /// One `be3:debug` call: performance measurements, a simulated access level, or what
    /// the host does not support. Whether it changed what the host shows.
    pub fn debug_call(&mut self, instance: EditorInstanceId, call: DebugCall) -> bool {
        match call {
            DebugCall::Performance {
                reply,
                group,
                measurements,
            } => {
                self.services.answers.push(reply.answer(&()));
                for measurement in measurements {
                    match measurement {
                        PerformanceMeasurement::Duration { name, nanoseconds } => {
                            be_host_base::performance::record_group_duration(
                                &group,
                                &name,
                                std::time::Duration::from_nanos(nanoseconds),
                            );
                        }
                        PerformanceMeasurement::Count { name, count } => {
                            be_host_base::performance::record_group_count(&group, &name, count);
                        }
                    }
                }
                false
            }
            DebugCall::SimulateAccess {
                reply,
                block,
                access,
            } => {
                let Some(_) = self.blocks.get(&instance) else {
                    self.services
                        .answers
                        .push((reply.into_op(), Outcome::Err(OpError::Canceled)));
                    return false;
                };
                self.services.answers.push(reply.answer(&()));
                // Whoever serves the editor, be-host or the stack's instance, simulates it in
                // the stack, which every editor's access is read from: full access is none.
                use be_block_graph::Access;
                use be_sdk_api::AccessLevel;
                let access = match access {
                    AccessLevel::None => Some(Access::None),
                    AccessLevel::KnowExists => Some(Access::KnowExists),
                    AccessLevel::Join => Some(Access::Join),
                    AccessLevel::View => Some(Access::View),
                    AccessLevel::Edit => Some(Access::Edit),
                    AccessLevel::Manage => None,
                };
                be_host_stack::simulate_access(Uuid::from_bytes(block), access);
                true
            }
            call @ (DebugCall::DebugTemplatesWatchNew { .. }
            | DebugCall::DebugTemplatesWatchNext { .. }) => {
                self.services
                    .answers
                    .push(call.refuse(OpError::Unsupported));
                false
            }
        }
    }

    /// Where the host placed `instance`'s view, which it hears at the next pass.
    pub fn set_view(&mut self, instance: EditorInstanceId, view: EditorView) {
        if let Some(entry) = self.blocks.get_mut(&instance) {
            entry.state.view = Some(view);
        }
    }

    /// Where the host last placed `instance`'s view (`set_view`).
    pub fn view(&self, instance: EditorInstanceId) -> Option<EditorView> {
        self.blocks.get(&instance)?.state.view
    }

    /// The size `instance` was last told it has.
    pub fn assigned_size(&self, instance: EditorInstanceId) -> Option<Vec2> {
        self.blocks.get(&instance)?.state.reported_size
    }

    /// Tells `instance` the size it has, once it changes.
    pub fn resized(&mut self, instance: EditorInstanceId, size: Vec2) -> Vec<Outbound> {
        let Some(entry) = self.blocks.get_mut(&instance) else {
            return Vec::new();
        };
        if entry.state.reported_size.is_some_and(|reported| {
            (reported.x - size.x).abs() < 0.01 && (reported.y - size.y).abs() < 0.01
        }) {
            return Vec::new();
        }
        entry.state.reported_size = Some(size);
        vec![Outbound::Event(
            instance,
            EditorEvent::Resized(Vec2 {
                x: size.x,
                y: size.y,
            }),
        )]
    }

    /// An instance asks for a web view (`shell.web-view-new`), which the host cannot show yet:
    /// it hears so at the next pass (`drive_web_views`). A host component, which shows nothing,
    /// is refused, as is any other shell call. Whether it changed what the host shows.
    pub fn web_view_new(&mut self, call: ShellCall) -> bool {
        let Some(instance) = be_sdk_app_host::calls::instance_of(&call) else {
            self.services
                .answers
                .push(call.refuse(OpError::Unsupported));
            return false;
        };
        let Some(served) = self.blocks.get_mut(&instance) else {
            self.services.answers.push(call.refuse(OpError::Canceled));
            return false;
        };
        match call {
            ShellCall::WebViewNew { .. } if matches!(served.role, InstanceRole::Host(..)) => {
                self.services
                    .answers
                    .push(call.refuse(OpError::Unsupported));
                false
            }
            ShellCall::WebViewNew { id, .. } => {
                served.state.unshown_web_views.push(id);
                true
            }
            call => {
                self.services
                    .answers
                    .push(call.refuse(OpError::Unsupported));
                false
            }
        }
    }

    /// Whether `instance` said it presents (`shell-message.present`).
    pub fn presenting(&self, instance: EditorInstanceId) -> bool {
        self.blocks
            .get(&instance)
            .is_some_and(|entry| entry.state.presenting)
    }

    /// Whether `instance` presents, as it says or as the host has it; whether that changed.
    pub fn set_presenting(&mut self, instance: EditorInstanceId, presenting: bool) -> bool {
        let Some(entry) = self.blocks.get_mut(&instance) else {
            return false;
        };
        let changed = entry.state.presenting != presenting;
        entry.state.presenting = presenting;
        changed
    }

    /// Whether `instance` shows within an instance that presents, as its placer has it; whether
    /// that changed.
    pub fn set_presented(&mut self, instance: EditorInstanceId, presented: bool) -> bool {
        let Some(entry) = self.blocks.get_mut(&instance) else {
            return false;
        };
        let changed = entry.state.presented != presented;
        entry.state.presented = presented;
        changed
    }
}
