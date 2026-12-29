use be_sdk_api::blocks::{ArtifactAction, BlockCommand};
use be_sdk_api::debug::debug::guest as debug;
use be_sdk_api::host_services::guest as host_services;
use be_sdk_api::shell_types::ShellMessage;
use be_sdk_api::{
    AccessLevel, BlockMute, ChildId, Failure, Focus, HostContact, LinkAdmits, NotifyMode,
    SecretText, ShareLink,
};
use be_sdk_api::{ContactsWatch, MutesWatch};
use uuid::Uuid;

use crate::{Asked, Editor, Live, ShellRequest, Subscription};

/// What the shell alone does and hears: the editor that shows the others in its tabs.
#[derive(Clone, Copy)]
pub struct Shell(Editor);

impl Shell {
    pub fn of(editor: Editor) -> Self {
        Self(editor)
    }

    /// Runs `run` with what other apps ask of it, in the order they asked. The host
    /// is asked for none until one is set.
    pub fn on_request(&self, run: impl Fn(ShellRequest) + 'static) -> Subscription {
        self.0.host().shows_watched.set(true);
        self.0.host().happened.requests.on(run)
    }

    pub fn contacts(&self) -> Live<Vec<HostContact>> {
        self.0
            .watched::<ContactsWatch>()
            .map(Option::unwrap_or_default)
    }

    /// Every block the account set to be notified about otherwise than of all, none until the
    /// server said, or on a host with no server.
    pub fn mutes(&self) -> Live<Option<Vec<BlockMute>>> {
        self.0.watched::<MutesWatch>().map(Option::flatten)
    }

    /// Sets how the signed-in account is notified about `block_id`; `mutes` follows every
    /// block's.
    pub fn set_mute(&self, block_id: Uuid, mode: NotifyMode) -> Asked<Result<(), Failure>> {
        Asked::of(
            self.0
                .host()
                .ask(|| host_services::set_mute(block_id, mode)),
        )
    }

    /// Tells the host the shell lays out as on a phone, or no longer does, which every
    /// editor then hears (`EditorShown::on_phone`). Only the shell's is heard.
    pub fn set_phone_layout(&self, on: bool) -> Asked<Result<(), Failure>> {
        Asked::of(self.0.host().ask(|| host_services::set_phone_layout(on)))
    }

    /// The share links open on `block_id` ("anyone with the link"), for its managers.
    pub fn share_links(&self, block_id: Uuid) -> Asked<Result<Vec<ShareLink>, Failure>> {
        Asked::of(
            self.0
                .host()
                .ask(|| host_services::list_share_links(block_id)),
        )
    }

    /// Makes a share link on `block_id` granting `access` to whoever `admits` lets open it, and
    /// answers the link to send.
    pub fn make_share_link(
        &self,
        block_id: Uuid,
        access: AccessLevel,
        admits: LinkAdmits,
    ) -> Asked<Result<SecretText, Failure>> {
        Asked::of(
            self.0
                .host()
                .ask(|| host_services::make_share_link(block_id, access, admits)),
        )
    }

    /// Revokes the share link `link` (a `ShareLink::id`) on `block_id`.
    pub fn revoke_share_link(&self, block_id: Uuid, link: &str) -> Asked<Result<(), Failure>> {
        let link = link.to_owned();
        Asked::of(
            self.0
                .host()
                .ask(move || host_services::revoke_share_link(block_id, link.clone())),
        )
    }

    pub fn contact_link(
        &self,
        block_id: Uuid,
        access: AccessLevel,
    ) -> Asked<Result<SecretText, Failure>> {
        Asked::of(
            self.0
                .host()
                .ask(|| host_services::make_contact_link(block_id, access)),
        )
    }

    /// Offers ownership of `block_id` to `account`, or withdraws the offer when `account` is the
    /// signed-in one (`host-services.transfer-ownership`). Fails as `set_access` does.
    pub fn transfer_ownership(&self, block_id: Uuid, account: Uuid) -> Asked<Result<(), Failure>> {
        Asked::of(
            self.0
                .host()
                .ask(|| host_services::transfer_ownership(block_id, account)),
        )
    }

    /// Accepts ownership of `block_id`, offered to the signed-in account
    /// (`host-services.accept-ownership`). Fails as `set_access` does.
    pub fn accept_ownership(&self, block_id: Uuid) -> Asked<Result<(), Failure>> {
        Asked::of(
            self.0
                .host()
                .ask(|| host_services::accept_ownership(block_id)),
        )
    }

    pub fn simulate_access(&self, block_id: Uuid, access: AccessLevel) {
        self.0
            .host()
            .ask(|| debug::simulate_access(block_id, access))
            .detach();
    }

    /// The editor's focus is now `focused`, which the host makes the focus every editor hears
    /// where the editor is the shell, or is where the shell's focus is.
    pub fn report_focus(&self, focused: Focus) {
        self.0.host().say(|said| said.focus = Some(focused.clone()));
        if *self.0.host().focused.borrow() == focused {
            return;
        }
        self.0.host().set_focused(focused);
        self.0.host().waker.wake();
    }

    pub fn regenerate_artifact(&self, block_id: Uuid) {
        let action = ArtifactAction::Regenerate;
        self.0
            .host()
            .command(block_id, BlockCommand::Artifact { action });
    }

    pub fn unlink_artifact(&self, block_id: Uuid) {
        let action = ArtifactAction::Unlink;
        self.0
            .host()
            .command(block_id, BlockCommand::Artifact { action });
    }

    /// Closes the editor of `block_id`.
    pub fn close_editor(&self, block_id: Uuid) {
        self.0.host().command(block_id, BlockCommand::CloseEditor);
    }

    pub fn dismiss_child(&self, child: ChildId) {
        self.0.host().tell(ShellMessage::DismissChild(child));
        self.0.host().changed();
    }

    /// The person asked to close this child, as closing its tab. The host closes a program
    /// window and does nothing yet for any other child.
    pub fn close_child(&self, child: ChildId) {
        self.0.host().tell(ShellMessage::CloseChild(child));
        self.0.host().changed();
    }
}
