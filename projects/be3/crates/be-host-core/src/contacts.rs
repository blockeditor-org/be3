use be_block_keys::{ContactCard, InviteCode};
use uuid::Uuid;

use be_host_base::host::{Mailbox, Post};
use be_host_stack::invite_link::InviteLink;

enum Reply {
    Link(Result<String, String>),
    Opened(InviteCode, Result<ContactCard, String>),
}

/// A contact link accepted.
struct Accepted(InviteCode, Result<ContactCard, String>);

/// A contact link opened, which the person accepts or declines.
pub struct Offered {
    code: InviteCode,
    pub card: ContactCard,
}

/// The person's contacts as the block stack's state deals with them: the dialog open, a link
/// made or opened, what the server answered. The host shows them (be-host's `stack_views::contacts`).
pub struct Contacts {
    pub open: bool,
    pub link: Option<String>,
    pub offered: Option<Offered>,
    pub removing: Option<Uuid>,
    waiting: Option<String>,
    pub busy: bool,
    pub error: Option<String>,
    /// Whether a contact link is being made (`new_link`), until the server answers it, whatever
    /// else is being done.
    making_link: bool,
    /// Why making the last contact link failed, apart from what else failed.
    link_error: Option<String>,
    /// Who the person just connected with.
    pub connected: Option<ContactCard>,
    replies: (Mailbox, Post<Reply>),
    /// Kept as the dialog closes: what the person accepted is theirs all the same.
    accepted: (Mailbox, Post<Accepted>),
}

impl Default for Contacts {
    fn default() -> Self {
        Self {
            open: false,
            link: None,
            offered: None,
            removing: None,
            waiting: None,
            busy: false,
            error: None,
            making_link: false,
            link_error: None,
            connected: None,
            replies: crate::desk().mailbox(|stack: &mut crate::StackState, reply| {
                stack.contacts.replied(reply);
            }),
            accepted: crate::desk().mailbox(|stack: &mut crate::StackState, accepted| {
                // An invitation is a contact link that carries a share link with its code: the
                // share link opens as a pasted one does, once the contact is made.
                if let Some(code) = stack.contacts.accepted(accepted) {
                    stack.share_links.follow_invitation(code);
                }
            }),
        }
    }
}

impl Contacts {
    pub fn show(&mut self) {
        self.open = true;
        self.link = None;
        self.error = None;
        self.connected = None;
    }

    pub fn close(&mut self) {
        let closed = std::mem::take(self);
        *self = Self {
            waiting: closed.waiting,
            making_link: closed.making_link,
            link_error: closed.link_error,
            accepted: closed.accepted,
            ..Self::default()
        };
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

    pub fn new_link(&mut self) {
        let post = self.replies.1.clone();
        self.busy = true;
        self.error = None;
        self.link = None;
        self.making_link = true;
        self.link_error = None;
        let made = be_host_stack::calls::make_contact_link(None);
        be_host_stack::spawn_request(async move { post.send(Reply::Link(made.await)) });
    }

    /// Holds the link the host was opened at (`StackState::open_address`) until the
    /// organization open is ready (`poll`).
    pub fn open_from_address(&mut self, text: &str) {
        self.waiting = Some(text.to_owned());
    }

    pub fn paste(&mut self, text: &str, base: &str) {
        self.open = true;
        self.connected = None;
        let Some(link) = InviteLink::parse_contact(text) else {
            self.error = Some(
                "That is not a contact link. Copy the whole link from the person who sent it."
                    .to_owned(),
            );
            return;
        };
        if !link.is_for(base) {
            self.error = Some(format!(
                "This contact link is for {}. Switch to an account on that server to use it.",
                link.server.unwrap_or_default()
            ));
            return;
        }
        let post = self.replies.1.clone();
        let code = link.code.clone();
        self.busy = true;
        self.error = None;
        let opened = be_host_stack::calls::open_contact_link(link.code);
        be_host_stack::spawn_request(async move { post.send(Reply::Opened(code, opened.await)) });
    }

    pub fn accept(&mut self) {
        let Some(offered) = self.offered.take() else {
            return;
        };
        let post = self.accepted.1.clone();
        let code = offered.code.clone();
        self.busy = true;
        let accepted = be_host_stack::calls::accept_contact_link(offered.code);
        be_host_stack::spawn_request(async move {
            post.send(Accepted(code, accepted.await));
        });
    }

    pub fn decline(&mut self) {
        self.offered = None;
    }

    pub fn ask_remove(&mut self, account: Uuid) {
        self.removing = Some(account);
    }

    pub fn cancel_remove(&mut self) {
        self.removing = None;
    }

    pub fn confirm_remove(&mut self) {
        if let Some(account) = self.removing.take() {
            let removed = be_host_stack::calls::remove_contact(account);
            // Told wherever the person is by then, as they may have closed the dialog.
            be_host_stack::spawn_request(async move {
                if let Err(why) = removed.await {
                    be_host_base::notices::refuse(format!(
                        "Removing that contact did not finish. {why}"
                    ));
                }
            });
        }
    }

    /// Publishes the contacts, which the host stack changed.
    pub fn publish(&mut self) {
        let contacts: Vec<be_sdk_api::HostContact> = be_host_stack::contacts()
            .into_iter()
            .map(|contact| be_sdk_api::HostContact {
                account: contact.account,
                display_name: contact.display_name,
                email: contact.email,
                verified: contact.record.is_some(),
            })
            .collect();
        be_host_base::watches::publish::<be_sdk_api::ContactsWatch>(&contacts);
    }

    /// Opens a link the page was opened with once the organization is ready; a local account,
    /// which has no server and so no contacts, refuses it.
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

    /// Takes what became of accepting a contact link; answers its code once accepted, whose share
    /// link, if it carries one, opens next.
    fn accepted(&mut self, Accepted(code, accepted): Accepted) -> Option<InviteCode> {
        if self.open {
            self.busy = false;
        }
        match accepted {
            Ok(card) => {
                self.connected = Some(card).filter(|_| self.open);
                return Some(code);
            }
            Err(error) if self.open => self.error = Some(error),
            Err(error) => be_host_base::notices::refuse(error),
        }
        None
    }

    fn replied(&mut self, reply: Reply) {
        self.busy = false;
        match reply {
            Reply::Link(Ok(link)) => {
                self.making_link = false;
                self.link = Some(link);
            }
            Reply::Link(Err(error)) => {
                self.making_link = false;
                self.link_error = Some(error.clone());
                self.error = Some(error);
            }
            Reply::Opened(code, Ok(card)) => self.offered = Some(Offered { code, card }),
            Reply::Opened(_, Err(error)) => self.error = Some(error),
        }
    }
}

/// What a root guest is handed (`be3:root`'s `make-secret`; be-host's root/own_stack/block_stack.rs, and the stack's instance).
impl Contacts {
    /// How the contact link `new_link` asked for stands: the link once made, or why it
    /// failed; none while it is being made.
    pub fn made(&self) -> Option<Result<String, String>> {
        if let Some(link) = &self.link {
            return Some(Ok(link.clone()));
        }
        match (self.making_link, &self.link_error) {
            (true, _) => None,
            (false, Some(error)) => Some(Err(error.clone())),
            (false, None) => Some(Err("no contact link was made".to_owned())),
        }
    }

    /// Lets go of the link made, which the root holds once handed it.
    pub fn forget_link(&mut self) {
        self.link = None;
    }
}

/// What a root is shown of it (`be3:stack`'s `core-view`).
impl Contacts {
    /// The person's self and the link opened as a root shows them, whether or not the
    /// host's own dialog is open.
    pub fn root_area(&self) -> be_wasm_stack_api::ContactsArea {
        let card = |card: &ContactCard| be_wasm_stack_api::ContactCard {
            name: named(&card.display_name, &card.email),
            email: card.email.clone(),
        };
        be_wasm_stack_api::ContactsArea {
            contacts: be_host_stack::contacts()
                .into_iter()
                .map(|contact| be_wasm_stack_api::ContactRow {
                    account: contact.account,
                    name: named(&contact.display_name, &contact.email),
                    email: contact.email,
                    verified: contact.record.is_some(),
                    mismatch: contact.mismatch.map(|mismatch| match mismatch {
                        be_block_client::contacts::Mismatch::Older => {
                            be_wasm_stack_api::ContactMismatch::Older
                        }
                        be_block_client::contacts::Mismatch::Unreadable => {
                            be_wasm_stack_api::ContactMismatch::Unreadable
                        }
                    }),
                })
                .collect(),
            offered: self.offered.as_ref().map(|offered| card(&offered.card)),
            connected: self.connected.as_ref().map(card),
            busy: self.busy,
            error: self.error.clone(),
        }
    }
}

/// Who a name names, as shown: their name, or their email where they gave none.
pub fn named(name: &str, email: &str) -> String {
    match name.trim().is_empty() {
        true => email.to_owned(),
        false => name.to_owned(),
    }
}
