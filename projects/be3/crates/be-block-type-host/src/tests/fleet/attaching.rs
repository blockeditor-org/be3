//! A device with a local account and one signed in beside it, their blocks in one store and one
//! database, and the server the second is on.

use be_block_graph::{UNFILED_TYPE, WORKSPACE_TYPE};
use be_block_protocol::Listing;
use be_type_workspace::WorkspaceContent;

use super::*;
use crate::attach::{Arrives, Lists, Names, NotAttached, Row, Survey, attach, survey, unlist};
use crate::detach::{Found, Had, Lacking, Settles, detach, gather};
use crate::transfer::Asked;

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
        forget(&self.file);
    }
}

fn database() -> std::path::PathBuf {
    std::env::temp_dir().join(format!("be-attaching-{}.sqlite3", Uuid::new_v4()))
}

/// The file SQLite keeps beside the database `file`, with this at its end.
fn beside(file: &std::path::Path, end: &str) -> std::path::PathBuf {
    let mut beside = file.to_owned().into_os_string();
    beside.push(end);
    beside.into()
}

fn forget(file: &std::path::Path) {
    for end in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(beside(file, end));
    }
}

/// Where each transaction in `log`, a write-ahead log of SQLite, ends.
fn writes_in(log: &[u8]) -> impl Iterator<Item = usize> {
    let number = |at: usize| u32::from_be_bytes(log[at..at + 4].try_into().expect("four bytes"));
    let frame = 24 + number(8) as usize;
    let of_this_log = move |at: &usize| log[at + 8..at + 16] == log[16..24];
    // A transaction's last frame alone says how long the database is.
    (32..)
        .step_by(frame)
        .take_while(move |at| at + frame <= log.len())
        .take_while(of_this_log)
        .filter(move |at| number(at + 4) != 0)
        .map(move |at| at + frame)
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
        let file = database();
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

    /// `run`, with a network that carries `up`, of a process that ends once it wrote `writes` times to its database after the last
    /// message it sent. False where it wrote no more than that.
    pub(in crate::tests) fn run_until<T>(
        &mut self,
        writes: usize,
        up: Carries,
        with: impl AsyncFnOnce(&mut Accounts) -> T,
    ) -> (Option<T>, bool) {
        let log = beside(&self.file, "-wal");
        self.wire = Wire::new();
        self.wire.up.send_replace(up);
        self.wire.writes.set(log.clone()).expect("it is new");
        self.wire.note_written();
        let whole = std::fs::read(&self.file).expect("the database is there");
        let ran = self.run(with);
        self.carries(Carries::Everything, Carries::Everything);
        // The log of the database holds all it wrote, in the order it did.
        assert!(
            std::fs::read(&self.file).expect("the database is there") == whole,
            "the log was written into the database"
        );
        let mut log = std::fs::read(log).expect("the log is there");
        let sent = self.wire.written.load(Ordering::SeqCst) as usize;
        let ends: Vec<usize> = writes_in(&log).filter(|end| *end > sent).collect();
        if writes >= ends.len() {
            return (ran, false);
        }
        log.truncate(writes.checked_sub(1).map_or(sent, |last| ends[last]));
        let file = database();
        std::fs::write(&file, whole).expect("the database is copied");
        std::fs::write(beside(&file, "-wal"), log).expect("the log is copied");
        self.refs = RefsDb::open(&file).expect("the device's refs open as they were");
        forget(&std::mem::replace(&mut self.file, file));
        (ran, true)
    }

    /// Damages the row of `table` (`Table`, by its number) that the device keeps of `block`, which
    /// one account has.
    pub(in crate::tests) fn damage(&mut self, table: i64, block: Uuid) {
        let damaged = rusqlite::Connection::open(&self.file).and_then(|database| {
            database.execute(
                "UPDATE refs SET value = X'' WHERE kind = ?1 AND instr(key, ?2) > 0",
                (table, block.as_bytes()),
            )
        });
        assert_eq!(damaged.expect("the row is damaged"), 1);
        self.refs = RefsDb::open(&self.file).expect("the device's refs open again");
    }

    /// Lets go of all the device keeps of the local account, as one begins that is made anew.
    pub(in crate::tests) fn forget_local(&mut self) {
        let (account, organization, _) = &self.local;
        let gone = self.refs.forget("", *account, *organization);
        gone.expect("the device's refs are written");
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

    /// Has the device go on with another account, which has nothing yet: the one it had, on another
    /// device of its own.
    pub(in crate::tests) fn switch(&mut self, name: &str) -> Arc<Peer<MemoryStore>> {
        self.token = self.server.token(self.server.account(name).id);
        self.phrase = be_block_keys::RecoveryPhrase::generate();
        let other = signed_in(&self.server, &self.rounds, &self.phrase, &self.token);
        std::mem::replace(&mut self.elsewhere, Arc::new(other))
    }

    /// Has `another` make the workspace `id`, whoever that id is kept for.
    pub(in crate::tests) fn plant(&mut self, another: &Peer<MemoryStore>, id: Uuid) {
        let account = self.elsewhere.account();
        self.server.overlook(account, true);
        self.beside(async {
            workspace_as(another, id, "Planted").await;
        });
        self.server.overlook(account, false);
    }

    /// Has the server lose the bytes of `object`.
    pub(in crate::tests) fn lose(&self, object: be_lib_parts::Hash) {
        self.server.lose_object(object);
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

/// The type modules, asked for an attach as the app does.
struct ListsIn<'a>(&'a mut Replicas<Quiet>, crate::Ctx<'a, Quiet>);

impl Lists for ListsIn<'_> {
    fn folder(&mut self, name: &str) -> Asked<'_, Option<Uuid>> {
        let name = name.to_owned();
        Box::pin(async move { self.0.folder(self.1, &name).await })
    }

    fn list(
        &mut self,
        kind: Uuid,
        content: Option<Vec<u8>>,
        change: be_sdk_type_api::Change,
    ) -> Asked<'_, Result<Option<(Vec<u8>, be_sdk_type_api::Description)>, String>> {
        Box::pin(async move {
            let client = be_block_content::be_block_model::local_client();
            let Some(listed) = (self.0.apply(self.1, kind, content, client, change)).await? else {
                return Ok(None);
            };
            let described = self.0.describe(self.1, kind, &listed).await;
            Ok(Some((listed, described.expect("what it lists reads"))))
        })
    }
}

/// Sends what waits, and has no edit taken into a commit.
struct Sends<'a>(&'a Accounts);

impl Settles for Sends<'_> {
    fn settle(
        &mut self,
        _: Vec<(Uuid, Uuid)>,
    ) -> Asked<'_, Result<(), be_block_client::ClientError>> {
        Box::pin(async move {
            while self.0.online.outbox_front(1) != [] {
                self.0.online.drain(|_| false).await?;
            }
            Ok(())
        })
    }
}

impl Accounts {
    /// Has all files of the online account here, with how far it was as each came.
    pub(in crate::tests) async fn gather(
        &self,
    ) -> Result<(Result<Found, Vec<Lacking>>, Vec<Had>), be_block_client::ClientError> {
        self.gather_all(&[]).await
    }

    async fn gather_all(
        &self,
        without: &[Uuid],
    ) -> Result<(Result<Found, Vec<Lacking>>, Vec<Had>), be_block_client::ClientError> {
        let told = Mutex::new(Vec::new());
        let had = |had| told.lock().unwrap().push(had);
        let found = gather(&self.online, without, &mut Sends(self), &had).await?;
        Ok((found, told.into_inner().unwrap()))
    }

    /// Has the local account, which has nothing, go on with the files of the online one: what
    /// stays there.
    pub(in crate::tests) async fn detach(
        &self,
    ) -> Result<Result<Found, Vec<Lacking>>, be_block_client::ClientError> {
        self.detach_all(&[]).await
    }

    /// As `detach`, without what the server lost of `lost`.
    pub(in crate::tests) async fn detach_without(
        &self,
        lost: &[Uuid],
    ) -> Result<Result<Found, Vec<Lacking>>, be_block_client::ClientError> {
        self.detach_all(lost).await
    }

    async fn detach_all(
        &self,
        without: &[Uuid],
    ) -> Result<Result<Found, Vec<Lacking>>, be_block_client::ClientError> {
        let found = match self.gather_all(without).await?.0 {
            Ok(found) => found,
            Err(lacking) => return Ok(Err(lacking)),
        };
        let detached = detach(&self.online, &self.local, &found, "Online").await?;
        Ok(detached.map(|()| found))
    }

    pub(in crate::tests) async fn survey(&mut self) -> Survey {
        let (local, online) = (&self.local, &*self.online);
        let mut modules = ListsIn(&mut self.replicas, (&self.online, &self.shared));
        let surveyed = survey(local, online, &mut modules, &names()).await;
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
        let mut modules = ListsIn(&mut self.replicas, (&self.online, &self.shared));
        attach(local, online, &mut modules, &names(), shown).await
    }

    pub(in crate::tests) async fn unlist(&mut self, from: &Peer<MemoryStore>, blocks: &[Uuid]) {
        let mut modules = ListsIn(&mut self.replicas, (&self.online, &self.shared));
        let unlisted = unlist(from, &mut modules, blocks).await;
        unlisted.expect("My files lists them no longer");
    }

    /// Sends all that waits, merging what was changed on the server too, as the app does.
    pub(in crate::tests) async fn send(&mut self) {
        while self.online.outbox_front(1) != [] {
            let drained = self.online.drain(|_| false).await;
            for outcome in drained.expect("the outbox drains") {
                match outcome {
                    Drained::Created { .. }
                    | Drained::Published { .. }
                    | Drained::Held { .. }
                    | Drained::Moved { .. }
                    | Drained::Resealed { .. }
                    | Drained::Appended { .. } => {}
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
        account: "Laptop".to_owned(),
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

/// Writes `words` in the log of `block`.
pub(in crate::tests) async fn say(peer: &Peer<MemoryStore>, block: Uuid, words: &str) {
    let said = peer.append(block, "test", words.as_bytes(), Default::default());
    said.await.expect("it is said");
}

/// What a local account said in the log of `block`, which `peer` has as history.
pub(in crate::tests) async fn said(peer: &Peer<MemoryStore>, block: Uuid) -> Vec<String> {
    let read = peer.read_log(block, 0, u32::MAX).await.expect("it is read");
    (read.entries.into_iter())
        .map(|entry| entry.imported.expect("it is history").said)
        .map(|said| String::from_utf8(said.expect("it opens").bytes).expect("words"))
        .collect()
}

/// Has `repository` hold a version for good, as a commit of its own, then saves what names it, as
/// a version command does.
pub(in crate::tests) async fn hold_version(
    peer: &Peer<MemoryStore>,
    repository: Uuid,
) -> be_lib_parts::Hash {
    let summary = peer.summary(repository).await.expect("it is there");
    let head = peer.head_of(&summary).expect("it was written");
    let mut version = peer.commits().get(head).expect("it is here");
    version.time += 1;
    let key = peer.sealing_key(repository).await.expect("it is sealed");
    let version = peer
        .commits()
        .put(key, &version)
        .expect("it is kept")
        .hash();
    let objects = [version];
    let held = peer.hold(repository, &objects, be_block_protocol::Hold::Lasting);
    held.await.expect("it is held");
    write(peer, repository, &format!("{version:?}")).await;
    version
}

/// Makes a workspace named `name`, empty.
pub(in crate::tests) async fn workspace(peer: &Peer<MemoryStore>, name: &str) -> Uuid {
    let block = Uuid::now_v7();
    workspace_as(peer, block, name).await;
    block
}

/// Makes the workspace `block`, named `name`, empty.
pub(in crate::tests) async fn workspace_as(peer: &Peer<MemoryStore>, block: Uuid, name: &str) {
    let metadata = named(name);
    let made = peer.create_block(block, WORKSPACE_TYPE, BlockParent::Root, &metadata, false);
    made.await.expect("it is made");
}

/// Has `workspace` list `children`, and nothing else.
pub(in crate::tests) async fn list(peer: &Peer<MemoryStore>, workspace: Uuid, children: &[Uuid]) {
    let summary = peer.summary(workspace).await.expect("it is there");
    let head = peer.head_of(&summary);
    let mut content = WorkspaceContent::default();
    if let Some(head) = head {
        let commit = peer.load_head(workspace, head).await.expect("it opens");
        let stored = peer.load_manifest(&commit.manifest).await;
        let stored = WorkspaceContent::from_stored(&stored.expect("it opens"));
        content = stored.expect("it decodes");
    }
    for child in content.root().blocks() {
        if !children.contains(&child) {
            let edit = content.root().remove(child);
            content.apply(&edit);
        }
    }
    for child in children {
        if !content.root().blocks().contains(child) {
            let edit = content.root().add(*child);
            content.apply(&edit);
        }
    }
    let saved = peer.save(workspace, &content, head).await;
    saved.expect("it is saved");
}

/// The files `peer`'s account has on the server, which its own block is not one of.
pub(in crate::tests) async fn files(peer: &Peer<MemoryStore>) -> Files {
    let mut shown = Files::new();
    let own = be_block::account_block(peer.organization(), peer.account());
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
            if summary.id == own {
                continue;
            }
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

pub(in crate::tests) fn card(peer: &Peer<MemoryStore>, name: &str) -> be_block_keys::ContactCard {
    let (account, identity) = (peer.account(), peer.keys().identity());
    be_block_client::contacts::card(account, identity, name, "someone@example.com")
}

/// Has the two accounts be each other's contact.
pub(in crate::tests) async fn befriend(maker: &Peer<MemoryStore>, accepter: &Peer<MemoryStore>) {
    use be_block_client::contacts::{Expected, accept_link, make_link};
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
