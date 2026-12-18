use std::rc::Rc;
use std::sync::Arc;

use be_block_client::{Credentials, Event, Peer, PeerConfig};
use be_block_keys::{InviteCode, RecoveryPhrase, noise::Channel};
use be_block_protocol::SessionHost;
use be_block_store::MemoryStore;
use uuid::Uuid;

use crate::Server;
use crate::in_process::World;

/// How many times a [`Player`] steps its world waiting for the server or a host before it fails
/// the test: each a frame of every device that wants one, or a round.
const PATIENCE: usize = 7200;

/// A player that is no device: an account of a test [`Server`] reaching it as a raw
/// be-block-client peer, with no be-host, as a game's own client would. It opens a Join link
/// and speaks to whoever hosts the block on its host channel (projects/be3/guides/blocks/hosted.md,
/// "Hosting"), so a test can watch members carry on across hosts. It runs in the server's world
/// (`in_process`), over a network of its own, and steps the world while it waits.
pub struct Player {
    name: String,
    peer: Arc<Peer<MemoryStore>>,
    events: tokio::sync::broadcast::Receiver<Event>,
    organization: Option<Uuid>,
    url: String,
    token: String,
    phrase: RecoveryPhrase,
    dial: be_block_client::Dial,
    world: Rc<World>,
}

impl Player {
    /// Makes an account named `name` on `server` and signs a player of it in.
    pub fn sign_in(server: &Server, name: &str) -> Self {
        let world = World::of(server).unwrap_or_else(|| {
            panic!("{name}'s server was not made in process: make it with server()")
        });
        let account = server.account(name);
        let token = server.token(account.id);
        let link = server.link();
        let dial: be_block_client::Dial = Arc::new(move || link.connect());
        let url = be_block_client::socket_url(&server.url());
        let phrase = RecoveryPhrase::generate();
        let peer = {
            let (url, token, phrase, dial, named) = (
                url.clone(),
                token.clone(),
                phrase.clone(),
                Arc::clone(&dial),
                name.to_owned(),
            );
            world.block_on(
                async move {
                    let (connection, _) = be_block_client::Connection::connect_dialed(
                        &url,
                        &be_block_client::Clock::real(),
                        &Credentials::Token(token.clone()),
                        &dial,
                    )
                    .await
                    .unwrap_or_else(|error| panic!("{named} could not connect: {error:?}"));
                    let personal =
                        be_block_protocol::read::<Vec<be_block_protocol::Organization>, _>(
                            &connection,
                            None,
                            be_block_protocol::Query::Organizations,
                        )
                        .await
                        .ok()
                        .and_then(Result::ok)
                        .and_then(|organizations| {
                            organizations.into_iter().find(|organization| {
                                organization.kind == be_block_protocol::OrganizationKind::Personal
                            })
                        })
                        .unwrap_or_else(|| panic!("{named} has no personal organization"))
                        .id;
                    connect(named, url, token, phrase, dial, personal).await
                },
                PATIENCE,
            )
        }
        .unwrap_or_else(|error| panic!("{name} did not sign in: {error}"));
        let events = peer.connection().subscribe();
        Player {
            name: name.to_owned(),
            peer,
            events,
            organization: None,
            url,
            token,
            phrase,
            dial,
            world,
        }
    }

    /// Runs `future` in its world to its end.
    fn run<T: Send + 'static>(
        &self,
        what: &str,
        future: impl std::future::Future<Output = T> + Send + 'static,
    ) -> T {
        self.world
            .block_on(future, PATIENCE)
            .unwrap_or_else(|error| panic!("{} waited too long to {what}: {error}", self.name))
    }

    /// A peer of its account in `organization`, as it signed in.
    fn peer_in(&self, organization: Uuid) -> Arc<Peer<MemoryStore>> {
        self.run(
            "open the organization",
            connect(
                self.name.clone(),
                self.url.clone(),
                self.token.clone(),
                self.phrase.clone(),
                Arc::clone(&self.dial),
                organization,
            ),
        )
    }
}

impl Player {
    /// Opens the share link `link` (as a device's share dialog shows it), answering the block
    /// it shares, and opens the organization it is in, as a guest of it if need be.
    pub fn open_share_link(&mut self, link: &str) -> Uuid {
        let code = link
            .split_once("#share/")
            .map_or(link, |(_, code)| code)
            .trim();
        let code = InviteCode::parse(code)
            .unwrap_or_else(|error| panic!("{link} is no share link: {error:?}"));
        let peer = Arc::clone(&self.peer);
        let (link, _) = self
            .run("open the link", async move {
                be_block_client::share_links::open_share_link(
                    &peer.connection(),
                    peer.keys().identity(),
                    peer.account(),
                    &code,
                    None,
                )
                .await
            })
            .unwrap_or_else(|error| panic!("{} could not open the link: {error:?}", self.name));
        self.organization = Some(link.organization);
        self.peer = self.peer_in(link.organization);
        self.events = self.peer.connection().subscribe();
        link.block
    }

    /// Joins `block`'s live session as a Join member, answering who hosts it as of the join.
    pub fn join(&mut self, block: Uuid) -> Option<SessionHost> {
        let organization = self
            .organization
            .unwrap_or_else(|| panic!("{} opened no link", self.name));
        let connection = self.peer.connection();
        let joined = self
            .run("join", async move {
                connection
                    .join(
                        organization,
                        block,
                        be_block_store::Hash::from_bytes([0; 32]),
                    )
                    .await
            })
            .unwrap_or_else(|error| panic!("{} could not join: {error:?}", self.name));
        joined.host
    }

    /// Waits until the server says a host other than `than` hosts `block`, answering it.
    pub fn host_other_than(&mut self, block: Uuid, than: Option<SessionHost>) -> SessionHost {
        let than = than.map(|host| host.client);
        loop {
            if let Event::Host {
                block: of,
                host: Some(host),
                ..
            } = self.next(&format!("a host other than {than:?}"))
                && of == block
                && Some(host.client) != than
            {
                return host;
            }
        }
    }

    /// Handshakes with `host` on `block`'s host channel and says `said` on the channel it
    /// opens, which has the host admit this player (projects/be3/guides/blocks/hosted.md, "Hosting").
    pub fn handshake(&mut self, block: Uuid, host: SessionHost, said: &[u8]) -> Channel {
        let peer = Arc::clone(&self.peer);
        let account = host.account;
        let (joining, first) = self
            .run("check the host", async move {
                peer.join_host(block, account).await
            })
            .unwrap_or_else(|error| panic!("{} could not check the host: {error:?}", self.name));
        let connection = self.peer.connection();
        self.run("reach the host", async move {
            connection.send_host(block, None, first).await
        })
        .unwrap_or_else(|error| panic!("{} could not reach the host: {error:?}", self.name));
        let answer = loop {
            if let Event::Hosted {
                block: of,
                from,
                payload,
                ..
            } = self.next("the host's answer")
                && of == block
                && from == host.client
            {
                break payload;
            }
        };
        let mut channel = joining
            .finish(&answer)
            .unwrap_or_else(|error| panic!("{}'s handshake failed: {error:?}", self.name));
        let connection = self.peer.connection();
        let sealed = channel.seal(said);
        self.run("speak", async move {
            connection.send_host(block, None, sealed).await
        })
        .unwrap_or_else(|error| panic!("{} could not speak: {error:?}", self.name));
        channel
    }

    fn next(&mut self, what: &str) -> Event {
        for _ in 0..PATIENCE {
            match self.events.try_recv() {
                Ok(event) => return event,
                Err(tokio::sync::broadcast::error::TryRecvError::Empty) => {}
                // Events dropped unseen may have held what it waits for: no test should pass or
                // fail on a guess about them.
                Err(tokio::sync::broadcast::error::TryRecvError::Lagged(skipped)) => {
                    panic!("{} missed {skipped} events waiting for {what}", self.name)
                }
                Err(error) => panic!("{}'s events ended waiting for {what}: {error}", self.name),
            }
            self.world
                .step()
                .unwrap_or_else(|error| panic!("{} could not wait for {what}: {error}", self.name));
        }
        panic!("{} waited too long for {what}", self.name)
    }
}

/// A peer of the account `token` signs in, in `organization`, over connections `dial` makes.
async fn connect(
    name: String,
    url: String,
    token: String,
    phrase: RecoveryPhrase,
    dial: be_block_client::Dial,
    organization: Uuid,
) -> Arc<Peer<MemoryStore>> {
    let peer = Peer::connect(
        PeerConfig::new(url, phrase.secret(), Credentials::Token(token))
            .organization(Some(organization))
            .dialing(dial),
        MemoryStore::new(),
    )
    .await
    .unwrap_or_else(|error| panic!("{name} could not open the organization: {error:?}"));
    Arc::new(peer)
}
