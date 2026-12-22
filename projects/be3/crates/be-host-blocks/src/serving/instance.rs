//! What the host keeps of each instance apart from its screens, read and changed for the host
//! (`InstanceState`'s state, pick, artifact, renders and published interfaces), and the answers
//! an instance gives the host.

use be_lib_geometry::Vec2;
use be_sdk_api::app::DialogRequest;
use be_sdk_api::app::EditorEvent;
use be_sdk_api::debug::debug::embed::Call as DebugCall;
use be_sdk_api::ops::{OpError, Outcome};
use be_sdk_api::{
    BlockPick, DialogAnswer, EditorInstanceId, EditorState, Focus, PerformanceMeasurement,
};
use be_sdk_app_host::calls::{EditorAnswer, EditorCall, Outbound};
use std::sync::Arc;
use uuid::Uuid;

use super::{ServedEvent, Serving, ServingHost};

impl Serving {
    /// What `instance` last said of itself, while it is open.
    pub fn said(&self, instance: EditorInstanceId) -> Option<&EditorState> {
        self.blocks.get(&instance).map(|entry| &entry.state.said)
    }

    /// What the picker `instance` picked, once it did.
    pub fn picked(&self, instance: EditorInstanceId) -> Option<BlockPick> {
        self.blocks.get(&instance)?.state.picked.clone()
    }

    /// How the dialog `instance` asked to be closed, once it did.
    pub fn answer(&self, instance: EditorInstanceId) -> Option<DialogAnswer> {
        self.blocks.get(&instance)?.state.answer
    }

    /// Gives the instance `instance`, opened as an artifact, the exporter that makes it and the
    /// settings it was made with, which it opens with (`OpeningKind::Artifact`).
    pub fn seed_artifact(&mut self, instance: EditorInstanceId, exporter: &str, data: &[u8]) {
        if let Some(entry) = self.blocks.get_mut(&instance) {
            entry.state.exporter = exporter.to_owned();
            entry.state.settings = data.to_vec();
        }
    }

    /// Hands the artifact `instance` the settings `data` it is made with, which it hears at the
    /// next pass.
    pub fn artifact_settings(&mut self, instance: EditorInstanceId, data: &[u8]) {
        if let Some(entry) = self.blocks.get_mut(&instance) {
            entry.state.settings = data.to_vec();
        }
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

    /// Whether the instance `instance` opened in its app.
    pub fn is_open(&self, instance: EditorInstanceId) -> bool {
        self.blocks
            .get(&instance)
            .is_some_and(|entry| entry.state.opened)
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
                .and_then(|role| role.block())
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
    /// instance is the shell, handed on as they are: what a process that serves these editors
    /// outside its runtimes reads beside them (`forwarded::ServedWatching`).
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

    /// Where the person's focus is now, which each instance hears at the next pass.
    pub fn set_focus(&mut self, focus: Option<Focus>) {
        self.focus = focus;
    }

    /// The host publishes `value` on `open`: whether any instance watches it.
    pub fn publish(&mut self, open: be_sdk_api::ops::MethodId, value: Arc<Vec<u8>>) -> bool {
        self.published.insert(open, value);
        self.watches_published(open)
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

    /// The size `instance` is laid out at, which it hears at the next pass.
    pub fn resized(&mut self, instance: EditorInstanceId, size: Vec2) {
        let Some(entry) = self.blocks.get_mut(&instance) else {
            return;
        };
        let held = entry.state.size;
        if held
            .is_none_or(|held| (held.x - size.x).abs() >= 0.01 || (held.y - size.y).abs() >= 0.01)
        {
            entry.state.size = Some(size);
        }
    }

    /// Whether `instance` shows within an editor that presents, which it hears at the next pass.
    pub fn set_presented(&mut self, instance: EditorInstanceId, presented: bool) {
        if let Some(entry) = self.blocks.get_mut(&instance) {
            entry.state.presented = presented;
        }
    }
}
