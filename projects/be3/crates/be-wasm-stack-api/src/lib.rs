//! The block stack's API (projects/be3/plans/host_as_platform_adapter.md, The block stack), defined in Rust
//! (`#[interface]`, projects/be3/plans/unified_serialization.md, Design). The stack's instance
//! (projects/be3/crates/be-host-stack-instance) exports `stack`, which its spawner, the root guest, calls through
//! `stack::embed`; `be3:root` uses its `types`: saving, the core's view and commands and the
//! secrets it makes, and the editors it opens.
//!
//! Its enums are closed: the stack's instance, the root guest and the host that runs them are
//! one build, staged together, so none hears a case it does not know.

pub use be_wasm_ops as ops;

/// The block stack's instance as it is staged (projects/be3/crates/be-host-stack-instance): the id its
/// manifest gives it, and its entry point among the staged files.
pub const STAGED_APP: &str = "be3.stack";
pub const STAGED_ENTRY: &str = "stack.wasm";

/// What the stack says of itself and of the editors it opens in apps the root spawned, defined
/// here once, which `be3:root` names too where the root and its host speak of the same.
pub mod types {
    use be_wasm_ops::ids::AccountId;
    use be_wasm_ops::ids::BlockId;
    use be_wasm_ops::ids::BlockTypeId;
    use be_wasm_ops::ids::OrganizationId;
    use be_wasm_ops::ids::Uuid;
    use be_wasm_schema::Schema;

    /// How the block stack's sync stands.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum SyncState {
        /// Everything is saved and sent.
        Saved,
        /// It is connecting to its server.
        Connecting,
        /// It is sending and receiving changes.
        Syncing,
        /// It is offline, with this many changes waiting to be sent.
        Offline(u32),
        /// It stopped syncing, for this reason, in words for the person.
        Failed(String),
    }

    /// What drive waits on of the block stack (projects/be3/guides/running/drive.md): why it is
    /// busy (`busy`, `settle`), why it is not in step with its server
    /// (`synced`), and whether it is connected to it (`offline`).
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct InStep {
        /// Which change of it this is, which the next `in-step` call names as
        /// `seen`: never 0.
        pub generation: u64,
        /// Why a driver should wait for it, one reason each.
        pub busy: Vec<String>,
        /// Whether everything `busy` names waits behind its server's answer (a
        /// request unanswered, the commands and loading behind it), which only the
        /// server or the clock declaring the connection lost moves on: a stopped
        /// clock's `pause` moves past it.
        pub on_server: bool,
        /// Why it is not in step with its server, one reason each.
        pub unsynced: Vec<String>,
        /// Whether it is connected to its server.
        pub connected: bool,
        /// Whether some change is not saved to this device yet, as `saving` says: a
        /// close asks the person first, which a host that must answer at once (a
        /// browser tab's) answers from this.
        pub unsaved: bool,
        /// Each editor it opened, as drive's `running` lists it (be-host-blocks'
        /// `child_status::running`).
        pub running: Vec<String>,
    }

    /// Whether the person's changes are saved: what the root shows while they
    /// are not, and when saving takes long (the slow save's toast). It changes
    /// at the rate the person types, so it is a watch of its own rather than a
    /// field of anything slower.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct SavingState {
        /// Which change of it this is, which the next `saving` call names as
        /// `seen`: never 0.
        pub generation: u64,
        /// Whether some change is not saved to this device yet.
        pub unsaved: bool,
        /// Counts the saves finished so far: a save that finishes while others
        /// are still unsaved still moves it, so a wait for saving starts afresh.
        pub saves: u64,
        /// How many saved changes are not sent to the server yet; a host with
        /// more says as many as fit.
        pub unsent: u32,
        /// How many changes deleting this device's copy of the blocks would
        /// lose: those not saved to it and those kept but not sent.
        pub losing: u32,
        /// How the block stack's sync with its server stands.
        pub sync: SyncState,
    }

    /// A password or other secret as the person typed it: its bytes, which the host zeroes once
    /// used (be-wasm-password's `Password`, never printed).
    pub type Password = be_wasm_password::Password;

    /// An account this device keeps, which the person can open.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct AccountRow {
        /// The stack's name for it, which `core-command`s name it by.
        pub key: String,
        pub name: String,
        pub email: String,
        /// Its server's address, or none for an account kept on this device
        /// alone, whose blocks go when it is removed.
        pub server: Option<String>,
        /// Whether it remembers the organization it was in last, which opening
        /// it goes back to.
        pub has_last_organization: bool,
        /// Whether it is the account open now.
        pub current: bool,
        /// The organizations it belongs to, by name.
        pub organizations: Vec<String>,
    }

    /// A sign-in the person finishes in their browser.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct BrowserSignIn {
        /// The page the person signs in on.
        pub url: String,
        /// The code that page asks for, which the root shows.
        pub code: String,
    }

    /// Adding an account, while the stack is at it.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct SigningIn {
        /// The browser sign-in, once the server gave one.
        pub browser: Option<BrowserSignIn>,
    }

    /// A new account on the server at `url`, which the person signs in to in
    /// their browser.
    #[derive(Debug, Schema)]
    #[schema(unfrozen)]
    pub struct ServerAccount {
        pub url: String,
        /// The gateway token the server's address needs, if it needs one: a
        /// secret, zeroed once the stack decoded it.
        pub gateway: Option<Password>,
    }

    /// Where a new account is kept.
    #[derive(Debug, Schema)]
    #[schema(unfrozen, closed)]
    pub enum NewAccount {
        /// On this device alone, under this name.
        Local(String),
        /// On a server.
        Server(ServerAccount),
    }

    /// Why the server refused a change, which the root words for the person.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Refusal {
        /// It would go over a limit.
        OverQuota,
        /// The server could not take it as it is.
        Invalid,
        /// The person's organization does not allow it.
        Policy,
        /// The person may not make it there.
        NotPermitted,
        /// The server would not say why.
        Unexplained,
    }

    /// Why a block's changes were set aside rather than sent, when it was not
    /// that the person lost access to it.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum SetAside {
        /// The server refused them.
        Refused(Refusal),
        /// They were locked offline with a key someone who lost access to the
        /// block may hold: only discarding them lets the person edit it again.
        KeyOutdated,
        /// They may have been locked with such a key, and the server kept back
        /// who may see the block now, so they could not be locked again:
        /// restoring them once it serves that sends them.
        Withheld,
        /// They were locked offline under a folder the block is not really
        /// in: only discarding them lets the person edit it again.
        Misplaced,
    }

    /// A block whose changes made on this device could not be sent, which
    /// stay until the person restores or discards them.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct UnsentEdit {
        pub block: BlockId,
        /// The block's name, if it has one.
        pub name: Option<String>,
        /// Whether the person may edit it again, so restoring sends them.
        pub offerable: bool,
        /// Why they were set aside, or none when access to it was lost.
        pub aside: Option<SetAside>,
        /// How many of its changes on this device never became a commit; a
        /// host with more says as many as fit.
        pub kept_edits: u32,
    }

    /// What the block stack waits for the person to do before it opens an
    /// organization's blocks. A host adds its own waits: for the person to
    /// choose a session, and to decide what to do after it failed
    /// (`be3:root`'s `host-view`).
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum CoreWait {
        /// Open or add an account.
        Account,
        /// Choose, join or create an organization.
        Organization,
        /// Write down the account's recovery phrase and confirm some of its
        /// words, which it needs before its keys are kept.
        Recovery,
        /// Unlock the account's keys on this device: with the recovery phrase,
        /// or by pairing with a device that holds them.
        Unlock,
    }

    /// An organization the account belongs to.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct OrganizationRow {
        pub id: OrganizationId,
        pub name: String,
    }

    /// Whether the account's organizations are listed yet.
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum OrganizationsListed {
        /// Asked of the server, not answered yet.
        #[default]
        Loading,
        /// The organizations, as the server answered.
        Loaded(Vec<OrganizationRow>),
        /// The server could not list them, which `reload-organizations` asks
        /// again.
        Failed,
    }

    /// An invitation into an organization, opened from its link.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Invitation {
        /// The organization's name.
        pub organization: String,
        /// Who invited the person, as their card says.
        pub inviter: String,
        /// Why this account cannot take it (already a member, say), or why
        /// nobody can (it expired), in words; none while it can be joined.
        pub problem: Option<String>,
        /// Whether the account open may join it now.
        pub can_join: bool,
    }

    /// The account's organizations, and joining or creating one.
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct OrganizationsArea {
        pub listed: OrganizationsListed,
        /// The invitation opened, until it is joined or put aside.
        pub joining: Option<Invitation>,
        /// Whether joining, creating or listing is under way.
        pub busy: bool,
        /// Why joining, creating or listing failed last, in words.
        pub error: Option<String>,
    }

    /// An account whose sign-in ended, which the person signs in to again.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Reauthenticating {
        /// The account's key, which `forget-account` names it by.
        pub key: String,
        pub name: String,
        /// Whether its sign-in is under way.
        pub busy: bool,
        /// Why signing in again failed, in words.
        pub error: Option<String>,
    }

    /// How an invitation into the organization stands.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum InvitationState {
        /// Made, not opened yet.
        Waiting,
        /// Opened by someone, not accepted yet.
        Opened,
        Accepted,
        Expired,
        Revoked,
    }

    /// An invitation into the organization, without its link, a secret that
    /// `invitation-link` hands over.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct InvitationRow {
        pub id: Uuid,
        pub state: InvitationState,
        /// Who made it.
        pub inviter: String,
        /// Who accepted it, once someone did.
        pub accepter: Option<String>,
        /// When it was made, opened, expires and ended (accepted or revoked),
        /// in milliseconds since the Unix epoch.
        pub created: i64,
        pub opened: Option<i64>,
        pub expires: i64,
        pub ended: Option<i64>,
        /// Whether its link can be had again (one of the person's own, still
        /// open).
        pub has_link: bool,
    }

    /// The organization's invitations, once the root asked for them.
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct InvitationsArea {
        /// Whether they are listed yet since `list-invitations` last asked.
        pub listed: bool,
        pub rows: Vec<InvitationRow>,
        /// Whether inviting, listing or revoking is under way.
        pub busy: bool,
        /// Why it failed last, in words.
        pub error: Option<String>,
    }

    /// What a member of the organization may do there.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum MemberRole {
        Administrator,
        Editor,
        /// Holds only grants made through share links.
        Guest,
    }

    /// A member of the organization.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct MemberRow {
        pub account: AccountId,
        /// Their name, or their email when they gave none.
        pub name: String,
        pub email: String,
        pub role: MemberRole,
        /// Whether it is the person themselves.
        pub me: bool,
        /// Whether it is an agent some member made.
        pub agent: bool,
        /// Whether the server added them on its own, no record in the
        /// organization's log signing them in.
        pub unsigned: bool,
    }

    /// The organization's members, once the root asked for them.
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct MembersArea {
        /// Whether they are listed yet since `list-members` last asked.
        pub listed: bool,
        pub members: Vec<MemberRow>,
        /// Whether listing, a role's change or a removal is under way.
        pub busy: bool,
        pub error: Option<String>,
    }

    /// An agent of the organization's: an account a program signs in as.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct AgentRow {
        pub account: AccountId,
        pub name: String,
    }

    /// The organization's agents, once the root asked for them.
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct AgentsArea {
        /// Whether they are listed yet since `list-agents` last asked.
        pub listed: bool,
        pub agents: Vec<AgentRow>,
        /// Whether listing, making or removing one is under way.
        pub busy: bool,
        pub error: Option<String>,
    }

    /// What a program signs in to a new agent with: handed over once, as it
    /// is made.
    #[derive(Debug, Schema)]
    #[schema(unfrozen)]
    pub struct AgentCredentials {
        pub name: String,
        /// What a program reads from BE3_AGENT_CREDENTIALS, as the host's
        /// block stack encodes it (`AgentCredentials::bundle`), with the
        /// token it signs in with: a secret the root only shows and copies.
        pub bundle: Password,
        /// The same for an agent whose proxy supplies its token, which it
        /// leaves out.
        pub proxy_bundle: Password,
        /// The Authorization header that proxy adds in its place.
        pub proxy_header: Password,
    }

    /// A member's new role.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct RoleChange {
        pub account: AccountId,
        pub role: MemberRole,
    }

    /// Who someone is, as their card says.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ContactCard {
        pub name: String,
        pub email: String,
    }

    /// How the server's record of a contact differed from the one this
    /// device kept.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ContactMismatch {
        /// An older record, as a server bringing back a replaced key would
        /// serve.
        Older,
        /// One that does not open: changed, or sealed under a recovery phrase
        /// this account took on another device, which this one needs too.
        Unreadable,
    }

    /// A contact: someone the person shares with directly.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ContactRow {
        pub account: AccountId,
        pub name: String,
        pub email: String,
        /// Whether this device holds their key.
        pub verified: bool,
        pub mismatch: Option<ContactMismatch>,
    }

    /// The person's contacts, and connecting with someone by a contact link.
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ContactsArea {
        pub contacts: Vec<ContactRow>,
        /// Who the contact link opened is from, while the person is asked to
        /// connect with them.
        pub offered: Option<ContactCard>,
        /// Who the person just connected with.
        pub connected: Option<ContactCard>,
        /// Whether making, opening or accepting a link is under way.
        pub busy: bool,
        pub error: Option<String>,
    }

    /// What a share link lets the person do with what it shares.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ShareAccess {
        View,
        Edit,
        /// Join it while someone hosts it.
        Join,
    }

    /// What a share link opens: the block's name (its maker's words, sealed
    /// with the link's code), its organization, what it lets the person do,
    /// and whether they join the organization as a guest. The name is
    /// untrusted text from whoever made the link: the root shows it as plain
    /// text only, on one line and cut short, never as markup or a link.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct SharePreview {
        pub name: String,
        pub organization: String,
        pub access: ShareAccess,
        pub guest: bool,
    }

    /// Opening a share link someone sent.
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ShareLinksArea {
        /// What the link opened would share, while the person is asked.
        pub offered: Option<SharePreview>,
        /// What it shared, once accepted.
        pub opened: Option<SharePreview>,
        pub busy: bool,
        pub error: Option<String>,
    }

    /// A block an editor asked to leave, which the host asks the person to
    /// confirm: named from the host's graph, never from what the editor says.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Leaving {
        pub block: BlockId,
        pub name: String,
        /// The name of the block it sits in, when it sits in one.
        pub within: Option<String>,
        /// Whether leaving is under way.
        pub busy: bool,
        /// Why leaving was refused (it needs the server), in words.
        pub refused: Option<String>,
    }

    /// The account's recovery phrase, while the person writes it down: its
    /// words themselves are a secret `make-secret`'s `recovery-phrase` hands
    /// over.
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct RecoveryArea {
        /// How many words the phrase has.
        pub words: u32,
        /// The positions, from 1, of the words the person types back to show
        /// they wrote it down.
        pub checked: Vec<u32>,
        /// Whether a new phrase replaces one the account had.
        pub replacing: bool,
        pub busy: bool,
        pub error: Option<String>,
    }

    /// Unlocking the account's keys on this device.
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct UnlockArea {
        /// The account's name, which a device it pairs with shows.
        pub account: String,
        /// Whether a pairing code is out, waiting for a device to approve it
        /// (the code itself is `make-secret`'s `pairing-code`).
        pub pairing: bool,
        pub error: Option<String>,
    }

    /// Another device asking to pair, which shows a code its person types
    /// here to approve it.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct PairingRequest {
        /// The host's number for the request.
        pub id: u64,
        /// The device, as it names itself: its own untrusted words. Approving
        /// rests on the code alone, so a root never presents the name as
        /// verified.
        pub device: String,
        /// Why approving it was refused (it needs the server), in words.
        pub refused: Option<String>,
    }

    /// Approving a pairing request with the code its device shows: a secret.
    #[derive(Debug, Schema)]
    #[schema(unfrozen)]
    pub struct PairingApproval {
        pub id: u64,
        pub code: Password,
    }

    /// Something a host or the stack tells the person of its own: that
    /// something failed, or why something they asked for was refused. The
    /// root shows it however it shows such things (a toast) until the person
    /// dismisses it or does what it offers, which the root does with its own
    /// host: copying `report`, opening `link` (`be3:root`'s `open-page`).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Notice {
        /// Its id, which `dismiss-notice` names: the same while it is shown.
        pub id: u64,
        /// What it says, as one line or a few.
        pub message: String,
        /// Whether it says something failed, which reads as an alert and
        /// stays until it is answered, rather than why something was
        /// refused, which may go by itself after a while.
        pub failure: bool,
        /// A report of what failed, which it offers to copy.
        pub report: Option<String>,
        /// A link it offers to open.
        pub link: Option<String>,
    }

    /// The push service a device's push endpoint belongs to.
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum PushService {
        /// Web Push (RFC 8030): the endpoint's `address` is the URL the
        /// server posts to, a browser's subscription or a UnifiedPush
        /// distributor's.
        WebPush,
        /// Firebase Cloud Messaging: `address` is the device's registration
        /// token.
        Fcm,
    }

    /// Where the server sends this device's pushes, and the keys it seals
    /// them to.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct PushEndpoint {
        pub service: PushService,
        pub address: String,
        pub p256dh: Vec<u8>,
        pub auth: Vec<u8>,
    }

    /// The notification a push this device opened shows: titled with the
    /// block's name and naming its sender as this device knows them, never
    /// from what the sender wrote; pressing it opens the block.
    /// A push this device received (`open-push`).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ReceivedPush {
        /// Its payload as the browser decrypted it, with the subscription's keys it holds (the
        /// web): be-block-protocol's `PushMessage`, encoded.
        Opened(Vec<u8>),
        /// Its body as the distributor handed it (Android's UnifiedPush), sealed to this device's
        /// own keys (`set-push-address`), which the stack opens (RFC 8291).
        Sealed(Vec<u8>),
    }

    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ShownNotification {
        pub title: String,
        pub body: String,
        pub organization: OrganizationId,
        pub block: BlockId,
    }

    /// The notices shown at one time.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ShownNotices {
        /// Which change of the notices they are, which the next `notices`
        /// call names as `seen`: never 0.
        pub generation: u64,
        /// Every notice shown, oldest first.
        pub shown: Vec<Notice>,
    }

    /// What happened to the app the stack runs in, as its platform says, which the stack acts
    /// on (`lifecycle`).
    #[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Lifecycle {
        /// It went to the background, where it may be suspended: the stack saves what its open
        /// blocks hold now, as closing would.
        Background,
        /// It came back to the foreground, took the focus, or found the network changed: the
        /// stack reconnects now rather than when its wait ends.
        Foreground,
        /// A hurried stretch began (a driven run that seals at once, drive's `hurry`): from now
        /// on the stack seals what its open blocks owe as each of its steps ends, so little is
        /// left to lose, and an owed seal is work to wait for rather than a timer.
        Hurried,
        /// The hurried stretch ended: the stack seals after a quiet spell again.
        Unhurried,
        /// What the platform can tell of the device now, for work that waits until it would
        /// bother no one (the search index's idle compaction): whether the person is away, and
        /// whether it runs on mains power. Until told, the stack takes both as true.
        Rest { away: bool, on_power: bool },
        /// Whether this device shows the account's notifications, as its platform says
        /// (Settings' push switch shows it): until told, it cannot.
        PushDevice(PushDeviceState),
        /// Whether the device's storage is held, as a slow disk holds it (drive's `store hold`,
        /// a test's fault): while it is, the stack takes no command in, so what the person
        /// changes waits unsaved until it is released.
        SavesHeld(bool),
    }

    /// Whether a device shows the account's notifications (`Lifecycle::PushDevice`).
    #[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum PushDeviceState {
        /// Its platform cannot show them.
        #[default]
        Unsupported,
        /// It can, and they are off.
        Off,
        /// They are on.
        On,
        /// The person refused them in the platform's own settings.
        Denied,
    }

    /// A kind of settings the host applies itself, which the stack holds a
    /// block of in each layer (projects/be3/guides/blocks/workspaces.md, "Settings the host
    /// applies itself").
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum SettingsKind {
        /// be-block's `DisplaySettings`: the theme, motion, scale and screens.
        Display,
        /// be-block-input's `InputSettings`: pointers and keyboards.
        Input,
    }

    /// A layer of settings: what every device of the account shares, or what
    /// this device keeps over it.
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum SettingsLayer {
        EveryDevice,
        ThisDevice,
    }

    /// Each layer's settings as the stack holds them: its block's content
    /// with the host's writes it does not hold yet over it, each as a
    /// document's encoding (be-block-model's `Document`) of the kind's type,
    /// none for a layer with no block. The host layers them itself. The
    /// object ids in an encoding are made anew each time and mean nothing
    /// across the protocol: only the settings they hold do.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct LayerSettings {
        pub every_device: Option<Vec<u8>>,
        pub this_device: Option<Vec<u8>>,
    }

    /// A kind of settings as the stack holds it.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct HeldLayers {
        /// Which change of them it is, which the next `held-settings` call
        /// names as `seen`: never 0.
        pub generation: u64,
        /// Each layer's settings, none until every layer's block is read.
        pub read: Option<LayerSettings>,
    }

    /// The input remaps the host runs (be-block-input's `InputRemapper`, the block the
    /// account's input settings name): the staged app `app`'s worker `module`, with its
    /// configuration.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct RemapRun {
        pub app: String,
        pub module: String,
        pub config: Vec<u8>,
    }

    /// The remaps as the stack holds them.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct HeldRemap {
        /// Which change of them it is, which the next `remap-run` call names as
        /// `seen`: never 0.
        pub generation: u64,
        /// Whether the stack read the input settings and the remapper block
        /// they name: until it has, `run` is none and the host keeps running
        /// what it ran.
        pub read: bool,
        /// What the host runs: none while the input settings name no
        /// remapper, or its block names nothing to run.
        pub run: Option<RemapRun>,
    }

    /// A write the host makes to a layer: the settings it lands on (`base`)
    /// and those it wants (`wanted`), each a document's encoding of the
    /// kind's type. What changed from the one to the other is carried into
    /// whatever the layer holds when it is written, so a setting written there
    /// meanwhile stays.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct SettingsWrite {
        /// The layer it lands on.
        pub layer: SettingsLayer,
        pub base: Vec<u8>,
        pub wanted: Vec<u8>,
    }

    /// The block types, templates and editors of the apps staged on this
    /// device, as an app is told them (the app protocol's `catalog`, and the
    /// debug templates it offers), each in be-wasm-ops' encoding, and the
    /// apps found staged.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct BlockCatalog {
        /// Which change of it this is, which the next `block-types` call
        /// names as `seen`: never 0.
        pub generation: u64,
        /// be-sdk-api's `Catalog`: a root adds the editors of the programs
        /// its host lists (`be3:root`'s `program-editors`).
        pub catalog: Vec<u8>,
        /// be-sdk-api's `list<debug-template>`.
        pub debug_templates: Vec<u8>,
        /// The apps the host found staged, in the order it found them,
        /// which the root's Running Apps panel lists beside those it runs.
        pub apps: Vec<FoundApp>,
    }

    /// An app found staged, as its manifest names it.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct FoundApp {
        pub id: String,
        pub version: String,
        pub name: String,
    }

    /// A block quick open offers, as a host's quick open offers it.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct OpenableBlock {
        pub block: BlockId,
        pub block_type: BlockTypeId,
        pub name: String,
        /// What its row says under the name: where the block is (the name
        /// of the block holding it), or a search hit's text.
        pub detail: String,
        /// Where in the block a search hit is (be-sdk-api's
        /// `SearchLocation`, in be-wasm-ops' encoding), which opening it
        /// shows; empty for none.
        pub at: Vec<u8>,
    }

    /// A block's kept thumbnail as the stack keeps it (projects/be3/guides/blocks/host.md,
    /// "Thumbnails").
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct StoredThumbnail {
        /// The picture, as PNG.
        pub picture: Vec<u8>,
        /// Whether it shows the block's content as its head holds it now: one
        /// that does not is shown while a new one is drawn.
        pub current: bool,
        /// The manifest id of the app whose editor drew it: one drawn by
        /// another than the block's editor now is drawn again.
        pub app: String,
        /// The content the block's head holds now (a thumbnail's `source`),
        /// which a picture drawn from here on shows at least.
        pub source: Vec<u8>,
    }

    /// What the stack reads of a block placed as a preview (`thumbnail`).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ThumbnailRead {
        /// An editor of it is open in the stack, so its preview is drawn live:
        /// what that shows may be ahead of any picture kept.
        Live,
        /// It has no thumbnail this account may read: the content its head
        /// holds now (a thumbnail's `source`), empty for a block with none.
        None(Vec<u8>),
        /// Its kept thumbnail.
        Kept(StoredThumbnail),
    }

    /// A secret the host hands the person once, as the answer to the command
    /// that made it, never in `core-view`: the root holds it only while it
    /// shows it.
    #[derive(Debug, Schema)]
    #[schema(unfrozen, closed)]
    pub enum CoreSecret {
        /// A link whoever holds it may use: an invitation's, or a contact
        /// link.
        Link(Password),
        /// A new agent's credentials.
        Agent(AgentCredentials),
        /// The account's recovery phrase, its words separated by spaces.
        Phrase(Password),
        /// A pairing code, which a device holding the account's keys
        /// approves.
        Code(Password),
    }

    /// A session of the organization: the blocks the person had open, as
    /// they left them.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct SessionRow {
        pub id: Uuid,
        pub name: String,
        /// The type of session it is, which the editor it opens in names.
        pub session_type: BlockTypeId,
        /// Whether it is the session the person used last.
        pub current: bool,
    }

    /// A type a new session can be, with its name.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct SessionKind {
        pub id: BlockTypeId,
        pub name: String,
    }

    /// A profile: which settings this device uses.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ProfileRow {
        pub id: Uuid,
        pub name: String,
        /// Whether this device uses it now.
        pub current: bool,
    }

    /// The organization's sessions and this device's profiles.
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct SessionsArea {
        /// Whether the sessions and profiles are read yet.
        pub loaded: bool,
        /// The organization's sessions, of every type.
        pub sessions: Vec<SessionRow>,
        /// The types a new session can be.
        pub session_kinds: Vec<SessionKind>,
        /// The type of session this device opens, which a new session is
        /// unless the person picks another.
        pub session_type: BlockTypeId,
        pub profiles: Vec<ProfileRow>,
    }

    /// Defines `CoreView` and `CoreChanges`, a field of the one for each of the other's, so a
    /// field added to the view is compared and sent on its own with no list to keep in step.
    macro_rules! core_view {
        (
            $(#[$meta:meta])*
            pub struct CoreView {
                $(#[$generation_meta:meta])*
                pub generation: u64,
                $( $(#[$field_meta:meta])* pub $field:ident : $ty:ty ),* $(,)?
            }
        ) => {
            $(#[$meta])*
            #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
            #[schema(unfrozen)]
            pub struct CoreView {
                $(#[$generation_meta])*
                pub generation: u64,
                $( $(#[$field_meta])* pub $field: $ty ),*
            }

            /// What changed of the `CoreView` since the generation a root named (`core`): each
            /// field that changed, whole, and none that did not; every field for a root that
            /// saw none.
            #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
            #[schema(unfrozen)]
            pub struct CoreChanges {
                /// The generation the view comes to with them.
                pub generation: u64,
                $( pub $field: Option<$ty> ),*
            }

            impl CoreView {
                /// What makes `old` into this view: every field when there is none.
                pub fn changes_since(&self, old: Option<&CoreView>) -> CoreChanges {
                    CoreChanges {
                        generation: self.generation,
                        $( $field: match old {
                            Some(old) if old.$field == self.$field => None,
                            _ => Some(self.$field.clone()),
                        } ),*
                    }
                }

                /// Takes in `changes`, coming to their generation.
                pub fn apply(&mut self, changes: CoreChanges) {
                    self.generation = changes.generation;
                    $( if let Some(changed) = changes.$field {
                        self.$field = changed;
                    } )*
                }

                /// Whether this view differs from `other` but for their generations.
                pub fn differs(&self, other: &CoreView) -> bool {
                    false $( || self.$field != other.$field )*
                }
            }
        };
    }

    core_view! {
    /// What the block stack shows the person, a field per area, each the
    /// plain data its area shows; the root words it, and holds what is open
    /// and what is being asked itself. It changes at the rate its slowest
    /// areas do; saving, which is fast, is `saving`.
    pub struct CoreView {
        /// Which change of it this is, which the next `core` call names as
        /// `seen`: never 0.
        pub generation: u64,
        /// The blocks whose changes could not be sent, oldest first.
        pub unsent: Vec<UnsentEdit>,
        /// What the block stack waits for the person to do, which the root
        /// shows its area for; none once an organization's blocks are open.
        pub waits_for: Option<CoreWait>,
        /// The accounts this device keeps.
        pub accounts: Vec<AccountRow>,
        /// Adding an account, while the stack is at it.
        pub signing_in: Option<SigningIn>,
        /// Why adding, opening or removing an account failed last, in words,
        /// until the next attempt.
        pub account_error: Option<String>,
        /// The account's organizations.
        pub organizations: OrganizationsArea,
        /// An account whose sign-in ended, while the host asks the person to
        /// sign in to it again.
        pub reauthenticating: Option<Reauthenticating>,
        /// The organization's invitations.
        pub invitations: InvitationsArea,
        /// The organization's members.
        pub members: MembersArea,
        /// The organization's agents.
        pub agents: AgentsArea,
        /// The person's contacts.
        pub contacts: ContactsArea,
        /// Opening a share link.
        pub share_links: ShareLinksArea,
        /// A block an editor asked to leave, while the host asks to confirm.
        pub leaving: Option<Leaving>,
        /// Whether switching organizations waits for the person to discard the
        /// changes not saved to this device yet (`core-command.confirm-discard`
        /// or `cancel-discard`).
        pub switch_discards: bool,
        /// The recovery phrase, while it is written down.
        pub recovery: RecoveryArea,
        /// Unlocking the account's keys on this device.
        pub unlock: UnlockArea,
        /// Other devices asking to pair with this one, oldest first.
        pub pairing: Vec<PairingRequest>,
        /// The organization whose blocks are open, by name, while one is. Who
        /// is signed in is the account of `accounts` that is `current`.
        pub organization: Option<String>,
        /// Whether the organization is a company's, whose members it invites,
        /// rather than the person's own.
        pub company: bool,
        /// Whether the account is a local one, with no server: it has no
        /// contacts and opens no share links.
        pub local: bool,
        /// Whether the person administers the organization: its members and
        /// invitations.
        pub administrator: bool,
        /// Why the organization's escrow key is not to be trusted yet, while
        /// it is not: the host's own reason, in its words, which the root
        /// shows as it is.
        pub escrow_warning: Option<String>,
        /// The server this build signs in to unless the person names another,
        /// which adding an account offers first.
        pub default_server: Option<DefaultServer>,
        /// Whether the person is choosing a session of the organization open
        /// (`choose-session`), which the root shows once the stack waits for
        /// nothing.
        pub choosing_session: bool,
        /// The organization's sessions and this device's profiles, which the
        /// account's settings at the root keep.
        pub sessions: SessionsArea,
        /// The block of the session this device shows, while the
        /// organization's blocks are open: the root shows its editor
        /// (`editor-of`), filling the window under its own UI.
        pub showing: Option<BlockId>,
        /// The blocks this device keeps hosting with no editor open (Keep hosting), by name,
        /// which the root offers to stop (`core-command.stop-hosting`).
        pub hosting: Vec<HostedBlock>,
    }
    }

    /// The server a build signs in to unless the person names another.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DefaultServer {
        /// Its name, in words.
        pub name: String,
        /// Its address.
        pub url: String,
        /// Whether signing in needs a gateway token.
        pub gateway_required: bool,
    }

    /// A block this device keeps hosting with no editor open (Keep hosting).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct HostedBlock {
        pub block: BlockId,
        pub name: String,
        /// Whether it hosts it now: its component runs and the server names
        /// this device host, rather than standing by while another hosts it.
        pub now: bool,
    }

    /// An editor the stack wants run with no view (`headless`): the root spawns its app, opens
    /// it there (`open-headless`), and lets go of it once it is wanted no more.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct HeadlessEditor {
        /// What the root names it by to `open-headless`, which the stack names it by too: its
        /// editor's id once opened.
        pub key: u64,
        /// The staged app it runs in, by its manifest's id.
        pub app: String,
        /// The app's entry point, as its manifest names it, which the root spawns.
        pub module: String,
        pub role: HeadlessRole,
    }

    /// What a headless editor does.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum HeadlessRole {
        /// Runs a hosted block's host component, `host` of its app's manifest, on `block`
        /// (projects/be3/guides/blocks/hosted.md, "Hosting").
        Host { block: BlockId, host: [u8; 16] },
        /// Makes the dynamic artifact `block` from its source, with the exporter its metadata
        /// names (projects/be3/guides/blocks/host.md, "Artifacts").
        Exporter { block: BlockId },
    }

    /// The headless editors the stack wants run (`headless`).
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct HeadlessEditors {
        /// Which change of them this is, which the next `headless` call names as `seen`: never
        /// 0.
        pub generation: u64,
        pub editors: Vec<HeadlessEditor>,
    }

    /// What the person asked of the block stack, a case per area's request.
    #[derive(Debug, Schema)]
    #[schema(unfrozen, closed)]
    pub enum CoreCommand {
        /// Stop hosting a block kept hosting (`core-view.hosting`).
        StopHosting(BlockId),
        /// Send a block's unsent changes again.
        RestoreUnsent(BlockId),
        /// Drop a block's unsent changes for good, which the root asks the
        /// person to confirm first.
        DiscardUnsent(BlockId),
        /// Open the account of this key, in the organization it was in last.
        OpenAccount(String),
        /// Open the account of this key, choosing its organization afresh.
        ChooseOrganization(String),
        /// Sign out of the account of this key and forget it on this device;
        /// one kept on this device alone takes its blocks with it, which the
        /// root asks the person to confirm first.
        ForgetAccount(String),
        /// Add an account, which `signing-in` shows until it is added or
        /// fails, unless one is being added already.
        AddAccount(NewAccount),
        /// Ask the server now whether the browser sign-in finished, rather
        /// than at its next turn.
        CheckSignIn,
        /// Stop adding an account, and forget why the last attempt failed.
        CancelSignIn,
        /// Leave the account open for the accounts, keeping it on this device.
        SwitchAccount,
        /// List the account's organizations again.
        ReloadOrganizations,
        /// Open the organization, in the session the person used last.
        OpenOrganization(OrganizationId),
        /// Create an organization of this name.
        CreateOrganization(String),
        /// Open the invitation of the link the person pasted: a bearer
        /// secret, so a `password`, zeroed once decoded.
        OpenInvitation(Password),
        /// Open a link the host was opened at (`host.opened-links`): an
        /// invitation's at once, a share's or a contact's once the
        /// organization open is ready, as the host's address names it. A
        /// bearer secret, so a `password`.
        OpenLink(Password),
        /// Join the organization of the invitation opened.
        JoinInvited,
        /// Put the invitation opened aside.
        CancelJoin,
        /// Sign in again to the account `reauthenticating` names, which
        /// `signing-in` shows until it is done.
        Reauthenticate,
        /// List the organization's invitations.
        ListInvitations,
        /// Revoke the invitation of this id.
        RevokeInvitation(Uuid),
        /// List the organization's members.
        ListMembers,
        /// Give a member another role. The host refuses a change of the
        /// person's own role, or one leaving the organization no
        /// administrator, saying why in `members`' error.
        SetMemberRole(RoleChange),
        /// Remove a member from the organization, which the root asks the
        /// person to confirm first.
        RemoveMember(AccountId),
        /// List the organization's agents.
        ListAgents,
        /// Remove an agent from the organization.
        RemoveAgent(AccountId),
        /// Open the contact link the person pasted: a bearer secret, so a
        /// `password`, zeroed once decoded.
        OpenContactLink(Password),
        /// Connect with whoever the contact link opened is from.
        AcceptContact,
        /// Put the contact link opened aside, with who the person last
        /// connected with and why it last failed: the root starts afresh.
        ForgetContactLink,
        /// Remove a contact, which the root asks the person to confirm first.
        RemoveContact(AccountId),
        /// Open the share link the person pasted: a bearer secret, so a
        /// `password`.
        OpenShareLink(Password),
        /// Open what the share link offered.
        AcceptShareLink,
        /// Put the share link offered aside, with what was opened and why it
        /// last failed: the root starts afresh.
        ForgetShareLink,
        /// Leave the block `leaving` names, unless another is asked by then.
        ConfirmLeave(BlockId),
        /// Stay in it.
        CancelLeave,
        /// Choose another organization: at once if every change is saved to
        /// this device, else once the person discards those not saved
        /// (`core-view.switch-discards`).
        SwitchOrganization,
        /// Discard the changes not saved to this device, and switch
        /// organizations as `core-view.switch-discards` waits to.
        ConfirmDiscard,
        /// Keep them, and stay in the organization open.
        CancelDiscard,
        /// Confirm the recovery phrase with the words at `checked`, typed in
        /// that order and separated by spaces: a secret.
        ConfirmRecovery(Password),
        /// Make a new recovery phrase in place of the one shown.
        NewRecoveryPhrase,
        /// Keep the recovery phrase the account had, making no new one.
        CancelRecovery,
        /// Unlock the account's keys with its recovery phrase: a secret.
        UnlockWithPhrase(Password),
        /// Withdraw the pairing code out.
        CancelPairing,
        /// Approve a device's pairing request with the code it shows.
        ApprovePairing(PairingApproval),
        /// Choose another session of the organization open.
        ChooseSession,
        /// Stop choosing a session, back in the one open.
        CloseSessions,
        /// Open the session of this id.
        OpenSession(Uuid),
        /// Open a new session of this type.
        NewSession(BlockTypeId),
        /// Use the profile of this id on this device.
        UseProfile(Uuid),
        /// Make a new profile, and use it on this device.
        NewProfile,
    }

    // unsafe(memory)
    /// Each secret it carries is a `Password` (a link, a phrase, a pairing code, a gateway
    /// token), which zeroes itself when dropped, so it may be a `#[secret]` argument.
    unsafe impl be_wasm_ops::ZeroesOnDrop for CoreCommand {}

    /// What the person asked of the block stack that makes a secret the host
    /// hands them, which `make-secret` answers with.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum SecretCommand {
        /// Make an invitation into the organization: its link.
        InviteMember,
        /// The link of the invitation of this id again, while it is one of
        /// the person's own and still open.
        InvitationLink(Uuid),
        /// Make an agent of this name: its credentials.
        CreateAgent(String),
        /// Make a contact link, which whoever holds it may connect with the
        /// person by.
        ContactLink,
        /// The recovery phrase being written down, which the host keeps until
        /// it is confirmed, so it may be had again.
        RecoveryPhrase,
        /// A pairing code for this device, putting one out: a new one
        /// replaces any already out. One nobody waits for any more when the
        /// host answers (`answer_secret` says so) the host withdraws.
        PairingCode,
    }

    /// Which gestures over a pan-and-zoom editor's content move the root's
    /// camera of it, as its manifest's `pan` capability says.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum PanMode {
        /// The wheel, a pinch, and a middle or Space drag.
        TwoFinger,
        /// No gesture: only the editor's own controls move its view.
        None,
        /// Also a plain drag, or one finger, when the editor asks
        /// (`view-change.pan-drag`) for a press on nothing of its own.
        OneFinger,
    }

    /// What the root spawns to show a block: the staged app and its entry
    /// point, by the ids its manifest gives them.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct EditorApp {
        pub app: String,
        pub module: String,
        /// The editor, as its app's manifest names it (an `editor-id`): what
        /// a placement naming an editor is compared with.
        pub editor: Uuid,
        /// The app's name, in words, as its manifest gives it.
        pub name: String,
        /// Whether the editor draws a preview of its block (its manifest's
        /// views name `preview`), which a child placed as one shows.
        pub preview: bool,
        /// Whether the editor pans and zooms its own world (its manifest's
        /// `pan-and-zoom` capability): placed with an intrinsic size, the
        /// root tells it the part of its world it shows
        /// (`screen-request.view-frame`, with the screens it asks for)
        /// rather than laying it out at that size and drawing it at its
        /// place's zoom.
        pub pan_and_zoom: bool,
        /// Which gestures over its content move the root's camera of it
        /// (its manifest's `pan` capability).
        pub pan: PanMode,
        /// Whether the host shows the windows the editor opens from its
        /// main view as its own, as a desktop shows its shell's: the root
        /// asks the view with windows (`screen-request.windows`) and floats
        /// each window the editor opens (`window-request.open`).
        pub hosts_windows: bool,
        /// The extensions its manifest names (`be3:desktop`), each of which the root asks the
        /// host to grant the app's instance as it spawns it (`be3:sandbox`'s
        /// `grant.extension`).
        pub extensions: Vec<String>,
    }

    /// A block the root shows in an editor, as its placement names it.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct ShownBlock {
        pub block: BlockId,
        /// The editor asked for (an editor's id in its app's manifest), as a
        /// child's placement may name one: none for the editor the host
        /// chooses, the session's own for its block, else the type's default.
        pub editor: Option<Uuid>,
        /// The block the editor is shown through, as a child's placement may
        /// name one.
        pub view_block: Option<BlockId>,
    }

    /// What a child the root opens an editor for shows: a block, or a
    /// dialog an app runs for its placer, a picker, a rename form or an
    /// Export dialog (the app protocol's `child-content`, be-sdk-api's
    /// `ChildContent`, in be-wasm-ops' encoding), which the host opens in
    /// the editor that runs it, as be-host does: the editor accepting
    /// `pick` or `rename`, or the one declaring the export's exporter.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Shown {
        Block(ShownBlock),
        Dialog(ShownDialog),
    }

    /// A dialog a child shows.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ShownDialog {
        /// What it runs: the app protocol's `child-content`, in be-wasm-ops' encoding.
        pub content: Vec<u8>,
        /// Whether it opens as a sheet, laid out for touch, as be-host opens a dialog placed in
        /// a view anchored to an edge of its owner's (a phone's sheet).
        pub sheet: bool,
        /// For a host panel the root draws, whether it is done with: a pick from the host's
        /// menu, or Escape in it, which the host tells its placer as the dialog's answer
        /// (`child-status.dialog`), as be-host tells it of its own panel.
        pub done: bool,
    }

    /// An editor the host opened in an app the root spawned.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct OpenedEditor {
        /// Its instance, as the app protocol names it (`editor-instance-id`):
        /// what the root's screens of it name.
        pub editor: u64,
        /// The frames that open it, which the root sends the app before
        /// anything that names it.
        pub frames: Vec<Vec<u8>>,
        /// The name of the app it opened in, as its manifest says: the
        /// label of the pane each screen of the app shows in, as be-host
        /// labels its own.
        pub name: String,
    }

    /// Frames for one app the root spawned.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct RelayedFrames {
        pub instance: u64,
        pub frames: Vec<Vec<u8>>,
        /// Why the editors in the app broke the app protocol, after the frames: they are served
        /// no more, and the root stops the app, as be-host stops an app of its own that breaks
        /// it.
        pub broke: Option<String>,
    }

    /// An editor the host opened in an app the root spawned.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct OpenedIn {
        /// The op of the app's sandbox `instance` resource.
        pub instance: u64,
        /// The editor's instance, as `opened-editor` named it.
        pub editor: u64,
    }

    /// What the editors the stack serves asked to close (the app protocol's
    /// `close-editor`), which the root does: the session's editor closing
    /// itself closes the host as the root's own Close does, and an editor the
    /// shell or its placer closed goes from the place showing it. With it,
    /// how the session's editor lays out, which the root tells every app it
    /// embeds.
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct EditorAsks {
        /// Which change of it this is, which the next `editor-asks` call names as
        /// `seen`: never 0.
        pub generation: u64,
        /// How many times the session's editor closed itself: the root closes
        /// the host each time it counts one more.
        pub session_closes: u64,
        /// The editors the shell or a placer closed, which the root lets go of
        /// the places of; each goes from here once the root closed it
        /// (`close-editor`).
        pub editors: Vec<OpenedIn>,
        /// Whether the session's editor, the shell, said it lays out as on a
        /// phone (`set-phone-layout`): the root tells every app it embeds
        /// with its frame (`frame-spec.phone`), as be-host tells its own.
        pub phone_layout: bool,
    }

    /// A child an editor the host opened placed (the app protocol's
    /// `child-placement`, which the root reads), as the root shows it.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ShownChild {
        /// The child's id, as the placement names it (`child-id`).
        pub child: u64,
        /// The block it shows, as its placement names it, for a block child
        /// the root opens an editor for: the host words its status from the
        /// editor that edits it (`editor-of`) until that editor is open, as
        /// be-host knows a child's editor before it opens (a canvas sizes a
        /// new card by its `resize`).
        pub shows: Option<Shown>,
        /// The program window it shows, for a window child
        /// (`child-content.window`), with what the window says of itself,
        /// which its status is worded from. The root closes it when its
        /// placer asks to close the child (`shell-message.close-child`).
        pub window: Option<ShownWindow>,
        /// The editor that shows it, once the host opened it (`open-editor`)
        /// in an app the root spawned for it: none while that is under way,
        /// or when the root shows nothing of it.
        pub shown_in: Option<OpenedIn>,
        /// Whether it takes input where it is placed rather than leaving it
        /// to its placer: a child placed active, live or in place.
        pub active: bool,
        /// Why the root shows nothing of it, said for the person to read:
        /// its app could not start or stopped, or the root shows no such
        /// child yet.
        pub error: Option<String>,
        /// How the root shows a child placed as a preview.
        pub preview: ShownPreview,
        /// For a child placed as a preview whose editor painted its preview
        /// view, the picture of it its placer draws: the host offers the
        /// placer's app a copy of what that surface shows as this image (the
        /// app protocol's `child-preview.image`). The root names a new image
        /// each time the editor presents the view anew.
        pub picture: Option<PreviewPicture>,
        /// The size it wants, in its placer's view's points: for a child placed
        /// to fit its content (`child-placement.fit`), the room it took once
        /// it drew, else the size its editor's content wants, as it told the
        /// shell (`shell-message.intrinsic-size`), which a canvas fits a new
        /// card to (the app protocol's `child-status.intrinsic`).
        pub intrinsic: Option<ViewSize>,
        /// For a child that takes its placer's frame (placed active or live,
        /// not taken back), the menu of the editor drawing that frame's
        /// chrome, the innermost child taking it in turn, which its placer
        /// may show (the app protocol's `child-status.menu`, as that editor
        /// told it: be-sdk-api's `Vec<MenuItem>` in be-wasm-ops' encoding);
        /// empty for none. A pick
        /// from it the placer says (`shell-message.child-menu-pick`) reaches
        /// that editor.
        pub menu: Vec<u8>,
    }

    /// A picture of a child's preview view (`shown-child.picture`).
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct PreviewPicture {
        /// The surface of the instance `shown-child.shown-in` names that
        /// shows the preview view, as its app presented it last; none for a
        /// block's kept thumbnail, which the host offered already (the
        /// root's `stack.thumbnail`).
        pub surface: Option<u32>,
        /// The image the placer's app imports it as (`import-texture`), new
        /// for each frame the view is presented with.
        pub image: u64,
        /// Its size once the host offered it to the placer's app, which may
        /// import it from then on: none while it is being offered, or could
        /// not be (`host.offer-picture`).
        pub offered: Option<PictureSize>,
    }

    /// The size in pixels of a picture the host offered an app.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen)]
    pub struct PictureSize {
        pub width: u32,
        pub height: u32,
    }

    /// How the root shows a child placed as a preview (the app protocol's
    /// `child-mode.preview`).
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum ShownPreview {
        /// It is not placed as one: the root runs its editor where it is.
        None,
        /// Its editor's preview view, which its placer draws as a picture
        /// (`shown-child.picture`) once the editor painted it.
        View,
        /// Its editor draws no preview, so its placer draws the block's
        /// name in its place.
        Label,
    }

    /// A program window a child shows (`shown-child.window`): the host's id of it, and what it
    /// says of itself as the host last told (`host.windows`), none while the host tells nothing
    /// of it.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ShownWindow {
        pub id: u64,
        pub state: Option<WindowState>,
    }

    /// What a program window says of itself, as its host keeps it: what its placer's status of
    /// it says (the app protocol's `child-status`: title, icon, group, raises, bell, minimizes,
    /// full screen, notice and menu ask), and the size its program asks for.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct WindowState {
        pub title: String,
        pub icon: Option<WindowIcon>,
        /// The program it belongs to, which its placer groups its windows by: empty for none.
        pub group: String,
        pub raised: u64,
        pub rung: u64,
        pub minimized: u64,
        pub fullscreen: bool,
        pub notice: Option<String>,
        pub menu_asked: Option<WindowMenuAsk>,
        /// The size its program asks for, in points, once it asked one.
        pub intrinsic: Option<ViewSize>,
    }

    /// A program window's icon, as RGBA pixels.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct WindowIcon {
        pub width: u32,
        pub height: u32,
        pub rgba: Vec<u8>,
    }

    /// A program window's ask for its tab's menu (the app protocol's `menu-ask`): counting up with
    /// each ask, and where, in the window's points.
    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct WindowMenuAsk {
        pub asked: u64,
        pub x: f32,
        pub y: f32,
    }

    /// A size in a view's points.
    #[derive(Clone, Copy, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ViewSize {
        pub width: f32,
        pub height: f32,
    }
}

/// The block stack as an instance of its own, which the root guest spawns and talks to
/// (projects/be3/plans/host_as_platform_adapter.md, The block stack): it keeps the person's blocks in the directory
/// its spawner granted it (`/data`), syncs them with their server and runs their type modules
/// through the sandbox it was granted.
#[be_wasm_ops::interface(package = "be3:stack", export)]
pub mod stack {
    use super::types::BlockCatalog;
    use super::types::CoreChanges;
    use super::types::CoreCommand;
    use super::types::CoreSecret;
    use super::types::EditorApp;
    use super::types::EditorAsks;
    use super::types::HeadlessEditors;
    use super::types::HeldLayers;
    use super::types::HeldRemap;
    use super::types::InStep;
    use super::types::Lifecycle;
    use super::types::OpenableBlock;
    use super::types::OpenedEditor;
    use super::types::OpenedIn;
    use super::types::PushEndpoint;
    use super::types::ReceivedPush;
    use super::types::RelayedFrames;
    use super::types::SavingState;
    use super::types::SecretCommand;
    use super::types::SettingsKind;
    use super::types::SettingsWrite;
    use super::types::Shown;
    use super::types::ShownChild;
    use super::types::ShownNotices;
    use super::types::ShownNotification;
    use super::types::ThumbnailRead;
    use super::types::ViewSize;
    use be_wasm_ops::ids::BlockId;
    use be_wasm_ops::ids::Hash;
    use be_wasm_ops::ids::OrganizationId;
    use be_wasm_schema::Schema;

    /// An app staged on this device, which the stack knows the block types of.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct StagedApp {
        /// Its manifest's name among the staged files.
        pub name: String,
        /// The manifest's text.
        pub manifest: String,
        /// The session tag of its type module, if it has one: the hash staged beside the module
        /// (`NAME.sha256`), which a replica's state is saved under (projects/be3/guides/type_modules.md).
        pub type_module_tag: Option<Hash>,
    }

    /// The kind of device the stack runs on, which a device profile it makes for it takes.
    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum DeviceClass {
        #[default]
        Desktop,
        Phone,
        Tablet,
        /// A tablet with an e-paper display.
        EpaperTablet,
    }

    /// The dev workspace a stack opens (be-host's `--dev-workspace`).
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DevWorkspace {
        /// The server its account is on: a test's (`--dev-workspace=URL`), else a local
        /// account named Dev, added if this device keeps none.
        pub server: Option<String>,
        /// The token the account at `server` signs in with, which a test's server issues.
        pub token: Option<String>,
    }

    /// What a stack starts with.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct StartConfig {
        /// The dev workspace to open, if any: its account opens on its first organization.
        pub dev_workspace: Option<DevWorkspace>,
        /// The kind of device it runs on.
        pub device: DeviceClass,
        /// Whether the session's editor is the desktop shell (be-host's `--desktop`), which shows
        /// the windows its programs open as a desktop's own.
        pub desktop: bool,
        /// The name the device profile and session it makes for this device take, as its host
        /// names the device ("Desktop", "Phone", or "Browser" on the web).
        pub device_name: String,
        /// The apps staged on this device.
        pub apps: Vec<StagedApp>,
        /// The build's metadata (be-lib-build-id's `FILE`), if the stack is to know it.
        pub build: Option<String>,
        /// The offset of the person's time zone from UTC, in seconds.
        pub utc_offset: i32,
    }

    // The editors the stack opens in apps the root spawned.

    pub trait Stack {
        /// Starts the stack for `config`: from then on it runs the block stack for the account
        /// and organization the person has open, stopping it and starting it again as they open
        /// another, so the account's secrets never leave it. A stack already running is stopped
        /// first, as `stop` does without waiting for it: the new one opens the store once the
        /// last one let it go. Answers once the stack for the organization open on this device,
        /// if one is, started; when the organization must be listed first (the dev workspace's,
        /// or none was open), it answers before any stack runs, which starts once it opens.
        async fn start(config: StartConfig);
        /// Stops the stack, starting none for an organization opened after until `start`: what
        /// its open blocks hold is kept on this device, and it answers once
        /// its worker ended, so the spawner may let the instance go without losing an edit. Answers
        /// at once when no stack runs.
        async fn stop();
        /// Whether the person's changes are saved, once it differs from the
        /// generation `seen`: at once for any other generation, such as 0.
        #[standing]
        async fn saving(seen: u64) -> SavingState;
        /// What changed of what the stack shows the person since the generation `seen`, once
        /// something did: every field for a generation it does not hold, such as 0.
        #[standing]
        async fn core(seen: u64) -> CoreChanges;
        /// Does what the person asked; what it changed `core` shows. It answers at once. A command
        /// naming what the view no longer lists (it went while the person was asked) changes
        /// nothing: a block, an account, a contact by its account, a pairing request by its id, or
        /// a block to leave that `leaving` no longer names. A secret in it (`add-account`'s
        /// gateway token, a pasted link, a recovery phrase) is zeroed once decoded.
        async fn ask_core(#[secret] command: CoreCommand);
        /// Makes the secret `command` asks for and hands it over once made, then lets go of it:
        /// none if it cannot be made, why reaching `core`. Cancelled before the stack took it, it
        /// is never made; a secret made once the caller no longer waits for it is lost for good,
        /// and one that cannot be had again the stack undoes: an agent it just made it removes,
        /// saying so in `agents`' error, and a pairing code it withdraws.
        async fn make_secret(command: SecretCommand) -> Option<CoreSecret>;
        /// The stack's notices, once they differ from those of the generation `seen`: at once for
        /// any other generation, such as 0.
        #[standing]
        async fn notices(seen: u64) -> ShownNotices;
        /// The person dismissed the notice `id`, or did what it offered, which the root did: the
        /// stack lets it go, and an account's notice from the server it dismisses there too. A
        /// notice already gone changes nothing.
        async fn dismiss_notice(id: u64);
        /// Tells the stack what happened to the app it runs in (`Lifecycle`), as the platform
        /// tells its host, which its root relays. It answers at once.
        async fn lifecycle(change: Lifecycle);
        /// What drive waits on of it (`InStep`), once it differs from the generation `seen`: at
        /// once for any other generation, such as 0. An owed seal is work to wait for while a
        /// hurried stretch lasts (`Lifecycle::Hurried`).
        #[standing]
        async fn in_step(seen: u64) -> InStep;
        /// The server's public key, which a push subscription is made with (VAPID), or why the
        /// stack could not ask for it.
        async fn push_key() -> Result<Vec<u8>, String>;
        /// Registers this device's push endpoint for the account signed in, or says why not.
        async fn register_push(endpoint: PushEndpoint) -> Result<(), String>;
        /// Forgets the push endpoint at `address` for the account signed in, or says why not.
        async fn unregister_push(address: String) -> Result<(), String>;
        /// The address a distributor gave this device for its pushes (Android's UnifiedPush), or
        /// none once it took it back: the stack keeps it beside the keys it makes for this device
        /// (RFC 8291) and registers the endpoint for the account signed in, or forgets the one it
        /// registered, or says why not.
        async fn set_push_address(address: Option<String>) -> Result<(), String>;
        /// Opens a push this device received, by the stack's own clock: the notification to show,
        /// or none where this device cannot open it (it does not decrypt with this device's keys,
        /// it was shown already, no key yet, another block's, too old, no stack running).
        async fn open_push(push: ReceivedPush) -> Option<ShownNotification>;
        /// The browser sign-in pages the stack asked to open since this was last answered, oldest
        /// first, which the root opens through its host's `open-page` as sign-in pages: answered
        /// once there are some.
        #[standing]
        async fn sign_in_pages() -> Vec<String>;
        /// The names of `blocks`, in their order, as the graph holds them: none for one it does
        /// not list or that has no name.
        async fn block_names(blocks: Vec<BlockId>) -> Vec<Option<String>>;
        /// The catalog of the apps staged on this device, once it differs from the generation
        /// `seen`: at once for any other generation, such as 0.
        #[standing]
        async fn block_types(seen: u64) -> BlockCatalog;
        /// The blocks quick open offers for `text`: those the graph holds whose names match it,
        /// those open in an editor first, then the search index's hits in content, once the
        /// index answered; every block it holds, by name, for no text.
        async fn find_blocks(text: String) -> Vec<OpenableBlock>;
        /// The kept thumbnail of `block`, placed as a preview, or why its preview is drawn live
        /// or drawn anew (projects/be3/guides/blocks/host.md, "Thumbnails").
        async fn thumbnail(block: BlockId) -> ThumbnailRead;
        /// Keeps `picture` (PNG, `width` by `height` pixels) as `block`'s thumbnail, drawn by
        /// the editor of `app` from `source` (as `thumbnail` answered before the drawing
        /// began): shared with the block's other readers where this account may edit it, else
        /// kept for this device alone. Answers why it was not kept.
        async fn keep_thumbnail(
            block: BlockId,
            app: String,
            source: Vec<u8>,
            width: u32,
            height: u32,
            picture: Vec<u8>,
        ) -> Result<(), String>;
        /// Writes the next chunk of a file dropped on an editor of `block` into a part of the
        /// block, sealed under the block's key, as the root reads it from the host
        /// (`host.read-dropped`): `writer` is the root's number for the file, its first chunk
        /// starts the part and its `last` finishes it. Answered once the chunk is sealed, the
        /// last with the part (be-block-store's `PartRef` in be-wasm-ops' encoding), which the
        /// block's open replica holds until a commit of the block names it or the replica goes:
        /// a child the editor makes of it reuses it. Refused for a block no editor has open.
        async fn store_dropped(
            block: BlockId,
            writer: u64,
            chunk: Vec<u8>,
            last: bool,
        ) -> Result<Option<Vec<u8>>, String>;
        /// Opens `block` as the editor `opener` names asked to (its `open-block` action), or as
        /// the session's editor would for none: the nearest editor placing it that shows blocks
        /// shows it, as the stack routes an editor's own.
        async fn open_block(opener: Option<OpenedIn>, block: OpenableBlock);
        /// Opens `block` of `organization` as a pressed notification asks (the session's editor
        /// shows it): the organization opened first if another is, and the block once the stack
        /// lists it. Answered once it opened, or why not: no such organization of the account's,
        /// or not listed within `PRESSED_PATIENCE` on the stack's clock.
        async fn open_pushed(organization: OrganizationId, block: BlockId) -> Result<(), String>;
        /// `kind` as the stack holds it, once it differs from the generation `seen`: at once for
        /// any other generation, such as 0. The stack holds the blocks of `kind`'s layers that the
        /// account's settings at the root name for this device (the profile's and every
        /// device's), read again as they change.
        #[standing]
        async fn held_settings(kind: SettingsKind, seen: u64) -> HeldLayers;
        /// The remaps the host runs, once they differ from the generation `seen`: at once for any
        /// other generation, such as 0. The stack holds the remapper block the input settings it
        /// holds name (`held-settings`), read again as it changes.
        #[standing]
        async fn remap_run(seen: u64) -> HeldRemap;
        /// Writes `writes` in order, each to the layer it names, or to the other while only that
        /// has a block: kept until the layer's block holds them, and sent again over what it
        /// holds as the stack restarts. Refused whole, writing none, if any write's settings do
        /// not decode as `kind`'s.
        async fn write_settings(
            kind: SettingsKind,
            writes: Vec<SettingsWrite>,
        ) -> Result<(), String>;
        /// The editor that shows `shown`, or why none does: no app edits its
        /// block's type, or the person may not view it.
        async fn editor_of(shown: Shown) -> Result<EditorApp, String>;
        /// Opens `shown`'s editor in the app the root spawned as `instance` (the
        /// op of its sandbox `instance` resource), which must run the app that
        /// `editor-of` names for it, and may run others the stack opened there.
        /// The stack serves what the editor asks of it from then on (blocks, host services, the
        /// network, debug and the published interfaces), as be-host serves an app of its own, until
        /// the app stops: everything the app sends on the editor's ops and on those it starts under
        /// them the root forwards (`forward`), and what the stack answers (`forwarded`) it sends the
        /// app unread. The stack's ops carry be-wasm-ops' `RELAYED_BIT`, so they never meet the
        /// root's.
        async fn open_editor(instance: u64, shown: Shown) -> Result<OpenedEditor, String>;
        /// The editors the stack wants run with no view, once they differ from the generation
        /// `seen`: at once for any other generation, such as 0. The root spawns each one's app,
        /// opens it (`open-headless`), and lets go of it once it is listed no more.
        #[standing]
        async fn headless(seen: u64) -> HeadlessEditors;
        /// Opens the headless editor `key` (`headless`) in the app the root spawned as
        /// `instance`, which runs its app, as `open-editor` opens one with a view: the root runs
        /// it with no screens, forwarding and relaying its frames as an editor's.
        async fn open_headless(instance: u64, key: u64) -> Result<OpenedEditor, String>;
        /// Tells the stack the headless editor `key` failed, for `why`: its app's open was
        /// refused or it stopped. The stack stops wanting it (`headless`) and starts it again
        /// only once its block stops being one this device hosts and becomes one again.
        async fn headless_failed(key: u64, why: String);
        /// Hands the stack what the editor `editor`, opened in the root's
        /// `instance`, told the shell that the stack acts on (be-sdk-api's
        /// `Vec<ShellMessage>`, in be-wasm-ops' encoding): for a dialog
        /// (`shown.dialog`), what its placer's status says: the block it picked
        /// (`picked`), its answer (`close-dialog`), whether it takes Escape
        /// itself (`handles-dismiss`), and whether it shows as a card
        /// (`show-card`); for any editor, a program window it placed it asks to
        /// close (`close-child`, of a child whose `shown-child.window` names it),
        /// and what it copied (`copy`), for the clipboard.
        /// The root acts on the rest itself, and the stack drops any other.
        async fn tell_shell(instance: u64, editor: u64, messages: Vec<u8>);
        /// Closes the editor `editor` the stack opened in the root's `instance`:
        /// the stack stops serving it, drops what it held for it, and closes it in
        /// the app (the app protocol's `close`), which keeps running its other
        /// editors. The root calls it once no place shows the editor.
        async fn close_editor(instance: u64, editor: u64);
        /// What the editors it serves asked to close (`EditorAsks`), once it differs
        /// from the generation `seen`: at once for any other generation, such as 0.
        #[standing]
        async fn editor_asks(seen: u64) -> EditorAsks;
        /// Lets go of every editor the stack opened in the root's `instance`, which stopped or which
        /// the root let go of: the stack stops serving them and drops what it held for them (their
        /// replicas and the blocks it listed for them). The root calls it once the instance is gone.
        async fn let_go(instance: u64);
        /// The frames for the stack of the app the root spawned as `instance`, in
        /// the order it sent them: be-wasm-ops frames, each as it encoded it.
        /// The stack ignores those for an instance it opened no editor in, or
        /// that the root let go of (`let-go`).
        async fn forward(instance: u64, frames: Vec<Vec<u8>>);
        /// What the stack sent the apps the root spawned since the last call,
        /// each app's in order: be-wasm-ops frames, each as the stack encoded it.
        /// Answered once there are some.
        #[standing]
        async fn forwarded() -> Vec<RelayedFrames>;
        /// The children the editor `editor`, opened in the root's `instance`,
        /// placed in its view `view` (a `view-id`), as the root shows them now:
        /// every one, each time any changed. The stack tells the editor each
        /// child's status from it (the app protocol's `child-status`, with what
        /// the manifest of the app shown in it says), until the next call for
        /// that view; a child left out it no longer reports.
        async fn show_children(instance: u64, editor: u64, view: u64, children: Vec<ShownChild>);
        /// Tells the editor `editor`, opened in the root's `instance`, what the
        /// root saw that the app protocol says as an `editor-event` (be-sdk-api's
        /// `EditorEvent`, in be-wasm-ops' encoding, as `dock` carries its
        /// updates): the keyboard went into a child it placed (`child-focused`),
        /// a child asked for its details (`child-details`), the person picked
        /// from a menu of its that a dock or a placer showed (`menu-pick`), or a
        /// block is dragged over one of its views (`drag`). The stack sends it as
        /// be-host sends its own editors those, and drops any other.
        async fn tell_editor(instance: u64, editor: u64, event: Vec<u8>);
        /// Hands the editor `editor`, opened in the root's `instance`, how the
        /// sound it plays plays, as the root's host said (`be3:root`'s
        /// `host.audio`): be-sdk-api's `AudioStatus`, in be-wasm-ops' encoding,
        /// which the stack answers its `audio-status-watch` with, as be-host
        /// answers its own editors'.
        async fn audio_status(instance: u64, editor: u64, status: Vec<u8>);
        /// Asks an editor the stack opened in an app the root spawned to show one of the host
        /// panels (the app protocol's `host-panel`, be-sdk-api's `HostPanel`, in be-wasm-ops'
        /// encoding), as be-host asks its shell when its menu opens one: the root asks the
        /// editor showing its session's block. The stack drops a panel it cannot read.
        async fn show_panel(instance: u64, editor: u64, panel: Vec<u8>);
        /// Tells the editor `editor`, opened in the root's `instance`, the size
        /// it is laid out at as a child placed with an intrinsic size
        /// (`child-placement.intrinsic`), which the root draws at its place's
        /// zoom: the app protocol's `editor-event.resized`, as be-host tells a
        /// child it lays out so. The root calls it once the size changed.
        async fn assign_size(instance: u64, editor: u64, size: ViewSize);
        /// Hands the editor `editor`, opened in the root's `instance`, the dock
        /// updates the root's docks made for it (projects/be3/guides/apps/children.md, Docks
        /// across apps), in order: the app protocol's `list<dock-update>`
        /// (be-sdk-api's `DockUpdate`) in be-wasm-ops' encoding
        /// (`be_wasm_ops::encode`), as `fonts` is. The stack answers the editor's
        /// `dock-watch` with them, as it does those of its own docks.
        async fn dock(instance: u64, editor: u64, updates: Vec<u8>);
    }
}

/// What runs the stack's instance: its exports (`stack`), served by `guest`.
pub fn executor<G: stack::exports::Guest>(guest: G) -> ops::guest::Executor {
    let guest = std::rc::Rc::new(guest);
    ops::guest::Executor::new(Box::new(move |resources, started| {
        let mut started = started;
        stack::exports::dispatch(&guest, resources, &mut started).unwrap_or(
            ops::guest::Serve::Done(ops::Outcome::Err(ops::OpError::Unsupported)),
        )
    }))
}

/// How many calls of `services` wait for their answer at most, each side bounding its own: past
/// it the stack's editors' asks wait in their queue, the oldest dropped, and its root refuses
/// another.
/// How long a pressed notification's block may take to open (`open-pushed`): its organization
/// opened and listed, on the stack's clock.
pub const PRESSED_PATIENCE: std::time::Duration = std::time::Duration::from_secs(30);

pub const MAX_SERVICE_REQUESTS: usize = 64;

/// What the stack's instance asks of the platform for the editors it serves, which only the
/// platform does: a file picked or saved, a link opened, a copy put on the clipboard, an app's
/// staged data read. Its root
/// serves it on the instance's own channel, doing each with its own host, as an interface a
/// spawner hands its child (projects/be3/decisions/a_grant_is_an_interface_a_spawner_hands_its_child.md),
/// each call answered when done. Every call names the root's instance the asking editor runs in,
/// the instance's word: neither the root nor the host checks it against the editors the stack
/// opened, and the host takes only the app it runs from it (a dialog's, which names it where the
/// platform can); what each carries is the app protocol's own encoding,
/// which this interface does not read. At most one pick or save of an editor waits (the
/// instance's to keep), and the root refuses a call past `MAX_SERVICE_REQUESTS` waiting.
#[be_wasm_ops::interface(package = "be3:stack")]
pub mod services {
    use be_wasm_ops::ids::BlockId;

    // Each names the root's instance the editor runs in and `app`, the staged app the stack
    // opened the editor in, which the root checks the instance runs, refusing the call
    // (`denied`) if it does not.
    pub trait Services {
        /// Asks the person to pick a file (be-sdk-api's `FileFilter`) for an editor of `block`:
        /// answered once picked with be-sdk-api's `StoredPick`, the file stored as a part of
        /// `block` as a dropped one is (`store-dropped`), which the root reads from its host a
        /// chunk at a time.
        /// Standing: it waits for a person to choose, which is no work of the host's.
        #[standing]
        async fn pick_file(instance: u64, app: String, block: BlockId, filter: Vec<u8>) -> Vec<u8>;
        /// Asks the person where to save `file` (be-sdk-api's `SavedFile`): answered with the
        /// `FileSave`.
        /// Standing: it waits for a person to choose, which is no work of the host's.
        #[standing]
        async fn save_file(instance: u64, app: String, file: Vec<u8>) -> Vec<u8>;
        /// Opens `url` in the person's browser, as an app's link. It answers at once.
        async fn open_link(instance: u64, app: String, url: String);
        /// Turns this device's notifications on or off (`be3:account`'s push switch), which the
        /// platform does: answered once done, or why not. Whether they are on comes back as
        /// `Lifecycle::PushDevice`.
        async fn set_push_device(instance: u64, app: String, on: bool) -> Result<(), String>;
        /// Puts what an editor copied on the clipboard, every representation rendered
        /// (be-sdk-api's `ClipItem`s). It answers at once.
        async fn copy(instance: u64, app: String, items: Vec<Vec<u8>>);
        /// Reads the app's staged data, which a guest cannot fetch itself: its listing for no
        /// `path`, else the file `path` among its files, or why not (be-sdk-api's
        /// `host-services.list-data` and `read-data`).
        async fn read_data(
            instance: u64,
            app: String,
            path: Option<String>,
        ) -> Result<Vec<u8>, String>;
    }
}

pub use stack::{DevWorkspace, DeviceClass, StagedApp, StartConfig};
pub use types::{
    AccountRow, AgentCredentials, AgentRow, AgentsArea, BlockCatalog, BrowserSignIn, ContactCard,
    ContactMismatch, ContactRow, ContactsArea, CoreChanges, CoreCommand, CoreSecret, CoreView,
    CoreWait, DefaultServer, EditorApp, EditorAsks, FoundApp, HeadlessEditor, HeadlessEditors,
    HeadlessRole, HeldLayers, HeldRemap, HostedBlock, InStep, Invitation, InvitationRow, InvitationState,
    InvitationsArea, LayerSettings, Leaving, Lifecycle, MemberRole, MemberRow, MembersArea,
    NewAccount, Notice, OpenableBlock, OpenedEditor, OpenedIn, OrganizationRow, OrganizationsArea,
    OrganizationsListed, PairingApproval, PairingRequest, PanMode, PictureSize, PreviewPicture,
    ProfileRow, PushDeviceState, PushEndpoint, PushService, Reauthenticating, ReceivedPush,
    RecoveryArea, Refusal, RelayedFrames, RemapRun, RoleChange, SavingState, SecretCommand, ServerAccount,
    SessionKind, SessionRow, SessionsArea, SetAside, SettingsKind, SettingsLayer, SettingsWrite,
    ShareAccess, ShareLinksArea, SharePreview, Shown, ShownBlock, ShownChild, ShownDialog,
    ShownNotices, ShownNotification, ShownPreview, ShownWindow, SigningIn, StoredThumbnail,
    SyncState, ThumbnailRead, UnlockArea, UnsentEdit, ViewSize, WindowIcon, WindowMenuAsk,
    WindowState,
};
