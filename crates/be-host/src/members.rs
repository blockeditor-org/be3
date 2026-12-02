use be_block_protocol::{Member, OrganizationRole};
use be_host_base::host::{Mailbox, Post};
use uuid::Uuid;

type Reply = Result<be_host_stack::MemberList, String>;

/// The organization's members as the block stack's state deals with them. The host shows them
/// (`stack_views::members`).
pub(crate) struct Members {
    pub(crate) open: bool,
    pub(crate) members: Vec<Member>,
    /// Members no record in the organization's log signed in: ones the server added on its own,
    /// since a person signs in as they accept an invitation.
    pub(crate) unsigned: Vec<Uuid>,
    pub(crate) removing: Option<Uuid>,
    pub(crate) busy: bool,
    pub(crate) error: Option<String>,
    replies: (Mailbox, Post<Reply>),
}

impl Default for Members {
    fn default() -> Self {
        Self {
            open: false,
            members: Vec::new(),
            unsigned: Vec::new(),
            removing: None,
            busy: false,
            error: None,
            replies: crate::stack_desk().mailbox(|stack: &mut crate::StackState, reply| {
                stack.members.replied(reply);
            }),
        }
    }
}

impl Members {
    fn answer(&self) -> Box<dyn FnOnce(Reply) + Send> {
        let post = self.replies.1.clone();
        Box::new(move |reply| post.send(reply))
    }

    pub(crate) fn show(&mut self) {
        self.open = true;
        self.error = None;
        self.busy = true;
        be_host_stack::list_members(self.answer());
    }

    pub(crate) fn close(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn set_role(&mut self, account: Uuid, role: OrganizationRole) {
        self.busy = true;
        self.error = None;
        be_host_stack::set_role(account, role, self.answer());
    }

    pub(crate) fn ask_remove(&mut self, account: Uuid) {
        self.removing = Some(account);
    }

    pub(crate) fn cancel_remove(&mut self) {
        self.removing = None;
    }

    pub(crate) fn confirm_remove(&mut self) {
        if let Some(account) = self.removing.take() {
            self.busy = true;
            self.error = None;
            be_host_stack::remove_member(account, self.answer());
        }
    }

    fn replied(&mut self, reply: Reply) {
        self.busy = false;
        match reply {
            Ok(listed) => {
                self.members = listed.members;
                self.unsigned = listed.unsigned;
            }
            Err(error) => self.error = Some(error),
        }
    }
}
