use be_block_keys::{ContactCard, InviteCode};
use uuid::Uuid;

use be_host_base::host::{Mailbox, Post};
use be_host_stack::invite_link::InviteLink;

enum Reply {
    Link(Result<String, String>),
    Opened(InviteCode, Result<ContactCard, String>),
    Accepted(InviteCode, Result<ContactCard, String>),
}

/// A contact link opened, which the person accepts or declines.
pub(crate) struct Offered {
    code: InviteCode,
    pub(crate) card: ContactCard,
}

/// The person's contacts as the block stack's state deals with them: the dialog open, a link
/// made or opened, what the server answered. The host shows them (`stack_views::contacts`).
pub(crate) struct Contacts {
    pub(crate) open: bool,
    pub(crate) link: Option<String>,
    pub(crate) offered: Option<Offered>,
    pub(crate) removing: Option<Uuid>,
    waiting: Option<String>,
    pub(crate) busy: bool,
    pub(crate) error: Option<String>,
    /// Whether a contact link is being made (`new_link`), until the server answers it, whatever
    /// else is being done.
    making_link: bool,
    /// Why making the last contact link failed, apart from what else failed.
    link_error: Option<String>,
    /// Who the person just connected with.
    pub(crate) connected: Option<ContactCard>,
    replies: (Mailbox, Post<Reply>),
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
            replies: crate::stack_desk().mailbox(|stack: &mut crate::StackState, reply| {
                // An invitation is a contact link that carries a share link with its code: the
                // share link opens as a pasted one does, once the contact is made.
                if let Some(code) = stack.contacts.replied(reply) {
                    stack.share_links.follow_invitation(code);
                }
            }),
        }
    }
}

impl Contacts {
    pub(crate) fn show(&mut self) {
        self.open = true;
        self.link = None;
        self.error = None;
        self.connected = None;
    }

    pub(crate) fn close(&mut self) {
        *self = Self {
            waiting: self.waiting.take(),
            making_link: self.making_link,
            link_error: self.link_error.take(),
            ..Self::default()
        };
    }

    pub(crate) fn new_link(&mut self) {
        let post = self.replies.1.clone();
        self.busy = true;
        self.error = None;
        self.link = None;
        self.making_link = true;
        self.link_error = None;
        be_host_stack::make_contact_link(None, move |made| {
            post.send(Reply::Link(made));
        });
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn open_from_address(&mut self, text: &str) {
        self.waiting = Some(text.to_owned());
    }

    pub(crate) fn paste(&mut self, text: &str, base: &str) {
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
        be_host_stack::open_contact_link(link.code, move |opened| {
            post.send(Reply::Opened(code, opened));
        });
    }

    pub(crate) fn accept(&mut self) {
        let Some(offered) = self.offered.take() else {
            return;
        };
        let post = self.replies.1.clone();
        let code = offered.code.clone();
        self.busy = true;
        be_host_stack::accept_contact_link(offered.code, move |accepted| {
            post.send(Reply::Accepted(code, accepted));
        });
    }

    pub(crate) fn decline(&mut self) {
        self.offered = None;
    }

    pub(crate) fn ask_remove(&mut self, account: Uuid) {
        self.removing = Some(account);
    }

    pub(crate) fn cancel_remove(&mut self) {
        self.removing = None;
    }

    pub(crate) fn confirm_remove(&mut self) {
        if let Some(account) = self.removing.take() {
            be_host_stack::remove_contact(account);
        }
    }

    /// Publishes the contacts, which the host stack changed.
    pub(crate) fn publish(&mut self) {
        let contacts: Vec<be_sdk_api::HostContact> = be_host_stack::contacts()
            .into_iter()
            .map(|contact| be_sdk_api::HostContact {
                account: contact.account.into_bytes(),
                display_name: contact.display_name,
                email: contact.email,
                verified: contact.public.is_some(),
            })
            .collect();
        be_host_base::watches::publish::<be_sdk_api::ContactsWatch>(&contacts);
    }

    /// Opens a link the page was opened with once the organization is ready; a local account,
    /// which has no server and so no contacts, refuses it.
    pub(crate) fn poll(&mut self, base: &str, ready: bool, local: bool) {
        if ready && let Some(text) = self.waiting.take() {
            match local {
                true => be_host_base::notices::refuse(be_host_core::NO_SERVER.to_owned()),
                false => self.paste(&text, base),
            }
        }
    }

    /// Takes a reply; answers the code of a contact link just accepted, whose share link, if
    /// it carries one, opens next.
    fn replied(&mut self, reply: Reply) -> Option<InviteCode> {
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
            Reply::Accepted(code, Ok(card)) => {
                self.connected = Some(card);
                return Some(code);
            }
            Reply::Opened(_, Err(error)) | Reply::Accepted(_, Err(error)) => {
                self.error = Some(error)
            }
        }
        None
    }
}

/// What a root guest is handed (`be3:root`'s `make-secret`; root/block_stack.rs).
#[cfg(not(target_os = "android"))]
impl Contacts {
    /// How the contact link `new_link` asked for stands: the link once made, or why it
    /// failed; none while it is being made.
    pub(crate) fn made(&self) -> Option<Result<String, String>> {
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
    pub(crate) fn forget_link(&mut self) {
        self.link = None;
    }
}
