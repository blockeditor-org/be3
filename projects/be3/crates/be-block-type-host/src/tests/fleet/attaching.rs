//! A device with a local account and one signed in beside it, their blocks in one store and one
//! database, and the server the second is on.

use be_block_graph::{UNFILED_TYPE, WORKSPACE_TYPE};
use be_block_protocol::Listing;
use be_type_workspace::WorkspaceContent;

use super::*;
use crate::attach::{Arrives, Names, NotAttached, Row, Survey, attach, survey};

pub(in crate::tests) const FILES_FROM: &str = "Files from Laptop";

/// What an account shows: each block by its name and what it is, below the one it lies in, those a
/// workspace doesn't list marked as in the trash.
pub(in crate::tests) type Files = Vec<String>;

pub(in crate::tests) struct Attaching {
    server: Server,
    rounds: Rounds,
    /// The account it attaches to, on another device.
    elsewhere: Arc<Peer<MemoryStore>>,
    phrase: be_block_keys::RecoveryPhrase,
    token: String,
    wire: Arc<Wire>,
    store: MemoryStore,
    refs: RefsDb,
    file: std::path::PathBuf,
    /// The account and organization of the local account, and its secret.
    local: (Uuid, Uuid, be_block_keys::RecoveryPhrase),
}

impl Drop for Attaching {
    fn drop(&mut self) {
        for end in ["", "-wal", "-shm"] {
            let mut file = self.file.clone().into_os_string();
            file.push(end);
            let _ = std::fs::remove_file(file);
        }
    }
}

/// The device's two accounts, open.
pub(in crate::tests) struct Accounts {
    pub(in crate::tests) local: Peer<MemoryStore>,
    pub(in crate::tests) online: Arc<Peer<MemoryStore>>,
    shared: Arc<Mutex<Quiet>>,
    replicas: Replicas<Quiet>,
}

impl Attaching {
    pub(in crate::tests) fn new() -> Self {
        let (server, rounds) = served();
        let token = server.token(server.account("Owner").id);
        let phrase = be_block_keys::RecoveryPhrase::generate();
        let elsewhere = signed_in(&server, &rounds, &phrase, &token);
        let file = std::env::temp_dir().join(format!("be-attaching-{}.sqlite3", Uuid::new_v4()));
        Self {
            server,
            rounds,
            elsewhere: Arc::new(elsewhere),
            phrase,
            token,
            wire: Wire::new(),
            store: MemoryStore::new(),
            refs: RefsDb::open(&file).expect("the device's refs open"),
            file,
            local: (
                Uuid::now_v7(),
                Uuid::now_v7(),
                be_block_keys::RecoveryPhrase::generate(),
            ),
        }
    }

    /// Runs `with` on the device's accounts, as a process that ends after it: none where it waits
    /// for what the network does not carry, and ends there.
    pub(in crate::tests) fn run<T>(
        &mut self,
        with: impl AsyncFnOnce(&mut Accounts) -> T,
    ) -> Option<T> {
        let (wire, server) = (Arc::clone(&self.wire), self.server.clone());
        let config = PeerConfig::new(
            be_block_client::socket_url(&server.url()),
            self.phrase.secret(),
            Credentials::Token(self.token.clone()),
        )
        .organization(Some(self.elsewhere.organization()))
        .refs(self.refs.clone())
        .dialing(Arc::new(move |_| wire.connect(&server)));
        let (account, organization, phrase) = &self.local;
        let own = PeerConfig::new("", phrase.secret(), Credentials::Header).refs(self.refs.clone());
        let local = Peer::local(own, *account, *organization, self.store.clone());
        let local = local.expect("the local account opens");
        let store = self.store.clone();
        let ran = self.rounds.polled().run(async move {
            let online = Peer::connect(config, store).await;
            let online = online.expect("the account signs in");
            let contacts = online.refresh_contacts().await;
            contacts.expect("the contacts are read");
            let mut accounts = Accounts {
                local,
                online: Arc::new(online),
                shared: Arc::default(),
                replicas: Replicas::new(attached_modules().await),
            };
            with(&mut accounts).await
        });
        self.wire.cuts.send_modify(|cuts| *cuts += 1);
        self.rounds.polled().settle();
        self.refs = RefsDb::open(&self.file).expect("the device's refs open again");
        ran
    }

    /// Damages what the device keeps as the summary of `block`, which one account has.
    pub(in crate::tests) fn damage_summary(&mut self, block: Uuid) {
        // `Table::Summary`.
        let damaged = rusqlite::Connection::open(&self.file).and_then(|database| {
            database.execute(
                "UPDATE refs SET value = X'' WHERE kind = 15 AND instr(key, ?1) > 0",
                [block.as_bytes()],
            )
        });
        assert_eq!(damaged.expect("the row is damaged"), 1);
        self.refs = RefsDb::open(&self.file).expect("the device's refs open again");
    }

    /// Runs `with` as another device of the online account.
    pub(in crate::tests) fn elsewhere<T>(
        &mut self,
        with: impl AsyncFnOnce(&Peer<MemoryStore>) -> T,
    ) -> T {
        let elsewhere = Arc::clone(&self.elsewhere);
        self.beside(async move { with(&elsewhere).await })
    }

    /// Runs what other devices do.
    pub(in crate::tests) fn beside<T>(&mut self, with: impl Future<Output = T>) -> T {
        let ran = self.rounds.polled().run(with);
        ran.expect("the server answers a device that is always connected")
    }

    /// Another account on the server, on a device of its own.
    pub(in crate::tests) fn another(&mut self, name: &str) -> Peer<MemoryStore> {
        let token = self.server.token(self.server.account(name).id);
        let phrase = be_block_keys::RecoveryPhrase::generate();
        signed_in(&self.server, &self.rounds, &phrase, &token)
    }

    /// Has the network carry so much from now on.
    pub(in crate::tests) fn carries(&self, up: Carries, down: Carries) {
        self.wire.up.send_replace(up);
        self.wire.down.send_replace(down);
    }
}

/// A device that is always connected, signed in with `token` to the server's personal accounts.
fn signed_in(
    server: &Server,
    rounds: &Rounds,
    phrase: &be_block_keys::RecoveryPhrase,
    token: &str,
) -> Peer<MemoryStore> {
    let organization = server.personal_organization();
    let reached = server.clone();
    let config = PeerConfig::new(
        be_block_client::socket_url(&server.url()),
        phrase.secret(),
        Credentials::Token(token.to_owned()),
    )
    .organization(Some(organization))
    .dialing(Arc::new(move |_| reached.connect()));
    let connected = (rounds.polled()).run(Peer::connect(config, MemoryStore::new()));
    (connected.expect("the server answers")).expect("the account signs in")
}

async fn attached_modules() -> crate::Modules {
    let modules = vec![
        in_process::<be_type_text::BlockTypes>("be3.text"),
        in_process::<be_type_workspace::BlockTypes>("be3.workspace"),
    ];
    started(modules, be_block_client::Clock::manual()).await
}

impl Accounts {
    pub(in crate::tests) async fn survey(&mut self) -> Survey {
        let surveyed = survey(
            &self.local,
            &*self.online,
            &mut self.replicas.modules,
            &names(),
        )
        .await;
        surveyed.expect("the two accounts are compared")
    }

    /// Attaches the local account, and sends all it brings.
    pub(in crate::tests) async fn attach(&mut self) {
        let rows = self.survey().await.rows;
        self.attach_as(&rows).await.expect("it is attached");
        self.send().await;
    }

    pub(in crate::tests) async fn attach_as(&mut self, shown: &[Row]) -> Result<(), NotAttached> {
        let (local, online) = (&self.local, &*self.online);
        attach(local, online, &mut self.replicas.modules, &names(), shown).await
    }

    /// Sends all that waits, merging what was changed on the server too, as the app does.
    pub(in crate::tests) async fn send(&mut self) {
        while self.online.outbox_front(1) != [] {
            let drained = self.online.drain(|_| false).await;
            for outcome in drained.expect("the outbox drains") {
                match outcome {
                    Drained::Created { .. } | Drained::Published { .. } => {}
                    Drained::Diverged { block, remote, .. } => {
                        let ctx = (&self.online, &self.shared);
                        let merged = self.replicas.merge_diverged(ctx, block, remote).await;
                        merged.expect("both sides' changes merge");
                    }
                    other => panic!("{other:?}"),
                }
            }
        }
    }
}

/// The rows of `survey` by name, each as what is shown of it.
pub(in crate::tests) fn rows(survey: &Survey) -> Vec<(Option<String>, Arrives, u64)> {
    let mut rows: Vec<_> = (survey.rows.iter())
        .map(|row| (row.name.clone(), row.arrives, row.blocks))
        .collect();
    rows.sort_by_key(|(name, _, _)| name.clone());
    rows
}

/// A row that `rows` tells.
pub(in crate::tests) fn row(
    name: &str,
    arrives: Arrives,
    blocks: u64,
) -> (Option<String>, Arrives, u64) {
    (Some(name.to_owned()), arrives, blocks)
}

fn names() -> Names {
    Names {
        workspace: FILES_FROM.to_owned(),
        unfiled: "Unfiled".to_owned(),
    }
}

fn named(name: &str) -> be_block_content::BlockMetadata {
    let mut metadata = be_block_content::BlockMetadata::default();
    metadata.insert(&be_block_content::NAME, &name.to_owned());
    metadata
}

pub(in crate::tests) fn my_files(peer: &Peer<MemoryStore>) -> Uuid {
    be_block::my_files(peer.organization(), peer.account())
}

pub(in crate::tests) fn unfiled(peer: &Peer<MemoryStore>) -> Uuid {
    be_block::unfiled(peer.organization(), peer.account())
}

/// Makes the account's My files and Unfiled, empty, as the app does when it is first opened.
pub(in crate::tests) async fn make_own(peer: &Peer<MemoryStore>) {
    for (block, kind, name) in [
        (my_files(peer), WORKSPACE_TYPE, "My files"),
        (unfiled(peer), UNFILED_TYPE, "Unfiled"),
    ] {
        let metadata = named(name);
        let made = peer.create_block(block, kind, BlockParent::Root, &metadata, false);
        made.await.expect("it is made");
    }
}

/// Makes a text named `name` in `parent`, which holds its name.
pub(in crate::tests) async fn text(
    peer: &Peer<MemoryStore>,
    name: &str,
    parent: BlockParent,
) -> Uuid {
    let block = Uuid::now_v7();
    text_as(peer, block, name, parent).await;
    block
}

/// Makes the text `block`, named `name`, in `parent`, which holds its name.
pub(in crate::tests) async fn text_as(
    peer: &Peer<MemoryStore>,
    block: Uuid,
    name: &str,
    parent: BlockParent,
) {
    let metadata = named(name);
    let made = peer.create_block(block, TextContent::CONTENT_TYPE, parent, &metadata, false);
    made.await.expect("it is made");
    write(peer, block, name).await;
}

pub(in crate::tests) async fn write(peer: &Peer<MemoryStore>, block: Uuid, text: &str) {
    let summary = peer.summary(block).await.expect("it is there");
    let content = TextBlock::new(text.to_owned()).content();
    let saved = peer.save(block, &content, peer.head_of(&summary)).await;
    saved.expect("it is saved");
}

/// Makes a workspace named `name`, empty.
pub(in crate::tests) async fn workspace(peer: &Peer<MemoryStore>, name: &str) -> Uuid {
    let (block, metadata) = (Uuid::now_v7(), named(name));
    let made = peer.create_block(block, WORKSPACE_TYPE, BlockParent::Root, &metadata, false);
    made.await.expect("it is made");
    block
}

/// Has `workspace` list `children`, and nothing else.
pub(in crate::tests) async fn list(peer: &Peer<MemoryStore>, workspace: Uuid, children: &[Uuid]) {
    let mut content = WorkspaceContent::default();
    for child in children {
        let edit = content.root().add(*child);
        content.apply(&edit);
    }
    let summary = peer.summary(workspace).await.expect("it is there");
    let saved = peer.save(workspace, &content, peer.head_of(&summary)).await;
    saved.expect("it is saved");
}

/// The files `peer`'s account has on the server.
pub(in crate::tests) async fn files(peer: &Peer<MemoryStore>) -> Files {
    let mut shown = Files::new();
    let mut below = vec![
        (String::new(), BlockParent::Root, None::<Vec<Uuid>>),
        ("Deleted/".to_owned(), BlockParent::Detached, None),
    ];
    while let Some((path, parent, lists)) = below.pop() {
        let listing = match parent {
            BlockParent::Detached => Listing::Deleted,
            parent => Listing::Children(parent),
        };
        let listed = peer.listing(listing).await.expect("it is listed").blocks;
        peer.learn(&listed).await.expect("its keys are read");
        for summary in listed {
            let trash = match &lists {
                Some(lists) if !lists.contains(&summary.id) => " (in the trash)",
                _ => "",
            };
            let metadata = peer.metadata(&summary).expect("its name opens");
            let name = metadata.name().unwrap_or_default();
            let holds = match summary.content_type {
                TextContent::CONTENT_TYPE => {
                    let head = summary.head.expect("it was written");
                    let manifest = peer.load_head(summary.id, head).await.expect("it opens");
                    let stored = peer.load_manifest(&manifest.manifest).await;
                    let content = TextContent::from_stored(&stored.expect("it opens"));
                    format!(": {}", TextBlock::text(&content.expect("it decodes")))
                }
                _ => String::new(),
            };
            shown.push(format!("{path}{name}{holds}{trash}"));
            // Unfiled has no content: all in it is there.
            let lists = match summary.content_type {
                UNFILED_TYPE | TextContent::CONTENT_TYPE => None,
                _ => Some((peer.content_references(&summary).await).expect("it opens")),
            };
            let parent = BlockParent::Block(summary.id);
            below.push((format!("{path}{name}/"), parent, lists));
        }
    }
    shown.sort_unstable();
    shown
}

/// Has the two accounts be each other's contact.
pub(in crate::tests) async fn befriend(maker: &Peer<MemoryStore>, accepter: &Peer<MemoryStore>) {
    use be_block_client::contacts::{Expected, accept_link, card, make_link};
    let card = |peer: &Peer<MemoryStore>, name| {
        card(
            peer.account(),
            peer.keys().identity(),
            name,
            "someone@example.com",
        )
    };
    let identity = |peer: &Peer<MemoryStore>| peer.keys().identity().clone();
    let code = make_link(&maker.connection(), &identity(maker), &card(maker, "Maker"))
        .await
        .expect("the link is made");
    accept_link(
        &accepter.connection(),
        &identity(accepter),
        &card(accepter, "Accepter"),
        &code,
        Expected::Contact,
        &Default::default(),
    )
    .await
    .expect("the link is accepted");
    maker.finish_links().await.expect("the links are finished");
    for peer in [maker, accepter] {
        peer.refresh_contacts()
            .await
            .expect("the contacts are read");
    }
}
