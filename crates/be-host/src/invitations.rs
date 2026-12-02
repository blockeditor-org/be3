//! The organization's invitations: the Invite member dialog, which makes one and ends on its
//! link, and the invite list, where an administrator sees each one's state, copies its own
//! links again, revokes outstanding ones and makes a fresh link for an expired one
//! (guides/blocks/keys.md, "Inviting").

use be_host_base::host::{Mailbox, Post};
use be_host_stack::Invite;
use uuid::Uuid;

enum Reply {
    Made(Result<String, String>),
    Listed(Result<Vec<Invite>, String>),
}

/// The organization's invitations as the block stack's state deals with them. The host shows
/// them (`stack_views::invitations`).
pub(crate) struct Invitations {
    /// The Invite member dialog is open.
    pub(crate) inviting: bool,
    /// The link it made.
    pub(crate) made: Option<String>,
    /// Whether an invitation is being made (`invite`), until the server answers it, whatever
    /// else the list's requests are doing.
    creating: bool,
    /// Why making the last invitation failed, apart from the list's own errors.
    make_error: Option<String>,
    /// The invite list is open.
    pub(crate) listing: bool,
    pub(crate) rows: Vec<Invite>,
    pub(crate) busy: bool,
    pub(crate) error: Option<String>,
    replies: (Mailbox, Post<Reply>),
}

impl Default for Invitations {
    fn default() -> Self {
        Self {
            inviting: false,
            made: None,
            creating: false,
            make_error: None,
            listing: false,
            rows: Vec::new(),
            busy: false,
            error: None,
            replies: crate::stack_desk().mailbox(|stack: &mut crate::StackState, reply| {
                stack.invitations.replied(reply);
            }),
        }
    }
}

impl Invitations {
    fn listed(&self) -> Box<dyn FnOnce(Result<Vec<Invite>, String>) + Send> {
        let post = self.replies.1.clone();
        Box::new(move |reply| post.send(Reply::Listed(reply)))
    }

    /// Opens the Invite member dialog and makes an invitation at once: there is nothing to
    /// fill in, since the link is for whoever it is sent to.
    pub(crate) fn invite(&mut self) {
        self.inviting = true;
        self.made = None;
        self.error = None;
        self.make_error = None;
        self.creating = true;
        self.busy = true;
        let post = self.replies.1.clone();
        be_host_stack::create_invitation(Box::new(move |made| post.send(Reply::Made(made))));
    }

    pub(crate) fn close_invite(&mut self) {
        self.inviting = false;
        self.made = None;
        self.error = None;
    }

    pub(crate) fn show(&mut self) {
        self.listing = true;
        self.error = None;
        self.busy = true;
        be_host_stack::list_invitations(self.listed());
    }

    pub(crate) fn close(&mut self) {
        let inviting = (
            self.inviting,
            self.made.take(),
            self.creating,
            self.make_error.take(),
        );
        *self = Self::default();
        (self.inviting, self.made, self.creating, self.make_error) = inviting;
    }

    pub(crate) fn revoke(&mut self, link: Uuid) {
        self.busy = true;
        self.error = None;
        be_host_stack::revoke_invitation(link, self.listed());
    }

    fn replied(&mut self, reply: Reply) {
        self.busy = false;
        if matches!(reply, Reply::Made(_)) {
            self.creating = false;
        }
        match reply {
            Reply::Made(Ok(link)) => {
                self.made = Some(link);
                if self.listing {
                    self.busy = true;
                    be_host_stack::list_invitations(self.listed());
                }
            }
            Reply::Listed(Ok(rows)) => self.rows = rows,
            Reply::Made(Err(error)) => {
                self.make_error = Some(error.clone());
                self.error = Some(error);
            }
            Reply::Listed(Err(error)) => self.error = Some(error),
        }
    }
}

/// What a root guest is handed (`be3:root`'s `make-secret`; root/block_stack.rs).
#[cfg(not(target_os = "android"))]
impl Invitations {
    /// The link of the invitation `id` again, while it is one of the person's own and still
    /// open.
    pub(crate) fn link_of(&self, id: Uuid) -> Option<String> {
        self.rows
            .iter()
            .find(|invite| invite.id == id)
            .and_then(open_link)
    }

    /// How the invitation `invite` asked for stands: its link once made, or why it failed;
    /// none while it is being made.
    pub(crate) fn made(&self) -> Option<Result<String, String>> {
        if let Some(link) = &self.made {
            return Some(Ok(link.clone()));
        }
        match (self.creating, &self.make_error) {
            (true, _) => None,
            (false, Some(error)) => Some(Err(error.clone())),
            (false, None) => Some(Err("no invitation was made".to_owned())),
        }
    }
}

/// An invitation's link, for one of the person's own still open.
#[cfg(not(target_os = "android"))]
pub(crate) fn open_link(invite: &Invite) -> Option<String> {
    matches!(
        invite.state,
        be_block_protocol::InvitationState::Waiting | be_block_protocol::InvitationState::Opened
    )
    .then(|| invite.link.clone())
    .flatten()
}
