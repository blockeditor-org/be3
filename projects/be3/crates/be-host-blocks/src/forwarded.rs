//! The stack's instance's end of an app a root guest embeds
//! (projects/be3/decisions/a_roots_embedded_editors_are_served_by_the_stacks_instance.md): the
//! editors the stack's instance opens in it and serves as it serves an app of its own, over frames the root
//! forwards (`be3:stack`'s `forward`) and relays back (`stack.forwarded`) unread. The root
//! runs the app itself (its hello, pacing, screens, input and presents); this end hears only what
//! the app sends on the editors' ops and those under them, so it serves block calls, host
//! services, the network, debug and the published interfaces with the app's manifest's rules,
//! as `Runtime` does.

use std::sync::Arc;

use be_sdk_api::ChildStatus;
use be_sdk_api::DockUpdate;
use be_sdk_api::EditorInstanceId;
use be_sdk_api::EditorState;
use be_sdk_api::ViewId;
use be_sdk_api::app::EditorEvent;
use be_sdk_api::ops::OpError;
use be_sdk_api::shell::embed::Call as ShellCall;
use be_sdk_api::shell_types::ShellMessage;
use be_sdk_manifest::AppManifest;
use uuid::Uuid;

use be_sdk_app_host::calls::{EditorCall, Heard, Outbound};
use be_sdk_app_host::wire::Wire;

use crate::serving::{AppCatalog, InstanceRole, Serving, ServingHost};

/// One app a root guest embeds, as its host serves it, reaching the host that runs it through
/// `H`.
pub struct Forwarded<H: ServingHost> {
    wire: Wire,
    /// What it serves the editors of their blocks, with no screen of the host's.
    pub(crate) serving: Serving,
    outside: H,
    /// The shell among its editors, the session's own (`set_shell`).
    shell: Option<EditorInstanceId>,
    /// The revision of what the host publishes its editors last took (`step`).
    published: Option<u64>,
}

impl<H: ServingHost + Default> Forwarded<H> {
    /// Serves the app `app` with its manifest's grants: its extensions, its network, its block
    /// agents and sharing.
    pub fn new(app: &AppManifest) -> Self {
        Self::with_host(app, H::default())
    }

    /// Serves the app `app` as `new` does, reaching the host that runs it through `outside`.
    pub fn with_host(app: &AppManifest, outside: H) -> Self {
        let mut serving = Serving::default();
        serving.network = app.network.clone();
        serving.block_agents = app.block_agents;
        serving.sharing = app.sharing;
        serving.app_id = app.identity.id.clone();
        // Its editors hear what the host publishes each step: a change wakes the host for it.
        be_host_base::watches::serve_forwarded();
        Self {
            wire: Wire::granting(app.extensions.clone())
                .offering(be_host_grants::published::offered)
                .relayed(),
            serving,
            outside,
            shell: None,
            published: None,
        }
    }

    /// The id of the app it serves, as its manifest gives it.
    pub fn app_id(&self) -> &str {
        &self.serving.app_id
    }

    /// Opens an editor of `role` as `instance`, for the account's device `client_id`, telling
    /// it the app's block types: the frames that open it, for the root to send the app.
    pub fn open(
        &mut self,
        instance: EditorInstanceId,
        role: InstanceRole,
        client_id: Uuid,
        block_types: &Arc<AppCatalog>,
    ) -> Vec<Vec<u8>> {
        self.serving.connect(client_id, block_types);
        self.serving.take_in(instance, role);
        self.step()
    }

    /// Opens an editor of an artifact (`InstanceRole::Artifact`) as `instance`, as `open` does,
    /// made by the source's exporter `exporter` with the settings `data`, which it opens with:
    /// its settings view shows them, and what it changes is its draft
    /// (`EditorState::artifact_draft`).
    pub fn open_artifact(
        &mut self,
        instance: EditorInstanceId,
        role: InstanceRole,
        exporter: &str,
        data: &[u8],
        client_id: Uuid,
        block_types: &Arc<AppCatalog>,
    ) -> Vec<Vec<u8>> {
        self.serving.connect(client_id, block_types);
        self.serving.take_in(instance, role);
        self.serving.seed_artifact(instance, exporter, data);
        self.step()
    }

    /// Hands the artifact editor `instance` the settings `data` it makes the artifact with, which
    /// it hears with the next `step`.
    pub fn artifact_settings(&mut self, instance: EditorInstanceId, data: &[u8]) {
        self.serving.artifact_settings(instance, data);
    }

    /// Asks the artifact editor `instance` to make the artifact again with the settings `data`.
    pub fn regenerate_artifact(&mut self, instance: EditorInstanceId, data: &[u8]) {
        let messages = self.serving.regenerate_artifact(instance, data);
        self.wire.send(messages);
    }

    /// Takes what the editor `instance` says of itself now, as its root relays it
    /// (`be3:stack`'s `report-editor`).
    pub fn report(&mut self, instance: EditorInstanceId, state: EditorState) {
        self.serving.report(instance, state);
    }

    /// What the editor `instance` last said of itself, while it is open.
    pub fn said(&self, instance: EditorInstanceId) -> Option<&EditorState> {
        self.serving.said(instance)
    }

    /// Tells the editor `instance` the statuses of the children it placed in its view `view`, as
    /// its root shows them: those that changed since the last call for that view, sent with
    /// the next `step`. A child left out is no longer reported.
    pub fn show_children(
        &mut self,
        instance: EditorInstanceId,
        view: ViewId,
        statuses: Vec<ChildStatus>,
    ) {
        let told = self.serving.set_statuses(instance, view, statuses);
        self.wire.send(told);
    }

    /// Tells the editor `instance` what its root saw that the app protocol says as an event,
    /// sent with the next `step`: the keyboard went into a child of it (`child-focused`), a
    /// child asked for its details (`child-details`), a pick from one of its menus a dock or a
    /// placer showed (`menu-pick`), a block dragged over one of its views (`drag`), a
    /// dismissal its placer asked of it shown as a dialog that answers one itself (`dismiss`,
    /// Escape in a picker over the creation it shows), or the person ending the full screen it
    /// asked for (`stop-presenting`). Any other event is the host's to send, and is dropped.
    pub fn tell(&mut self, instance: EditorInstanceId, event: EditorEvent) {
        if matches!(
            event,
            EditorEvent::MenuPick(_)
                | EditorEvent::ChildFocused(_)
                | EditorEvent::ChildDetails(_)
                | EditorEvent::Drag(_)
                | EditorEvent::Dismiss
                | EditorEvent::StopPresenting
        ) {
            self.wire.send(vec![Outbound::Event(instance, event)]);
        }
    }

    /// Whether the editor `instance` shows within an editor that presents, which it hears
    /// with the next `step`.
    pub fn set_presented(&mut self, instance: EditorInstanceId, presented: bool) {
        self.serving.set_presented(instance, presented);
    }

    /// Takes what the editor `instance` told the shell that the host acts on, as its root relays
    /// it (`be3:stack`'s `tell-shell`; `Serving::hear_shell`).
    pub fn shell_told(&mut self, instance: EditorInstanceId, messages: Vec<ShellMessage>) {
        self.serving.hear_shell(&self.outside, instance, messages);
    }

    /// The block the dialog `instance` picked, once it did.
    pub fn picked(&self, instance: EditorInstanceId) -> Option<be_sdk_api::BlockPick> {
        self.serving.picked(instance)
    }

    /// How the dialog `instance` asked to be closed, once it did.
    pub fn answer(&self, instance: EditorInstanceId) -> Option<be_sdk_api::DialogAnswer> {
        self.serving.answer(instance)
    }

    /// Asks the editor `instance`, opened as a creation (`InstanceRole::Creation`), to make its
    /// block, as be-host commits a creation: the block, or why not, arrives as its
    /// `InstanceEvent::Created`.
    pub fn commit_creation(&mut self, instance: EditorInstanceId) {
        let messages = self.serving.commit_creation(instance);
        self.wire.send(messages);
    }

    /// Makes the editor `instance` the shell, the session's own editor: it alone hears what only
    /// the shell does, such as be3:desktop's windows. The first stays the shell until it closes.
    pub fn set_shell(&mut self, instance: EditorInstanceId) {
        if self.shell.is_some() {
            return;
        }
        self.shell = Some(instance);
        self.serving.set_shell(Some(instance));
    }

    /// Asks its shell (`set_shell`) to show the dialog `dialog` for `block`, as be-host asks its
    /// own shell what an editor's block command asks for (a share, an export). Answers whether
    /// it runs the shell, which alone shows these.
    pub fn show_dialog(&mut self, block: Uuid, dialog: be_sdk_api::ShellDialog) -> bool {
        let Some(shell) = self.shell else {
            return false;
        };
        let messages = self.serving.show_dialog(shell, block, dialog);
        self.wire.send(messages);
        true
    }

    /// Has its editor `instance` show `dialog` for `block`, as be-host asks the editor that
    /// handles dialogs around one (a Close dialog). Answers whether it runs that editor.
    pub fn show_dialog_in(
        &mut self,
        instance: EditorInstanceId,
        block: Uuid,
        dialog: be_sdk_api::ShellDialog,
    ) -> bool {
        if !self.is_open(instance) {
            return false;
        }
        let messages = self.serving.show_dialog(instance, block, dialog);
        self.wire.send(messages);
        true
    }

    /// Shows `block`'s history at `commit` in its shell.
    /// Answers whether it has a shell.
    pub fn show_history(&mut self, block: Uuid, commit: Option<[u8; 32]>) -> bool {
        let Some(shell) = self.shell else {
            return false;
        };
        self.serving.show_history(shell, block, commit);
        true
    }

    /// Whether the editor `instance` is the shell (`set_shell`).
    pub fn is_shell(&self, instance: EditorInstanceId) -> bool {
        self.shell == Some(instance)
    }

    /// Whether its shell (`set_shell`) said it lays out as on a phone (`set-phone-layout`),
    /// which every app the root embeds is told with its frame, as be-host tells its own.
    pub fn phone_layout(&self) -> bool {
        self.shell.is_some() && self.serving.phone_layout()
    }

    /// Asks the editor `instance` to show the host's panel `panel`, as be-host asks its shell
    /// (`show_panel`): it hears it with its shows.
    pub fn show_panel(&mut self, instance: EditorInstanceId, panel: be_sdk_api::HostPanel) {
        self.serving.show_panel(instance, panel);
    }

    /// Hands the editor `instance` the states of the artifacts it watches among `states`, as
    /// `Runtime` hands them (`set_artifact_states`).
    pub fn set_artifact_states(
        &mut self,
        instance: EditorInstanceId,
        states: Vec<be_sdk_api::ArtifactState>,
    ) {
        self.serving.set_artifact_states(instance, states);
    }

    /// Whether the editor `instance` opened in its app.
    pub fn is_open(&self, instance: EditorInstanceId) -> bool {
        self.serving.is_open(instance)
    }

    /// Closes the editor `instance`: it is served no more, and the app hears it closed with the
    /// next `step`.
    pub fn close(&mut self, instance: EditorInstanceId) {
        if self.shell == Some(instance) {
            self.shell = None;
            self.serving.set_shell(None);
        }
        if self.serving.close(&self.outside, instance) {
            self.wire.send(vec![Outbound::Close(instance)]);
        }
    }

    /// Closes every editor it serves, before it is let go of (the root let go of its instance,
    /// or it broke the protocol): each lets go of its blocks as `close` has it, and the app is
    /// told nothing more.
    pub fn close_all(&mut self) {
        self.shell = None;
        self.serving.set_shell(None);
        self.serving.close_all(&self.outside);
    }

    /// The size the editor `instance` is laid out at as a child placed with an intrinsic size,
    /// which it hears with the next `step` (`editor-context.size`).
    pub fn resized(&mut self, instance: EditorInstanceId, size: be_lib_geometry::Vec2) {
        self.serving.resized(instance, size);
    }

    /// Tells the editor `instance` where in its block it was opened (`editor-event.reveal`), as
    /// `reveal` tells an editor be-host runs, sent with the next `step`. Answers whether it
    /// could: false until the editor opened in its app (`is_open`), which would not hear it
    /// before.
    pub fn reveal(&mut self, instance: EditorInstanceId, at: be_sdk_api::SearchLocation) -> bool {
        if !self.is_open(instance) {
            return false;
        }
        let told = self.serving.reveal(instance, at);
        let telling = !told.is_empty();
        self.wire.send(told);
        telling
    }

    /// Asks the editor `instance` to show the block `open` names, as be-host asks the editor
    /// that handles show requests (`show-request.block`), sent with the next `step`.
    pub fn show_block(
        &mut self,
        instance: EditorInstanceId,
        open: be_sdk_api::blocks::OpenRequest,
    ) {
        self.serving.show_block(instance, open);
    }

    /// Hands the editor `instance` the dock updates its root's docks made for it
    /// (`be3:stack`'s `dock`), which answer its `dock-watch` with the next `step`.
    pub fn dock(&mut self, instance: EditorInstanceId, updates: Vec<DockUpdate>) {
        self.wire.send(
            updates
                .into_iter()
                .map(|update| Outbound::Editor(instance, EditorCall::Dock(update)))
                .collect(),
        );
    }

    /// Takes the frames the root forwarded, in order, and serves what they ask: the frames that
    /// answer, for the root to relay. Why the app is to stop, if its frames broke the protocol.
    pub fn receive(&mut self, frames: Vec<Vec<u8>>) -> Result<Vec<Vec<u8>>, String> {
        let mut heard = Vec::new();
        for frame in frames {
            self.wire.receive(&frame, &mut heard)?;
        }
        for heard in heard {
            self.heard(heard);
        }
        Ok(self.step())
    }

    /// Sends the app what changed for its editors since: their blocks, searches and versions,
    /// what the services it asked for answered, and what it watches. The frames that say it,
    /// for the root to relay.
    pub fn step(&mut self) -> Vec<Vec<u8>> {
        // The focus the shell reported, which a root's editors hear.
        self.serving.set_focus(self.outside.focus());
        // What the host publishes (be-host-base's watches: be3:desktop's windows, the desktop's
        // bar; `Watches::published`), taken once it changed.
        let revision = be_host_base::watches::revision();
        if self.published != Some(revision) {
            self.published = Some(revision);
            for (open, value) in be_host_base::watches::published() {
                self.serving.publish(open, value);
            }
        }
        let mut messages = self.serving.pass(&self.outside);
        for message in &mut messages {
            self.serving.translate(message, false);
        }
        self.wire.send(messages);
        self.serving.deliver();
        for (op, outcome) in self.serving.take_answers() {
            self.wire.answer(op, outcome);
        }
        let waiting = self.wire.waiting();
        let answers = self.serving.answers(&mut self.outside, &waiting);
        let accepted = self.serving.take_accepted();
        let wire = &mut self.wire;
        self.serving
            .relay(|replica, frame| wire.relay(replica, frame));
        for (op, outcome) in self
            .serving
            .stream_fetches(|body, item| wire.stream_item(body, item))
        {
            wire.answer(op, outcome);
        }
        for (watch, value) in answers {
            self.wire.answer_watch(watch, value);
        }
        for send in accepted {
            self.wire.accepted(send);
        }
        self.wire.take_outbound()
    }

    fn heard(&mut self, heard: Heard) {
        let serving = &mut self.serving;
        let outside = &mut self.outside;
        match heard {
            Heard::Blocks(instance, call) => {
                serving.blocks_call(outside, instance, call);
            }
            Heard::Watch(instance, open, _) => {
                serving.watch_published(instance, open);
            }
            Heard::Unwatch(instance, open) => serving.unwatch_published(instance, open),
            Heard::Published(instance, started) => {
                serving.published_call(instance, started);
            }
            Heard::Debug(instance, call) => {
                let mut asked = (instance, call);
                serving.translate(&mut asked, true);
                serving.debug_call(asked.0, asked.1);
            }
            Heard::Ended(op) => serving.ended(outside, op),
            Heard::Service(service) => serving.serve(outside, service),
            Heard::Network(instance, call) => serving.network(outside, instance, call),
            Heard::Withdrawn(op) => serving.withdraw(op),
            Heard::Shell(call) => self.shell(call),
            // The root runs the app: nothing else of it reaches here, since the root forwards only
            // the editors' ops and those under them.
            Heard::Hello(_)
            | Heard::Layout(_)
            | Heard::FrameNeeded
            | Heard::MissingCharacters(_)
            | Heard::LaidOut(_)
            | Heard::Presented(_)
            | Heard::ShutDown
            | Heard::Unanswered(_)
            | Heard::Paintings(_) => {}
            // What an editor answers the host asked it (the block its creation made, an
            // artifact's outcome, a render), which its listeners hear as an event
            // (`InstanceEvent::Created`), as `Runtime` answers it.
            Heard::Answer(instance, answer) => {
                let mut answered = (instance, answer);
                serving.translate(&mut answered, true);
                serving.answered(outside, answered.0, answered.1);
            }
        }
    }
}

impl<H: ServingHost> Forwarded<H> {
    /// Asks the editor `instance` to render representation `format` of its copy `serial`,
    /// sent with the next `step`: the request its `ServedEvent::Rendered` answers, none for an
    /// editor it does not serve.
    pub fn render_clip(
        &mut self,
        instance: EditorInstanceId,
        serial: u64,
        format: String,
    ) -> Option<u64> {
        let (messages, request) = self.serving.render_clip(instance, serial, format);
        self.wire.send(messages);
        request
    }

    /// The published calls its editors made since, each with whether its editor is the shell.
    pub fn take_published_calls(&mut self) -> Vec<(bool, be_sdk_api::ops::Started)> {
        self.serving.take_published_calls()
    }

    /// The published interfaces' watches its editors keep open.
    pub fn published_opens(&self) -> Vec<be_sdk_api::ops::MethodId> {
        self.serving.published_opens()
    }
}

/// What the editors a process serves for a root (`Forwarded`, by the root's instance each runs
/// in) watch and call of the published interfaces that reach their host rather than the
/// platform's grant (projects/be3/decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md): those the
/// process's own block stack publishes (`watches::STACK_OWNED`, an account's storage), which it
/// reads beside its own runtimes' through a granted part of its own.
#[derive(Default)]
pub struct ServedWatching {
    part: Option<std::sync::Arc<std::sync::Mutex<be_host_base::watches::GrantedPart>>>,
}

impl ServedWatching {
    /// Takes in what the editors of `served` watch now, and the calls they made since.
    pub fn gather<'a, H: ServingHost + 'a>(
        &mut self,
        served: impl IntoIterator<Item = (&'a u64, &'a mut Forwarded<H>)>,
    ) {
        let part = self.part.get_or_insert_with(|| {
            be_host_base::watches::granted_part(be_host_base::watches::publishing_scope())
        });
        let mut served: Vec<_> = served.into_iter().collect();
        served.sort_unstable_by_key(|(instance, _)| **instance);
        let mut opens = Vec::new();
        for (_, forwarded) in served {
            for (_, started) in forwarded.take_published_calls() {
                be_host_base::watches::call_granted(part, started);
            }
            opens.extend(forwarded.published_opens());
        }
        part.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .watching(opens);
    }
}

impl<H: ServingHost + Default> Forwarded<H> {
    /// Answers what an editor tells the shell around it, and refuses what else it asks: the root's
    /// views take none of it yet, so what is told is dropped. Where its children take the keyboard rides on their
    /// placements (`keyboard-ask`), which the root reads itself.
    fn shell(&mut self, call: ShellCall) {
        let ShellCall::Tell { reply, .. } = call else {
            let (op, outcome) = call.refuse(OpError::Unsupported);
            self.wire.answer(op, outcome);
            return;
        };
        let (op, outcome) = reply.answer(&());
        self.wire.answer(op, outcome);
    }
}

impl<H: ServingHost> Drop for Forwarded<H> {
    /// Answers the renders still asked of editors that go with the app.
    fn drop(&mut self) {
        self.serving.let_go_all(&self.outside);
    }
}

#[cfg(test)]
mod tests;
