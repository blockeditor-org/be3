//! The host's own block stack as a root guest on the page shows it: `be3:root`'s `host-view`
//! with the stack's state as it words it (`StackState::core_view`) and the blocks the host keeps
//! hosting; the root's `ask-core` commands, which the stack's state does
//! (`StackState::core_command`); its `make-secret` requests, answered once the stack made the
//! secret and then let go of on the host's side, since the root holds it while it shows it; and
//! whether its changes are saved (`host.saving`).

use be_wasm_root_api::{
    CoreCommand, CoreSecret, HostView, HostedBlock, SavingState, SecretCommand,
};
use be_wasm_root_host::Root;

use be_host_core::secrets::Secrets;

use crate::HostCore;

/// What the root asked of the block stack that the host has not answered yet.
#[derive(Default)]
pub(super) struct BlockStack {
    /// The secrets it asked for being made (`make-secret`).
    secrets: Secrets,
}

impl BlockStack {
    /// Does what the root asked of the block stack since the last frame, answers the secrets it
    /// asked for that are made, and shows it the block stack as it now stands. The root is
    /// woken only when what it is shown changed (`Root::show_core`).
    pub(super) fn step(&mut self, core: &mut HostCore, root: &mut Root) {
        let commands = root.take_core_commands();
        let asked = root.take_secret_requests();
        self.serve(core, commands, asked, |id, secret| {
            root.answer_secret(id, secret)
        });
        root.show_core(view(core));
        root.show_saving(saving());
    }

    /// Answers the secrets made since the last step through `answer`, which says whether the
    /// root still waited for each, then does the root's `commands` of the block stack and
    /// starts making the secrets it `asked` for, then does what the block stack's state asked
    /// of the host in all that. What was made is answered first, so nothing started here (an
    /// agent deferred until the request before it was answered, a command that opens the
    /// agents) replaces or clears it.
    fn serve(
        &mut self,
        core: &mut HostCore,
        commands: Vec<CoreCommand>,
        asked: Vec<(u64, SecretCommand)>,
        mut answer: impl FnMut(u64, Option<CoreSecret>) -> bool,
    ) {
        self.secrets.answer_made(&mut core.stack, &mut answer);
        for command in commands {
            core.stack.core_command(command);
            // What the block stack's state asked of the host in doing it, before the next.
            core.hear_stack();
        }
        self.secrets.ask(&mut core.stack, asked, answer);
        core.hear_stack();
    }
}

/// Whether the person's changes are saved to the host's own block stack (`host.saving`), which
/// the root asks before it closes the host and counts what deleting its copy would lose by.
fn saving() -> SavingState {
    let status = be_host_stack::status();
    SavingState {
        generation: 0,
        unsaved: status.unsaved > 0,
        saves: status.saves,
        unsent: u32::try_from(status.unsent).unwrap_or(u32::MAX),
        losing: u32::try_from(status.unsaved + status.kept).unwrap_or(u32::MAX),
        sync: status.sync_state(),
    }
}

/// What the root is shown: the host's own parts (`platform::host_view`) with what the stack's
/// state shows (`StackState::core_view`) and the blocks the host keeps hosting.
fn view(core: &HostCore) -> HostView {
    HostView {
        stack: core.stack.core_view(),
        hosting: crate::hosting::kept(&core.hosts, &core.registry)
            .iter()
            .map(|kept| HostedBlock {
                block: kept.block.into_bytes(),
                name: kept.name.clone(),
                now: kept.now,
            })
            .collect(),
        ..super::super::platform::host_view(core)
    }
}
