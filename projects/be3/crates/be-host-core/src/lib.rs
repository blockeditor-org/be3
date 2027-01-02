//! The block stack as the person deals with it, apart from how a host shows it
//! (projects/be3/plans/host_as_platform_adapter.md, The block stack): their accounts, organizations, keys and what they
//! share. It has no beui of its own, so the block stack's instance links it as be-host does
//! (built as the instance's wasm it has no wgpu or V8 either); a root guest's `core-view` shows
//! it.

use std::collections::HashMap;

use be_block_protocol::{Organization, OrganizationRole};
use be_host_base::host;
use be_host_base::host_state::HostStateError;
use be_host_stack::accounts::{self, AccountError, Session};
use be_host_stack::accounts::{AccountStore, Request, SavedAccount, ServerLocation, SigningIn};
use be_host_stack::invite_link::InviteLink;
use be_host_stack::keys;
use be_wasm_stack_api::ServerError;
use uuid::Uuid;

mod attach;
pub mod contacts;
pub mod core_command;
pub mod core_view;
mod detach;
pub mod device_settings;
pub mod held_settings;
pub mod instance;
pub mod invitations;
pub mod members;
pub mod remap;
pub mod root_settings;
pub mod secrets;
pub mod share_link;
pub mod workspaces;

/// What a local account says when asked for contacts or a share link, which need a server.
pub const NO_SERVER: &str = "This account is kept on this device only, so it has no contacts and opens no share links. \
     Attach it to an account first, from the menu.";

/// An account to add at a server, with the gateway token its address may need.
#[derive(Clone)]
pub struct AccountForm {
    pub url: String,
    pub authorization: String,
}

/// Leaves out the authorization, so no log ever holds it.
impl std::fmt::Debug for AccountForm {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AccountForm")
            .field("url", &self.url)
            .field("authorization", &"..")
            .finish()
    }
}

/// What the block stack's state asks of the host.
pub enum StackEvent {
    /// An organization opened: what the host held for the one open before goes.
    OrganizationOpened,
    /// Another account is signed in to: what the host held for the one before goes.
    AccountSwitched,
    /// Signing in goes on at this page in the person's browser, which the host opens.
    SignInPage(String),
    /// An account at `server` is forgotten, signed in with `token`: the host signs it
    /// out there, through the device's push registration where it has one. `last` is whether no
    /// other account there is kept, so its gateway's token goes once it is
    /// (`AccountStore::signed_out`). `push_address` is the endpoint this device registered, as
    /// it was before the account went (`AccountStore::push_endpoint`), which the server forgets
    /// for the account.
    SignedOut {
        server: ServerLocation,
        token: String,
        last: bool,
        push_address: Option<String>,
    },
    /// What a local account was given goes: it was never listed, as detaching was given up.
    GivenUp(Uuid),
}

/// The block stack as the person deals with it, which a host keeps.
pub struct StackState {
    /// What it asked of the host that the host has not done yet.
    pub events: Vec<StackEvent>,
    /// The name its host gives this device ("Desktop", "Phone", or "Browser" on the web), which
    /// its session and a pairing request it sends another device take.
    pub device_name: String,
    /// The organizations each saved account last listed.
    pub workspaces: workspaces::WorkspaceCache,
    pub dev_workspace: bool,
    /// The token the dev workspace was handed to sign in with, as an unattended device is: the
    /// phrase of an account signed in with it is saved without being shown to anyone.
    dev_token: Option<String>,
    pub resumed: bool,
    /// Whether it runs without a UI, leaving the clean mark as it is (`open`).
    background: bool,
    /// Whether the account store marks this run clean (`keep_clean_mark`), as last written:
    /// none while no account is active.
    marked_clean: Option<bool>,
    /// How many runs in a row ended mid-work with this account open, were this one to.
    unclean_runs: u32,
    /// The device's accounts, kept apart from the host's own state (`accounts.sqlite3`).
    pub store: AccountStore,
    /// The accounts this device keeps, adding one, and why that last failed: what the block
    /// stack's instance keeps too (be-host-stack's `accounts::Book`).
    pub book: accounts::Book,
    pub signed_in: bool,
    /// Whether what the account just opened holds is still asked, and one organization of it opens
    /// by itself (`open_any_organization`).
    arriving: Arriving,
    /// The local account being attached to the one open, or to the one the person chooses.
    attaching: Option<attach::Attaching>,
    finishing: attach::Finishing,
    /// Files being moved from another account of this device to the one open.
    moving: attach::Moving,
    /// The account open, while it is being detached from its server.
    detaching: Option<detach::Detaching>,
    /// Why the link the person pasted before there was an account opens nothing.
    pub link_error: Option<String>,
    /// How many links were opened, by which one that waits is told from another.
    links_opened: u64,
    pub organization: Option<Organization>,
    pub organizations: Vec<Organization>,
    pub joining: Option<Joining>,
    pub organizations_loaded: bool,
    pub organizations_load_failed: bool,
    pub organizations_cached: bool,
    pub pending_organization_request: Option<host::Mailbox>,
    pub organization_created: u64,
    pub organization_error: Option<ServerError>,

    pub reauth: Option<ReauthState>,
    /// How many of the gateway's refusals of the block stack that runs the person answered
    /// (`Status::gateway_refusals`).
    gateway_answered: u64,
    /// Whether they went on without the server, so none to come is asked about until they try again.
    gateway_aside: bool,
    /// Whether the token the gateway refuses is one the person gave in answer.
    gateway_given: bool,
    pub removing_account: Option<Account>,
    pub invitations: invitations::Invitations,
    pub agents_open: bool,
    pub agents: Vec<be_block_protocol::Agent>,
    /// The agent just made, by its account, with the credentials shown once.
    pub agent_created: Option<(Uuid, accounts::AgentCredentials)>,
    pub contacts: contacts::Contacts,
    pub share_links: share_link::ShareLinks,
    pub members: members::Members,
    pub scheduled_organization_list: bool,
    pub server_url: String,
    pub account: Account,
    pub leaving: Option<Uuid>,
    /// The answer to leaving `leaving`, while it is on its way, and why it was refused (offline,
    /// it needs the server), which the leave dialog shows.
    pub leave_answers: Option<host::Mailbox>,
    pub leave_refused: Option<String>,
    /// Answers to approving pairing requests, and the refusals the pairing dialog shows, by
    /// request.
    pub pairing_answers: HashMap<u64, host::Mailbox>,
    pub pairing_refused: HashMap<u64, String>,
    pub keys: keys::KeyState,
    pub identity: Option<[u8; 32]>,
    /// This device's id among its account's devices.
    pub client: Uuid,
    /// The account's settings at the root of the organization open: its sessions, device
    /// profiles and files.
    pub root_settings: root_settings::RootSettings,
    /// Whether the person is choosing which session of the organization to open.
    pub choosing_session: bool,
    /// The device profile just set up for this device, until the host shows it.
    pub set_up_profile: Option<Uuid>,
    /// The block of the session this device shows, while the organization's blocks are open
    /// and the stack lists it (`ensure_session`, kept by whoever runs the stack each frame).
    pub showing: Option<Uuid>,
    /// The session it shows once the stack lists its block, while it waits for one.
    pub awaited: Option<Uuid>,
    /// Whether the block stack was connected to its server at the last `serve_open`, which
    /// lists the organizations again once it connects.
    connected: bool,
    /// The organization a share link opened elsewhere, opened once the organizations listed
    /// again name it.
    opening_after_link: Option<Uuid>,
}

pub type Account = SavedAccount;

/// Where the block stack's state's letters are delivered: its requests' answers and the
/// replies it waits on, apart from the host's, so its code names nothing of the host.
pub fn desk() -> host::Desk<StackState> {
    thread_local! {
        static STACK_DESK: host::Desk<StackState> = host::Desk::default();
    }
    STACK_DESK.with(|desk| *desk)
}

/// Spawns `work`, whose answer the block stack's state takes as `answered`.
pub fn request<T: Send + 'static>(
    work: impl be_host_stack::Request<T>,
    answered: impl Fn(&mut StackState, T) + 'static,
) -> host::Mailbox {
    let (mailbox, post) = desk().mailbox(answered);
    be_host_stack::spawn_request(async move { post.send(work.await) });
    mailbox
}

/// How an account opens, until an organization of it does or the person is to choose one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Arriving {
    /// The person chooses.
    #[default]
    No,
    /// The only organization opens.
    Account,
    /// One that was given its recovery phrase here: its own organization opens.
    NewAccount,
}

pub struct Joining {
    pub link: InviteLink,
    /// The link as it was opened, for a later run to open again.
    pub text: String,
    /// Read before signing in: whose invitation it is, into what, and where it stands.
    pub preview: Option<accounts::InvitationPreview>,
    /// Read by the account signed in, which may accept it.
    pub invitation: Option<accounts::Invited>,
    /// Why the account signed in can't take it (already a member, say).
    pub refused: Option<String>,
    /// Its preview's answer, while it is on its way.
    pub previewing: Option<host::Mailbox>,
    /// Why it could not be read before there was an account.
    pub unread: Option<AccountError>,
}

pub enum OrganizationOperation {
    Load,
    Create(String),
    LookUp(be_block_keys::InviteCode),
    Join(be_block_keys::InviteCode),
    ListAgents,
    CreateAgent(String),
    RemoveAgent(Uuid),
}

pub enum OrganizationResult {
    /// The organizations listed, the account's keys, and the server and account they were
    /// listed for, under which they are cached (`workspaces::WorkspaceCache`).
    Loaded(Vec<Organization>, accounts::Keys, (String, Uuid)),
    /// Those kept, for a server that did not list them, and why it did not.
    Cached(Vec<Organization>, AccountError),
    Created(Organization),
    Invitation(accounts::Invited),
    Joined(Uuid),
    Agents(
        Option<Vec<be_block_protocol::Agent>>,
        Option<(Uuid, accounts::AgentCredentials)>,
    ),
}

pub type OrganizationRequestError = AccountError;

pub struct ReauthState {
    pub account: Account,
    pub error: Option<ServerError>,
    /// Whether only the gateway's token is refused, and the account's sign-in stands.
    pub gateway: bool,
}

/// How many runs in a row that ended mid-work with an account open keep the next from opening it.
const UNCLEAN_ENDS: u32 = 2;

impl StackState {
    /// The block stack's state over the accounts `store` keeps: signed in to the account it
    /// last had open, if any, with nothing listed or asked yet.
    ///
    /// `UNCLEAN_ENDS` runs in a row that ended mid-work with the account open (`keep_clean_mark`),
    /// whatever ended them (a panic, a kill, the power lost), start on the account list, as
    /// opening the account may be what ends them. One alone opens it again: the system ends an
    /// app as it likes. The account it opens is marked running until this run settles.
    ///
    /// A run without a UI (`background`: one for a push), which its host or the system may end at
    /// any moment, neither goes by that mark nor changes it: it says nothing of the last run
    /// with one.
    pub fn open(store: AccountStore, background: bool) -> Result<Self, HostStateError> {
        let accounts = store.accounts()?;
        let mut ends = store.unclean_ends()?;
        if !background && ends >= UNCLEAN_ENDS {
            ends = 0;
            store.clear_active_account()?;
        }
        let active = store.active_account()?;
        if !background && active.is_some() {
            store.mark_running(ends + 1)?;
        }
        let account = active
            .and_then(|(server, id)| {
                accounts
                    .iter()
                    .find(|account| account.server.key() == server && account.id == id)
            })
            .cloned();
        let signed_in = account.is_some();
        let client = store.client_id()?;
        let identity = match &account {
            Some(account) => store.identity(account)?,
            None => None,
        };
        store.authorize_gateways();
        let account = account.unwrap_or_else(|| Account {
            server: ServerLocation::Local,
            id: Uuid::nil(),
            email: String::new(),
            name: String::new(),
            token: String::new(),
            last_organization_id: None,
        });
        let mut stack = Self {
            events: Vec::new(),
            device_name: be_block::DeviceClass::Desktop.name().to_owned(),
            resumed: false,
            background,
            marked_clean: signed_in.then_some(false),
            unclean_runs: ends + 1,
            dev_workspace: false,
            dev_token: None,
            workspaces: workspaces::WorkspaceCache::default(),
            store,
            book: accounts::Book::new(accounts),
            signed_in,
            arriving: match signed_in {
                true => Arriving::Account,
                false => Arriving::No,
            },
            attaching: None,
            finishing: attach::Finishing::default(),
            moving: attach::Moving::default(),
            detaching: None,
            link_error: None,
            links_opened: 0,
            organization: None,
            organizations: Vec::new(),
            joining: None,
            organizations_loaded: false,
            organizations_load_failed: false,
            organizations_cached: false,
            pending_organization_request: None,
            organization_created: 0,
            organization_error: None,
            reauth: None,
            gateway_answered: 0,
            gateway_aside: false,
            gateway_given: false,
            removing_account: None,
            invitations: invitations::Invitations::default(),
            agents_open: false,
            agents: Vec::new(),
            agent_created: None,
            contacts: contacts::Contacts::default(),
            share_links: share_link::ShareLinks::default(),
            members: members::Members::default(),
            scheduled_organization_list: false,
            server_url: account.server.url(),
            account,
            leaving: None,
            leave_answers: None,
            leave_refused: None,
            pairing_answers: HashMap::new(),
            pairing_refused: HashMap::new(),
            keys: keys::KeyState::default(),
            identity,
            client,
            root_settings: root_settings::RootSettings::new(be_sdk_manifest::WORKSPACE_EDITOR),
            choosing_session: false,
            set_up_profile: None,
            showing: None,
            awaited: None,
            connected: false,
            opening_after_link: None,
        };
        stack.resume_attaching();
        stack.finish_detached();
        if stack.signed_in {
            stack.resume_detaching(&stack.account.clone());
        }
        Ok(stack)
    }

    /// Opens the organization `id` once listed, choosing its session.
    pub fn choose_session_of(&mut self, id: Uuid) {
        if self.open_listed(id) {
            self.choosing_session = true;
        }
    }

    /// Opens `session`, the session of the organization open the person chose, on this device.
    pub fn open_session(&mut self, session: Uuid) {
        self.root_settings.use_session(self.client, session);
        self.choosing_session = false;
    }

    /// Opens a new session of the organization open, shown in `editor`, on this device.
    pub fn open_new_session(&mut self, editor: Uuid) {
        self.say_guest();
        self.root_settings.new_session(self.client, editor);
        self.choosing_session = false;
    }

    /// Uses the device profile `profile` on this device.
    pub fn use_profile(&mut self, profile: Uuid) {
        self.root_settings.use_profile(self.client, profile);
    }

    /// Makes a device profile, for this device.
    pub fn new_profile(&mut self) {
        self.say_guest();
        self.root_settings.new_profile(self.client);
    }

    /// The account's settings at the root of the organization open, made where they are not
    /// yet, as a guest's (its own, owner-only) when the account is one: none until the root is
    /// read.
    pub fn ensure_settings(&mut self) -> Option<Uuid> {
        self.say_guest();
        self.root_settings.ensure()
    }

    /// Tells the stack whether the account is a guest of the organization open, which the
    /// settings it makes at the root read (`RootSettings::create`): said before each that makes
    /// any, so none uses what was said for an organization open before.
    fn say_guest(&self) {
        be_host_stack::set_guest(self.role() == be_sdk_api::AccountRole::Guest);
    }

    /// The session this device shows of the organization open, made with the account's files
    /// and a device profile of `class` first where they are not yet: none until the settings
    /// at the root are read, each named `name`, as the host names the device.
    /// A profile it set up is kept for the host to show (`set_up_profile`).
    pub fn ensure_session(&mut self, class: be_block::DeviceClass, name: &str) -> Option<Uuid> {
        let settings = self.ensure_settings();
        self.root_settings.ensure_my_files();
        self.root_settings.ensure_unfiled();
        settings?;
        self.root_settings.ensure_pages();
        self.root_settings
            .ensure_profile(self.client, class, name)?;
        if let Some(profile) = self.root_settings.take_set_up() {
            self.set_up_profile = Some(profile);
        }
        self.root_settings.ensure_session(self.client, name)
    }

    /// Makes an invitation to the organization open, which the Invite member dialog shows.
    pub fn invite_member(&mut self) {
        if self.organization.is_some() {
            self.invitations.invite();
        }
    }

    /// Makes an agent called `name` in the organization open (projects/be3/guides/blocks/keys.md).
    pub fn create_agent(&mut self, name: String) {
        if self.organization.is_some() && !name.trim().is_empty() {
            self.begin_organization_request(OrganizationOperation::CreateAgent(name));
        }
    }

    /// Removes the agent `account` from the organization open.
    pub fn remove_agent(&mut self, account: Uuid) {
        if self.organization.is_some() {
            self.begin_organization_request(OrganizationOperation::RemoveAgent(account));
        }
    }

    /// Asks the server for a code that pairs another device with this account.
    pub fn start_pairing(&mut self) {
        self.keys.start_pairing(
            self.server_url.clone(),
            self.account.token.clone(),
            self.account.id,
            self.device_name.clone(),
            Self::paired(),
        );
    }

    /// Makes the account `name` on this device alone and signs in to it.
    pub fn add_local_account(&mut self, name: String) {
        if let Some(saved) = self.book.add_local(&self.store, name) {
            self.server_url = String::new();
            self.switch_account(saved);
        }
    }

    /// Signs in at the form's server with `token` when given, and through the browser otherwise; to
    /// the account under the key `again` when it is one signed in to again.
    pub fn begin_account_request(
        &mut self,
        form: AccountForm,
        token: Option<String>,
        again: Option<String>,
    ) {
        self.book.sign_in(
            &form.url,
            Some(form.authorization),
            token,
            again,
            desk().mailbox(StackState::account_answered),
        );
    }

    pub fn account_answered(&mut self, event: accounts::LoginEvent) {
        let link = self.waiting_text();
        let (result, request) = match self.book.answered(&self.store, event, link) {
            Some(accounts::Answered::Browser(browser)) => {
                self.events
                    .push(StackEvent::SignInPage(browser.url.clone()));
                return;
            }
            Some(accounts::Answered::Finished(result, request)) => (result, request),
            None => return,
        };
        if request.again.is_some() && request.again == self.reauth_key() {
            self.finish_reauth_request(result, &request);
            return;
        }
        match result {
            Ok(session) => {
                if let Some(saved) = self.book.keep(&self.store, session, &request) {
                    self.server_url = request.url;
                    self.switch_account(saved);
                }
            }
            Err(error) => {
                let failed = error.signing_in_at(&request.url);
                self.book.sign_in_ended(&self.store, Some(failed));
            }
        }
    }

    /// Goes on with the sign-in the last run left in flight (`Book::resume`), and with the link
    /// that waits for its account unless this run was opened at another.
    pub fn resume_sign_in(&mut self) {
        let answers = desk().mailbox(StackState::account_answered);
        if let Some(link) = self.book.resume(&self.store, answers)
            && !self.signed_in
            && self.waiting_text().is_none()
        {
            self.open_link(&link);
        }
    }

    /// The key of the account to sign in to again, if one is.
    fn reauth_key(&self) -> Option<String> {
        self.reauth
            .as_ref()
            .map(|reauth| accounts::account_key(&reauth.account))
    }

    /// Whether the sign-in in flight is to the account to sign in to again.
    fn signing_in_again(&self) -> bool {
        let again = self.book.signing_in().and_then(SigningIn::again);
        again.is_some() && again == self.reauth_key().as_deref()
    }

    pub fn begin_reauth_request(&mut self) {
        let Some(reauth) = &self.reauth else {
            return;
        };
        let account = reauth.account.clone();
        let again = Some(accounts::account_key(&account));
        if self.book.signing_in().is_some() {
            return;
        }
        let ServerLocation::Remote(url) = account.server else {
            self.reauth.as_mut().unwrap().error = Some(ServerError::said(
                "This local account is no longer available. Create a new local account.",
            ));
            return;
        };
        self.begin_account_request(
            AccountForm {
                url,
                authorization: String::new(),
            },
            None,
            again,
        );
    }

    /// Takes in what the server `request` asked answered the account to sign in to again.
    fn finish_reauth_request(&mut self, result: Result<Session, AccountError>, request: &Request) {
        let Some(mut reauth) = self.reauth.take() else {
            return;
        };
        match result {
            Ok(session) => {
                if session.account != reauth.account.id {
                    self.book.sign_in_ended(&self.store, None);
                    request.let_go();
                    reauth.error = Some(ServerError::said(
                        "Sign in to the same account to restore this session.",
                    ));
                    self.reauth = Some(reauth);
                    return;
                }
                let mut updated = reauth.account.clone();
                updated.id = session.account;
                updated.email = session.email;
                updated.name = session.display_name;
                updated.token = session.token;
                if let Err(error) = self.store.save_signed_in(&updated, None) {
                    request.let_go();
                    self.book.sign_in_ended(&self.store, None);
                    reauth.error = Some(ServerError::said(accounts::not_kept(&error)));
                    self.reauth = Some(reauth);
                    return;
                }
                self.book.update(&updated);
                if self.account.server == updated.server && self.account.id == updated.id {
                    self.account.token = updated.token;
                }
                self.organization_error = None;
                self.organizations_loaded = false;
                self.organizations_load_failed = false;
                self.begin_organization_request(OrganizationOperation::Load);
            }
            Err(error) => {
                self.book.sign_in_ended(&self.store, None);
                reauth.error = Some(error.of(&request.url));
                self.reauth = Some(reauth);
            }
        }
    }

    /// Whether the gateway refused this device since the person last answered that.
    fn gateway_refused(&self, status: &be_host_stack::Status) -> bool {
        !self.gateway_aside && status.gateway_refusals > self.gateway_answered
    }

    /// The block stack connected, so the gateway takes the token this device holds: a refusal of an
    /// earlier one heard late asks for none.
    pub fn gateway_passed(&mut self) {
        self.reauth.take_if(|reauth| reauth.gateway);
        self.gateway_answered = be_host_stack::status().gateway_refusals;
        self.gateway_given = false;
    }

    /// Stops the block stack. The next counts the refusals it hears anew.
    pub fn stop(&mut self) {
        be_host_stack::stop();
        self.gateway_answered = 0;
    }

    /// The person has the server tried again: a gateway that refuses then is asked about, as
    /// before they went on without the server.
    pub fn try_again(&mut self) {
        self.gateway_answered = be_host_stack::status().gateway_refusals;
        self.gateway_aside = false;
        be_host_stack::try_again();
    }

    /// Asks the server whose gateway refused this device again with `token`, which the device keeps
    /// in place of any it held for it; without one goes on without the server.
    pub fn authorize_gateway(&mut self, token: Option<String>) {
        let Some(mut reauth) = self.reauth.take_if(|reauth| reauth.gateway) else {
            return;
        };
        let token = token.unwrap_or_default();
        let token = token.trim();
        if token.is_empty() {
            self.gateway_aside = true;
            return;
        }
        if let Err(error) = self.store.set_gateway(&reauth.account.server, token) {
            reauth.error = Some(ServerError::said(accounts::not_kept(&error)));
            self.reauth = Some(reauth);
            return;
        }
        self.gateway_answered = be_host_stack::status().gateway_refusals;
        self.gateway_given = true;
        self.store.authorize_gateways();
        self.reload_organizations();
        be_host_stack::retry_now();
    }

    /// The one of `listed` that the account open goes on in: the last one open, or its own, where
    /// the files of a local account are added and that alone is detached.
    fn goes_on_in(&self, listed: &[Organization]) -> Option<Organization> {
        let own = self.attaching.is_some() || self.detaching.is_some();
        let goes_on = |organization: &&Organization| match own {
            true => organization.kind == be_block_protocol::OrganizationKind::Personal,
            false => Some(organization.id) == self.account.last_organization_id,
        };
        listed.iter().find(goes_on).cloned()
    }

    pub fn resume_organization(&mut self) {
        if !self.signed_in || self.identity.is_none() || self.organization.is_some() {
            return;
        }
        let kept = (self.workspaces).workspaces(&self.server_url, self.account.id);
        if let Some(organization) = self.goes_on_in(&kept) {
            self.open_organization(organization);
            self.resumed = true;
            // The dev workspace asked for an organization to open, and one has: an account
            // added later opens on its organizations, as on a host started without it.
            self.dev_workspace = false;
        }
    }

    pub fn refresh_open_organization(&mut self) -> bool {
        if !std::mem::take(&mut self.resumed) {
            return false;
        }
        let Some(open) = self.organization.clone() else {
            return false;
        };
        match self
            .organizations
            .iter()
            .find(|organization| organization.id == open.id)
            .cloned()
        {
            Some(listed) if listed == open => {}
            Some(listed) => {
                self.organization = Some(listed);
            }
            None => {
                self.choose_organization_of(self.account.clone());
            }
        }
        true
    }

    /// Opens an organization the person need not choose: the first in the dev workspace, and
    /// otherwise the only one of an account just opened, or a new account's own.
    pub fn open_any_organization(&mut self) {
        let dev_workspace = std::mem::take(&mut self.dev_workspace);
        let arriving = std::mem::take(&mut self.arriving);
        if self.organization.is_some() {
            return;
        }
        let own = |organization: &&Organization| {
            organization.kind == be_block_protocol::OrganizationKind::Personal
        };
        let opens = match (dev_workspace, arriving, &*self.organizations) {
            (true, _, listed) => listed.first(),
            (false, Arriving::Account | Arriving::NewAccount, [only]) => Some(only),
            (false, Arriving::NewAccount, listed) => listed.iter().find(own),
            (false, Arriving::No | Arriving::Account, _) => None,
        };
        if let Some(organization) = opens.cloned() {
            self.open_organization(organization);
        }
    }

    /// Whether the account signed in is given its recovery phrase with nobody shown it: one that is
    /// unattended, or a local one, whose key sits in plaintext beside its database, so that there
    /// is nothing to lose.
    fn phrase_unseen(&self) -> bool {
        self.account.server == ServerLocation::Local
            || self.dev_token.as_ref() == Some(&self.account.token)
    }

    pub fn begin_organization_request(&mut self, operation: OrganizationOperation) {
        if self.pending_organization_request.is_some() {
            return;
        }
        let url = self.server_url.clone();
        let token = self.account.token.clone();
        let me = self.me();
        let account = self.account.id;
        let cached = self.workspaces.workspaces(&url, account);
        // A local account's one organization, and its key, are on this device: nothing to ask.
        let local = (self.account.server == ServerLocation::Local).then(|| {
            let keys = accounts::Keys {
                account,
                recovery: self.identity.map(|identity| {
                    be_block_keys::RecoverySecret::from_bytes(identity)
                        .identity()
                        .public
                }),
                sealed: Vec::new(),
                logs: Vec::new(),
            };
            let organization = Organization {
                id: account,
                name: "Personal".to_owned(),
                kind: be_block_protocol::OrganizationKind::Personal,
                role: OrganizationRole::Editor,
                escrows: Vec::new(),
            };
            (organization, keys)
        });
        let work = async move {
            if let Some((organization, keys)) = local {
                return match operation {
                    OrganizationOperation::Load => Ok(OrganizationResult::Loaded(
                        vec![organization],
                        keys,
                        (url, account),
                    )),
                    _ => Err(AccountError::said(
                        "A local account has no server to do that with.",
                    )),
                };
            }
            let me = || {
                me.clone().ok_or_else(|| {
                    AccountError::said("Unlock this account with its recovery phrase first.")
                })
            };
            match operation {
                OrganizationOperation::Load => {
                    match accounts::organizations(url.clone(), token.clone()).await {
                        Ok(organizations) => {
                            let keys = accounts::keys(url.clone(), token.clone()).await?;
                            // Shown with or without an organization open, so a new account
                            // sees them too; while one is open, its stack follows changes.
                            if let Ok(listed) = accounts::account_notices(url.clone(), token).await
                            {
                                accounts::notices::show(listed);
                            }
                            Ok(OrganizationResult::Loaded(
                                organizations,
                                keys,
                                (url, account),
                            ))
                        }
                        Err(error) if !error.invalid_token => match cached.is_empty() {
                            true => Err(error),
                            false => Ok(OrganizationResult::Cached(cached, error)),
                        },
                        Err(error) => Err(error),
                    }
                }
                OrganizationOperation::Create(name) => {
                    accounts::create_organization(url, token, me()?, name)
                        .await
                        .map(OrganizationResult::Created)
                }
                OrganizationOperation::LookUp(code) => accounts::invitation(url, token, code)
                    .await
                    .map(OrganizationResult::Invitation),
                OrganizationOperation::Join(code) => {
                    accounts::accept_invitation(url, token, me()?, code)
                        .await
                        .map(OrganizationResult::Joined)
                }
                OrganizationOperation::ListAgents => be_host_stack::calls::agents()
                    .await
                    .map(|agents| OrganizationResult::Agents(Some(agents), None))
                    .map_err(AccountError::said),
                OrganizationOperation::CreateAgent(name) => {
                    let created = be_host_stack::calls::create_agent(name, None)
                        .await
                        .map_err(AccountError::said)?;
                    let agents = be_host_stack::calls::agents().await.ok();
                    Ok(OrganizationResult::Agents(agents, Some(created)))
                }
                OrganizationOperation::RemoveAgent(account) => {
                    be_host_stack::calls::remove_agent(account)
                        .await
                        .map(|agents| OrganizationResult::Agents(Some(agents), None))
                        .map_err(AccountError::said)
                }
            }
        };
        self.organization_error = None;
        self.pending_organization_request = Some(request(work, StackState::organization_answered));
    }

    pub fn organization_answered(
        &mut self,
        result: Result<OrganizationResult, OrganizationRequestError>,
    ) {
        if !self.signed_in {
            return;
        }
        self.pending_organization_request = None;
        match result {
            Ok(OrganizationResult::Cached(organizations, error)) => {
                self.organizations = organizations;
                self.organizations_loaded = true;
                self.organizations_load_failed = false;
                self.organizations_cached = true;
                if error.gateway && !self.gateway_aside {
                    self.begin_reauth(true);
                }
                if error.other_build {
                    self.organization_error = Some(error.of(&self.server_url));
                }
                if self.organization.is_some() || self.joining.is_some() {
                    return;
                }
                if let Some(organization) = self.goes_on_in(&self.organizations) {
                    self.open_organization(organization);
                }
                self.open_any_organization();
            }
            Ok(OrganizationResult::Loaded(organizations, keys, (url, account))) => {
                self.workspaces.set(&url, account, organizations.clone());
                self.organizations = organizations;
                self.organizations_loaded = true;
                self.organizations_load_failed = false;
                self.organizations_cached = false;
                // A local account's server is this device: nothing it says is a stranger's.
                let held = match self.account.server {
                    ServerLocation::Local => None,
                    _ => self.identity,
                };
                self.keys.loaded(keys, held);
                if let Some(lost) = self.keys.lost() {
                    self.organization_error = Some(ServerError::said(lost));
                    return;
                }
                if self.keys.needs_recovery() {
                    if self.phrase_unseen() {
                        self.keys.skip_confirmation(
                            self.server_url.clone(),
                            self.account.token.clone(),
                            self.identity,
                            StackState::recovery_saved(),
                        );
                    }
                    return;
                }
                if self.keys.needs_unlock(self.identity) {
                    return;
                }
                if self.joining.is_some() {
                    self.arriving = Arriving::No;
                    self.look_up_invite();
                    return;
                }
                if self.refresh_open_organization() {
                    return;
                }
                // The organization already open is not opened again: that restarts its stack
                // under the first start's requests that are still on their way.
                if let Some(organization) = self.goes_on_in(&self.organizations)
                    && self.organization.as_ref().map(|open| open.id) != Some(organization.id)
                {
                    self.open_organization(organization);
                }
                self.open_any_organization();
            }
            Ok(OrganizationResult::Created(organization)) => {
                self.organizations.push(organization.clone());
                // Beside those kept, which `self.organizations` lacks after a load that failed.
                let (url, account) = (&self.server_url, self.account.id);
                let mut kept = self.workspaces.workspaces(url, account);
                kept.push(organization.clone());
                self.workspaces.set(url, account, kept);
                self.organization_created += 1;
                self.open_organization(organization);
            }
            Ok(OrganizationResult::Invitation(invitation)) => {
                if let Some(joining) = &mut self.joining {
                    joining.invitation = Some(invitation);
                }
            }
            Ok(OrganizationResult::Joined(organization)) => {
                self.joining = None;
                self.account.last_organization_id = Some(organization);
                self.organizations_loaded = false;
                self.organizations_load_failed = false;
                self.begin_organization_request(OrganizationOperation::Load);
            }

            Ok(OrganizationResult::Agents(agents, created)) => {
                if let Some(agents) = agents {
                    self.agents = agents;
                }
                if created.is_some() {
                    self.agent_created = created;
                }
            }
            Err(error) if error.invalid_token => self.begin_reauth(false),
            // A preview read is kept: the account signed in can't take the invitation, and is
            // told whose it is and offered another account.
            Err(error)
                if self.joining.as_ref().is_some_and(|joining| {
                    joining.preview.is_some() && joining.invitation.is_none()
                }) =>
            {
                if let Some(joining) = &mut self.joining {
                    joining.refused = Some(error.message);
                }
            }
            Err(error) => {
                self.joining = self
                    .joining
                    .take()
                    .filter(|joining| joining.invitation.is_some());
                if !self.organizations_loaded {
                    self.organizations_load_failed = true;
                }
                // The question of the gateway's token says it, unless the person put it aside.
                if error.gateway && !self.gateway_aside {
                    self.begin_reauth(true);
                } else {
                    self.organization_error = Some(error.of(&self.server_url));
                }
            }
        }
    }

    pub fn look_up_invite(&mut self) {
        // One the gateway kept from being read before there was an account.
        if (self.joining.as_ref()).is_some_and(|it| it.preview.is_none() && it.previewing.is_none())
        {
            self.preview_invite();
        }
        let Some(joining) = &self.joining else {
            return;
        };
        // Looked up once a preview says it is open, and once per account signed in.
        let open = joining.preview.as_ref().is_some_and(|preview| {
            matches!(
                preview.state,
                be_block_protocol::InvitationState::Waiting
                    | be_block_protocol::InvitationState::Opened
            )
        });
        if joining.invitation.is_some() || joining.refused.is_some() || !open {
            return;
        }
        if !joining
            .link
            .is_for(&accounts::server_address(&self.server_url))
        {
            self.organization_error = Some(ServerError::said(format!(
                "This invite link is for {}. Switch to an account on that server to join.",
                joining.link.server.clone().unwrap_or_default()
            )));
            self.joining = None;
            return;
        }
        let code = joining.link.code.clone();
        self.begin_organization_request(OrganizationOperation::LookUp(code));
    }

    pub fn invitation_previewed(
        &mut self,
        previewed: Result<accounts::InvitationPreview, AccountError>,
    ) {
        if let Some(joining) = &mut self.joining {
            joining.previewing = None;
            joining.unread = None;
        }
        match previewed {
            Ok(preview) => {
                if let Some(joining) = &mut self.joining {
                    joining.preview = Some(preview);
                }
                if self.signed_in
                    && self.organizations_loaded
                    && !self.keys.needs_recovery()
                    && self.keys.lost().is_none()
                {
                    self.look_up_invite();
                }
            }
            // Read again once an account is signed in, which says why it can't be.
            Err(error) if !self.signed_in => {
                if let Some(joining) = &mut self.joining {
                    joining.unread = Some(error);
                }
            }
            Err(error) => {
                let joining = self.joining.take();
                let server = joining.and_then(|joining| joining.link.server);
                let server = server.as_ref().unwrap_or(&self.server_url);
                self.organization_error = Some(error.of(server));
            }
        }
    }

    /// Opens the link at `address`, the address a host was opened at, by what its fragment names:
    /// an invitation's at once, a share's or a contact's once the organization open is ready.
    /// Answers whether it named one.
    pub fn open_address(&mut self, address: &str) -> bool {
        let fragment = address.split_once('#').map_or("", |(_, fragment)| fragment);
        if fragment.starts_with("invite/") {
            self.open_invite(address);
        } else if fragment.starts_with("share/") {
            self.share_links.open_from_address(address);
        } else if fragment.starts_with("contact/") {
            self.contacts.open_from_address(address);
        } else {
            return false;
        }
        true
    }

    /// Opens the link `text`, which the host was opened at or the person pasted before there was an
    /// account: without one it waits, in place of any other that does.
    pub fn open_link(&mut self, text: &str) {
        self.link_error = None;
        if !self.signed_in {
            if !InviteLink::names_one(text) {
                self.link_error = Some(
                    "That is not an invite, share or contact link. Copy the whole link from \
                     whoever sent it."
                        .to_owned(),
                );
                return;
            }
            self.joining = None;
            self.contacts.waiting = None;
            self.share_links.waiting = None;
        }
        self.links_opened += 1;
        self.open_address(text);
    }

    /// Why the link opened before there was an account opens nothing, once that is known.
    pub fn link_error(&self) -> Option<String> {
        let dead = || self.joining.as_ref().filter(|_| !self.signed_in)?.dead();
        self.link_error.clone().or_else(dead)
    }

    /// Puts the link that opens nothing aside, with why. One that waits stays.
    pub fn leave_link(&mut self) {
        self.link_error = None;
        self.joining.take_if(|joining| joining.dead().is_some());
    }

    /// The link that waits for an account, as it was opened.
    fn waiting_text(&self) -> Option<String> {
        let joining = self.joining.as_ref().map(|joining| &joining.text);
        joining
            .or(self.contacts.waiting.as_ref())
            .or(self.share_links.waiting.as_ref())
            .cloned()
    }

    /// The link that waits for an account, as the person is shown it.
    pub fn waiting_link(&self) -> Option<be_wasm_stack_api::WaitingLink> {
        if let Some(joining) = &self.joining {
            if joining.dead().is_some() {
                return None;
            }
            // A gateway's token is asked for as the person signs in.
            let unread = joining.unread.as_ref().filter(|error| !error.gateway);
            return Some(be_wasm_stack_api::WaitingLink {
                number: self.links_opened,
                server: joining.link.server.clone(),
                invitation: joining.invitation(),
                reading: joining.previewing.is_some(),
                unread: unread.map(|error| error.message.clone()),
            });
        }
        let contact = (self.contacts.waiting.as_deref()).map(InviteLink::parse_contact);
        let share = (self.share_links.waiting.as_deref()).map(InviteLink::parse_share);
        contact
            .or(share)
            .map(|link| be_wasm_stack_api::WaitingLink {
                number: self.links_opened,
                server: link.and_then(|link| link.server),
                invitation: None,
                reading: false,
                unread: None,
            })
    }

    pub fn open_invite(&mut self, text: &str) {
        let Some(link) = InviteLink::parse(text) else {
            self.organization_error = Some(ServerError::said(
                "That is not an invite link. Copy the whole link from the person who invited you.",
            ));
            return;
        };
        self.organization_error = None;
        // The person's own link reads nothing: opening it would mark it opened for them.
        if self.signed_in
            && be_host_stack::is_own_invitation(&self.server_url, self.account.id, &link.code)
        {
            self.organization_error = Some(ServerError::said(
                "This is your own invite link: send it to the person you want to invite.",
            ));
            return;
        }
        self.joining = Some(Joining {
            link,
            text: text.to_owned(),
            preview: None,
            invitation: None,
            refused: None,
            previewing: None,
            unread: None,
        });
        self.preview_invite();
    }

    /// Reads the invitation being opened at the server its link names, before signing in too, so
    /// whoever has no account here yet sees who invited them and to what.
    pub fn preview_invite(&mut self) {
        let Some(joining) = &mut self.joining else {
            return;
        };
        let server = (joining.link.server.clone())
            .unwrap_or_else(|| accounts::server_address(&self.server_url));
        let preview = accounts::preview_invitation(server, joining.link.code.clone());
        joining.unread = None;
        joining.previewing = Some(request(preview, StackState::invitation_previewed));
    }

    /// What the organization open needs each frame while its block stack runs, whoever runs it
    /// (be-host's frame, the stack's instance): the organizations listed again once the stack
    /// connects, the contacts and share links polled, an organization a share link opened
    /// elsewhere opened, and what its editors watch of the account (its standing, contacts, storage and
    /// mutes, what its settings keep offline, the reads kinds' layers) published, `changes`
    /// being what the block stack changed since the last call.
    pub fn serve_open(&mut self, changes: &be_host_stack::Changes) {
        let status = be_host_stack::status();
        // The server ended the account's sign-in: the person is asked to sign in again, as an
        // organization request refused for its token asks.
        if status.signed_out && self.signed_in {
            self.begin_reauth(false);
        } else if self.gateway_refused(&status) && self.signed_in {
            self.begin_reauth(true);
        }
        let connected = status.connected;
        if connected && !self.connected {
            self.retry_organizations();
        }
        self.connected = connected;
        let ready = self.organization.as_ref().is_some_and(|organization| {
            be_host_stack::installed_for(self.account.id, organization.id)
        });
        self.publish_standing(ready.then_some(&status));
        let local = self.account.server == ServerLocation::Local;
        let base = accounts::server_address(&self.server_url);
        // Offline, the first try to connect ends too, and what the link's dialog says then is why it
        // can't be opened.
        let asks = ready && (local || !status.connecting);
        self.contacts.poll(&base, asks, local);
        self.share_links.poll(&base, asks, local);
        let current = self
            .organization
            .as_ref()
            .map(|organization| organization.id);
        if let Some(elsewhere) = self.share_links.take_elsewhere(current) {
            // Listed again, so a guest's new organization is among them, then opened.
            self.opening_after_link = Some(elsewhere);
            self.organizations_loaded = false;
            self.begin_organization_request(OrganizationOperation::Load);
        }
        if self.organizations_loaded
            && let Some(wanted) = self.opening_after_link
            && let Some(organization) = self
                .organizations
                .iter()
                .find(|organization| organization.id == wanted)
                .cloned()
        {
            self.opening_after_link = None;
            self.open_organization(organization);
        }
        if changes.contacts {
            self.contacts.publish();
            publish_came_from();
        }
        publish_storage(changes.storage);
        if changes.mutes {
            publish_mutes();
        }
        if self.root_settings.loaded() {
            let settings = &self.root_settings;
            let company = self
                .organization
                .as_ref()
                .filter(|organization| {
                    organization.kind == be_block_protocol::OrganizationKind::Company
                })
                .map(|organization| organization.id);
            be_host_stack::offline_choice::publish(
                &settings.offline_settings(self.client, company),
                settings.workspaces(),
                company.is_none(),
            );
            for (kind, layers) in
                settings.reads_moved(be_host_stack::unread::kinds, changes, self.client)
            {
                be_host_stack::unread::publish(kind, layers);
            }
        }
    }

    pub fn retry_organizations(&mut self) {
        if self.pending_organization_request.is_some() || self.reauth.is_some() {
            return;
        }
        if self.organizations_load_failed {
            self.organizations_load_failed = false;
        } else if self.organizations_cached {
            self.begin_organization_request(OrganizationOperation::Load);
        }
    }

    pub fn load_organizations_if_needed(&mut self) {
        if !self.organizations_loaded
            && !self.organizations_load_failed
            && self.pending_organization_request.is_none()
            && self.reauth.is_none()
        {
            self.begin_organization_request(OrganizationOperation::Load);
        }
    }

    pub fn key_event(&mut self, event: Option<keys::KeyEvent>) {
        if !self.signed_in {
            return;
        }
        let secret = match event {
            Some(keys::KeyEvent::RecoverySaved(secret)) => {
                if self.arriving == Arriving::Account {
                    self.arriving = Arriving::NewAccount;
                }
                secret
            }
            Some(keys::KeyEvent::Unlocked(secret)) => secret,
            None => return,
        };
        if let Err(error) = self.store.set_identity(&self.account, secret) {
            self.organization_error = Some(ServerError::said(error.to_string()));
            return;
        }
        self.identity = Some(secret);
        if self.organization.is_none() {
            self.organizations_loaded = false;
            self.organizations_load_failed = false;
            self.begin_organization_request(OrganizationOperation::Load);
        }
    }

    pub fn recovery_saved() -> keys::Answer<()> {
        desk().mailbox(|stack: &mut StackState, saved| {
            let event = stack.keys.saved(saved);
            stack.key_event(event);
        })
    }

    pub fn paired() -> keys::Answer<[u8; 32]> {
        desk().mailbox(|stack: &mut StackState, paired| {
            let event = stack.keys.paired(paired);
            stack.key_event(event);
        })
    }
    pub fn open_organization(&mut self, organization: Organization) {
        self.resumed = false;
        self.arriving = Arriving::No;
        // What the host held for the organization open before goes.
        self.events.push(StackEvent::OrganizationOpened);
        self.forget_root_settings();
        self.keys.cancel_pairing();
        self.organization = Some(organization.clone());
        // The person goes back to the one before, if nothing is detached.
        if self.detaching.is_some() {
            return;
        }
        self.account.last_organization_id = Some(organization.id);
        let account = self.account.clone();
        self.book.update(&account);
        if let Err(error) = self
            .store
            .set_last_organization(&self.account, Some(organization.id))
        {
            self.organization_error = Some(ServerError::said(error.to_string()));
        }
    }

    /// Opens the dev workspace (be-root's `--dev-workspace`): the account of this device on
    /// `remote_url`'s server, or a local one, named Dev and added if the device keeps none,
    /// signed in with `token` if given, opens on its first organization. An organization
    /// resumed already is the one it asks for: one chosen later is the person's to choose.
    pub fn open_dev_workspace(&mut self, remote_url: Option<String>, token: Option<String>) {
        self.dev_workspace = self.organization.is_none();
        if self.signed_in {
            return;
        }
        let server = match &remote_url {
            Some(url) => ServerLocation::Remote(accounts::server_address(url)),
            None => ServerLocation::Local,
        };
        if let Some(account) = self
            .book
            .accounts()
            .iter()
            .find(|account| account.server == server)
            .cloned()
        {
            self.switch_account(account);
            return;
        }
        self.dev_token.clone_from(&token);
        let Some(url) = remote_url else {
            self.add_local_account("Dev".to_owned());
            return;
        };
        self.begin_account_request(
            AccountForm {
                url,
                authorization: String::new(),
            },
            token,
            None,
        );
    }

    /// The block stack to run for the organization open, its data in `data_dir`, unless it runs
    /// already or none can: no organization is open, or the account's identity is not known.
    pub fn stack_config(&self, data_dir: std::path::PathBuf) -> Option<be_host_stack::Config> {
        let organization = self.organization.as_ref()?.id;
        let identity = self.identity?;
        if be_host_stack::installed_for(self.account.id, organization) {
            return None;
        }
        Some(be_host_stack::Config {
            local: self.account.server == ServerLocation::Local,
            server_url: self.server_url.clone(),
            token: self.account.token.clone(),
            account: self.account.id,
            organization,
            identity,
            display_name: self.account.name.clone(),
            email: self.account.email.clone(),
            data_dir,
            clock: be_block_client::Clock::real(),
        })
    }

    /// Tells the editors what the organization open says of the account, and how its stack stands
    /// (`status`), once it runs.
    fn publish_standing(&self, status: Option<&be_host_stack::Status>) {
        use be_wasm_stack_api::SyncState;
        let open = self.organization.as_ref();
        let several = self.organizations.len() > 1;
        let link_base = match self.server_url.is_empty() {
            true => String::new(),
            false => accounts::server_address(&self.server_url),
        };
        be_host_base::watches::publish::<be_sdk_api::StandingWatch>(&be_sdk_api::AccountStanding {
            role: open.map(|_| self.role()),
            link_base,
            among: open.filter(|_| several).map(|open| open.name.clone()),
            held_up: status.is_some_and(|status| {
                let sends = matches!(
                    status.sync_state(),
                    SyncState::Saved | SyncState::Connecting | SyncState::Syncing
                );
                status.unsent > 0 || !sends
            }),
        });
    }

    /// Lets go of what was read and chosen of the root settings of the organization open
    /// before, as another opens.
    fn forget_root_settings(&mut self) {
        self.root_settings = root_settings::RootSettings::new(self.root_settings.shell());
        self.choosing_session = false;
    }

    pub fn switch_account(&mut self, account: Account) {
        match &mut self.attaching {
            Some(attaching) if attaching.is(&account) => self.stop_attaching(),
            Some(attaching) => attaching.elsewhere(),
            None => {}
        }
        self.resume_detaching(&account);
        self.finishing = attach::Finishing::default();
        self.moving = attach::Moving::default();
        let server_url = account.server.url();
        // What the host held for the account signed in before goes.
        self.events.push(StackEvent::AccountSwitched);
        self.forget_root_settings();
        self.organization = None;
        self.organizations.clear();
        // A held invite link is looked up again for the account signed in now.
        if let Some(joining) = &mut self.joining {
            joining.invitation = None;
            joining.refused = None;
        }
        self.resumed = false;
        self.organizations_loaded = false;
        self.organizations_load_failed = false;
        self.organizations_cached = false;
        self.pending_organization_request = None;
        self.organization_error = None;
        self.reauth = None;
        self.gateway_answered = 0;
        self.gateway_aside = false;
        self.gateway_given = false;
        self.invitations = invitations::Invitations::default();
        self.agents_open = false;
        self.agent_created = None;
        self.contacts.leave_account();
        self.share_links.leave_account();
        self.members.close();
        self.keys = keys::KeyState::default();
        self.identity = self.store.identity(&account).unwrap_or_else(|error| {
            self.organization_error = Some(ServerError::said(error.to_string()));
            None
        });
        self.account = account;
        self.server_url = server_url;
        self.signed_in = true;
        self.arriving = Arriving::Account;
        if let Err(error) = self.store.set_active_account(&self.account) {
            self.book.error = Some(error.to_string());
        }
        self.marked_clean = None;
        self.unclean_runs = 1;
        self.mark_clean(false);
        self.resume_organization();
    }

    /// Opens `account` for the person to choose an organization of it, whichever it had open last.
    pub fn choose_organization_of(&mut self, mut account: Account) {
        account.last_organization_id = None;
        if let Err(error) = self.store.set_last_organization(&account, None) {
            self.book.error = Some(error.to_string());
        }
        self.switch_account(account);
        self.arriving = Arriving::No;
    }

    /// Marks the run clean in the account store while the block stack is `settled`
    /// (`stack_settled`), and running again once it is not, writing only when that changes: a
    /// run that ends while it is marked running, however it ends, counts as ended mid-work
    /// (`open`). Whoever runs the stack calls it as the stack changes (be-host's frame, the
    /// instance's steps).
    pub fn keep_clean_mark(&mut self, settled: bool) {
        if self.signed_in {
            self.mark_clean(settled);
        }
    }

    /// The run ended having saved what it held (it stopped, closed or restarts), after which the
    /// stack is not stepped again to say it settled (`keep_clean_mark`).
    pub fn ended_cleanly(&mut self) {
        if self.signed_in {
            self.mark_clean(true);
        }
    }

    fn mark_clean(&mut self, clean: bool) {
        if self.background || self.marked_clean == Some(clean) {
            return;
        }
        let marked = match clean {
            true => self.store.mark_clean(),
            false => self.store.mark_running(self.unclean_runs),
        };
        match marked {
            Ok(()) => self.marked_clean = Some(clean),
            Err(error) => eprintln!("be-host-core: the run's clean mark was not kept: {error}"),
        }
    }

    pub fn forget_account(&mut self, account: &Account) {
        // A local account has no server to sign out of.
        let push_address = self.store.push_endpoint().ok().flatten();
        if !self.book.forget(&self.store, account) {
            return;
        }
        if (self.attaching.as_ref()).is_some_and(|attaching| attaching.is(account)) {
            self.stop_attaching();
        }
        self.stop_detaching(account);
        // A local account whose files are not all sent is there to open again.
        self.keep_attached(|kept| {
            kept.retain(|attached| {
                let to = attached.to.0 == account.server.key() && attached.to.1 == account.id;
                !to && attached.local != account.id
            });
        });
        self.keep_taking(|kept| kept.retain(|taking| !taking.is_to(account)));
        if account.server != ServerLocation::Local {
            let mut left = self.book.accounts().iter();
            self.events.push(StackEvent::SignedOut {
                server: account.server.clone(),
                token: account.token.clone(),
                last: !left.any(|left| left.server == account.server),
                push_address,
            });
        }
        if self.account.server == account.server && self.account.id == account.id {
            self.signed_in = false;
        }
    }

    pub fn log_out_account(&mut self, account: &Account) {
        if account.server == ServerLocation::Local {
            self.removing_account = Some(account.clone());
            return;
        }
        self.forget_account(account);
    }

    pub fn account_by_key(&self, key: &str) -> Option<Account> {
        self.book.by_key(key)
    }

    pub fn me(&self) -> Option<accounts::Me> {
        Some(accounts::Me {
            account: self.account.id,
            identity: self.identity?,
            display_name: self.account.name.clone(),
            email: self.account.email.clone(),
        })
    }

    /// The account's role in the organization open, a member while none is: an administrator
    /// only of a company.
    pub fn role(&self) -> be_sdk_api::AccountRole {
        match self.organization.as_ref() {
            Some(organization) if organization.role == OrganizationRole::Guest => {
                be_sdk_api::AccountRole::Guest
            }
            Some(organization)
                if organization.kind == be_block_protocol::OrganizationKind::Company
                    && organization.role == OrganizationRole::Administrator =>
            {
                be_sdk_api::AccountRole::Administrator
            }
            _ => be_sdk_api::AccountRole::Member,
        }
    }

    pub fn locked(&self) -> bool {
        self.identity.is_none() || self.keys.needs_unlock(self.identity)
    }

    /// Asks the person to sign in again to the account, or, for `gateway`, for the token its
    /// server's gateway wants.
    pub fn begin_reauth(&mut self, gateway: bool) {
        if self.reauth.is_some() {
            return;
        }
        let wrong = gateway && self.gateway_given;
        self.reauth = Some(ReauthState {
            account: self.account.clone(),
            error: wrong.then(|| ServerError::said("The gateway token isn’t right.")),
            gateway,
        });
    }

    /// Leaving answered: done, or refused with why, which the leave dialog shows.
    pub fn left(&mut self, left: Result<(), String>) {
        self.leave_answers = None;
        match left {
            Ok(()) => {
                self.leaving = None;
                self.leave_refused = None;
            }
            Err(refused) => self.leave_refused = Some(refused),
        }
    }

    /// Approving a pairing request answered: a refusal stays on the request's dialog.
    pub fn pairing_approved(&mut self, from: u64, approved: Result<(), String>) {
        self.pairing_answers.remove(&from);
        match approved {
            Ok(()) => self.pairing_refused.remove(&from),
            Err(refused) => self.pairing_refused.insert(from, refused),
        };
    }
}

/// Whether the block stack this process runs is settled with nothing unsaved, as
/// `StackState::keep_clean_mark` takes it (`be_host_stack::could_end_now`).
pub fn stack_settled() -> bool {
    be_host_stack::could_end_now()
}

#[cfg(test)]
mod tests;

/// Follows the account's storage while an editor watches it, and publishes each answer.
fn publish_storage(changed: bool) {
    be_host_stack::watch_storage(be_host_base::watches::watched::<
        be_sdk_api::StorageUsageWatch,
    >());
    if !changed {
        return;
    }
    let usage = be_host_stack::storage_usage().map(|usage| be_sdk_api::AccountStorage {
        held: usage.held,
        pending: usage.pending,
        quota: usage.quota,
    });
    be_host_base::watches::publish::<be_sdk_api::StorageUsageWatch>(&usage);
}

/// Publishes which workspaces came from an account kept on a device alone.
fn publish_came_from() {
    let former = be_host_stack::former_accounts().into_iter();
    let came = former.flat_map(|(_, former)| {
        let name = former.name;
        (former.workspaces.into_iter()).map(move |(block, at)| be_sdk_api::CameFrom {
            block,
            account: name.clone(),
            at,
        })
    });
    be_host_base::watches::publish::<be_sdk_api::CameFromWatch>(&came.collect::<Vec<_>>());
}

/// Publishes the account's mutes, which the block stack read anew.
fn publish_mutes() {
    let mutes = be_host_stack::mutes().map(|mutes| {
        mutes
            .into_iter()
            .map(|(block, mode)| be_sdk_api::BlockMute {
                block,
                mode: be_host_stack::app_graph::mute_to(mode),
            })
            .collect::<Vec<_>>()
    });
    be_host_base::watches::publish::<be_sdk_api::MutesWatch>(&mutes);
}
