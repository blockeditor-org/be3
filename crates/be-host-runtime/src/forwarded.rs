//! The host's end of an app a root guest embeds (plans/host_as_platform_adapter.md, 4g7b1): the
//! editors the host opens in it and serves as it serves an app of its own, over frames the root
//! forwards (`be3:root`'s `host.forward`) and relays back (`host.forwarded`) unread. The root
//! runs the app itself (its hello, pacing, screens, input and presents); this end hears only what
//! the app sends on the editors' ops and those under them, so it serves block calls, host
//! services, the network, debug and the published interfaces with the app's manifest's rules,
//! as `Runtime` does. Step 5 moves the block stack into the root and deletes this end.

use std::sync::Arc;

use be_sdk_api::{
    DockUpdate, EditorInstanceId, ViewId, app::EditorEvent, embed::shell::Call as ShellCall,
    ops::OpError, shell_types::ShellMessage,
};
use be_sdk_manifest::AppManifest;
use uuid::Uuid;

use super::{
    HostChildStatus, InstanceRole,
    calls::{EditorCall, Heard, Outbound},
    instances::Instances,
    wire::Wire,
};
use be_host_base::host;

/// One app a root guest embeds, as its host serves it.
pub struct Forwarded {
    wire: Wire,
    instances: Instances,
    /// The shell among its editors, the session's own (`set_shell`).
    shell: Option<EditorInstanceId>,
    /// The revision of what the host publishes its editors last took (`step`).
    published: Option<u64>,
}

impl Forwarded {
    /// Serves the app `app` with its manifest's grants: its extensions, its network, its block
    /// agents and sharing.
    pub fn new(app: &AppManifest) -> Self {
        let mut instances = Instances::default();
        instances.allow_network(app.network.clone());
        instances.allow_block_agents(app.block_agents);
        instances.allow_sharing(app.sharing);
        instances.set_app_id(app.identity.id.clone());
        // Its editors hear what the host publishes each step: a change wakes the host for it.
        be_host_base::watches::serve_forwarded();
        Self {
            wire: Wire::granting(app.extensions.clone())
                .offering(super::published::offered)
                .relayed(),
            instances,
            shell: None,
            published: None,
        }
    }

    /// Opens an editor of `role` as `instance`, for the account's device `client_id`, telling
    /// it the app's block types: the frames that open it, for the root to send the app.
    pub fn open(
        &mut self,
        instance: EditorInstanceId,
        role: InstanceRole,
        client_id: Uuid,
        block_types: &Arc<crate::AppCatalog>,
    ) -> Vec<Vec<u8>> {
        self.instances
            .open_forwarded(instance, role, client_id, block_types);
        self.step()
    }

    /// Opens an editor of an artifact (`InstanceRole::Artifact`) as `instance`, as `open` does,
    /// made by the source's exporter `exporter` with the settings `data`, which it opens with:
    /// its settings view shows them, and what it changes is its draft (`artifact_draft`).
    pub fn open_artifact(
        &mut self,
        instance: EditorInstanceId,
        role: InstanceRole,
        exporter: &str,
        data: &[u8],
        client_id: Uuid,
        block_types: &Arc<crate::AppCatalog>,
    ) -> Vec<Vec<u8>> {
        self.instances
            .open_forwarded(instance, role, client_id, block_types);
        self.instances.seed_artifact(instance, exporter, data);
        self.step()
    }

    /// The settings the person changed in the artifact editor `instance`'s settings view, not
    /// applied yet.
    pub fn artifact_draft(&self, instance: EditorInstanceId) -> Option<Vec<u8>> {
        self.instances.artifact_draft(instance)
    }

    /// Tells the editor `instance` the statuses of the children it placed in its view `view`, as
    /// its root shows them: those that changed since the last call for that view, sent with
    /// the next `step`. A child left out is no longer reported.
    pub fn show_children(
        &mut self,
        instance: EditorInstanceId,
        view: ViewId,
        statuses: Vec<HostChildStatus>,
    ) {
        let told = self
            .instances
            .set_forwarded_statuses(instance, view, statuses);
        self.wire.send(told);
    }

    /// Tells the editor `instance` what its root saw that the app protocol says as an event,
    /// sent with the next `step`: the keyboard went into a child of it (`child-focused`), a
    /// child asked for its details (`child-details`), a pick from one of its menus a dock or a
    /// placer showed (`menu-pick`), or a block dragged over one of its views (`drag`). Whether it
    /// shows within an editor that presents (`presenting-changed`) is the host's to word: it
    /// becomes the editor's `presented`. Any other event is the host's to send, and is dropped.
    pub fn tell(&mut self, instance: EditorInstanceId, event: EditorEvent) {
        match event {
            // That it shows within an editor that presents, which the root works out as be-host's
            // own UI does: the host words `presenting-changed` from it with its own presenting.
            EditorEvent::PresentingChanged(presented) => {
                self.instances.set_presented(instance, presented);
                return;
            }
            EditorEvent::MenuPick(_) => self.instances.note_menu_pick(instance),
            EditorEvent::ChildFocused(_) | EditorEvent::ChildDetails(_) | EditorEvent::Drag(_) => {}
            _ => return,
        }
        self.wire.send(vec![Outbound::Event(instance, event)]);
    }

    /// Hands the editor `instance` the part of its world its main view shows and at what scale
    /// (`editor-event.view-changed`), as be-host's camera hands a pan-and-zoom editor placed by
    /// a parent: sent with the next `step`, once it changed.
    pub fn set_view(&mut self, instance: EditorInstanceId, view: crate::EditorView) {
        self.instances.serving.set_view(instance, view);
    }

    /// Takes what the dialog `instance` (a picker, a rename form or an Export dialog) told the
    /// shell that its placer's status says, as its root relays it (`be3:root`'s
    /// `host.tell-shell`): the block it picked, its answer, whether it takes Escape itself and
    /// whether it shows as a card, and, for any editor, what it copied. The block ids they name
    /// cross out of a checkout's local ids first, as a `Tell` be-host hears from its own apps'
    /// does.
    pub fn shell_told(&mut self, instance: EditorInstanceId, messages: Vec<ShellMessage>) {
        let mut told = (instance, messages);
        self.instances.translate(&mut told, true);
        self.instances.hear_relayed_shell(instance, told.1);
    }

    /// The block the dialog `instance` picked, once it did.
    pub fn picked(&self, instance: EditorInstanceId) -> Option<be_sdk_api::BlockPick> {
        self.instances.picked(instance)
    }

    /// How the dialog `instance` is, as it last told the shell: its answer, and whether it takes
    /// Escape itself.
    pub fn dialog_status(&self, instance: EditorInstanceId) -> be_sdk_api::DialogStatus {
        self.instances.dialog_status(instance).unwrap_or_default()
    }

    /// Whether the editor `instance` shows as a card, as it last told the shell.
    pub fn card(&self, instance: EditorInstanceId) -> bool {
        self.instances.card(instance)
    }

    /// Asks the editor `instance`, opened as a creation (`InstanceRole::Creation`), to make its
    /// block, as be-host commits a creation: the block, or why not, arrives as its
    /// `InstanceEvent::Created`.
    pub fn commit_creation(&mut self, instance: EditorInstanceId) {
        let messages = self.instances.commit_creation(instance);
        self.wire.send(messages);
    }

    /// Makes the editor `instance` the shell, the session's own editor, as be-host's own UI makes
    /// its (`set_shell`): it alone hears what only the shell does, such as be3:desktop's
    /// windows. The first stays the shell until it closes.
    pub fn set_shell(&mut self, instance: EditorInstanceId) {
        if self.shell.is_some() {
            return;
        }
        self.shell = Some(instance);
        self.instances.set_shell(Some(instance));
    }

    /// Asks its shell (`set_shell`) to show the dialog `dialog` for `block`, as be-host asks its
    /// own shell what an editor's block command asks for (a share, an export). Answers whether
    /// it runs the shell, which alone shows these.
    pub fn show_dialog(&mut self, block: Uuid, dialog: be_sdk_api::ShellDialog) -> bool {
        let Some(shell) = self.shell else {
            return false;
        };
        let messages = self.instances.show_dialog(shell, block, dialog);
        self.wire.send(messages);
        true
    }

    /// Takes the focus the shell reports (`ShellMessage::Focused`: the tab shown, or a
    /// container revealed in its files) as the host's, which every editor's focused block
    /// answers, as be-host's own UI takes it from its shell. What another editor reports is
    /// not the host's.
    pub fn shell_focus(&self, instance: EditorInstanceId, messages: &[ShellMessage]) {
        if !self.is_shell(instance) {
            return;
        }
        for message in messages {
            if let ShellMessage::Focused(focus) = message {
                crate::set_focus(
                    focus.block_id.map(|block_id| {
                        (
                            Uuid::from_bytes(block_id),
                            Uuid::from_bytes(focus.block_type),
                        )
                    }),
                    focus.editor.map(Uuid::from_bytes),
                    focus.via.iter().copied().map(Uuid::from_bytes).collect(),
                );
            }
        }
    }

    /// Whether the editor `instance` is the shell (`set_shell`).
    pub fn is_shell(&self, instance: EditorInstanceId) -> bool {
        self.shell == Some(instance)
    }

    /// Whether its shell (`set_shell`) said it lays out as on a phone (`set-phone-layout`),
    /// which every app the root embeds is told with its frame, as be-host tells its own.
    pub fn phone_layout(&self) -> bool {
        self.shell.is_some() && self.instances.phone_layout()
    }

    /// Asks the editor `instance` to show the host's panel `panel`, as be-host asks its shell
    /// (`show_panel`): it hears it with its shows.
    pub fn show_panel(&mut self, instance: EditorInstanceId, panel: be_sdk_api::HostPanel) {
        self.instances.show_panel(instance, panel);
    }

    /// Hands the editor `instance` the states of the artifacts it watches among `states`, as
    /// `Runtime` hands them (`set_artifact_states`).
    pub fn set_artifact_states(
        &mut self,
        instance: EditorInstanceId,
        states: Vec<be_sdk_api::ArtifactState>,
    ) {
        self.instances.set_artifact_states(instance, states);
    }

    /// Whether the editor `instance` opened in its app.
    pub fn is_open(&self, instance: EditorInstanceId) -> bool {
        self.instances.is_open(instance)
    }

    /// Closes the editor `instance`: it is served no more, and the app hears it closed with the
    /// next `step`.
    pub fn close(&mut self, instance: EditorInstanceId) {
        if self.shell == Some(instance) {
            self.shell = None;
            self.instances.set_shell(None);
        }
        if self.instances.remove(instance) {
            self.wire.send(vec![Outbound::Close(instance)]);
        }
    }

    /// Closes every editor it serves, before it is let go of (the root let go of its instance,
    /// or it broke the protocol): each lets go of its blocks as `close` has it, and the app is
    /// told nothing more.
    pub fn close_all(&mut self) {
        self.shell = None;
        self.instances.set_shell(None);
        self.instances.close_all();
    }

    /// Tells the editor `instance` the size it is laid out at as a child placed with an
    /// intrinsic size (`editor-event.resized`), as be-host tells a child it lays out so, sent
    /// with the next `step` once it changed.
    pub fn resized(&mut self, instance: EditorInstanceId, size: beui::Vec2) {
        let told = self.instances.resized(instance, size);
        self.wire.send(told);
    }

    /// Tells the editor `instance` where in its block it was opened (`editor-event.reveal`), as
    /// `reveal` tells an editor be-host runs, sent with the next `step`. Answers whether it
    /// could: false until the editor opened in its app (`is_open`), which would not hear it
    /// before.
    pub fn reveal(&mut self, instance: EditorInstanceId, at: be_sdk_api::SearchLocation) -> bool {
        if !self.is_open(instance) {
            return false;
        }
        let told = self.instances.reveal(instance, at);
        let telling = !told.is_empty();
        self.wire.send(told);
        telling
    }

    /// Asks the editor `instance` to show the block `open` names, as be-host asks the editor
    /// that handles show requests (`show-request.block`), sent with the next `step`.
    pub fn show_block(&mut self, instance: EditorInstanceId, open: crate::BlockOpen) {
        self.instances.show_block(instance, open);
    }

    /// Hands the editor `instance` the dock updates its root's docks made for it
    /// (`be3:root`'s `host.dock`), which answer its `dock-watch` with the next `step`.
    pub fn dock(&mut self, instance: EditorInstanceId, updates: Vec<DockUpdate>) {
        self.wire.send(
            updates
                .into_iter()
                .map(|update| Outbound::Editor(instance, EditorCall::Dock(update)))
                .collect(),
        );
    }

    /// Whether one of its editors waits for a block's content: its own, or one it watches.
    pub fn awaiting_content(&self) -> bool {
        self.instances.awaiting_forwarded_content()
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
        // The focus the shell reported, which a root's editors hear as be-host's own do.
        self.instances.set_focus(crate::runtime::focus());
        // What the host publishes (be-host-base's watches: be3:desktop's windows, the desktop's
        // bar), as be-host's own runtimes hear it (`Watches::published`), taken once it changed.
        let revision = be_host_base::watches::revision();
        if self.published != Some(revision) {
            self.published = Some(revision);
            for (open, value) in be_host_base::watches::published() {
                self.instances.publish(open, value);
            }
        }
        let next = self.instances.next_screens(host::pass());
        let mut messages: Vec<Outbound> = next.opened;
        messages.extend(self.instances.drive_web_views());
        for message in &mut messages {
            self.instances.translate(message, false);
        }
        self.wire.send(messages);
        for (op, outcome) in self.instances.take_answers() {
            self.wire.answer(op, outcome);
        }
        let waiting = self.wire.waiting();
        let answers = self.instances.answers(&waiting);
        let accepted = self.instances.take_accepted();
        let wire = &mut self.wire;
        self.instances
            .relay(|replica, frame| wire.relay(replica, frame));
        for (op, outcome) in self
            .instances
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
        let instances = &mut self.instances;
        match heard {
            Heard::Blocks(instance, call) => {
                instances.blocks_call(instance, call);
            }
            Heard::Watch(instance, open, _) => {
                instances.watch_published(instance, open);
            }
            Heard::Unwatch(instance, open) => instances.unwatch_published(instance, open),
            Heard::Published(instance, started) => {
                instances.published_call(instance, started);
            }
            Heard::Debug(instance, call) => {
                let mut asked = (instance, call);
                instances.translate(&mut asked, true);
                instances.debug_call(asked.0, asked.1);
            }
            Heard::Ended(op) => instances.ended(op),
            Heard::Service(service) => instances.serve(service),
            Heard::Network(instance, call) => instances.network(instance, call),
            Heard::Withdrawn(op) => instances.withdraw(op),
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
                instances.translate(&mut answered, true);
                instances.answered(answered.0, answered.1);
            }
        }
    }
}

impl Forwarded {
    /// Fails a web view an editor opens, as be-host does, and answers what an editor tells the
    /// shell around it, and refuses what else it asks: the root's
    /// views take none of it yet (plans/host_as_platform_adapter.md, 4g7b3f and 4g7c to 4g7e),
    /// so what is told is dropped. Where its children take the keyboard rides on their
    /// placements (`keyboard-ask`), which the root reads itself.
    fn shell(&mut self, call: ShellCall) {
        // A web view fails as under be-host: its editor hears so (`drive_web_views`).
        if matches!(call, ShellCall::WebViewNew { .. }) {
            self.instances.shell_call(call);
            return;
        }
        let ShellCall::Tell { reply, .. } = call else {
            let (op, outcome) = call.refuse(OpError::Unsupported);
            self.wire.answer(op, outcome);
            return;
        };
        let (op, outcome) = reply.answer(&());
        self.wire.answer(op, outcome);
    }
}

#[cfg(test)]
mod tests;
