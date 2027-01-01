use std::{
    collections::{BTreeMap, BTreeSet, HashMap, VecDeque},
    pin::Pin,
    sync::{Arc, Mutex, PoisonError},
    task::{Context, Poll},
    time::Duration,
};

use be_block_commit::CommitId;
use be_block_protocol::{
    Authenticated, ClientId, Greeting, JoinedSession, Journal, JournalEntry, MembershipEntry,
    PairingMessage, Query, Secret, SessionEvent, SessionSend, SessionState, Target, Topic, Welcome,
    hello, read_hello, server,
};
use be_lib_parts::Hash;
use be_wasm_ops::{
    Method, MethodId, OpId, Side,
    net::{Arrival, Caller, Peer},
};
use futures_util::{
    StreamExt,
    future::{Either, select},
    stream::FuturesUnordered,
};
use tokio::sync::{broadcast, mpsc, watch};
use uuid::Uuid;

use crate::{
    ClientError, Clock,
    transport::{Frame, Reader, Writer, connect, spawn},
};

const EVENT_CAPACITY: usize = 4096;

const PING_FRAME_BYTES: usize = 32;

/// The socket plus the greeting. Once connected no request has a deadline of its own: each is
/// answered or fails with `Disconnected` when the connection closes.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// The client's ping timing, in be-block-protocol because the server's idle limit is derived
/// from it.
pub use be_block_protocol::{PING_INTERVAL, PONG_WAIT};
/// Silence after something was sent that the connection takes as a sign the server may be gone:
/// it pings then rather than at `PING_INTERVAL`, so a link that went silent under a request is
/// noticed in `ANSWER_WAIT` plus `PONG_WAIT`. The ping waits as long as any, so a server that
/// is slow but answers is not taken for gone. A message that has no answer (a relay, an
/// append) on an otherwise quiet link costs one extra ping this long after it.
pub const ANSWER_WAIT: Duration = Duration::from_secs(5);
/// How long a call waits with nothing coming for it or for what was sent before it. The server is
/// asked then whether it has caught up (`server::Server::caught_up`). A read
/// (`server::Server::read`) still unanswered as it says so fails (`ClientError::Unanswered`), so
/// whoever asked can say so and ask again. What changes something could be done twice if it were
/// asked again, so for that the connection is taken for gone: an edit is then sealed on this device
/// as one the server may hold. The server answers calls in turn, so one it still works out, or whose
/// answer is on its way, however slow it or the line, comes first: one that hangs in the server for
/// ever is waited for as long as its connection lives.
pub const CALL_WAIT: Duration = Duration::from_secs(30);

pub type Answer<T> = Pin<Box<dyn Future<Output = Result<T, ClientError>> + Send>>;

thread_local! {
    /// Set while an `out_of_step` future is polled.
    static OUT_OF_STEP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// `future`, the requests it starts on a `Connection` counted as out of step with the server
/// rather than awaited (`Connection::awaited_requests`): work that keeps a device in step
/// (sending the outbox, reading again what it shows already) and that a driver waits for with
/// `synced`, not `settle`. A request is counted by the poll that starts it, so what `future`
/// spawns is counted as its own task says. Wrap a read where it is defined, by what it is.
pub fn out_of_step<F: Future>(future: F) -> OutOfStep<F> {
    OutOfStep(Box::pin(future))
}

pub struct OutOfStep<F>(Pin<Box<F>>);

impl<F: Future> Future for OutOfStep<F> {
    type Output = F::Output;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<F::Output> {
        let _entered = OutOfStepScope::enter();
        self.0.as_mut().poll(context)
    }
}

/// Counts the requests started on this thread as out of step while `OutOfStep` polls, until it
/// is dropped, which restores what was counted before, a panic unwinding through it too.
struct OutOfStepScope(bool);

impl OutOfStepScope {
    fn enter() -> Self {
        Self(OUT_OF_STEP.replace(true))
    }
}

impl Drop for OutOfStepScope {
    fn drop(&mut self) {
        OUT_OF_STEP.set(self.0);
    }
}

pub async fn ask<T>(
    pending: impl Future<Output = Result<Result<T, be_block_protocol::Error>, be_wasm_ops::OpError>>,
) -> Result<T, ClientError> {
    Ok(pending.await??)
}

type Pump = Pin<Box<dyn Future<Output = ()> + Send>>;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Event {
    /// The tree of an entry point the connection follows changed, up to `sequence`: read it with
    /// `Query::Tree` (`Peer::changed_page`). The server tells nothing more of the entry until
    /// it is read to its end.
    TreeAdvanced {
        entry: Uuid,
        sequence: u64,
    },
    /// What lies at the top of the organization, in the trash or is shared with this account may
    /// have changed: list them again.
    Roots,
    /// A block this connection follows the summary of (`Peer::follow_known`), one it knows of
    /// without following a tree that holds it, changed: read its summary again.
    KnownChanged(Uuid),
    /// The server wrote a membership entry into a block's session (`SessionEvent::Membership`).
    Membership {
        block: Uuid,
        entry: MembershipEntry,
    },
    /// A block's journal starts from `commit` now, under its head `head`, sealed on `on` and
    /// holding its session's order through `through` in its `run`, with its base's sealed `state`
    /// when that is news to whoever is on `on` (`SessionEvent::Sealed`).
    Sealed {
        block: Uuid,
        commit: CommitId,
        through: u64,
        run: be_block_commit::Run,
        head: CommitId,
        on: Option<CommitId>,
        state: Option<Vec<u8>>,
    },
    Relayed {
        block: Uuid,
        from: ClientId,
        payload: Vec<u8>,
        /// When the server took it, by its clock (`SessionEvent::Relayed::received`).
        received: i64,
    },
    /// The order of a block's session numbered a submission, this connection's own too
    /// (`SessionEvent::Sequenced`); its payload sealed.
    Sequenced {
        block: Uuid,
        entry: JournalEntry,
    },
    /// A message on a block's host channel (`SessionEvent::Hosted`;
    /// projects/be3/guides/blocks/hosted.md): from the lease holder to this member, or to this
    /// holder from a member. Sealed end to end (`hosted::Channel`).
    Hosted {
        block: Uuid,
        from: ClientId,
        payload: Vec<u8>,
        received: i64,
    },
    /// Who hosts a block's session now (`SessionEvent::Host`), and whether it is this
    /// connection. Told too as each join of the session is answered, with the host as of it
    /// (`joined`): a join starts this connection in the session afresh, with no claim of its own.
    Host {
        block: Uuid,
        host: Option<be_block_protocol::SessionHost>,
        ours: bool,
        joined: bool,
    },
    /// A Join member came to or left a block's session this connection holds the lease of
    /// (`SessionEvent::Joiner`).
    Joiner {
        block: Uuid,
        change: be_block_protocol::JoinerChange,
    },
    Paired(PairingMessage),
    /// Entries were appended to a block's signed log the connection follows
    /// (`Peer::read_log`): `Peer::logged` takes them as they verify.
    Appended(be_block_protocol::Appended),
    /// An entry of a block's signed log the connection follows was redacted: `Peer::redacted`
    /// drops what this device kept of it.
    Redacted(be_block_protocol::Redacted),
    /// Keys this account may open were stored through another connection (`Topic::Keys`), or
    /// opened here by any path (`KeyBook::on_opened`: a fetch, a contact verified since, escrow):
    /// `Peer::keys_changed`, then reading again what was locked, opens what they unlock.
    KeysChanged,
    /// The account's notification modes changed on another of its devices
    /// (`Topic::Mutes`).
    MutesChanged,
    /// A message arrived in the account's mailbox, or another connection deleted one
    /// (`Topic::Mailbox`): a notice, an accepted link's card, a contact's key change, or a record
    /// of a contact made or removed. A device that takes a record into the account's block
    /// deletes its letter, so this tells the account's other devices that the block changed too.
    MailboxChanged,
    /// The organization's key work for this account may have changed (`Topic::KeyWork`): read it
    /// again.
    KeyWorkChanged,
    /// What the account's storage holds changed (`Topic::Storage`).
    StorageChanged,
}

#[derive(Default)]
struct Registry {
    subscribed: bool,
    /// The sessions this connection is in, by block, with the organization each block is in.
    sessions: HashMap<Uuid, Uuid>,
    /// The joins of each block on their way, and what its session told meanwhile, held until
    /// the newest is answered, so a subscriber hears none before it.
    joining: HashMap<Uuid, Joining>,
    /// The id the next join takes, counting up, so a later join has a larger one.
    joins: u64,
    /// This connection in each session it is in, as the session names it.
    clients: HashMap<Uuid, ClientId>,
}

/// A block's session being joined (`Registry::joining`).
#[derive(Default)]
struct Joining {
    /// The joins on their way, by id. The server answers them in the order they were sent, so
    /// the largest is answered last and its answer is the session as it is.
    out: BTreeSet<u64>,
    /// The join whose answer this connection took last; one answered after it is older, and
    /// stale.
    applied: u64,
    /// What the session told while a join newer than `applied` was on its way, each change of
    /// host with the membership index it is as of.
    held: Vec<(Event, Option<u64>)>,
}

impl Joining {
    /// Whether a join newer than the one taken is on its way, whose answer what the session
    /// tells now waits for.
    fn holding(&self) -> bool {
        self.out.last().is_some_and(|newest| *newest > self.applied)
    }
}

/// Takes a join that was dropped unanswered off its block's (`Connection::join`).
struct JoinHold {
    connection: Arc<Connection>,
    block: Uuid,
    join: u64,
    answered: bool,
}

impl Drop for JoinHold {
    fn drop(&mut self) {
        if self.answered {
            return;
        }
        let held = {
            let mut registry = self.connection.registry();
            let Some(joining) = registry.joining.get_mut(&self.block) else {
                return;
            };
            joining.out.remove(&self.join);
            // An earlier join still on its way answers for the session.
            if joining.holding() {
                return;
            }
            let held = std::mem::take(&mut joining.held);
            if joining.out.is_empty() {
                registry.joining.remove(&self.block);
            }
            held
        };
        // No answer is left to come before them, so they are told as they came. What the
        // dropped join changed on the server (its leave and join again) the session's
        // subscribers never hear, so its membership jumps an index and a replica joins again
        // (`Replicas::heard`).
        for (event, _) in held {
            let _ = self.connection.events.send(event);
        }
    }
}

/// What a connection signs in with, in its greeting.
#[derive(Clone)]
pub enum Credentials {
    Token(String),
    /// The request's Authorization header, which a proxy injects (`authorize`): `be` behind
    /// one, which never holds the token.
    Header,
}

impl Credentials {
    fn token(&self) -> Option<Secret> {
        match self {
            Self::Token(token) => Some(Secret(token.clone())),
            Self::Header => None,
        }
    }
}

pub struct Connection {
    peer: Peer,
    /// The requests started on it that count as awaited (`awaited`), by op, with their method.
    awaited: Mutex<BTreeMap<OpId, MethodId>>,
    shut: mpsc::UnboundedSender<()>,
    pumps: mpsc::UnboundedSender<Pump>,
    events: broadcast::Sender<Event>,
    closed: watch::Receiver<bool>,
    /// Asked to close (`close`): closed to whoever asks from then on, though its worker may
    /// still be shutting the socket.
    asked_to_close: std::sync::atomic::AtomicBool,
    due: watch::Receiver<Duration>,
    registry: Mutex<Registry>,
    /// The clock the connection keeps time by (`Clock::real` for an offline one).
    clock: Clock,
    /// What reaching the account's block learned, kept for the next pass
    /// (`AccountRecords::open`).
    pub(crate) account_block: Mutex<Option<crate::peer::account_block::Reached>>,
    /// The name and email the server greeted it with, until the peer published them as the
    /// account's name card (`Peer::publish_name`).
    pub(crate) greeted: Mutex<Option<(String, String)>>,
}

impl Caller for Connection {
    fn start(&self, parent: Option<OpId>, method: Method, args: be_wasm_ops::Carried) -> OpId {
        let op = self.peer.start(parent, method, args);
        if !OUT_OF_STEP.get() {
            self.awaited().insert(op, method.id);
        }
        op
    }

    fn poll_op(&self, op: OpId, context: &mut Context<'_>) -> Poll<Arrival> {
        let arrival = self.peer.poll_op(op, context);
        if let Poll::Ready(Arrival::Done(_)) = &arrival {
            self.awaited().remove(&op);
        }
        arrival
    }

    fn credit(&self, op: OpId, items: u32, bytes: u64) {
        self.peer.credit(op, items, bytes);
    }

    fn cancel(&self, op: OpId) {
        self.awaited().remove(&op);
        self.peer.cancel(op);
    }

    fn forget(&self, op: OpId) {
        self.awaited().remove(&op);
        self.peer.forget(op);
    }
}

impl Connection {
    /// Opens a connection signed in with `credentials`, in its greeting: the connection, and
    /// who it signed in as. One the server does not sign in fails with its refusal, and is
    /// closed before any call.
    pub async fn connect(
        url: &str,
        clock: &Clock,
        credentials: &Credentials,
    ) -> Result<(Arc<Self>, Authenticated), ClientError> {
        Self::open(connect(url), clock, credentials).await
    }

    /// Opens a connection as `connect` does, over a WebSocket to `url` on a stream `dial` makes
    /// rather than one to its host: to a server in process, over streams in memory.
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn connect_dialed(
        url: &str,
        clock: &Clock,
        credentials: &Credentials,
        dial: &be_lib_net::Dial,
    ) -> Result<(Arc<Self>, Authenticated), ClientError> {
        let socket = crate::transport::native::socket(url, Some(dial));
        let socket = async { socket.await.map_err(ClientError::Disconnected) };
        Self::open(socket, clock, credentials).await
    }

    async fn open(
        opened: impl std::future::Future<Output = Result<(Writer, Reader), ClientError>>,
        clock: &Clock,
        credentials: &Credentials,
    ) -> Result<(Arc<Self>, Authenticated), ClientError> {
        let greeting = Greeting {
            token: credentials.token(),
        };
        let opening = std::pin::pin!(async {
            let (mut writer, mut reader) = opened.await?;
            let signed_in = greet(&mut writer, &mut reader, &greeting).await?;
            Ok::<_, ClientError>((writer, reader, signed_in))
        });
        let (writer, reader, signed_in) = match select(opening, clock.sleep(CONNECT_TIMEOUT)).await
        {
            Either::Left((opened, _)) => opened?,
            Either::Right(_) => return Err(ClientError::TimedOut("connecting to the server")),
        };
        let (outbound, frames) = mpsc::unbounded_channel();
        let peer = Peer::new(Side::Guest, move |frame| {
            let _ = outbound.send(frame);
        });
        let (shut, shutting) = mpsc::unbounded_channel();
        let (pumps, pumping) = mpsc::unbounded_channel();
        let (events, _) = broadcast::channel(EVENT_CAPACITY);
        let (closing, closed) = watch::channel(false);
        let opened = clock.now();
        let (due, watched) = watch::channel(opened + PING_INTERVAL);
        let connection = Arc::new(Self {
            peer: peer.clone(),
            awaited: Mutex::default(),
            shut,
            pumps,
            events,
            closed,
            asked_to_close: std::sync::atomic::AtomicBool::new(false),
            due: watched,
            registry: Mutex::new(Registry::default()),
            clock: clock.clone(),
            account_block: Mutex::new(None),
            greeted: Mutex::new(Some((
                signed_in.display_name.clone(),
                signed_in.email.clone(),
            ))),
        });
        spawn(worker(
            Carried {
                writer,
                reader,
                peer,
                frames,
                shut: shutting,
                pumps: pumping,
                clock: clock.clone(),
                opened,
                due,
            },
            closing,
        ));
        Ok((connection, signed_in))
    }

    pub fn offline() -> Arc<Self> {
        let peer = Peer::new(Side::Guest, |_| {});
        peer.close();
        let (shut, _) = mpsc::unbounded_channel();
        let (pumps, _) = mpsc::unbounded_channel();
        let (events, _) = broadcast::channel(1);
        let (_, closed) = watch::channel(true);
        let (_, due) = watch::channel(Duration::MAX);
        Arc::new(Self {
            peer,
            awaited: Mutex::default(),
            shut,
            pumps,
            events,
            closed,
            asked_to_close: std::sync::atomic::AtomicBool::new(true),
            due,
            registry: Mutex::new(Registry::default()),
            clock: Clock::real(),
            account_block: Mutex::new(None),
            greeted: Mutex::new(None),
        })
    }

    /// The clock this connection keeps time by: monotonic, or a test's manual one.
    pub fn clock(&self) -> &Clock {
        &self.clock
    }

    fn awaited(&self) -> std::sync::MutexGuard<'_, BTreeMap<OpId, MethodId>> {
        self.awaited.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The requests this connection sent the server that hold up settle, by their method's
    /// name: each it has not had (and handed on) the answer to, started outside `out_of_step`,
    /// until the connection closes, as it does once it is declared lost (`ANSWER_WAIT` and
    /// `PONG_WAIT` after a request went unanswered), so a link that silently stopped answering
    /// holds up settle no longer than that.
    pub fn awaited_requests(&self) -> Vec<&'static str> {
        if self.is_closed() {
            return Vec::new();
        }
        self.awaited()
            .values()
            .map(|method| {
                be_block_protocol::server::METHODS
                    .iter()
                    .find(|known| known.id == *method)
                    .map_or("an unnamed request", |known| {
                        known
                            .name
                            .split_once('#')
                            .map_or(known.name, |(_, local)| local)
                    })
            })
            .collect()
    }

    fn registry(&self) -> std::sync::MutexGuard<'_, Registry> {
        self.registry.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn pump(&self, pump: impl Future<Output = ()> + Send + 'static) {
        let _ = self.pumps.send(Box::pin(pump));
    }

    /// Tells this connection's subscribers that keys this account may open arrived: a key opened
    /// here (`KeyBook::on_opened`), from a fetch, a contact verified since it was sealed, or
    /// escrow.
    pub(crate) fn keys_opened(&self) {
        let _ = self.events.send(Event::KeysChanged);
    }

    /// Tells this connection's subscribers of a redaction a read learned of, as the push they
    /// missed would have (`Peer::read_log`).
    pub(crate) fn redaction_read(&self, redacted: be_block_protocol::Redacted) {
        let _ = self.events.send(Event::Redacted(redacted));
    }

    /// Hears what the server tells this connection (`server::Server::events`) from now on: the
    /// trees, sessions and topics it follows (`Peer::follow_topics`), and its account's other
    /// connections' messages.
    pub fn subscribe(self: &Arc<Self>) -> broadcast::Receiver<Event> {
        let receiver = self.events.subscribe();
        if std::mem::replace(&mut self.registry().subscribed, true) {
            return receiver;
        }
        let mut told = server::client::events(&self.peer);
        let connection = Arc::clone(self);
        self.pump(async move {
            while let Some(event) = told.recv().await {
                if let Some(event) = connection.heard(event) {
                    let _ = connection.events.send(event);
                }
            }
        });
        receiver
    }

    /// What `event` tells this connection's subscribers; none for a session's while it is being
    /// joined, which waits for the join's answer (`join_session`).
    fn heard(&self, event: be_block_protocol::Event) -> Option<Event> {
        use be_block_protocol::Event as Told;
        Some(match event {
            Told::TreeAdvanced {
                entry, sequence, ..
            } => Event::TreeAdvanced { entry, sequence },
            Told::TopicChanged { topic, .. } => match topic {
                Topic::Roots => Event::Roots,
                Topic::Keys => Event::KeysChanged,
                Topic::KeyWork => Event::KeyWorkChanged,
                Topic::Mutes => Event::MutesChanged,
                Topic::Mailbox => Event::MailboxChanged,
                Topic::Storage => Event::StorageChanged,
                Topic::Known(block) => Event::KnownChanged(block),
                Topic::Tree(_) | Topic::Session(_) | Topic::BlockLog(_) => return None,
            },
            Told::Paired(message) => Event::Paired(message),
            Told::Appended(appended) => Event::Appended(appended),
            Told::Redacted(redacted) => Event::Redacted(redacted),
            Told::Session { block, event, .. } => {
                let mut index = None;
                let event = match event {
                    SessionEvent::Membership(entry) => Event::Membership { block, entry },
                    SessionEvent::Sealed {
                        commit,
                        through,
                        run,
                        head,
                        on,
                        state,
                    } => Event::Sealed {
                        block,
                        commit,
                        through,
                        run,
                        head,
                        on,
                        state,
                    },
                    SessionEvent::Relayed {
                        from,
                        payload,
                        received,
                    } => Event::Relayed {
                        block,
                        from,
                        payload,
                        received,
                    },
                    SessionEvent::Sequenced(entry) => Event::Sequenced { block, entry },
                    SessionEvent::Hosted {
                        from,
                        payload,
                        received,
                    } => Event::Hosted {
                        block,
                        from,
                        payload,
                        received,
                    },
                    SessionEvent::Host(change) => {
                        index = Some(change.index);
                        Event::Host {
                            block,
                            host: change.host,
                            // Worked out again once held events are let go, as the join they
                            // wait on names this connection's client.
                            ours: change.host.is_some_and(|host| {
                                self.registry().clients.get(&block) == Some(&host.client)
                            }),
                            joined: false,
                        }
                    }
                    SessionEvent::Joiner(change) => Event::Joiner { block, change },
                };
                let mut registry = self.registry();
                if let Some(joining) = registry.joining.get_mut(&block)
                    && joining.holding()
                {
                    joining.held.push((event, index));
                    return None;
                }
                event
            }
        })
    }

    /// Joins a block's session in `organization`, running the build `tag` of its type: this
    /// connection's id, the session's state, the block's journal as of joining, sealed, and
    /// whether this account may edit it as the server answered. What the order numbers after it
    /// arrives as `Event::Sequenced`, after the join is answered.
    pub fn join_session(
        self: &Arc<Self>,
        organization: Uuid,
        block: Uuid,
        tag: Hash,
    ) -> Answer<(ClientId, SessionState, Option<Journal>, bool)> {
        let joining = self.join(organization, block, tag);
        Box::pin(async move {
            let JoinedSession {
                client,
                state,
                journal,
                may_edit,
                ..
            } = joining.await?;
            Ok((client, state, journal, may_edit))
        })
    }

    /// Joins a block's session as `join_session` does, answering all the server said: as a
    /// participant, or, below View, as a Join member, which hears only the host channel and who
    /// holds the lease (projects/be3/guides/blocks/hosted.md).
    ///
    /// Of joins of one block on their way at once, the server answers the newest last: it takes
    /// over what the others held, and only its answer changes what this connection knows of
    /// the session and lets the held events go. An earlier one answered after it is answered to
    /// its caller and changes nothing. Dropping a join's future takes it off: once no join newer
    /// than the last answered is on its way, what was held is told as it came.
    pub fn join(
        self: &Arc<Self>,
        organization: Uuid,
        block: Uuid,
        tag: Hash,
    ) -> Answer<JoinedSession> {
        let join = {
            let mut registry = self.registry();
            registry.joins += 1;
            let join = registry.joins;
            registry.joining.entry(block).or_default().out.insert(join);
            join
        };
        let mut hold = JoinHold {
            connection: Arc::clone(self),
            block,
            join,
            answered: false,
        };
        // Through the connection, so the join is a request `settle` waits on
        // (`awaited_requests`).
        let joining = be_block_protocol::ask::<JoinedSession, _>(
            self,
            Some(organization),
            Query::Session { block, tag },
            true,
        );
        Box::pin(async move {
            let joined = joining.await;
            hold.answered = true;
            let connection = Arc::clone(&hold.connection);
            let held = {
                let mut registry = connection.registry();
                let Some(joining) = registry.joining.get_mut(&block) else {
                    return Ok(joined??);
                };
                joining.out.remove(&join);
                // A newer join of the block answers for it, or answered already.
                let newest =
                    join > joining.applied && joining.out.last().is_none_or(|newer| *newer < join);
                if !newest {
                    if joining.out.is_empty() && joining.held.is_empty() {
                        registry.joining.remove(&block);
                    }
                    return Ok(joined??);
                }
                joining.applied = join;
                let held = std::mem::take(&mut joining.held);
                if joining.out.is_empty() {
                    registry.joining.remove(&block);
                }
                match &joined {
                    Ok(Ok(joined)) => {
                        registry.sessions.insert(block, organization);
                        registry.clients.insert(block, joined.client);
                    }
                    _ => {
                        registry.sessions.remove(&block);
                        registry.clients.remove(&block);
                    }
                }
                held
            };
            let joined = joined??;
            // Who hosts as of the join, before anything that changed it since.
            let _ = connection.events.send(Event::Host {
                block,
                host: joined.host,
                ours: joined.host.is_some_and(|host| host.client == joined.client),
                joined: true,
            });
            for (mut event, index) in held {
                // A change of host the server sent before it took the join is older than what
                // the join answered: told now, it would undo it.
                if index.is_some_and(|index| index <= joined.host_as_of) {
                    continue;
                }
                if let Event::Host { host, ours, .. } = &mut event {
                    *ours = host.is_some_and(|host| host.client == joined.client);
                }
                let _ = connection.events.send(event);
            }
            Ok(joined)
        })
    }

    /// The organization of a block's session this connection is in.
    fn session(&self, block: Uuid) -> Result<Uuid, ClientError> {
        self.registry()
            .sessions
            .get(&block)
            .copied()
            .ok_or_else(|| {
                ClientError::Refused(
                    be_block_protocol::ErrorCode::InvalidRequest,
                    "join the session before speaking in it".into(),
                )
            })
    }

    pub fn leave_session(&self, block: Uuid) -> Answer<()> {
        let organization = {
            let mut registry = self.registry();
            registry.clients.remove(&block);
            registry.sessions.remove(&block)
        };
        let left = organization.map(|organization| {
            server::client::unfollow(&self.peer, Some(organization), Topic::Session(block))
        });
        Box::pin(async move {
            if let Some(left) = left {
                let _ = left.await;
            }
            Ok(())
        })
    }

    fn send_session(&self, block: Uuid, kind: SessionSend, payload: Vec<u8>) -> Answer<()> {
        let sent = self.session(block).map(|organization| {
            server::client::send(
                &self.peer,
                Some(organization),
                Target::Session { block, kind },
                payload,
            )
        });
        Box::pin(async move { Ok(sent?.await??) })
    }

    /// Sends `payload` on `block`'s host channel: from the lease holder to the member `to`, or
    /// from any other member, naming none, to the holder (`SessionSend::Host`).
    pub fn send_host(&self, block: Uuid, to: Option<ClientId>, payload: Vec<u8>) -> Answer<()> {
        self.send_session(block, SessionSend::Host(to), payload)
    }

    /// Claims the lease of `block`'s session: the server writes the claim into its order.
    pub fn claim(&self, block: Uuid) -> Answer<()> {
        self.send_session(block, SessionSend::Claim, Vec::new())
    }

    pub fn relay(&self, block: Uuid, to: Option<ClientId>, payload: Vec<u8>) -> Answer<()> {
        self.send_session(block, SessionSend::Ephemeral(to), payload)
    }

    /// Hands the session's order a submission, its payload sealed: answered once the server
    /// numbered it and kept it in the journal, which every participant hears as
    /// `Event::Sequenced`.
    pub fn submit(&self, block: Uuid, submission: be_block_session::Submission) -> Answer<()> {
        let kind = SessionSend::Ordered(be_block_protocol::Submission {
            origin: submission.id.origin,
            counter: submission.id.counter,
            base: submission.base,
            barrier: submission.barrier,
        });
        self.send_session(block, kind, submission.payload)
    }

    pub fn closed(&self) -> watch::Receiver<bool> {
        self.closed.clone()
    }

    pub fn due(&self) -> watch::Receiver<Duration> {
        self.due.clone()
    }

    /// Whether the connection closed, or was asked to (`close`): one asked to close is never
    /// handed on, though its socket may take a moment to shut.
    pub fn is_closed(&self) -> bool {
        self.asked_to_close
            .load(std::sync::atomic::Ordering::Acquire)
            || *self.closed.borrow()
    }

    /// `transfer`, or a lost connection once this one ends: a transfer takes a connection of its
    /// own, on which a store may be silent for long. It is on the heap, as every caller of a
    /// transfer would hold it on its stack.
    pub(crate) fn while_open<T>(
        &self,
        transfer: impl Future<Output = Result<T, ClientError>>,
    ) -> impl Future<Output = Result<T, ClientError>> {
        use futures_util::future::{Either, select};
        let mut closed = self.closed();
        let transfer = Box::pin(transfer);
        async move {
            let ended = std::pin::pin!(closed.wait_for(|closed| *closed));
            match select(transfer, ended).await {
                Either::Left((moved, _)) => moved,
                Either::Right(_) => Err(ClientError::Disconnected(
                    "moving an object was cut short".into(),
                )),
            }
        }
    }

    pub fn close(&self) {
        self.asked_to_close
            .store(true, std::sync::atomic::Ordering::Release);
        let _ = self.shut.send(());
    }
}

/// Greets the server with our build and `greeting`, and answers who its greeting says the
/// connection signed in as.
async fn greet(
    writer: &mut Writer,
    reader: &mut Reader,
    greeting: &Greeting,
) -> Result<Authenticated, ClientError> {
    let ours = be_lib_build_id::current().map_err(ClientError::NoBuild)?;
    writer
        .send(hello(ours, greeting))
        .await
        .map_err(ClientError::Disconnected)?;
    let Some(bytes) = next_binary(writer, reader).await? else {
        return Err(ClientError::Disconnected(
            "the server closed the connection before greeting it".into(),
        ));
    };
    greeted(ours, &bytes)
}

/// What a server's first message, `bytes`, says to a device of the build `ours`. One that is no
/// greeting says nothing of the server's build: it is a connection that failed.
pub(crate) fn greeted(ours: &str, bytes: &[u8]) -> Result<Authenticated, ClientError> {
    let theirs = read_hello(bytes)
        .ok_or_else(|| ClientError::Disconnected("what answered is no server's greeting".into()))?;
    if !be_lib_build_id::compatible(ours, &theirs.build) {
        return Err(ClientError::Incompatible {
            ours: ours.to_owned(),
            theirs: theirs.build,
        });
    }
    let welcome: Welcome = theirs.said().ok_or_else(|| {
        ClientError::Disconnected("the server's greeting said nothing readable".into())
    })?;
    Ok(welcome?)
}

#[cfg(not(target_arch = "wasm32"))]
async fn next_binary(
    writer: &mut Writer,
    reader: &mut Reader,
) -> Result<Option<Vec<u8>>, ClientError> {
    loop {
        match reader.next().await {
            Some(Frame::Binary(bytes)) => return Ok(Some(bytes)),
            Some(Frame::Ping(payload)) => writer
                .pong(payload)
                .await
                .map_err(ClientError::Disconnected)?,
            Some(Frame::Failed(reason)) => return Err(ClientError::Disconnected(reason)),
            Some(Frame::Closed) | None => return Ok(None),
        }
    }
}

#[cfg(target_arch = "wasm32")]
async fn next_binary(
    _writer: &mut Writer,
    reader: &mut Reader,
) -> Result<Option<Vec<u8>>, ClientError> {
    Ok(match reader.next().await {
        Some(Frame::Binary(bytes)) => Some(bytes),
        Some(Frame::Closed) | None => None,
    })
}

fn is_ping(frame: &[u8]) -> bool {
    frame.len() <= PING_FRAME_BYTES
        && matches!(
            be_wasm_ops::FrameHead::of(frame),
            Ok(be_wasm_ops::FrameHead::Start { method, .. }) if method == be_block_protocol::server::__args::SERVER_PING
        )
}

fn queue(queued: &mut VecDeque<(Out, bool)>, frame: Vec<u8>) {
    match is_ping(&frame) {
        true => queued.push_front((Out::Message(frame), true)),
        false => queued.push_back((Out::Message(frame), false)),
    }
}

/// The calls sent and not answered yet, each with when the server last answered it or anything it
/// was sent before it, or when it was sent.
#[derive(Default)]
struct Calls(BTreeMap<OpId, Called>);

struct Called {
    since: Duration,
    read: bool,
}

impl Calls {
    fn sent(&mut self, frame: &[u8], now: Duration) {
        use be_block_protocol::server::__args::{SERVER_READ, SERVER_SEND, SERVER_WRITE};
        use be_wasm_ops::FrameHead;
        match FrameHead::of(frame) {
            Ok(FrameHead::Start { op, method, .. })
                if [SERVER_READ, SERVER_SEND, SERVER_WRITE].contains(&method) =>
            {
                let (since, read) = (now, method == SERVER_READ);
                self.0.insert(op, Called { since, read });
            }
            Ok(FrameHead::Cancel { op }) => {
                self.0.remove(&op);
            }
            _ => {}
        }
    }

    /// Hears `frame`, unless it answers `ping`, which the server answers ahead of the rest.
    fn heard(&mut self, frame: &[u8], ping: Option<OpId>, now: Duration) {
        if let Ok(be_wasm_ops::FrameHead::Complete { op, .. }) = be_wasm_ops::FrameHead::of(frame)
            && ping != Some(op)
        {
            self.0.remove(&op);
            for (_, called) in self.0.range_mut(op..) {
                called.since = now;
            }
        }
    }

    /// When the first of them has waited long enough to ask whether the server caught up.
    fn due(&self) -> Option<Duration> {
        let since = self.0.values().map(|called| called.since).min();
        since.map(|since| since + CALL_WAIT)
    }

    /// Takes those sent before `caught_up`, which the server now answered.
    fn take_unanswered(&mut self, caught_up: OpId) -> BTreeMap<OpId, Called> {
        let later = self.0.split_off(&caught_up);
        std::mem::replace(&mut self.0, later)
    }
}

struct Carried {
    writer: Writer,
    reader: Reader,
    peer: Peer,
    frames: mpsc::UnboundedReceiver<Vec<u8>>,
    shut: mpsc::UnboundedReceiver<()>,
    pumps: mpsc::UnboundedReceiver<Pump>,
    clock: Clock,
    opened: Duration,
    due: watch::Sender<Duration>,
}

async fn worker(carried: Carried, closing: watch::Sender<bool>) {
    let peer = carried.peer.clone();
    carry(carried).await;
    peer.close();
    let _ = closing.send(true);
}

enum Out {
    Message(Vec<u8>),
    #[cfg(not(target_arch = "wasm32"))]
    Pong(Vec<u8>),
}

#[cfg(not(target_arch = "wasm32"))]
type Sending = std::pin::Pin<Box<dyn Future<Output = (Writer, bool, Result<(), String>)> + Send>>;
#[cfg(target_arch = "wasm32")]
type Sending = std::pin::Pin<Box<dyn Future<Output = (Writer, bool, Result<(), String>)>>>;

fn write(mut writer: Writer, out: Out, ping: bool) -> Sending {
    Box::pin(async move {
        let written = match out {
            Out::Message(bytes) => writer.send(bytes).await,
            #[cfg(not(target_arch = "wasm32"))]
            Out::Pong(payload) => writer.pong(payload).await,
        };
        (writer, ping, written)
    })
}

enum Woke {
    Wrote(Writer, bool, Result<(), String>),
    Outbound(Option<Vec<u8>>),
    Frame(Option<Frame>),
    Timer,
    Shut(bool),
}

async fn carry(
    Carried {
        writer,
        mut reader,
        peer,
        mut frames,
        shut,
        mut pumps,
        clock,
        opened,
        due,
    }: Carried,
) {
    let mut running: FuturesUnordered<Pump> = FuturesUnordered::new();
    let mut ping: Option<be_wasm_ops::net::Pending<()>> = None;
    let mut caught_up: Option<be_wasm_ops::net::Pending<()>> = None;
    let mut writer = Some(writer);
    let mut sending: Option<(Sending, Duration)> = None;
    let mut queued: VecDeque<(Out, bool)> = VecDeque::new();
    let mut heard = opened;
    // When anything was last written: a client that keeps hearing frames still pings once it has
    // sent nothing for PING_INTERVAL, so the server, which gives up on a connection it has not
    // heard from (be-block-protocol's `CLIENT_SILENCE`), hears it.
    let mut wrote = opened;
    let mut owed = false;
    let mut pinged: Option<Duration> = None;
    // When an op other than a ping was started with nothing heard since.
    let mut asked: Option<Duration> = None;
    let mut calls = Calls::default();
    let mut sending_message = false;
    let mut reading_first = false;
    let mut shut = Some(shut);
    // The sleep to the next deadline, kept across passes and made again only when the deadline
    // comes sooner: one that moved later (a frame heard puts the next ping off) is waited for
    // as it is, the loop finding nothing due yet when it fires. In a guest each sleep is a call
    // of its host's, which a sleep made afresh on every frame heard would ask, cancel and ask
    // again, stepping the guest for each.
    let mut alarm = crate::Alarm::new(clock.clone());
    loop {
        let now = clock.now();
        let early = asked.is_some_and(|at| now >= at + ANSWER_WAIT);
        let quiet = heard.min(wrote);
        let mut silent = calls.due().filter(|_| caught_up.is_none());
        if silent.is_some_and(|due| now >= due) {
            caught_up = Some(server::client::caught_up(&peer));
            silent = None;
        }
        if !owed && pinged.is_none() && (now >= quiet + PING_INTERVAL || early) {
            ping = Some(server::client::ping(&peer));
            owed = true;
        }
        while let Ok(frame) = frames.try_recv() {
            queue(&mut queued, frame);
        }
        if sending.is_none()
            && let Some((out, is_ping)) = queued.pop_front()
            && let Some(idle) = writer.take()
        {
            // Only an op started asks for an answer: credit, a yield, an answer or a cancel
            // written asks for none, so nothing heard after one is no reason to ping early.
            sending_message = !is_ping
                && matches!(&out, Out::Message(frame)
                    if matches!(be_wasm_ops::FrameHead::of(frame), Ok(be_wasm_ops::FrameHead::Start { .. })));
            match &out {
                Out::Message(frame) => calls.sent(frame, now),
                #[cfg(not(target_arch = "wasm32"))]
                Out::Pong(_) => {}
            }
            sending = Some((write(idle, out, is_ping), now));
        }
        let stuck = sending
            .as_ref()
            .map(|(_, since)| (heard + PING_INTERVAL).max(*since) + PONG_WAIT);
        let next = match (pinged, stuck) {
            (Some(sent), stuck) => {
                stuck.map_or(sent + PONG_WAIT, |stuck| stuck.min(sent + PONG_WAIT))
            }
            (None, Some(stuck)) if owed => stuck,
            (None, _) if owed => quiet + PING_INTERVAL,
            (None, _) => asked
                .map(|at| at + ANSWER_WAIT)
                .into_iter()
                .fold(quiet + PING_INTERVAL, Duration::min),
        };
        let next = silent.map_or(next, |due| due.min(next));
        due.send_if_modified(|due| std::mem::replace(due, next) != next);
        let woke = {
            let mut frame = std::pin::pin!(reader.next());
            let mut passed = std::pin::pin!(alarm.passed(Some(next)));
            let accepting = sending.is_none();
            std::future::poll_fn(|context| {
                if let Some(shutting) = &mut shut
                    && let Poll::Ready(shutting) = shutting.poll_recv(context)
                {
                    return Poll::Ready(Woke::Shut(shutting.is_some()));
                }
                while let Poll::Ready(Some(pump)) = pumps.poll_recv(context) {
                    running.push(pump);
                }
                while let Poll::Ready(Some(())) = running.poll_next_unpin(context) {}
                if let Some((write, _)) = &mut sending
                    && let Poll::Ready((writer, ping, written)) = write.as_mut().poll(context)
                {
                    return Poll::Ready(Woke::Wrote(writer, ping, written));
                }
                for reading in [reading_first, !reading_first] {
                    if reading {
                        if let Poll::Ready(frame) = frame.as_mut().poll(context) {
                            return Poll::Ready(Woke::Frame(frame));
                        }
                    } else if accepting && let Poll::Ready(outbound) = frames.poll_recv(context) {
                        return Poll::Ready(Woke::Outbound(outbound));
                    }
                }
                passed.as_mut().poll(context).map(|()| Woke::Timer)
            })
            .await
        };
        reading_first = matches!(woke, Woke::Outbound(_));
        match woke {
            Woke::Shut(true) => return,
            Woke::Shut(false) => shut = None,
            Woke::Wrote(_, _, Err(_)) => return,
            Woke::Wrote(idle, is_ping, Ok(())) => {
                writer = Some(idle);
                sending = None;
                wrote = clock.now();
                if is_ping {
                    owed = false;
                    pinged = Some(wrote);
                } else if sending_message && asked.is_none() {
                    asked = Some(clock.now());
                }
            }
            Woke::Timer => {
                let now = clock.now();
                if pinged.is_some_and(|sent| now >= sent + PONG_WAIT)
                    || stuck.is_some_and(|stuck| now >= stuck)
                {
                    return;
                }
            }
            Woke::Outbound(None) => return,
            Woke::Outbound(Some(frame)) => queue(&mut queued, frame),
            Woke::Frame(frame) => {
                heard = clock.now();
                pinged = None;
                asked = None;
                match frame {
                    Some(Frame::Binary(bytes)) => {
                        calls.heard(&bytes, ping.as_ref().map(|ping| ping.op()), heard);
                        if peer.receive(&bytes).is_err() {
                            return;
                        }
                        if ping.as_mut().is_some_and(answered) {
                            ping = None;
                        }
                        if let Some(answer) = caught_up.take_if(|asked| answered(asked)) {
                            for (op, called) in calls.take_unanswered(answer.op()) {
                                if !called.read {
                                    return;
                                }
                                use be_wasm_ops::FrameHead;
                                let frame =
                                    |head: FrameHead| head.frame(&be_wasm_ops::Carried::default());
                                queued.push_back((
                                    Out::Message(frame(FrameHead::Cancel { op })),
                                    false,
                                ));
                                let error = Some(be_wasm_ops::OpError::Unanswered);
                                if peer
                                    .receive(&frame(FrameHead::Complete { op, error }))
                                    .is_err()
                                {
                                    return;
                                }
                            }
                        }
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    Some(Frame::Ping(payload)) => queued.push_back((Out::Pong(payload), false)),
                    #[cfg(not(target_arch = "wasm32"))]
                    Some(Frame::Failed(_)) => return,
                    Some(Frame::Closed) | None => return,
                }
            }
        }
    }
}

fn answered(ping: &mut be_wasm_ops::net::Pending<()>) -> bool {
    let mut context = Context::from_waker(std::task::Waker::noop());
    Pin::new(ping).poll(&mut context).is_ready()
}
