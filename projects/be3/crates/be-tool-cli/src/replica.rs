use std::marker::PhantomData;
use std::sync::{Arc, PoisonError};

use std::sync::Mutex;
use std::time::Instant;

use be_block_client::Event;
use be_block_client::{ClientError, Peer};
use be_block_content::{LiveEdit, Misread};
use be_block_protocol::{ClientId, ErrorCode};
use be_block_store::ObjectStore;
use be_block_type_host::{Replicas, Source};
use be_sdk_type_api::{EditorId, Status};
use be_sdk_type_guest::editor::{EditorMirror, FromEditor, PeerMessage, PeerPresence, ToEditor};
use tokio::sync::{broadcast, watch};
use uuid::Uuid;

use crate::session::explain;

const CLOSING: std::time::Duration = std::time::Duration::from_secs(5);

/// Where a test holds back the presence the replica tells a session, keyed by the session's
/// account: what the replica says of its peers waits until released, so a test sees what the
/// session does with a peer whose presence is late.
#[cfg(test)]
pub const PRESENCE_PAUSE: &str = "be-tool-cli presence";

/// Where a test holds a session still, keyed by its account: what wakes it (`Session::next`)
/// waits until released, so a test sees what the others do while it does nothing.
#[cfg(test)]
pub const SESSION_PAUSE: &str = "be-tool-cli session";

pub struct Held<S> {
    frames: Vec<ToEditor>,
    errors: Vec<String>,
    released: bool,
    store: PhantomData<fn() -> S>,
}

impl<S> Default for Held<S> {
    fn default() -> Self {
        Self {
            frames: Vec::new(),
            errors: Vec::new(),
            released: false,
            store: PhantomData,
        }
    }
}

fn held<S>(shared: &Arc<Mutex<Held<S>>>) -> std::sync::MutexGuard<'_, Held<S>> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<S: ObjectStore + 'static> be_block_type_host::Host for Held<S> {
    type Store = S;

    fn spawn(task: impl Future<Output = ()> + 'static) {
        tokio::task::spawn_local(task);
    }

    fn wake() {}

    fn record(shared: &Arc<Mutex<Self>>, error: ClientError) {
        held(shared).errors.push(explain(error));
    }

    fn record_sync(shared: &Arc<Mutex<Self>>, error: ClientError) {
        Self::record(shared, error);
    }

    fn not_taken(_: &Peer<S>, shared: &Arc<Mutex<Self>>, _: Uuid, code: ErrorCode) {
        Self::report(
            shared,
            format!("the server does not take the block as it is: {code}"),
        );
    }

    fn uncombined(_: &Peer<S>, shared: &Arc<Mutex<Self>>, _: Uuid, misread: Option<Misread>) {
        Self::report(shared, be_block_content::uncombined("the block", misread));
    }

    // It never asks for these (`Replicas::keys_late`): a command ends before.
    fn keys_late(_: &Peer<S>, _: &Arc<Mutex<Self>>, _: &[Uuid]) {}

    fn key_came(_: &Arc<Mutex<Self>>, _: Uuid) {}

    fn tell(_: &Peer<S>, shared: &Arc<Mutex<Self>>, _: Uuid, say: impl FnOnce(&str) -> String) {
        Self::report(shared, say("the block"));
    }

    fn report(shared: &Arc<Mutex<Self>>, message: String) {
        held(shared).errors.push(message);
    }

    fn set_locked(shared: &Arc<Mutex<Self>>, block: Uuid, locked: bool) {
        if locked {
            held(shared).errors.push(format!(
                "this account holds no key that opens block {block}"
            ));
        }
    }

    fn to_editor(shared: &Arc<Mutex<Self>>, _: Uuid, editor: EditorId, bytes: Vec<u8>) -> bool {
        if editor == EDITOR
            && let Some(frame) = ToEditor::decode(&bytes)
        {
            held(shared).frames.push(frame);
        }
        true
    }

    fn released(shared: &Arc<Mutex<Self>>, _: Uuid) {
        held(shared).released = true;
    }
}

pub enum Woken {
    Event(Box<Option<Event>>),
    Module,
    Deadline,
    Closed,
}

/// The one editor of a session's block, which `Session::mirror` stands for.
const EDITOR: EditorId = 1;

pub struct Session<S: ObjectStore + 'static, C: LiveEdit + Clone + Default> {
    peer: Arc<Peer<S>>,
    block: Uuid,
    shared: Arc<Mutex<Held<S>>>,
    replicas: Replicas<Held<S>>,
    events: broadcast::Receiver<Event>,
    closed: watch::Receiver<bool>,
    mirror: EditorMirror<C>,
    /// The entry point whose tree holds the block, followed so another device's publish
    /// reaches the replica, and the sequence read to.
    followed: Option<(Uuid, u64)>,
    /// What the replica said of its peers while a test held it back (`PRESENCE_PAUSE`).
    #[cfg(test)]
    withheld: Vec<ToEditor>,
}

impl<S: ObjectStore + 'static, C: LiveEdit + Clone + Default> Session<S, C> {
    /// Opens `block`'s session showing `shown` (kind and value), so the first the others hear
    /// of this session's presence (`SessionMessage::Shown`) already holds it. `show` changes it
    /// later.
    pub async fn open(
        peer: Arc<Peer<S>>,
        block: Uuid,
        sources: Vec<Source>,
        shown: Vec<(Uuid, Vec<u8>)>,
    ) -> Result<Self, String> {
        let content_type = C::CONTENT_TYPE;
        let replicas = Replicas::new(
            be_block_type_host::started(sources, be_block_client::Clock::real()).await,
        );
        let events = peer.connection().subscribe();
        let closed = peer.connection().closed();
        let mut session = Self {
            peer,
            block,
            shared: Arc::new(Mutex::new(Held::default())),
            replicas,
            events,
            closed,
            mirror: EditorMirror::default(),
            followed: None,
            #[cfg(test)]
            withheld: Vec::new(),
        };
        if !be_block_type_host::is_known(content_type) {
            return Err(format!("no type module has the block type {content_type}"));
        }
        session
            .replicas
            .show_on_opening(block, EDITOR, shown.into_iter().collect());
        session
            .replicas
            .open((&session.peer, &session.shared), block, content_type, false)
            .await?;
        if !session.replicas.is_open(block) {
            let errors = std::mem::take(&mut held(&session.shared).errors);
            return Err(match errors.is_empty() {
                true => format!("block {block} could not be opened"),
                false => errors.join("; "),
            });
        }
        session.replicas.attach(block, EDITOR, true);
        session.follow().await;
        session.settle().await;
        if let Some(failure) = session.mirror.failure() {
            return Err(format!("block {block}: {failure}"));
        }
        Ok(session)
    }

    pub fn peer(&self) -> &Arc<Peer<S>> {
        &self.peer
    }

    pub fn show(&mut self, kind: Uuid, value: Option<Vec<u8>>) {
        self.say(FromEditor::ShowPresence { kind, value });
    }

    pub fn send(&mut self, to: Option<ClientId>, channel: Uuid, payload: Vec<u8>) {
        self.say(FromEditor::SendToPeers {
            to,
            channel,
            payload,
        });
    }

    pub fn edit(&mut self, operation: C::Op) {
        if let Some(message) = self.mirror.operate(None, operation) {
            self.say(message);
        }
    }

    pub fn content(&self) -> Option<&C> {
        self.mirror.content()
    }

    pub fn status(&self) -> Option<Status> {
        self.replicas.status(self.block)
    }

    pub fn is_holder(&self) -> bool {
        self.status().is_some_and(|status| status.holder)
    }

    pub fn client(&self) -> Option<ClientId> {
        self.replicas.session(self.block).map(|(client, _)| client)
    }

    /// The members that may hold the lease: those with edit access that run the build the
    /// session speaks.
    pub fn editors(&self) -> Vec<ClientId> {
        self.replicas.editors(self.block)
    }

    /// Who holds the lease of the block's session, by its membership.
    pub fn holder(&self) -> Option<ClientId> {
        self.replicas.holder(self.block)
    }

    pub fn claim(&mut self) {
        self.replicas.claim(self.block);
    }

    /// Seals what the order holds, once it holds every edit submitted here.
    pub async fn seal(&mut self) {
        while self.replicas.ordering() {
            let woken = self.next().await;
            if self.handle(woken).await.is_err() {
                break;
            }
        }
        self.replicas
            .seal((&self.peer, &self.shared), self.block, false)
            .await;
        self.settle().await;
    }

    /// Follows the tree the block lies in, from its summary now.
    async fn follow(&mut self) {
        let Ok(summary) = self.peer.summary(self.block).await else {
            return;
        };
        let Some(entry) = summary.entry else {
            return;
        };
        if let Ok((_, _, since)) = self.peer.changed_since(entry, summary.changed).await {
            self.followed = Some((entry, since));
        }
    }

    /// Reads what changed in the followed tree, and tells the replica the block's head.
    async fn advanced(&mut self) {
        let Some((entry, since)) = self.followed else {
            return;
        };
        let Ok((_, _, sequence)) = self.peer.changed_since(entry, since).await else {
            return;
        };
        self.followed = Some((entry, sequence));
        let ctx = (&self.peer, &self.shared);
        for (block, head) in self.peer.take_moved_heads() {
            if block == self.block {
                self.replicas.heard_head(ctx, block, head);
            }
        }
        for told in crate::session::lowerings(&self.peer) {
            eprintln!("be: {told}");
        }
    }

    fn say(&mut self, message: FromEditor) {
        self.replicas
            .relay_from_editor(self.block, EDITOR, message.encode(), Instant::now());
    }

    pub fn presence(&self) -> &[PeerPresence] {
        self.mirror.presence()
    }

    /// Whether `client`'s presence has arrived in full, whatever it shows: everything it
    /// showed as of when it saw this session's replica, or this one saw it
    /// (`EditorMirror::heard`).
    pub fn heard(&self, client: ClientId) -> bool {
        self.mirror.heard(client)
    }

    /// Sets aside what the replica says of its peers while a test holds it back, and gives it
    /// back once released.
    #[cfg(test)]
    fn withhold(&mut self, frames: Vec<ToEditor>) -> Vec<ToEditor> {
        if be_lib_test_pause::is_held(PRESENCE_PAUSE, self.peer.account().as_u128()) {
            let (held, frames) = frames
                .into_iter()
                .partition(|frame| matches!(frame, ToEditor::Presence { .. }));
            self.withheld.extend::<Vec<ToEditor>>(held);
            return frames;
        }
        std::mem::take(&mut self.withheld)
            .into_iter()
            .chain(frames)
            .collect()
    }

    #[cfg(not(test))]
    fn withhold(&mut self, frames: Vec<ToEditor>) -> Vec<ToEditor> {
        frames
    }

    /// Wakes once a test lets go of what `withhold` set aside. Each `next` while frames are
    /// set aside comes to `point` again, so a test's `reached` counts those waits.
    fn released(&self) -> impl Future<Output = ()> + use<S, C> {
        #[cfg(test)]
        let waiting = (!self.withheld.is_empty()).then(|| self.peer.account().as_u128());
        #[cfg(not(test))]
        let waiting: Option<u128> = None;
        async move {
            match waiting {
                #[cfg(test)]
                Some(key) => be_lib_test_pause::point(PRESENCE_PAUSE, key).await,
                _ => std::future::pending().await,
            }
        }
    }

    pub fn take_messages(&mut self) -> Vec<PeerMessage> {
        self.mirror.take_peer_messages()
    }

    /// Whether the server refused this account's edits, which ends the session (`Session::next`):
    /// going on, its replica would wait on an outbox that is not sent here
    /// (`Replicas::joins_once_sent`).
    pub fn lost_access(&self) -> bool {
        self.replicas.joins_once_sent(self.block)
    }

    pub async fn next(&mut self) -> Woken {
        #[cfg(test)]
        be_lib_test_pause::point(SESSION_PAUSE, self.peer.account().as_u128()).await;
        if *self.closed.borrow() || self.lost_access() {
            return Woken::Closed;
        }
        let wake_at = self.replicas.modules.wake_at();
        let clock = self.replicas.modules.clock().clone();
        let sleeping = async {
            match wake_at {
                Some(at) => clock.sleep_until(at).await,
                None => std::future::pending().await,
            }
        };
        let released = self.released();
        tokio::select! {
            () = released => Woken::Module,
            event = self.events.recv() => match event {
                Ok(event) => Woken::Event(Box::new(Some(event))),
                Err(broadcast::error::RecvError::Lagged(_)) => Woken::Event(Box::new(None)),
                Err(broadcast::error::RecvError::Closed) => Woken::Closed,
            },
            _ = self.closed.changed() => Woken::Closed,
            () = self.replicas.woken() => Woken::Module,
            () = sleeping => Woken::Deadline,
        }
    }

    pub async fn handle(&mut self, woken: Woken) -> Result<(), String> {
        let ctx = (&self.peer, &self.shared);
        match woken {
            Woken::Closed => {
                let why = match self.lost_access() {
                    true => "this account may no longer write to the block",
                    false => "the connection to the server closed",
                };
                return Err(why.to_owned());
            }
            Woken::Event(event) => match *event {
                Some(Event::KeysChanged) => {
                    self.peer.keys_changed();
                    // The session's block opened before this woke, so none is left closed.
                    self.replicas.unlock(ctx).await;
                }
                Some(Event::TreeAdvanced { entry, .. })
                    if self.followed.is_some_and(|(followed, _)| followed == entry) =>
                {
                    self.advanced().await;
                }
                Some(event) => self.replicas.heard(ctx, &event),
                None => self.replicas.resynchronize(ctx),
            },
            Woken::Deadline | Woken::Module => self.replicas.modules.tick_due(),
        }
        self.settle().await;
        Ok(())
    }

    pub async fn settle(&mut self) {
        loop {
            self.replicas.pump((&self.peer, &self.shared)).await;
            while self.replicas.relaying() || (self.replicas.joining() && !*self.closed.borrow()) {
                self.replicas.woken().await;
                self.replicas.pump((&self.peer, &self.shared)).await;
            }
            let (frames, errors) = {
                let mut held = held(&self.shared);
                (
                    std::mem::take(&mut held.frames),
                    std::mem::take(&mut held.errors),
                )
            };
            for error in errors {
                eprintln!("be: {error}");
            }
            let answers: Vec<FromEditor> = self
                .withhold(frames)
                .into_iter()
                .filter_map(|frame| self.mirror.receive(frame))
                .collect();
            if answers.is_empty() {
                return;
            }
            for answer in answers {
                self.say(answer);
            }
        }
    }

    pub async fn close(mut self) {
        self.replicas.close(self.block);
        let closing = async {
            while !held(&self.shared).released || self.replicas.leaving() {
                let woken = self.next().await;
                if self.handle(woken).await.is_err() {
                    return;
                }
            }
        };
        let _ = tokio::time::timeout(CLOSING, closing).await;
    }
}
