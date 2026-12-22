//! An instance's coming and going (`Serving::take_in`, `close`), and what is relayed of it
//! for a root: its block ids in its scope (`translate`), what it says of itself (`report`) and
//! what it told the shell (`hear_shell`).

use be_lib_stable_hash::HashMap;
use be_sdk_api::{EditorInstanceId, EditorState, shell_types::ShellMessage};
use be_sdk_app_host::calls::BlockIds;
use uuid::Uuid;

use super::{InstanceBlocks, InstanceRole, ServedEvent, Serving, ServingHost, roles_changed};

impl Serving {
    /// Takes `instance` in as `role`, unless it is in already.
    pub fn take_in(&mut self, instance: EditorInstanceId, role: InstanceRole) {
        self.blocks
            .entry(instance)
            .or_insert_with(|| InstanceBlocks::new(role));
    }

    /// Closes `instance`: what it asked and what waits for it ends, it lets go of what it held
    /// of the stack, and its renders still asked are answered with nothing. Whether it was open
    /// in its app.
    pub fn close(&mut self, host: &impl ServingHost, instance: EditorInstanceId) -> bool {
        self.withdraw_all(instance);
        self.gone.insert(instance);
        self.early_shows.remove(&instance);
        let Some(mut blocks) = self.blocks.remove(&instance) else {
            return false;
        };
        roles_changed();
        self.owners.retain(|_, owner| *owner != instance);
        be_host_stack::want(be_host_stack::Owner::Editor(instance.0), Vec::new());
        be_host_stack::want_searches(be_host_stack::Owner::Editor(instance.0), Vec::new());
        be_host_stack::want_versions(be_host_stack::Owner::Editor(instance.0), Vec::new());
        be_host_stack::want_channel(be_host_stack::Owner::Editor(instance.0), None);
        for request in blocks.state.renders.drain() {
            host.emit(
                &self.app_id,
                instance,
                ServedEvent::Rendered {
                    request,
                    body: None,
                },
            );
        }
        blocks.let_go(instance, &self.app_id);
        blocks.state.opened
    }

    /// Closes every instance, as `close` closes one, for an app that goes with its instances
    /// open: they let go of what they held of the stack, so no replica keeps an editor that is
    /// gone and no block stays open or wanted for it.
    pub fn close_all(&mut self, host: &impl ServingHost) {
        let instances: Vec<EditorInstanceId> = self.blocks.keys().copied().collect();
        for instance in instances {
            self.close(host, instance);
        }
    }

    /// Answers the renders still asked of instances that go with their app, as the app is let
    /// go of with them open.
    pub fn let_go_all(&mut self, host: &impl ServingHost) {
        if !self.blocks.is_empty() {
            roles_changed();
        }
        for (instance, entry) in &mut self.blocks {
            for request in entry.state.renders.drain() {
                host.emit(
                    &self.app_id,
                    *instance,
                    ServedEvent::Rendered {
                        request,
                        body: None,
                    },
                );
            }
        }
    }

    /// Hands each letter the serving code's mail holds to what hears it (`ServingMail`).
    pub fn deliver(&mut self) {
        let desk = self.mail.desk;
        desk.deliver(self);
    }

    /// Translates the block ids `message` carries for its instances between their scope's
    /// local ids and the real ones: `inward` from what an instance said, else to what it hears.
    pub fn translate(&self, message: &mut impl BlockIds, inward: bool) {
        let mut carries = false;
        message.visit_block_ids(&mut |_, _, _| carries = true);
        if !carries {
            return;
        }
        let mut scopes: HashMap<EditorInstanceId, Option<be_host_stack::Scope>> =
            HashMap::default();
        message.visit_block_ids(&mut |instance, _, _| {
            scopes.entry(instance).or_insert_with(|| {
                let block = self.role(instance)?.block()?.id;
                let source = be_host_stack::revisions::source(block).unwrap_or(block);
                be_host_stack::with_graph(|graph| graph.scope_of(source)).flatten()
            });
        });
        be_host_stack::with_graph(|graph| {
            message.visit_block_ids(&mut |instance, role, id| {
                let scope = scopes.get(&instance).copied().flatten();
                let Some(scope) = scope else {
                    return;
                };
                let block = Uuid::from_bytes(*id);
                let translated = match inward {
                    true => graph.to_real(scope, block, role),
                    false => graph.to_local(scope, block),
                };
                *id = translated.into_bytes();
            });
        });
    }

    /// Takes what the editor `instance` says of itself, as its root relays it.
    pub fn report(&mut self, instance: EditorInstanceId, state: EditorState) {
        let mut said = (instance, state);
        self.translate(&mut said, true);
        if let Some(entry) = self.blocks.get_mut(&instance) {
            entry.state.said = said.1;
        }
    }

    /// Takes what a root relays of what `instance` told the shell: as a dialog, the block it
    /// picked and how it asked to be closed, the first of each, which its placer's status says;
    /// and what it copied, which goes on the clipboard, and a failure it reports to the person.
    /// Anything else is the root's to act on, and is dropped.
    pub fn hear_shell(
        &mut self,
        host: &impl ServingHost,
        instance: EditorInstanceId,
        messages: Vec<ShellMessage>,
    ) {
        let mut told = (instance, messages);
        self.translate(&mut told, true);
        let Some(entry) = self.blocks.get_mut(&instance) else {
            return;
        };
        for message in told.1 {
            match message {
                ShellMessage::Picked(pick) => {
                    entry.state.picked.get_or_insert(pick);
                }
                ShellMessage::CloseDialog(answer) => {
                    entry.state.answer.get_or_insert(answer);
                }
                ShellMessage::Copy(clip) => host.copy(&self.app_id, instance, clip),
                ShellMessage::ReportFailure(message) => host.report_failure(message),
                _ => {}
            }
        }
    }
}
