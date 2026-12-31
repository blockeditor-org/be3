//! Opening a share link someone sent (projects/be3/guides/blocks/keys.md, "Share links"): pasted, or from the
//! web build's address bar. The person is told what the link shares, in which organization, and
//! whether opening it makes them a guest there, before anything is opened.

use be_block_keys::InviteCode;
use be_host_base::host::{Mailbox, Post};
use be_host_stack::calls::SharePreview;
use be_host_stack::invite_link::InviteLink;
use uuid::Uuid;

/// What a link the person opened shares.
struct Previewed(InviteCode, Result<Option<SharePreview>, String>);

enum Reply {
    /// The share link an invitation carries, read once its contact link made the contact.
    Invited(InviteCode, Result<Option<SharePreview>, String>),
    Opened(Result<SharePreview, String>),
}

/// A share link being opened, as the block stack's state deals with it. The host shows it
/// (be-host's `stack_views::share_links`).
pub struct ShareLinks {
    pub open: bool,
    pub offered: Option<(InviteCode, SharePreview)>,
    pub opened: Option<SharePreview>,
    /// The organization a link just opened is in, until the host looks whether it is the one
    /// open (`take_elsewhere`).
    landed: Option<Uuid>,
    /// A link from the address bar, opened once the account is ready.
    waiting: Option<String>,
    pub busy: bool,
    pub error: Option<String>,
    /// Dropped as the dialog closes or another link opens: a late answer greets no one.
    previews: (Mailbox, Post<Previewed>),
    /// Kept as the dialog closes: what was opened is the person's all the same.
    replies: (Mailbox, Post<Reply>),
}

fn previews() -> (Mailbox, Post<Previewed>) {
    crate::desk().mailbox(|stack: &mut crate::StackState, previewed| {
        stack.share_links.previewed(previewed);
    })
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
            previews: previews(),
            replies: crate::desk().mailbox(|stack: &mut crate::StackState, reply| {
                stack.share_links.replied(reply);
            }),
        }
    }
}

impl ShareLinks {
    pub fn show(&mut self) {
        self.open = true;
        self.offered = None;
        self.opened = None;
        self.error = None;
    }

    /// Closes the dialog. A link from the address bar not yet opened stays, and so do what an
    /// invitation shares and what was accepted, whose answers are on their way.
    pub fn close(&mut self) {
        self.open = false;
        self.offered = None;
        self.opened = None;
        self.busy = false;
        self.error = None;
        self.previews = previews();
    }

    /// Lets go of all that is the account's, as another opens: a link that waits stays.
    pub fn leave_account(&mut self) {
        *self = Self {
            waiting: self.waiting.take(),
            ..Self::default()
        };
    }

    /// Whether a link the host was opened at waits for the organization open (`poll`).
    pub fn link_waits(&self) -> bool {
        self.waiting.is_some()
    }

    /// Holds the link the host was opened at (`StackState::open_address`) until the
    /// organization open is ready (`poll`).
    pub fn open_from_address(&mut self, text: &str) {
        self.waiting = Some(text.to_owned());
    }

    /// Opens a link the page was opened with once the organization is ready; a local account,
    /// which has no server and so no share links, refuses it.
    pub fn poll(&mut self, base: &str, ready: bool, local: bool) {
        if ready && let Some(text) = self.waiting.take() {
            match local {
                true => {
                    be_host_base::notices::refuse(crate::NO_SERVER.to_owned());
                }
                false => self.paste(&text, base),
            }
        }
    }

    pub fn paste(&mut self, text: &str, base: &str) {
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
        self.previews = previews();
        let post = self.previews.1.clone();
        let code = link.code.clone();
        self.busy = true;
        self.error = None;
        let previewed = be_host_stack::calls::preview_share_link(link.code);
        be_host_stack::spawn_request(async move {
            post.send(Previewed(code, previewed.await));
        });
    }

    /// Reads the share link an invitation carries with its contact link's code
    /// (projects/be3/guides/blocks/keys.md, "An invitation"), once the contact is made, and offers it as
    /// a pasted one: a contact link that carries none shows nothing.
    pub fn follow_invitation(&mut self, code: InviteCode) {
        let post = self.replies.1.clone();
        let carried = code.clone();
        let previewed = be_host_stack::calls::preview_share_link(code);
        be_host_stack::spawn_request(async move {
            post.send(Reply::Invited(carried, previewed.await));
        });
    }

    pub fn accept(&mut self) {
        let Some((code, shown)) = self.offered.take() else {
            return;
        };
        let post = self.replies.1.clone();
        self.busy = true;
        let opened = be_host_stack::calls::open_share_link(code, (shown.block, shown.access));
        be_host_stack::spawn_request(async move { post.send(Reply::Opened(opened.await)) });
    }

    pub fn decline(&mut self) {
        self.offered = None;
    }

    /// The organization a link just opened is in, when it is not the one open: the host opens
    /// that one, where the block is shared with this account.
    pub fn take_elsewhere(&mut self, current: Option<Uuid>) -> Option<Uuid> {
        self.landed.take().filter(|landed| Some(*landed) != current)
    }

    fn previewed(&mut self, Previewed(code, preview): Previewed) {
        self.busy = false;
        match preview {
            Ok(Some(preview)) => self.offered = Some((code, preview)),
            Ok(None) => {
                self.error = Some("That link does not exist, or was revoked.".to_owned());
            }
            Err(error) => self.error = Some(error),
        }
    }

    fn replied(&mut self, reply: Reply) {
        match reply {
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
            Reply::Opened(opened) => {
                if self.open {
                    self.busy = false;
                }
                match opened {
                    Ok(opened) => {
                        self.landed = Some(opened.organization);
                        self.opened = Some(opened).filter(|_| self.open);
                    }
                    Err(error) if self.open => self.error = Some(error),
                    Err(error) => be_host_base::notices::refuse(error),
                }
            }
        }
    }
}

/// What a root is shown of it (`be3:stack`'s `core-view`).
impl ShareLinks {
    /// The share link opened as a root shows it, whether or not the host's own dialog is open:
    /// the block's name as its maker gave it, which the root shows as plain text alone.
    pub fn root_area(&self) -> be_wasm_stack_api::ShareLinksArea {
        let preview = |preview: &SharePreview| be_wasm_stack_api::SharePreview {
            name: preview.name.clone(),
            organization: preview.organization_name.clone(),
            access: match preview.access {
                be_block_graph::Access::Edit => be_wasm_stack_api::ShareAccess::Edit,
                be_block_graph::Access::Join => be_wasm_stack_api::ShareAccess::Join,
                _ => be_wasm_stack_api::ShareAccess::View,
            },
            guest: preview.guest,
        };
        be_wasm_stack_api::ShareLinksArea {
            offered: self.offered.as_ref().map(|(_, offered)| preview(offered)),
            opened: self.opened.as_ref().map(preview),
            busy: self.busy,
            error: self.error.clone(),
        }
    }
}

#[cfg(test)]
mod tests;
