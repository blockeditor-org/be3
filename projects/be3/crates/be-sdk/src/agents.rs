use be_sdk_api::host_services::guest as host_services;
use be_sdk_api::{BlockAgent, Failure, SecretText, TerminalHostBe};
use uuid::Uuid;

use crate::{Asked, Editor};

/// The agents that a program hosting a block signs in as, and the program itself: what the manifest's
/// `block_agents` lets an app make.
#[derive(Clone, Copy)]
pub struct Agents(Editor);

impl Agents {
    pub fn of(editor: Editor) -> Self {
        Self(editor)
    }

    /// Makes an agent named `name` that reaches `block_id` and the blocks under it with Edit,
    /// and nothing else, for a program hosting the block on a machine trusted less than the
    /// person's devices. Needs Manage on the block, and the manifest's `block_agents`.
    pub fn create(
        &self,
        block_id: Uuid,
        name: impl Into<String>,
    ) -> Asked<Result<BlockAgent, Failure>> {
        let name = name.into();
        Asked::of(
            self.0
                .host()
                .ask(|| host_services::create_block_agent(block_id, name)),
        )
    }

    /// A new token for an agent `create` made; every older one stops signing in.
    pub fn rotate_token(&self, agent: Uuid) -> Asked<Result<SecretText, Failure>> {
        Asked::of(
            self.0
                .host()
                .ask(|| host_services::rotate_agent_token(agent)),
        )
    }

    /// Deletes an agent `create` made.
    pub fn remove(&self, agent: Uuid) -> Asked<Result<(), Failure>> {
        Asked::of(self.0.host().ask(|| host_services::remove_agent(agent)))
    }

    /// Where to get `be` of the host's own build for a Linux machine of `arch` (`x86_64` or
    /// `arm64`): a download to check against its SHA-256, or a development build's bytes.
    /// Needs the manifest's `block_agents`.
    pub fn terminal_host_binary(
        &self,
        arch: impl Into<String>,
    ) -> Asked<Result<TerminalHostBe, Failure>> {
        let arch = arch.into();
        Asked::of(
            self.0
                .host()
                .ask(|| host_services::terminal_host_binary(arch)),
        )
    }

    /// The `build-info.json` a `be` of the host's own build carries, to compare with the one a
    /// machine runs. Needs the manifest's `block_agents`.
    pub fn terminal_host_build(&self) -> Asked<Result<String, Failure>> {
        Asked::of(self.0.host().ask(host_services::terminal_host_build))
    }
}
