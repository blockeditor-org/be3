//! Opening a share link someone sent (guides/blocks/keys.md, "Share links"): pasted, or from the
//! web build's address bar. The person is told what the link shares, in which organization, and
//! whether opening it makes them a guest there, before anything is opened.

use be_block_keys::InviteCode;
use be_host_base::host::{Mailbox, Post};
use be_host_stack::SharePreview;
use be_host_stack::invite_link::InviteLink;
use uuid::Uuid;

enum Reply {
    Previewed(InviteCode, Result<Option<SharePreview>, String>),
    /// The share link an invitation carries, read once its contact link made the contact.
    Invited(InviteCode, Result<Option<SharePreview>, String>),
    Opened(Result<SharePreview, String>),
}

/// A share link being opened, as the block stack's state deals with it. The host shows it
/// (`stack_views::share_links`).
pub(crate) struct ShareLinks {
    pub(crate) open: bool,
    pub(crate) offered: Option<(InviteCode, SharePreview)>,
    pub(crate) opened: Option<SharePreview>,
    /// The organization a link just opened is in, until the host looks whether it is the one
    /// open (`take_elsewhere`).
    landed: Option<Uuid>,
    /// A link from the address bar, opened once the account is ready.
    waiting: Option<String>,
    pub(crate) busy: bool,
    pub(crate) error: Option<String>,
    replies: (Mailbox, Post<Reply>),
}

impl Default for ShareLinks {
    fn default() -> Self {
        Self {
            open: false,
            offered: None,
            opened: None,
            landed: None,
            waiting: None,
            busy: false,
            error: None,
            replies: crate::stack_desk().mailbox(|stack: &mut crate::StackState, reply| {
                stack.share_links.replied(reply);
            }),
        }
    }
}

impl ShareLinks {
    pub(crate) fn show(&mut self) {
        self.open = true;
        self.offered = None;
        self.opened = None;
        self.error = None;
    }

    /// Closes the dialog, keeping a link from the address bar not yet opened, and the mailbox.
    pub(crate) fn close(&mut self) {
        self.open = false;
        self.offered = None;
        self.opened = None;
        self.landed = None;
        self.busy = false;
        self.error = None;
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn open_from_address(&mut self, text: &str) {
        self.waiting = Some(text.to_owned());
    }

    /// Opens a link the page was opened with once the organization is ready; a local account,
    /// which has no server and so no share links, refuses it.
    pub(crate) fn poll(&mut self, base: &str, ready: bool, local: bool) {
        if ready && let Some(text) = self.waiting.take() {
            match local {
                true => be_host_base::notices::refuse(be_host_core::NO_SERVER.to_owned()),
                false => self.paste(&text, base),
            }
        }
    }

    pub(crate) fn paste(&mut self, text: &str, base: &str) {
        self.open = true;
        self.opened = None;
        let Some(link) = InviteLink::parse_share(text) else {
            self.error = Some(
                "That is not a share link. Copy the whole link from the person who sent it."
                    .to_owned(),
            );
            return;
        };
        if !link.is_for(base) {
            self.error = Some(format!(
                "This share link is for {}. Switch to an account on that server to open it.",
                link.server.unwrap_or_default()
            ));
            return;
        }
        let post = self.replies.1.clone();
        let code = link.code.clone();
        self.busy = true;
        self.error = None;
        be_host_stack::preview_share_link(link.code, move |previewed| {
            post.send(Reply::Previewed(code, previewed));
        });
    }

    /// Reads the share link an invitation carries with its contact link's code
    /// (guides/blocks/keys.md, "An invitation"), once the contact is made, and offers it as
    /// a pasted one: a contact link that carries none shows nothing.
    pub(crate) fn follow_invitation(&mut self, code: InviteCode) {
        let post = self.replies.1.clone();
        let carried = code.clone();
        be_host_stack::preview_share_link(code, move |previewed| {
            post.send(Reply::Invited(carried, previewed));
        });
    }

    pub(crate) fn accept(&mut self) {
        let Some((code, shown)) = self.offered.take() else {
            return;
        };
        let post = self.replies.1.clone();
        self.busy = true;
        be_host_stack::open_share_link(code, (shown.block, shown.access), move |opened| {
            post.send(Reply::Opened(opened))
        });
    }

    pub(crate) fn decline(&mut self) {
        self.offered = None;
    }

    /// The organization a link just opened is in, when it is not the one open: the host opens
    /// that one, where the block is shared with this account.
    pub(crate) fn take_elsewhere(&mut self, current: Option<Uuid>) -> Option<Uuid> {
        self.landed.take().filter(|landed| Some(*landed) != current)
    }

    fn replied(&mut self, reply: Reply) {
        self.busy = false;
        match reply {
            Reply::Previewed(code, Ok(Some(preview))) => self.offered = Some((code, preview)),
            Reply::Previewed(_, Ok(None)) => {
                self.error = Some("That link does not exist, or was revoked.".to_owned());
            }
            Reply::Invited(code, Ok(Some(preview))) => {
                self.open = true;
                self.opened = None;
                self.error = None;
                self.offered = Some((code, preview));
            }
            Reply::Invited(_, Ok(None)) => {}
            Reply::Invited(_, Err(error)) => {
                self.open = true;
                self.error = Some(error);
            }
            Reply::Opened(Ok(opened)) => {
                self.landed = Some(opened.organization);
                self.opened = Some(opened);
            }
            Reply::Previewed(_, Err(error)) | Reply::Opened(Err(error)) => self.error = Some(error),
        }
    }
}
