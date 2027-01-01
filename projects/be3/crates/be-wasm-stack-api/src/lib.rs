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

/// What the person is told of a server that runs another build than this device.
pub const OTHER_BUILD: &str = "This app and the server are different versions.";

/// What the stack says of itself and of the editors it opens in apps the root spawned, defined
/// here once, which `be3:root` names too where the root and its host speak of the same.
pub mod types {
    use be_lib_ui_types::{DisplayConfig, GlassUse, InputConfig, PreferenceLayer};
    use be_wasm_host_types::{PictureSize, ViewSize, WindowState};
    use be_wasm_ops::ids::AccountId;
    use be_wasm_ops::ids::BlockId;
    use be_wasm_ops::ids::BlockTypeId;
    use be_wasm_ops::ids::OrganizationId;
    use be_wasm_schema::Schema;
    use uuid::Uuid;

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
        /// Its server runs another build, which takes nothing of this one's, with this many
        /// changes waiting to be sent.
        OtherBuild(u32),
        /// It stopped syncing, for this reason, in words for the person.
        Failed(String),
    }

    /// What stands between the person and the session of the organization open, while none shows and
    /// nothing waits for the person (`core-view.opening`).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Opening {
        /// Work under way, which ends in the session or in a failure: all the root says loads.
        UnderWay(OpeningWork),
        Failed(OpeningFailure),
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum OpeningWork {
        /// The stack starts, and reads what this device keeps.
        Starting,
        /// It reaches its server for the first time.
        Connecting,
        /// It reads the account's settings, which name the session.
        ReadingSettings,
    }

    /// Why no session opens.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct OpeningFailure {
        pub why: NotOpened,
        /// The same as the stack had it, for a report.
        pub detail: String,
        /// When it tries again by itself: none for what an instance started in its place would.
        pub tries: Option<Tries>,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum NotOpened {
        /// What this device keeps does not read: damaged, or another build's. An update may read
        /// it, and `core-command.start-over` removes it.
        Unreadable(Keeps),
        /// A newer build made the file this device keeps it in: it stays, for an update of the app
        /// to read.
        Newer(Keeps),
        /// Its server is not reached, and this device holds no copy to open meanwhile.
        Unreached,
        /// Its server is another build's.
        OtherBuild,
        /// The account's settings, which name the session, do not open: damaged, of a newer build,
        /// or not all here. Its other blocks may be fine, so nothing is removed for it.
        Settings,
        Other,
    }

    /// What of this device's data does not read.
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Keeps {
        /// The accounts, with their keys: nothing of any of them can be opened.
        Accounts,
        /// What it holds of every organization, of every account.
        Organizations,
        /// What it holds of this organization, of this account.
        Organization(KeptOrganization),
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct KeptOrganization {
        pub account: AccountId,
        pub organization: OrganizationId,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Tries {
        /// It is trying.
        Now,
        /// In this many milliseconds from when this was told.
        In(u64),
    }

    /// The notification a push this device opened shows (`open-push`): titled with the block's
    /// name and naming its sender as this device knows them, never from what the sender wrote;
    /// pressing it opens `block` of `organization` (`open-pushed`).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct PushedNotification {
        pub title: String,
        pub body: String,
        pub organization: OrganizationId,
        pub block: BlockId,
    }

    /// Whether the person's changes are saved: what the root shows while they
    /// are not, and when saving takes long (the slow save's toast). That they
    /// are saved, and synced, is told once they have been for a moment, or at
    /// once while the host closes (`Lifecycle::Background`): so it changes as
    /// the person starts to type and once they stop, not with each letter.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct SavingState {
        /// Which change of it this is, which the next `saving` call names as
        /// `seen`: never 0.
        pub generation: u64,
        /// Whether some change is not saved to this device yet.
        pub unsaved: bool,
        /// Whether changes have stayed unsaved for a few seconds since a save
        /// last finished, until all are saved.
        pub slow: bool,
        /// How many saved changes are not sent to the server yet; a host with
        /// more says as many as fit.
        pub unsent: u32,
        /// How many changes deleting this device's copy of the blocks would
        /// lose: those not saved to it and those kept but not sent.
        pub losing: u32,
        /// How the block stack's sync with its server stands.
        pub sync: SyncState,
    }

    /// What a stack that stopped left (`stop`).
    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct StackStopped {
        /// How many changes it could not keep on this device, which are lost.
        pub lost: u32,
        /// Whether some change it kept had not reached the server, which the next stack of this
        /// device sends.
        pub unsent: bool,
    }

    /// What the Block Stack State panel shows of the stack beside its saving (`SavingState`):
    /// whose it is, whether its peer runs, its graph, and what waits or conflicts.
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct StackStateShown {
        /// Which change of it this is, which the next `state` call names as `seen`: never 0.
        pub generation: u64,
        /// The account open, if one is.
        pub account: Option<AccountId>,
        /// Its organization open, if one is.
        pub organization: Option<OrganizationId>,
        /// Whether its peer runs.
        pub running: bool,
        /// How many roots its block graph holds, once it loaded.
        pub roots: Option<u32>,
        /// How many blocks it holds open.
        pub live_blocks: u32,
        /// How many changes wait to sync.
        pub waiting: u32,
        /// The blocks whose versions conflict.
        pub conflicted: Vec<BlockId>,
        /// Why it last failed, if it did.
        pub error: Option<String>,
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
        /// The account on a server that its files were added to, until all of them are there and it
        /// goes from this device.
        pub attached_to: Option<AttachedTo>,
    }

    /// The account that the files of one kept on this device alone were added to.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct AttachedTo {
        pub name: String,
        /// Whether some of them stay here.
        pub stays: bool,
    }

    /// Attaching an account kept on this device alone to one on a server, until the person says
    /// whether its files are added there.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Attaching {
        /// The account kept on this device, by name. The other is the one of `accounts` that is
        /// `current`, once one is chosen.
        pub from: String,
        pub comparing: Comparing,
        /// Whether the files are being added.
        pub busy: bool,
        /// Why they were not, in words, until the next time.
        pub error: Option<String>,
    }

    /// What attaching is to bring, while it is worked out.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Comparing {
        UnderWay,
        /// The server is not reached, which has to say what it has.
        Offline,
        /// Why the two could not be compared, in words.
        Failed(String),
        /// Files of another account are being moved to this one first: of the one of this name.
        Moving(String),
        Done(Compared),
    }

    /// What attaching brings.
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Compared {
        pub rows: Vec<AttachedRow>,
        pub apart: Vec<ApartRow>,
        /// How many bytes there is no room for.
        pub lacks: u64,
    }

    /// A file that attaching brings, or that it doesn't, with all that is new in it.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct AttachedRow {
        /// Its name, if it has one: none too for what lay in My files.
        pub name: Option<String>,
        pub arrives: Arrives,
        /// Who else reads what it goes onto or into, and so sees it too.
        pub shared: Option<SharedIn>,
        pub there: Option<There>,
        /// How many blocks it is.
        pub blocks: u64,
        pub bytes: u64,
    }

    /// What the account attached to has where a file goes.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum There {
        /// The workspace it goes into, by its name.
        In(Option<String>),
        /// A workspace of the same name as the one that arrives.
        SameName,
        /// The very file, which is this contact's.
        Of(String),
    }

    /// A file or workspace that others were let into.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct SharedIn {
        /// Its name, where it is not the very file that is changed.
        pub name: Option<String>,
        pub by: SharedBy,
    }

    /// Whose what is shared is.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum SharedBy {
        /// The account's own.
        You,
        Contact(String),
        /// Someone who is no contact, or whom the account may not know.
        Someone,
    }

    /// What becomes of a file as its account is attached.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Arrives {
        /// It is a workspace of its own there too.
        Workspace,
        /// Those of My files and Unfiled come into the account's own.
        MyFiles,
        /// Those of My files and Unfiled come into a workspace made for them.
        MyFilesBeside,
        /// It is new, in something that is there.
        Added,
        /// It is there, and was changed here.
        Changed,
        /// It is in the trash here, so there.
        Deleted,
        /// It is there, and moves to where it was moved here.
        Moved,
        /// It is in the trash there, and comes back, as it was changed here or what lies in it was.
        Back,
        /// Another account has it, and nothing is attached while there is one.
        Another,
        /// It is not added, and stays in the account kept on this device.
        Stays(NotCarried),
    }

    /// Why a file does not go from one account to another.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum NotCarried {
        /// It is damaged, or some of it is nowhere to be had.
        Damaged,
        /// The server no longer has all of it, so nobody does.
        Lost,
        /// A newer version of the app changed it.
        Newer,
        /// What the server says of it does not check.
        Forged,
        /// Some of its changes were never saved.
        Unsaved,
        /// Some of its changes could not be sent or read, and were set aside.
        SetAside,
        /// Something was written in it here and there.
        BothWrote,
        /// This device has no key yet for what the server has of it.
        Locked,
    }

    /// Having the account open, one on a server, go on without it on this device alone, until that
    /// is done or the person cancels.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Detaching {
        /// What stays behind is being worked out.
        Looking,
        /// The server is not reached, which has to say what it has. It goes on by itself once it is.
        Offline,
        /// Why it did not go on, in words.
        Failed(String),
        /// What the person is told before they say so.
        Asks(Leaves),
        /// The files are being had here.
        Fetching(Fetched),
        /// They are all here, and the account on this device alone is given them: too late to cancel.
        Finishing,
        /// These can't be had, so nothing was detached.
        Lacking(Vec<LackingRow>),
    }

    /// What detaching takes, and what stays with the account on the server.
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Leaves {
        /// How many files there are.
        pub files: u64,
        /// What they hold, of which some may be here.
        pub bytes: u64,
        /// What others own.
        pub others: Vec<OthersRow>,
        /// How many files in the account's own workspaces others keep from it.
        pub kept_private: u64,
        /// The companies whose workspaces stay.
        pub companies: Vec<String>,
    }

    /// A file or workspace that is someone else's.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct OthersRow {
        pub name: Option<String>,
        pub by: SharedBy,
    }

    /// How far the files are had here.
    #[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Fetched {
        pub files: u64,
        pub of: u64,
        /// What was downloaded since it began or went on.
        pub bytes: u64,
    }

    /// A file that can't be had here whole.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct LackingRow {
        pub name: Option<String>,
        pub why: NotCarried,
    }

    /// A file that both accounts have, and that stays where the one on the server moved it.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ApartRow {
        pub name: Option<String>,
        pub lies: Lies,
    }

    /// Where a file lies that is not in the same place in both accounts.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Lies {
        Elsewhere,
        /// In the trash of the account kept on this device alone.
        TrashedHere,
        /// In the trash of the account on the server alone.
        TrashedThere,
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

    /// Why a server did not do what it was asked.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ServerError {
        /// Why, in words.
        pub why: String,
        /// The server's address, where that is for running another build than this device, which an
        /// update of either mends.
        pub other_build: Option<String>,
    }

    impl AttachedRow {
        /// Whether it is not added, and stays in the account kept on this device.
        pub fn stays(&self) -> bool {
            matches!(self.arrives, Arrives::Stays(_))
        }
    }

    impl ServerError {
        /// One an update mends nothing of.
        pub fn said(why: impl Into<String>) -> Self {
            Self {
                why: why.into(),
                other_build: None,
            }
        }
    }

    /// Adding an account, while the stack is at it.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct SigningIn {
        /// The server's address.
        pub server: String,
        /// The browser sign-in, once the server gave one.
        pub browser: Option<BrowserSignIn>,
    }

    /// Why adding an account failed.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct SignInFailed {
        /// The server's address: none for an account kept on this device alone.
        pub server: Option<String>,
        /// Whether the gateway in front of the server wants a token, or another than it was
        /// given (`server-account.gateway`).
        pub gateway: bool,
        pub error: ServerError,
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
        /// On this device alone.
        Local,
        /// On a server.
        Server(ServerAccount),
    }

    /// Why the server refused a change, worded by `why`.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Refusal {
        /// It would go over a limit.
        OverQuota,
        /// The server could not take it as it is.
        Invalid,
        /// The person's organization does not allow it.
        Policy,
        /// The person may not do that.
        NotPermitted,
        TooLarge,
        /// A block would lie in itself.
        InItself,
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
        /// Others changed the block too, and which changes both already have
        /// can no longer be told: put together, those would count twice.
        Uncombined,
        /// Only things said in it (a chat's messages) could not be sent: its
        /// editor sends them again, restoring does not.
        Entries,
        /// Some of them are damaged on this device, so neither those nor what was changed since
        /// can be sent, until the person discards them.
        Damaged,
    }

    /// A block whose changes made on this device could not be sent, which
    /// stay until the person restores or discards them.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct UnsentEdit {
        pub block: BlockId,
        /// The block's name, if it has one.
        pub name: Option<String>,
        /// Whether the person may edit it again, so restoring sends them,
        /// unless they are `entries` alone.
        pub offerable: bool,
        /// Why they were set aside, or none when access to it was lost.
        pub aside: Option<SetAside>,
        /// How many of its changes on this device never became a commit; a
        /// host with more says as many as fit.
        pub kept_edits: u32,
        /// How many things said in it (a chat's messages) could not be sent,
        /// which discarding lets go of too; a host with more says as many as fit.
        pub entries: u32,
        /// How many blocks made in it were not sent either, which go with it when it is
        /// restored or discarded; a host with more says as many as fit.
        pub made_in: u32,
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
        /// Nothing yet: the server is asked what the account just opened holds.
        Arriving,
        /// Say whether the files of an account kept on this device are added (`core-view.attaching`).
        Attach,
        /// Say whether the account goes on without its server (`core-view.detaching`).
        Detach,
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
        /// Why joining, creating or listing failed last.
        pub error: Option<ServerError>,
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
        /// Why signing in again failed.
        pub error: Option<ServerError>,
        /// Its sign-in stands, and only the gateway in front of its server refused this device,
        /// which `authorize-gateway` gives a token for it.
        pub gateway: Option<GatewayToken>,
    }

    /// The token this device held for a gateway that refused it.
    #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum GatewayToken {
        /// None.
        Missing,
        /// One the gateway does not take.
        Refused,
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

    /// A link that waits for an account to open it.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct WaitingLink {
        /// Which of the links opened it is, counted by the host: another one of the same server is
        /// another link.
        pub number: u64,
        /// The address of the server it is for, if it names one.
        pub server: Option<String>,
        /// Whose invitation it is, once the server said.
        pub invitation: Option<Invitation>,
        /// Whether the server is asked whose it is.
        pub reading: bool,
        /// Why the server could not be asked, which `ReadLinkAgain` tries again.
        pub unread: Option<String>,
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

    /// What the account's settings have this device do, their layers resolved
    /// (projects/be3/guides/blocks/workspaces.md, "Settings for the device itself").
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DeviceSettings {
        /// Which change of them it is, which the next `device-settings` call
        /// names as `seen`: never 0.
        pub generation: u64,
        /// The display settings, none until every layer of them is read.
        pub display: Option<SessionSettings>,
        /// How the platform reads its input devices: none until every layer of
        /// the input settings, and the remapper block they name, is read.
        pub input: Option<InputConfig>,
    }

    /// How long nobody uses a session before its displays turn off and it
    /// locks, in seconds, where nothing says otherwise.
    const DEFAULT_IDLE: Option<u64> = Some(be_lib_ui_types::DEFAULT_IDLE_MINUTES as u64 * 60);

    /// What the display settings have a session do. Its default, which empty
    /// bytes decode as too, is what settings nobody made have it do.
    #[derive(Clone, Debug, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct SessionSettings {
        /// How the platform's displays are set up.
        pub displays: DisplayConfig,
        /// The person's preferences over the system's.
        pub preferences: PreferenceLayer,
        /// Whether window frames, bars and menus are drawn as glass.
        pub glass: GlassUse,
        /// How large the windows are drawn, and how much of a window's height
        /// the host's on-screen keyboard takes, in percent.
        #[schema(default = be_lib_ui_types::DEFAULT_SCALE_PERCENT)]
        pub scale: u32,
        #[schema(default = be_lib_ui_types::DEFAULT_KEYBOARD_PERCENT)]
        pub keyboard_height: u32,
        /// How long nobody uses the session before its displays turn off, and
        /// before it locks, in seconds; none for never.
        #[schema(default = DEFAULT_IDLE)]
        pub displays_off_after: Option<u64>,
        #[schema(default = DEFAULT_IDLE)]
        pub lock_after: Option<u64>,
    }

    impl Default for SessionSettings {
        fn default() -> Self {
            Self {
                displays: DisplayConfig::default(),
                preferences: PreferenceLayer::default(),
                glass: GlassUse::default(),
                scale: be_lib_ui_types::DEFAULT_SCALE_PERCENT,
                keyboard_height: be_lib_ui_types::DEFAULT_KEYBOARD_PERCENT,
                displays_off_after: DEFAULT_IDLE,
                lock_after: DEFAULT_IDLE,
            }
        }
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
        /// be-sdk-api's `Catalog`.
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

    /// A block to open.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct OpenableBlock {
        pub block: BlockId,
        pub block_type: BlockTypeId,
        pub name: String,
        /// Opens the page of the files that lists what it holds, in place of its document.
        pub contents: bool,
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
        /// Whether it was drawn in a light theme: it is shown in one like it alone.
        pub light: bool,
        /// What it may show of other blocks: nothing in one that is shared.
        pub given: Vec<Given>,
        /// How large its block wants to be shown, if it says.
        pub intrinsic: Option<IntrinsicSize>,
        /// Whether it shows nothing, as its block has nothing to picture.
        pub empty: bool,
    }

    /// A size in points.
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct IntrinsicSize {
        pub width: u32,
        pub height: u32,
    }

    /// Something of another block than its own that the editor drawing a picture was given, which
    /// the picture may show.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct Given {
        pub of: GivenOf,
        /// How that stood then, empty for a block that could not be read.
        pub was: Vec<u8>,
    }

    /// What of another block an editor was given.
    #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Schema)]
    #[schema(unfrozen, closed)]
    pub enum GivenOf {
        /// A block's content, or a preview of it, by its head.
        Content(BlockId),
        /// That the person may read a block, whose name shows.
        Access(BlockId),
        /// The blocks a query (the app protocol's `block-query`, encoded) lists, with their names
        /// and all else a `block-info` says, by a hash.
        Listing(Vec<u8>),
        /// The access to more blocks of its listings than are followed one by one: a picture given
        /// it goes, and is not only drawn anew, once one of them says otherwise.
        More,
        /// Anything else, which is not followed.
        Other,
    }

    /// What the root drew as a block's thumbnail (`keep-thumbnail`).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct DrawnThumbnail {
        /// The manifest id of the app whose editor drew it.
        pub app: String,
        /// The content it was drawn from, as `thumbnail` answered before the drawing began.
        pub source: Vec<u8>,
        /// What it may show of other blocks (`given`).
        pub given: Vec<Given>,
        /// Whether it was drawn in a light theme.
        pub light: bool,
        pub width: u32,
        pub height: u32,
        /// How large its block wants to be shown, if its editor says.
        pub intrinsic: Option<IntrinsicSize>,
        /// Whether it shows nothing, as its block has nothing to picture.
        pub empty: bool,
    }

    /// What the stack reads of a block placed as a preview (`thumbnail`).
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct ThumbnailRead {
        /// The block's head it was read at (`previewed-head.head`), empty for
        /// a block with none.
        pub head: Vec<u8>,
        /// The content that head holds (a thumbnail's `source`), which a
        /// picture drawn from here on shows at least: empty for a block with
        /// none.
        pub source: Vec<u8>,
        /// Its kept thumbnail, if it has one this account may read.
        pub kept: Option<StoredThumbnail>,
    }

    /// The heads of the blocks the root shows as previews (`show-children`): a
    /// thumbnail read at another is asked for again.
    #[derive(Clone, Debug, Default, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct PreviewedHeads {
        /// Which change of it this is, which the next `previewed-heads` call
        /// names as `seen`: never 0.
        pub generation: u64,
        /// Each block shown as a preview, where the stack knows it.
        pub heads: Vec<PreviewedHead>,
        /// The pictures they show whose `shown-child.given` stands otherwise than it did.
        pub pictures: Vec<PictureStands>,
    }

    /// How the content of a block shown as a preview stands.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct PreviewedHead {
        pub block: BlockId,
        /// Empty for a block the person cannot read, or cannot any more.
        pub head: Vec<u8>,
    }

    /// What a picture was given of other blocks, by an id the root names it by.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct PictureGiven {
        pub id: u64,
        pub given: std::sync::Arc<[Given]>,
    }

    /// How what a picture was given stands, otherwise than it did.
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct PictureStands {
        /// `picture-given.id`.
        pub id: u64,
        /// The same as long as it stands so: the picture is drawn anew for each once. None as the
        /// person cannot read all of it any more, so that the picture is not shown.
        pub now: Option<u64>,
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
    /// areas do; whether what the person does is saved is `saving`.
    pub struct CoreView {
        /// Which change of it this is, which the next `core` call names as
        /// `seen`: never 0.
        pub generation: u64,
        /// The blocks whose changes could not be sent, oldest first.
        pub unsent: Vec<UnsentEdit>,
        /// The account's settings, to open (`open-block`), while a session shows to open them.
        pub settings: Option<OpenableBlock>,
        /// What the block stack waits for the person to do, which the root
        /// shows its area for; none once an organization's blocks are open.
        pub waits_for: Option<CoreWait>,
        /// What the session waits for otherwise, or why it does not open: none once it shows.
        pub opening: Option<Opening>,
        /// The accounts this device keeps.
        pub accounts: Vec<AccountRow>,
        /// Attaching one of them to another, until the person answered.
        pub attaching: Option<Attaching>,
        /// Detaching the one open from its server, until it is done.
        pub detaching: Option<Detaching>,
        /// Adding an account, while the stack is at it.
        pub signing_in: Option<SigningIn>,
        /// Why adding an account failed last, until the next attempt.
        pub sign_in_failed: Option<SignInFailed>,
        /// Why opening or removing an account failed last, in words.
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
        /// The link that waits for an account to open it, if one does and it still opens something.
        pub waiting_link: Option<WaitingLink>,
        /// Why the link opened before there was an account opens nothing, in words, until
        /// `LeaveLink`.
        pub link_error: Option<String>,
        /// The person's contacts.
        pub contacts: ContactsArea,
        /// Opening a share link.
        pub share_links: ShareLinksArea,
        /// A block an editor asked to leave, while the host asks to confirm.
        pub leaving: Option<Leaving>,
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
        /// How far, in milliseconds, this device's clock reads past the
        /// server's, while too far for the server to take what it makes: no
        /// organization's blocks open, and the root says why where they would.
        pub clock_ahead: Option<u64>,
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
        /// Whether it is connected to its server, which the root has its host subscribe to pushes
        /// again for (`host.sync-push`).
        pub connected: bool,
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
    }

    /// A block this device keeps hosting with no editor open (Keep hosting).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct HostedBlock {
        pub block: BlockId,
        pub name: String,
        pub stands: HostingStands,
    }

    /// Whether this device hosts a block kept hosting now, or why not (`HostedBlock`).
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum HostingStands {
        /// Its component runs and the server names this device host.
        Now,
        /// It is opened, or its component started.
        Starting,
        /// Another device hosts it, and this one stands by.
        Elsewhere,
        /// The device is not connected to its server, for this reason if it knows one.
        Offline(Option<String>),
        /// The server refuses the account's sign-in, which no try again mends.
        SignedOut,
        /// The server lists it to the account no more.
        NoAccess,
        /// Its component failed here for this reason, and does not run again while it is kept.
        Failed(String),
    }

    /// What a stack does with a block with no person at it, as a device of the account it names,
    /// which it neither keeps nor lists among this device's accounts.
    #[derive(Debug, Schema)]
    #[schema(unfrozen)]
    pub struct Task {
        /// The address of the account's server.
        pub server: String,
        /// The credential its gateway takes, if it needs one.
        pub gateway: Option<Password>,
        /// The account's session with the server.
        pub token: Password,
        pub account: AccountId,
        pub organization: OrganizationId,
        /// The secret keys of the account's identity, 32 bytes.
        pub identity: Password,
        pub block: BlockId,
        pub block_type: BlockTypeId,
        pub does: Does,
    }

    /// What a `Task` is to do with its block.
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum Does {
        /// Host it (`be BLOCK host`): how it stands is `core-view.hosting`'s.
        Host,
        /// Run the commands of the app of its type on it (`HeadlessRole::Command`,
        /// `be TARGET ARGS`).
        Command,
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
        /// The app's entry point, or for a command its commands' module, as its manifest names
        /// it, which the root spawns.
        pub module: String,
        pub role: HeadlessRole,
    }

    /// What a headless editor does.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen, closed)]
    pub enum HeadlessRole {
        /// Runs a hosted block's host component, `host` of its app's manifest, on `block`
        /// (projects/be3/guides/blocks/hosted.md, "Hosting").
        Host { block: BlockId, host: Uuid },
        /// Makes the dynamic artifact `block` from its source, with the exporter its metadata
        /// names (projects/be3/guides/blocks/host.md, "Artifacts").
        Exporter { block: BlockId },
        /// Runs its app's commands on `block`, as the program the root's host is run as
        /// (`be3:sandbox`'s `Grant::Process`, projects/be3/guides/adding_an_app.md, "Commands").
        Command { block: BlockId },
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
        /// Do something with a block with no person at it, for as long as the stack runs, which
        /// runs the task's organization in place of what this device has open.
        Do(Task),
        /// Stop hosting a block kept hosting (`core-view.hosting`).
        StopHosting(BlockId),
        /// Send a block's unsent changes again.
        RestoreUnsent(BlockId),
        /// Drop a block's unsent changes for good, which the root asks the
        /// person to confirm first: those listed for `aside` (`unsent-edit.aside`), and none if they
        /// are listed for something else by now.
        DiscardUnsent {
            block: BlockId,
            aside: Option<SetAside>,
        },
        /// Try again now what `opening` says it tries again by itself. What it does not, an
        /// instance started in its place does.
        TryAgain,
        /// Remove what `opening` says does not read, for an instance started in its place to open
        /// afresh, as long as `opening` still names this: a passing failure deletes nothing. The
        /// root asks the person to confirm it first.
        StartOver(Keeps),
        /// Open the account of this key, in the organization it was in last.
        OpenAccount(String),
        /// Open the account of this key, choosing its organization afresh.
        ChooseOrganization(String),
        /// Attach the account open, one kept on this device alone, to one on a server, which the
        /// person chooses next.
        AttachAccount,
        /// Add its files to the account open now, as `core-view.attaching` shows.
        AddAttached,
        /// Have what the account of this key has of its files given to the account open now.
        MoveFromAccount(String),
        /// Compare the two accounts again.
        CompareAgain,
        /// Attach nothing, and open the account kept on this device again.
        CancelAttach,
        /// Show what detaching the account open, one on a server, takes, before anything is done.
        DetachAccount,
        /// Have all its files here, and then it on this device alone.
        Detach,
        /// Go on with what `core-view.detaching` says did not: where all it names is `lost`,
        /// without that.
        DetachAgain,
        /// Detach nothing, and open the account again.
        CancelDetach,
        /// Sign out of the account of this key and forget it on this device;
        /// one kept on this device alone takes its blocks with it, which the
        /// root asks the person to confirm first.
        ForgetAccount(String),
        /// Add an account, which `signing-in` shows until it is added or
        /// fails, unless one is being added already. One on this device alone is added only
        /// while no account is open.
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
        /// Open a link the host was opened at (`host.opened-links`), or one the
        /// person pasted before there was an account (`waiting-link`): an
        /// invitation's at once, a share's or a contact's once the
        /// organization open is ready. A bearer secret, so a `password`.
        OpenLink(Password),
        /// Ask the server again about the link that waits (`waiting-link`'s `unread`).
        ReadLinkAgain,
        /// Put the link that opens nothing aside, with why (`link-error`). One that waits stays.
        LeaveLink,
        /// Join the organization of the invitation opened.
        JoinInvited,
        /// Put the invitation opened aside.
        CancelJoin,
        /// Sign in again to the account `reauthenticating` names, which
        /// `signing-in` shows until it is done.
        Reauthenticate,
        /// Reach the server of the account `reauthenticating` names through its gateway with this
        /// token, or with none go on without the server.
        AuthorizeGateway(Option<Password>),
        /// The sign-in `signing-in` names is on screen: one the last run left in flight asks for
        /// its answer from then on, as its answer opens the account it adds.
        SignInShown,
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
        /// Choose another organization.
        SwitchOrganization,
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
        /// a view anchored to an edge of its owner's (a phone's sheet), and the height it goes on
        /// from (`child-placement.stands`).
        pub sheet: Option<u32>,
        /// For a host panel the root draws, whether it is done with: a pick from the host's
        /// menu, or Escape in it, which the host tells its placer as the dialog's answer
        /// (`child-status.answer`), as be-host tells it of its own panel.
        pub done: bool,
    }

    /// An editor the host opened in an app the root spawned.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct OpenedEditor {
        /// Its instance, as the app protocol names it (`editor-instance-id`):
        /// what the root's screens of it name.
        pub editor: u64,
        /// The name of the app it opened in, as its manifest says: the
        /// label of the pane each screen of the app shows in, as be-host
        /// labels its own.
        pub name: String,
    }

    /// An app the root spawned that broke the app protocol.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct BrokenApp {
        /// The op of the app's sandbox `instance` resource.
        pub instance: u64,
        pub why: String,
    }

    /// The call of an editor's a child's block may be made by: the last it made before it placed
    /// the child (the app protocol's `child-placements.after`).
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct PlacedAfter {
        /// The op of the placer's app's sandbox `instance` resource.
        pub instance: u64,
        /// The placer's instance, as `opened-editor` named it.
        pub editor: u64,
        pub op: u64,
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
        /// the places of; each goes from here once it closed.
        pub editors: Vec<OpenedIn>,
        /// The apps that broke the app protocol, whose editors are served no more: the root stops
        /// each.
        pub broken: Vec<BrokenApp>,
        /// Whether the session's editor, the shell, said it lays out as on a
        /// phone (`set-phone-layout`): the root tells every editor it
        /// shows (`editor-shown.on-phone`).
        pub phone_layout: bool,
        /// How many times the stack was about to stop for another account or organization: the
        /// root has its apps put away what they hold each time it counts one more, then says so
        /// (`put-away`), which the stack waits for.
        pub leaves: u64,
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
        /// Why the root shows nothing of it, said for the person to read:
        /// its app could not start or stopped, or the root shows no such
        /// child yet.
        pub error: Option<String>,
        /// Whether its app stopped too often on what it shows for the root to open it again,
        /// until its placer asks to (`shell-message.reopen-child`): `error` says why.
        pub reopens: bool,
        /// How the root shows a child placed as a preview.
        pub preview: ShownPreview,
        /// For a child placed as a preview whose editor painted its preview
        /// view, the picture of it its placer draws: the host offers the
        /// placer's app a copy of what that surface shows as this image (the
        /// app protocol's `child-preview.image`). The root names a new image
        /// each time the editor presents the view anew.
        pub picture: Option<PreviewPicture>,
        /// What that picture was given of other blocks, or the render that failed in its place: how
        /// that stands is told with its own block's head (`previewed-heads`). None while its editor
        /// draws it, and for one given nothing.
        pub given: Option<PictureGiven>,
        /// For a child sized by what it draws (one placed to fit its content,
        /// `child-placement.fit`, a dialog, or a host panel), the room it took
        /// once it drew, in its placer's view's points, and for one shown as a kept
        /// picture the size its block wants, which its placer reads
        /// as the size it wants (`editor-state.intrinsic`).
        pub room: Option<ViewSize>,
        /// Whether its editor drew a card in `room` (`view-size.card`).
        pub card: bool,
        /// For a live child, the state of the view that holds its content (the app protocol's
        /// `child-status.frame`: be-sdk-api's `ViewState` in be-wasm-ops' encoding), empty for any
        /// other. A command of it the placer runs (`shell-message.run-action`) runs in that view.
        pub frame: Vec<u8>,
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
        /// Its block has nothing to picture (the app protocol's `presented-frame.empty`), so its
        /// placer draws the block's name in its place until it has.
        Empty,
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
    use super::types::DeviceSettings;
    use super::types::DrawnThumbnail;
    use super::types::EditorApp;
    use super::types::EditorAsks;
    use super::types::Given;
    use super::types::HeadlessEditors;
    use super::types::OpenableBlock;
    use super::types::OpenedEditor;
    use super::types::OpenedIn;
    use super::types::PlacedAfter;
    use super::types::PreviewedHeads;
    use super::types::PushedNotification;
    use super::types::SecretCommand;
    use super::types::Shown;
    use super::types::ShownChild;
    use super::types::StackStateShown;
    use super::types::ThumbnailRead;
    use super::types::{SavingState, StackStopped};
    use be_lib_ui_types::{CanvasTouch, ThemeKind};
    use be_wasm_host_types::DisplayChange;
    use be_wasm_host_types::InStep;
    use be_wasm_host_types::Lifecycle;
    use be_wasm_host_types::PushEndpoint;
    use be_wasm_host_types::ReceivedPush;
    use be_wasm_host_types::ShownNotices;
    use be_wasm_ops::ids::BlockId;
    use be_wasm_ops::ids::OrganizationId;
    use be_wasm_schema::Schema;

    /// An app staged on this device, which the stack knows the block types of.
    #[derive(Clone, Debug, Eq, PartialEq, Schema)]
    #[schema(unfrozen)]
    pub struct StagedApp {
        pub id: String,
        /// The manifest's text.
        pub manifest: String,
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

    /// The dev workspace a stack opens (be-root's `--dev-workspace`).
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
        /// Whether its root runs without a UI (`host.background`), for a push say, so may be ended
        /// at any moment: the run then says nothing of whether the last one with a UI ended well.
        pub background: bool,
        /// The apps staged on this device.
        pub apps: Vec<StagedApp>,
        /// The build's metadata (be-lib-build-id's `FILE`), if the stack is to know it.
        pub build: Option<String>,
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
        /// its worker ended, so the spawner may let the instance go without losing an edit. First
        /// it gives the server a few seconds to take the edits on their way to it. Answers at
        /// once when no stack runs.
        async fn stop() -> StackStopped;
        /// Whether the person's changes are saved, once it differs from the
        /// generation `seen`: at once for any other generation, such as 0.
        #[standing]
        async fn saving(seen: u64) -> SavingState;
        /// What the Block Stack State panel shows of it, once it differs from the generation
        /// `seen`: at once for any other generation, such as 0. The root asks only while the
        /// panel shows.
        #[standing]
        async fn state(seen: u64) -> StackStateShown;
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
        /// tells its host, which its root relays. `Lifecycle::Background` it answers once the
        /// device keeps what its open blocks held, as the app may be ended from then on, and
        /// any other at once.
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
        /// it was shown already, no key yet, another block's, too old, no stack running). Or why
        /// it could not tell: the push was not dealt with.
        async fn open_push(push: ReceivedPush) -> Result<Option<PushedNotification>, String>;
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
        /// The kept thumbnail of `block`, placed as a preview, if it has one
        /// (projects/be3/guides/blocks/host.md, "Thumbnails"), or why it could not be read, such
        /// as its content not being on this device while it is offline. Of several, the one that
        /// serves a theme that is `light` or not.
        async fn thumbnail(block: BlockId, light: bool) -> Result<ThumbnailRead, String>;
        /// The heads of the blocks shown as previews, once they differ from the generation
        /// `seen`: at once for any other generation, such as 0.
        #[standing]
        async fn previewed_heads(seen: u64) -> PreviewedHeads;
        /// What a picture that `editors`, all open, drew may show of other blocks: what each was
        /// given so far, and `shown`, what the pictures inside it were. Or why it cannot tell.
        async fn given(editors: Vec<OpenedIn>, shown: Vec<Given>) -> Result<Vec<Given>, String>;
        /// Keeps `picture` (PNG) as `block`'s thumbnail, as it was `drawn`:
        /// shared with the block's other readers where that was given nothing of any other block,
        /// this account may edit it and the one shared is not a current one for the other theme,
        /// else kept for this device alone. Answers why it was not kept.
        async fn keep_thumbnail(
            block: BlockId,
            drawn: DrawnThumbnail,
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
        /// Opens `block` as the session's editor would.
        async fn open_block(block: OpenableBlock);
        /// Opens `block` of `organization` as a pressed notification asks (the session's editor
        /// shows it): the organization opened first if another is, and the block once the stack
        /// lists it. Answered once it opened, or why not: no such organization of the account's,
        /// or not listed within `PRESSED_PATIENCE` on the stack's clock.
        async fn open_pushed(organization: OrganizationId, block: BlockId) -> Result<(), String>;
        /// What the account's settings have this device do, once it differs from the generation
        /// `seen`: at once for any other generation, such as 0. The stack holds the blocks of the
        /// layers the account's settings at the root name for this device (the profile's and
        /// every device's), read again as they change.
        #[standing]
        async fn device_settings(seen: u64) -> DeviceSettings;
        /// Writes a change the host's platform made to its displays (`be3:root`'s
        /// `display-changes`), each setting of a display to the layer it is kept in: kept until
        /// the layer's block holds it, and sent again over what it holds as the stack restarts.
        async fn change_displays(change: DisplayChange);
        /// Writes the theme the person chose, none for the system's, as `change-displays`
        /// writes a setting.
        async fn set_theme(theme: Option<ThemeKind>);
        /// Writes whether fingers draw on canvases on this device, as `set-theme` writes the
        /// theme.
        async fn set_canvas_touch(touch: CanvasTouch);
        /// The editor that shows `shown`, or why none does: no app edits its
        /// block's type, or the person may not view it. For a child an editor placed it is
        /// answered once the stack took the call `after`, or serves that editor no more.
        async fn editor_of(shown: Shown, after: Option<PlacedAfter>) -> Result<EditorApp, String>;
        /// Opens `shown`'s editor in the app the root spawned as `instance` (the
        /// op of its sandbox `instance` resource), which must run the app that
        /// `editor-of` names for it, and may run others the stack opened there.
        /// The stack serves what the editor asks of it (blocks, host services, the network, debug
        /// and the published interfaces) over the grant `grant`, which the root gave the app
        /// before this call (`be3:sandbox`'s `sibling`, served by the stack's instance) and names
        /// to it as it opens the editor (the app protocol's `editor`), until the root takes the
        /// grant back or the app stops: then the stack drops what it held for the editor.
        /// One opened as a `preview` is a picture in its placer's view for as long as it is open:
        /// this device does not host its block for it, and closing the block leaves it.
        async fn open_editor(
            instance: u64,
            shown: Shown,
            preview: bool,
            grant: String,
        ) -> Result<OpenedEditor, String>;
        /// The editors the stack wants run with no view, once they differ from the generation
        /// `seen`: at once for any other generation, such as 0. The root spawns each one's app,
        /// opens it (`open-headless`), and lets go of it once it is listed no more.
        #[standing]
        async fn headless(seen: u64) -> HeadlessEditors;
        /// Opens the headless editor `key` (`headless`) in the app the root spawned as
        /// `instance`, which runs its app, over the grant `grant`, as `open-editor` opens one
        /// with a view: the root runs it with no screens.
        async fn open_headless(
            instance: u64,
            key: u64,
            grant: String,
        ) -> Result<OpenedEditor, String>;
        /// Tells the stack the headless editor `key` failed, for `why`: its app's open was
        /// refused or it stopped. The stack stops wanting it (`headless`) and starts it again
        /// only once its block stops being one this device hosts and becomes one again.
        async fn headless_failed(key: u64, why: String);
        /// Hands the stack what the editor `editor`, opened in the root's
        /// `instance`, told the shell that the stack acts on (be-sdk-api's
        /// `Vec<ShellMessage>`, in be-wasm-ops' encoding): what a dialog picked
        /// (`picked`) and how it asked to be closed (`close-dialog`), which its
        /// placer's status says; the commit its placer sent it
        /// (`commit-child`); an artifact's settings its dialog accepts
        /// (`apply-settings`), to store and make it again with; and what it copied
        /// (`copy`), for the clipboard. The root acts on the rest itself, and the stack
        /// drops any other.
        async fn tell_shell(instance: u64, editor: u64, messages: Vec<u8>);
        /// What the editor `editor`, opened in the root's `instance`, says of
        /// itself now (be-sdk-api's `EditorState`, encoded),
        /// each time it differs: its placer's status of it says it, and the
        /// stack works out from it where the focus is.
        async fn report_editor(instance: u64, editor: u64, state: Vec<u8>);
        /// What the editors it serves asked to close, and the apps that broke the app
        /// protocol (`EditorAsks`), once it differs from the generation `seen`: at once
        /// for any other generation, such as 0.
        #[standing]
        async fn editor_asks(seen: u64) -> EditorAsks;
        /// The root's apps put away what they held as the stack counted `leaves`
        /// (`EditorAsks`), and the stack took it in.
        async fn put_away(leaves: u64);
        /// The children the editor `editor`, opened in the root's `instance`,
        /// placed in its view `view` (a `view-id`), as the root shows them now:
        /// every one, each time any changed. The stack tells the editor each
        /// child's status from it (the app protocol's `child-status`, with what
        /// the manifest of the app shown in it says), until the next call for
        /// that view; a child left out it no longer reports.
        async fn show_children(instance: u64, editor: u64, view: u64, children: Vec<ShownChild>);
        /// The ids by which the editor `to` knows the blocks the editor `from` knows as `blocks`,
        /// in their order, each an app's `instance` of the root's and the editor opened in it:
        /// those a clip dragged from one to the other names, whose ids differ where either is
        /// within a checkout.
        async fn known_as(blocks: Vec<BlockId>, from: (u64, u64), to: (u64, u64)) -> Vec<BlockId>;
        /// Asks an editor the stack opened in an app the root spawned to show one of the host
        /// panels (the app protocol's `host-panel`, be-sdk-api's `HostPanel`, in be-wasm-ops'
        /// encoding), as be-host asks its shell when its menu opens one: the root asks the
        /// editor showing its session's block. The stack drops a panel it cannot read.
        async fn show_panel(instance: u64, editor: u64, panel: Vec<u8>);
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
    use be_lib_ui_types::KeptStorage;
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
        /// platform does: answered once done, or why not. Whether they are on comes back in
        /// `Lifecycle::Device`.
        async fn set_push_device(instance: u64, app: String, on: bool) -> Result<(), String>;
        /// Whether what this device holds stays kept, asking a browser that may delete it not to
        /// first if `ask` (`host.keep-storage`).
        async fn keep_storage(instance: u64, app: String, ask: bool) -> KeptStorage;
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
    AccountRow, AgentCredentials, AgentRow, AgentsArea, ApartRow, Arrives, AttachedRow, AttachedTo,
    Attaching, BlockCatalog, BrokenApp, BrowserSignIn, Compared, Comparing, ContactCard,
    ContactMismatch, ContactRow, ContactsArea, CoreChanges, CoreCommand, CoreSecret, CoreView,
    CoreWait, DefaultServer, Detaching, DeviceSettings, Does, DrawnThumbnail, EditorApp,
    EditorAsks, Fetched, FoundApp, GatewayToken, Given, GivenOf, HeadlessEditor, HeadlessEditors,
    HeadlessRole, HostedBlock, HostingStands, IntrinsicSize, Invitation, InvitationRow,
    InvitationState, InvitationsArea, Keeps, KeptOrganization, LackingRow, Leaves, Leaving, Lies,
    MemberRole, MemberRow, MembersArea, NewAccount, NotCarried, NotOpened, OpenableBlock,
    OpenedEditor, OpenedIn, Opening, OpeningFailure, OpeningWork, OrganizationRow,
    OrganizationsArea, OrganizationsListed, OthersRow, PairingApproval, PairingRequest,
    PictureGiven, PictureStands, PlacedAfter, PreviewPicture, PreviewedHead, PreviewedHeads,
    ProfileRow, Reauthenticating, RecoveryArea, Refusal, RoleChange, SavingState, SecretCommand,
    ServerAccount, ServerError, SessionKind, SessionRow, SessionSettings, SessionsArea, SetAside,
    ShareAccess, ShareLinksArea, SharePreview, SharedBy, SharedIn, Shown, ShownBlock, ShownChild,
    ShownDialog, ShownPreview, ShownWindow, SignInFailed, SigningIn, StackStateShown, StackStopped,
    StoredThumbnail, SyncState, Task, There, ThumbnailRead, Tries, UnlockArea, UnsentEdit,
    WaitingLink,
};

impl Refusal {
    /// In words for the person, to go on a sentence.
    pub fn why(self) -> &'static str {
        match self {
            Self::OverQuota => "it would go over a limit",
            Self::Invalid => "the server does not take it as it is",
            Self::Policy => "your organization does not allow it",
            Self::NotPermitted => "you may not do that",
            Self::TooLarge => "it is too large",
            Self::InItself => "it would lie in itself",
            Self::Unexplained => "the server would not say why",
        }
    }
}

impl SetAside {
    /// In words for the person, to go on a sentence.
    pub fn why(self) -> &'static str {
        match self {
            // Nothing sends it again by itself.
            Self::Refused(Refusal::OverQuota) => {
                "it would go over a limit: restore it once there is room"
            }
            Self::Refused(refusal) => refusal.why(),
            Self::KeyOutdated => {
                "it was locked offline with a key someone who lost access may hold"
            }
            Self::Withheld => {
                "the server did not show who may see it now, so it could not be locked again: restore it later to send it"
            }
            Self::Misplaced => {
                "it was locked offline under a folder it is not really in: discard it to go on editing"
            }
            Self::Uncombined => {
                "it could not be combined with others' changes without losing edits or counting some twice. Restoring it may not help: it may be set aside again"
            }
            Self::Entries => "something written in it could not be sent",
            Self::Damaged => {
                "a change to it is damaged on this device, so neither that nor what was changed since can be sent"
            }
        }
    }
}
