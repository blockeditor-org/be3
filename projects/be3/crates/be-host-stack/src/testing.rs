//! What tests of the stack and of what runs on it sign in with: the harness
//! (`Harness`), one account's stack against a test's block server, and the block types a
//! test serves in process (`serve_in_process`).
//!
//! It is compiled into every native build, inert unless a test calls it
//! (projects/be3/decisions/test_hooks_are_ordinary_code.md). The harness is handed what it signs in with
//! (`SignIn`) rather than the server, so the server itself (`be_host_server::testing::Server`)
//! lives beneath this crate and nothing a host ships links be-server; whoever holds the server
//! stops and starts it.

use std::sync::OnceLock;
use std::{path::PathBuf, sync::MutexGuard};

use be_block_client::{Admitted, Event};
use tokio::sync::broadcast::Receiver;
use tokio::sync::broadcast::error::RecvError;
use uuid::Uuid;

use crate::types::Source;

pub struct InProcess {
    pub sources: fn() -> Vec<Source>,
    pub knows: fn(Uuid) -> bool,
}

static IN_PROCESS: OnceLock<InProcess> = OnceLock::new();

pub fn serve_in_process(types: InProcess) {
    let _ = IN_PROCESS.set(types);
}

pub(crate) fn in_process() -> Option<&'static InProcess> {
    IN_PROCESS.get()
}

/// What the harness signs in with: an account a test's block server made, and where the
/// server listens.
pub struct SignIn {
    pub url: String,
    pub account: Uuid,
    pub email: String,
    pub token: String,
}

/// One account's stack signed in against a test's server, in the account's organization
/// "Counters": one at a time in a process, since the stack is one per process.
pub struct Harness {
    pub(crate) directory: PathBuf,
    /// Where the server listens, which `config` signs in at unless the stack reaches it
    /// through something else (`reached_at`).
    pub(crate) url: String,
    pub(crate) reached_at: Option<String>,
    pub(crate) account: Uuid,
    pub(crate) email: String,
    pub(crate) token: String,
    pub(crate) organization: Uuid,
    pub(crate) phrase: be_block_keys::RecoveryPhrase,
    pub(crate) clock: be_block_client::Clock,
    _one_stack: MutexGuard<'static, ()>,
}

impl Harness {
    /// Makes the organization "Counters" of the account `sign_in` names, the test server's
    /// "Counter"; `connect` starts the stack in it.
    pub fn start(sign_in: SignIn) -> Self {
        static ONE_STACK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let one_stack = ONE_STACK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        be_lib_build_id::install("test");
        // The previous test's stack has stopped (`stop_and_wait`, unless that test failed), so
        // nothing counts into these from here on but this test's.
        #[cfg(test)]
        crate::version::forget_counts();
        // Notices and the account's reads are one per process and outlive a stack, so a
        // previous test's would otherwise show in this one.
        be_host_base::notices::clear();
        crate::unread::forget();
        crate::set_rest(crate::Rest::default());
        let directory = std::env::temp_dir().join(format!("be3-test-stack-{}", Uuid::new_v4()));
        let SignIn {
            url,
            account,
            email,
            token,
        } = sign_in;
        let phrase = be_block_keys::RecoveryPhrase::generate();
        let me = crate::accounts::Me {
            account,
            identity: phrase.secret().to_bytes(),
            display_name: "Counter".to_owned(),
            email: email.clone(),
        };
        let organization = make_organization(url.clone(), token.clone(), me, "Counters");
        Self {
            directory,
            url,
            reached_at: None,
            account,
            email,
            token,
            organization,
            phrase,
            clock: be_block_client::Clock::real(),
            _one_stack: one_stack,
        }
    }

    /// Has the stack reach the server at `url`: through a relay, say.
    pub fn reached_at(mut self, url: String) -> Self {
        self.reached_at = Some(url);
        self
    }

    /// Runs the stack on `clock` (driven or manual) rather than the real one.
    pub fn on_clock(mut self, clock: be_block_client::Clock) -> Self {
        self.clock = clock;
        self
    }

    pub fn account(&self) -> Uuid {
        self.account
    }

    pub fn organization(&self) -> Uuid {
        self.organization
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn identity(&self) -> [u8; 32] {
        self.phrase.secret().to_bytes()
    }

    pub fn connect(&self) {
        crate::start(self.config(self.directory.join("objects")));
    }

    pub fn config(&self, data_dir: PathBuf) -> crate::Config {
        crate::Config {
            local: false,
            server_url: self.reached_at.clone().unwrap_or_else(|| self.url.clone()),
            token: self.token.clone(),
            account: self.account,
            organization: self.organization,
            identity: self.identity(),
            display_name: "Counter".to_owned(),
            email: self.email.clone(),
            data_dir,
            clock: self.clock.clone(),
        }
    }

    /// A peer of this account in its organization, as another device of it signs in.
    pub fn outside_config(&self) -> be_block_client::PeerConfig {
        be_block_client::PeerConfig::new(
            crate::accounts::socket_url(&self.url),
            be_block_keys::RecoverySecret::from_bytes(self.identity()),
            be_block_client::Credentials::Token(self.token.clone()),
        )
        .organization(Some(self.organization))
    }

    /// The organization every account of a server has of its own.
    pub fn personal(&self) -> Uuid {
        let listed = crate::accounts::organizations(self.url.clone(), self.token.clone());
        (runtime().block_on(listed).expect("the organizations load"))
            .into_iter()
            .find(|organization| organization.kind == be_block_protocol::OrganizationKind::Personal)
            .expect("registering joined the personal organization")
            .id
    }

    /// What another device of this account opens of `block`, in the personal organization.
    pub fn elsewhere<C: be_block_content::BlockContent>(&self, block: Uuid) -> Option<C> {
        let config = self.outside_config().organization(Some(self.personal()));
        runtime().block_on(async {
            let peer = be_block_client::Peer::connect(config, be_block_store::MemoryStore::new())
                .await
                .expect("another device signs in");
            peer.open(block).await.expect("the block opens")
        })
    }

    /// Saves `content` in the block of its type `block`, which lies at the top of the account's
    /// personal organization, as another device of it does.
    pub fn save_elsewhere<C: be_block_content::BlockContent>(
        &self,
        block: Uuid,
        content: &C,
    ) -> be_block_commit::CommitId {
        let config = self.outside_config().organization(Some(self.personal()));
        runtime().block_on(async {
            let peer = be_block_client::Peer::connect(config, be_block_store::MemoryStore::new())
                .await
                .expect("another device signs in");
            (peer
                .ensure::<C>(block, be_block_graph::BlockParent::Root)
                .await)
                .expect("the block is there");
            let head = peer.newest_head(block).await.expect("its head is known");
            (peer.save(block, content, head).await).expect("the content is saved");
            let head = peer.newest_head(block).await.expect("its head is known");
            head.expect("it has one")
        })
    }

    /// Offline, has this device hold no version of `block`, as one it listed but never read.
    pub fn lose(&self, block: Uuid) {
        crate::with_shared_mut(|shared| shared.seen.out_of_reach.insert(block));
    }

    /// A block this account made on the server from another device, in the organization, under
    /// a parent this device has not opened: nothing here lists it, so a create here naming its
    /// id is one the server refuses, though this device knows of no such block.
    pub fn block_out_of_sight(&self, content_type: Uuid) -> Uuid {
        let (parent, block) = (Uuid::now_v7(), Uuid::now_v7());
        runtime().block_on(async {
            let peer = be_block_client::Peer::connect(
                self.outside_config(),
                be_block_store::MemoryStore::new(),
            )
            .await
            .expect("another device signs in");
            for (id, under) in [
                (parent, be_block_graph::BlockParent::Root),
                (block, be_block_graph::BlockParent::Block(parent)),
            ] {
                peer.create_block(
                    id,
                    content_type,
                    under,
                    &be_block_content::BlockMetadata::default(),
                    false,
                )
                .await
                .expect("another device makes its block");
            }
        });
        block
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        be_block_commit::pin_now(None);
        // A clock a test held would freeze the module timers of every test after it.
        *crate::HELD_CLOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        if std::thread::panicking() {
            crate::abandon();
        } else {
            crate::stop_and_wait();
        }
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

/// Lets the caller's thread start waits on the real clock, as a host's does: a core that waits for
/// its apps does (`Core::leaves`).
pub fn waits_on_the_clock() -> tokio::runtime::EnterGuard<'static> {
    static CLOCK: std::sync::OnceLock<tokio::runtime::Runtime> = std::sync::OnceLock::new();
    CLOCK.get_or_init(runtime).enter()
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a test runtime starts")
}

/// Another account of the test's server, joined to the harness's organization by an
/// invitation the harness's stack made, as an editor, and signed in there on a device of its
/// own: someone who authors blocks and shares them with the harness's account.
pub struct Member {
    pub(crate) account: Uuid,
    pub(crate) runtime: tokio::runtime::Runtime,
    pub(crate) peer: std::sync::Arc<be_block_client::Peer<be_block_store::MemoryStore>>,
}

impl Harness {
    /// Invites the account `sign_in` names into the organization through the stack, which
    /// must be connected, and has it accept on a device of its own.
    pub fn invite(&self, sign_in: SignIn, name: &str) -> Member {
        let runtime = runtime();
        let link = runtime
            .block_on(crate::calls::create_invitation())
            .expect("the stack makes an invitation");
        let code = crate::invite_link::InviteLink::parse(&link)
            .expect("the invitation parses")
            .code;
        let phrase = be_block_keys::RecoveryPhrase::generate();
        let me = crate::accounts::Me {
            account: sign_in.account,
            identity: phrase.secret().to_bytes(),
            display_name: name.to_owned(),
            email: sign_in.email,
        };
        runtime
            .block_on(crate::accounts::accept_invitation(
                sign_in.url.clone(),
                sign_in.token.clone(),
                me,
                code,
            ))
            .expect("the invited account joins");
        let peer = runtime
            .block_on(be_block_client::Peer::connect(
                be_block_client::PeerConfig::new(
                    crate::accounts::socket_url(&sign_in.url),
                    phrase.secret(),
                    be_block_client::Credentials::Token(sign_in.token),
                )
                .organization(Some(self.organization)),
                be_block_store::MemoryStore::new(),
            ))
            .expect("the member signs in");
        Member {
            account: sign_in.account,
            runtime,
            peer: std::sync::Arc::new(peer),
        }
    }
}

impl Member {
    pub fn account(&self) -> Uuid {
        self.account
    }

    /// Makes an empty block of `content_type` under `parent`.
    pub fn make(&self, content_type: Uuid, parent: be_block_graph::BlockParent) -> Uuid {
        let block = Uuid::now_v7();
        self.runtime
            .block_on(self.peer.create_block(
                block,
                content_type,
                parent,
                &be_block_content::BlockMetadata::default(),
                false,
            ))
            .expect("the member makes its block");
        block
    }

    /// Shares `block` with the harness's account at `access`.
    pub fn share(&self, harness: &Harness, block: Uuid, access: be_block_graph::Access) {
        self.runtime
            .block_on(self.peer.share(
                block,
                harness.account,
                access,
                &harness.phrase.secret().identity(),
            ))
            .expect("the member shares its block");
    }
}

/// The next message on `block`'s host channel that `events` hear.
pub(crate) async fn next_hosted(events: &mut Receiver<Event>, block: Uuid) -> (u64, Vec<u8>) {
    loop {
        match events.recv().await {
            Ok(Event::Hosted {
                block: of,
                from,
                payload,
                ..
            }) if of == block => return (from, payload),
            Ok(_) | Err(RecvError::Lagged(_)) => {}
            Err(closed) => panic!("the events ended: {closed}"),
        }
    }
}

/// The device as the host of a block's host channel (projects/be3/guides/blocks/hosted.md,
/// "Hosting").
impl Member {
    /// Joins `block`'s session as an editor, claiming its lease if `claim`, and answers what it
    /// hears there.
    pub fn join_as_editor(&self, block: Uuid, claim: bool) -> Receiver<Event> {
        let peer = &self.peer;
        let organization = peer.organization();
        self.runtime.block_on(async {
            let events = peer.connection().subscribe();
            peer.refresh_keys(None)
                .await
                .expect("the host's keys arrive");
            peer.connection()
                .join(organization, block, be_lib_parts::Hash::from_bytes([3; 32]))
                .await
                .expect("the host joins");
            if claim {
                peer.connection()
                    .claim(block)
                    .await
                    .expect("the host claims the lease");
            }
            events
        })
    }

    /// Admits, holding `block`'s lease, the member that handshakes with it: the member's client
    /// and the channel to it.
    pub fn admit(&self, events: &mut Receiver<Event>, block: Uuid) -> (u64, Admitted) {
        let peer = &self.peer;
        self.runtime.block_on(async {
            let (member, first) = next_hosted(events, block).await;
            let (admitting, answer) = peer.admit(block, &first).await.expect("the member checks");
            peer.connection()
                .send_host(block, Some(member), answer)
                .await
                .expect("the answer goes");
            let (from, confirming) = next_hosted(events, block).await;
            assert_eq!(from, member);
            let (admitted, said) = admitting
                .confirm(&confirming)
                .expect("the member's first message opens");
            assert!(
                said.is_empty(),
                "the first message only confirms the channel"
            );
            (member, admitted)
        })
    }

    /// Waits for the next message to `block`'s host, which `member` says on its channel
    /// `admitted`.
    pub fn hears(
        &self,
        events: &mut Receiver<Event>,
        block: Uuid,
        member: u64,
        admitted: &mut Admitted,
    ) -> Vec<u8> {
        let (from, sealed) = self.runtime.block_on(next_hosted(events, block));
        assert_eq!(from, member);
        admitted
            .channel
            .open(&sealed)
            .expect("it opens on the member's channel")
    }

    /// Tells `member` of `block` `payload` on its channel `admitted`.
    pub fn tell(&self, block: Uuid, member: u64, admitted: &mut Admitted, payload: &[u8]) {
        let sealed = admitted.channel.seal(payload);
        self.runtime
            .block_on(
                self.peer
                    .connection()
                    .send_host(block, Some(member), sealed),
            )
            .expect("the host's message goes");
    }
}

/// Damages what `directory`, whose stack does not run, keeps as `block`'s summary, which was kept.
pub fn damage_summary(directory: &std::path::Path, block: Uuid) {
    // `Table::Summary`.
    let damaged = rusqlite::Connection::open(directory.join(crate::REFS_FILE))
        .and_then(|database| {
            database.execute(
                "UPDATE refs SET value = X'' WHERE kind = 15 AND instr(key, ?1) > 0",
                [block.as_bytes()],
            )
        })
        .expect("the row is damaged");
    assert_eq!(damaged, 1);
}

/// Makes the organization `name` of the account `me`, whose keys its server has from then on.
pub fn make_organization(url: String, token: String, me: crate::accounts::Me, name: &str) -> Uuid {
    let made = crate::accounts::create_organization(url, token, me, name.to_owned());
    let made = runtime().block_on(made);
    made.expect("the organization is created").id
}

/// Saves `content` in `block`, made at the root where it is not there yet, of a local account whose
/// stack, that of `config`, does not run.
pub fn save_locally<C: be_block_content::BlockContent>(
    config: &crate::Config,
    block: Uuid,
    content: &C,
) {
    let peer = crate::worker::local(config).expect("the account opens");
    runtime().block_on(async {
        (peer
            .ensure::<C>(block, be_block_graph::BlockParent::Root)
            .await)
            .expect("the block is there");
        let head = peer.newest_head(block).await.expect("its head is known");
        (peer.save(block, content, head).await).expect("the content is saved");
    });
}

/// What `block` holds in such an account.
pub fn saved_locally<C: be_block_content::BlockContent>(
    config: &crate::Config,
    block: Uuid,
) -> Option<C> {
    let peer = crate::worker::local(config).expect("the account opens");
    runtime()
        .block_on(peer.open(block))
        .expect("the block opens")
}
