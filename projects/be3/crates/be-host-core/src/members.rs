use be_block_protocol::{Member, OrganizationRole};
use be_host_base::host::{Mailbox, Post};
use uuid::Uuid;

type Reply = Result<be_host_stack::calls::MemberList, String>;

/// The organization's members as the block stack's state deals with them. The host shows them
/// (be-host's `stack_views::members`).
pub struct Members {
    pub open: bool,
    pub members: Vec<Member>,
    /// Members no record in the organization's log signed in: ones the server added on its own,
    /// since a person signs in as they accept an invitation.
    pub unsigned: Vec<Uuid>,
    pub removing: Option<Uuid>,
    pub busy: bool,
    pub error: Option<String>,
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
            replies: crate::desk().mailbox(|stack: &mut crate::StackState, reply| {
                stack.members.replied(reply);
            }),
        }
    }
}

impl Members {
    fn hear(&self, asked: impl be_host_stack::Request<Reply>) {
        let post = self.replies.1.clone();
        be_host_stack::spawn_request(async move { post.send(asked.await) });
    }

    pub fn show(&mut self) {
        self.open = true;
        self.error = None;
        self.busy = true;
        self.hear(be_host_stack::calls::list_members());
    }

    pub fn close(&mut self) {
        *self = Self::default();
    }

    pub fn set_role(&mut self, account: Uuid, role: OrganizationRole) {
        self.busy = true;
        self.error = None;
        self.hear(be_host_stack::calls::set_role(account, role));
    }

    pub fn ask_remove(&mut self, account: Uuid) {
        self.removing = Some(account);
    }

    pub fn cancel_remove(&mut self) {
        self.removing = None;
    }

    pub fn confirm_remove(&mut self) {
        if let Some(account) = self.removing.take() {
            self.busy = true;
            self.error = None;
            self.hear(be_host_stack::calls::remove_member(account));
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

/// What a root is shown of it (`be3:stack`'s `core-view`).
impl Members {
    /// The organization's self as a root shows them, `me` the person's own account:
    /// listed once `show` asked and the server answered.
    pub fn root_area(&self, me: Uuid) -> be_wasm_stack_api::MembersArea {
        be_wasm_stack_api::MembersArea {
            listed: self.open && !self.busy,
            members: self
                .members
                .iter()
                .map(|member| be_wasm_stack_api::MemberRow {
                    account: member.account,
                    name: named(member),
                    email: member.email.clone(),
                    role: match member.role {
                        OrganizationRole::Administrator => {
                            be_wasm_stack_api::MemberRole::Administrator
                        }
                        OrganizationRole::Editor => be_wasm_stack_api::MemberRole::Editor,
                        OrganizationRole::Guest => be_wasm_stack_api::MemberRole::Guest,
                    },
                    me: member.account == me,
                    agent: member.created_by.is_some(),
                    // An agent waits unsigned until its maker's next `tend` signs it in.
                    unsigned: member.created_by.is_none()
                        && self.unsigned.contains(&member.account),
                })
                .collect(),
            busy: self.busy,
            error: self.error.clone(),
        }
    }
}

/// Who a name names, as shown: their name, or their email where they gave none.
pub fn named(member: &Member) -> String {
    match member.display_name.trim().is_empty() {
        true => member.email.clone(),
        false => member.display_name.clone(),
    }
}
