use std::{
    collections::{BTreeMap, BTreeSet},
    sync::atomic::{AtomicU64, Ordering},
};

use be_block_protocol::{ClientId, OrganizationRole, PairingMessage};
use tokio::sync::{
    Mutex,
    mpsc::{Sender, error::TrySendError},
};

use crate::{Identity, ServerError, limits::MAX_FOLLOWS_PER_CONNECTION};
use uuid::Uuid;

/// A block in the organization that holds it. Live sessions are keyed by both: block
/// ids are chosen by clients, so another organization can hold a block with the same id, and the
/// two must never hear of each other.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct Place {
    pub organization: Uuid,
    pub block: Uuid,
}

#[derive(Clone, Debug)]
pub enum Push {
    /// A tree the connection follows advanced (`Event::TreeAdvanced`).
    TreeAdvanced {
        organization: Uuid,
        entry: Uuid,
        sequence: u64,
    },
    /// The account's roots in the organization may have changed (`Topic::Roots`).
    Roots {
        organization: Uuid,
    },
    /// The server wrote a membership entry into a session's order.
    Membership {
        block: Place,
        entry: std::sync::Arc<be_block_protocol::MembershipEntry>,
    },
    /// The journal of a session's block starts from `commit` now, its head, which holds its
    /// order through `through` (`session-event.sealed`).
    Sealed {
        block: Place,
        commit: be_block_commit::CommitId,
        through: u64,
        run: be_block_commit::Run,
        head: be_block_commit::CommitId,
        on: Option<be_block_commit::CommitId>,
        state: Option<Vec<u8>>,
    },
    Relayed {
        block: Place,
        from: ClientId,
        /// Shared by every participant's queue, so a relay to many costs one copy.
        payload: std::sync::Arc<[u8]>,
        received: i64,
    },
    /// A message on a session's host channel (`SessionSend::Host`), to one member.
    Hosted {
        block: Place,
        from: ClientId,
        payload: std::sync::Arc<[u8]>,
        received: i64,
    },
    /// Who holds a session's lease now, told to every member as it changes, as of the
    /// membership entry `index` that changed it.
    Host {
        block: Place,
        host: Option<be_block_protocol::SessionHost>,
        index: u64,
    },
    /// A Join member came or went, told to the lease holder.
    Joiner {
        block: Place,
        change: be_block_protocol::JoinerChange,
    },
    /// The order numbered a submission: every participant hears it, its author too.
    Sequenced {
        block: Place,
        entry: std::sync::Arc<be_block_protocol::JournalEntry>,
    },
    Paired(PairingMessage),
    /// A block the connection follows as one it knows of changed (`Topic::Known`).
    Known(Place),
    /// Entries were appended to a block's signed log (`Event::Appended`): told to the log's
    /// followers who may still view the block.
    Logged {
        block: Place,
        told: std::sync::Arc<crate::log::Told>,
    },
    /// An entry of a block's signed log was redacted (`Event::Redacted`): told to the log's
    /// followers who may still view the block.
    Redacted {
        block: Place,
        seq: u64,
    },
    /// A message arrived in the account's mailbox, or was deleted (`store/mailbox.rs`).
    MailboxChanged,
    /// The account's key work in the organization may have changed (`Topic::KeyWork`).
    KeyWorkChanged {
        organization: Uuid,
    },
    /// Keys the account may open in the organization were stored (`Topic::Keys`).
    KeysChanged {
        organization: Uuid,
    },
    /// The account's mutes in the organization changed through another of its
    /// connections (`Topic::Mutes`).
    MutesChanged {
        organization: Uuid,
    },
}

#[derive(Default)]
struct Joined {
    accounts: BTreeMap<u64, Uuid>,
    by_account: BTreeMap<Uuid, BTreeSet<u64>>,
    /// The organizations each connection works in: those it named in a call it was let make,
    /// with who it is there.
    organizations: BTreeMap<u64, BTreeMap<Uuid, Identity>>,
    by_organization: BTreeMap<Uuid, BTreeSet<u64>>,
    by_member: BTreeMap<(Uuid, Uuid), BTreeSet<u64>>,
    administrators: BTreeMap<Uuid, BTreeSet<u64>>,
    /// The entry points each connection follows, in any organization it works in.
    follows: BTreeMap<u64, BTreeMap<Place, Told>>,
    /// The connections following each entry point.
    followers: BTreeMap<Place, BTreeSet<u64>>,
    /// The blocks whose signed logs each connection follows (`Topic::BlockLog`).
    log_follows: BTreeMap<u64, BTreeSet<Place>>,
    /// The connections following each block's signed log.
    log_followers: BTreeMap<Place, BTreeSet<u64>>,
    /// The blocks each connection follows as blocks it knows of (`Topic::Known`), with what it
    /// was told of each.
    known_follows: BTreeMap<u64, BTreeMap<Place, KnownTold>>,
    /// The connections following each block as one they know of.
    known_followers: BTreeMap<Place, BTreeSet<u64>>,
}

/// What a connection was told of a block it follows as one it knows of (`Topic::Known`): what
/// its summary said when the connection last read it, and whether it was told of a change since.
/// Told once, it is told nothing more of the block until it reads the summary again with
/// `follow`, so a burst of changes reaches it once.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct KnownTold {
    /// None until the read that starts the follow answers.
    pub(crate) read: Option<crate::blocks::KnownState>,
    pub(crate) outstanding: bool,
}

/// What a connection was told of an entry point it follows. Once it is told the tree advanced,
/// it is told nothing more of it until it reads the tree's changes to their end, so however
/// many changes come in a burst it hears of them once, then once more for those after its read.
#[derive(Clone, Copy, Debug, Default)]
struct Told {
    /// Told, or reading, and not yet read to the end.
    outstanding: bool,
    /// The newest sequence the tree advanced to while outstanding.
    latest: Option<u64>,
    /// The sequence the connection last read the tree to its end at. A change's write reaches
    /// the hub after it commits, so a read can take the change first: a change at or before
    /// this is one the connection has, and telling it of one would leave it outstanding for a
    /// read the connection, already past it, never makes.
    read: u64,
}

fn unindex<K: Ord>(index: &mut BTreeMap<K, BTreeSet<u64>>, key: K, client: u64) {
    if let Some(clients) = index.get_mut(&key) {
        clients.remove(&client);
        if clients.is_empty() {
            index.remove(&key);
        }
    }
}

impl Joined {
    fn identity(&self, client: u64, organization: Uuid) -> Option<Identity> {
        self.organizations.get(&client)?.get(&organization).copied()
    }

    /// What `client` was told of `place`, if it follows it as a block it knows of.
    fn known_told(&mut self, client: u64, place: Place) -> Option<&mut KnownTold> {
        self.known_follows.get_mut(&client)?.get_mut(&place)
    }

    fn unfollow_known(&mut self, client: u64, place: Place) {
        if let Some(follows) = self.known_follows.get_mut(&client) {
            follows.remove(&place);
        }
        unindex(&mut self.known_followers, place, client);
    }

    fn leave_account(&mut self, client: u64) {
        if let Some(account) = self.accounts.remove(&client) {
            unindex(&mut self.by_account, account, client);
        }
        let organizations: Vec<Uuid> = self
            .organizations
            .get(&client)
            .map(|joined| joined.keys().copied().collect())
            .unwrap_or_default();
        for organization in organizations {
            self.leave_organization(client, organization);
        }
        self.follows.remove(&client);
        for place in self.log_follows.remove(&client).unwrap_or_default() {
            unindex(&mut self.log_followers, place, client);
        }
        for place in self
            .known_follows
            .remove(&client)
            .unwrap_or_default()
            .into_keys()
        {
            unindex(&mut self.known_followers, place, client);
        }
    }

    fn leave_organization(&mut self, client: u64, organization: Uuid) {
        if let Some(follows) = self.follows.get_mut(&client) {
            let left: Vec<Place> = follows
                .keys()
                .filter(|place| place.organization == organization)
                .copied()
                .collect();
            for place in left {
                follows.remove(&place);
                unindex(&mut self.followers, place, client);
            }
        }
        if let Some(follows) = self.log_follows.get_mut(&client) {
            let left: Vec<Place> = follows
                .iter()
                .filter(|place| place.organization == organization)
                .copied()
                .collect();
            for place in left {
                follows.remove(&place);
                unindex(&mut self.log_followers, place, client);
            }
        }
        if let Some(follows) = self.known_follows.get_mut(&client) {
            let left: Vec<Place> = follows
                .keys()
                .filter(|place| place.organization == organization)
                .copied()
                .collect();
            for place in left {
                follows.remove(&place);
                unindex(&mut self.known_followers, place, client);
            }
        }
        let identity = self
            .organizations
            .get_mut(&client)
            .and_then(|joined| joined.remove(&organization));
        if self
            .organizations
            .get(&client)
            .is_some_and(BTreeMap::is_empty)
        {
            self.organizations.remove(&client);
        }
        if let Some(identity) = identity {
            unindex(&mut self.by_organization, identity.organization, client);
            unindex(
                &mut self.by_member,
                (identity.organization, identity.account),
                client,
            );
            unindex(&mut self.administrators, identity.organization, client);
        }
    }
}

#[derive(Default)]
pub struct WatchHub {
    next: AtomicU64,
    clients: Mutex<BTreeMap<u64, Sender<Push>>>,
    joined: Mutex<Joined>,
    /// The one connection each block's agent signed in on last; any other of its connections
    /// fails its next sign-in check and closes (`Connection::signed_in`).
    live: std::sync::Mutex<BTreeMap<Uuid, u64>>,
}

impl WatchHub {
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes `client` the live connection of the block's agent `account`; answers the one it
    /// replaced.
    pub fn go_live(&self, account: Uuid, client: u64) -> Option<u64> {
        let mut live = self
            .live
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        live.insert(account, client)
            .filter(|replaced| *replaced != client)
    }

    pub fn is_live(&self, account: Uuid, client: u64) -> bool {
        let live = self
            .live
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        live.get(&account) == Some(&client)
    }

    pub fn leave_live(&self, account: Uuid, client: u64) {
        let mut live = self
            .live
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if live.get(&account) == Some(&client) {
            live.remove(&account);
        }
    }

    pub async fn register(&self, sender: Sender<Push>) -> u64 {
        let client = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        self.clients.lock().await.insert(client, sender);
        client
    }

    /// Follows `place`, before the read that starts it, so nothing changed during the read is
    /// missed; answers whether it did not follow it already. Refused once the connection
    /// follows `MAX_FOLLOWS_PER_CONNECTION`, and while it does not work in the organization.
    pub async fn follow(&self, client: u64, place: Place) -> Result<bool, ServerError> {
        let mut joined = self.joined.lock().await;
        if joined
            .organizations
            .get(&client)
            .is_none_or(|organizations| !organizations.contains_key(&place.organization))
        {
            return Ok(false);
        }
        let follows = joined.follows.entry(client).or_default();
        if !follows.contains_key(&place) && follows.len() >= MAX_FOLLOWS_PER_CONNECTION {
            return Err(crate::limits::too_many(
                "entry points one connection follows; unfollow some first",
                MAX_FOLLOWS_PER_CONNECTION,
            ));
        }
        let new = !follows.contains_key(&place);
        follows.entry(place).or_default().outstanding = true;
        joined.followers.entry(place).or_default().insert(client);
        Ok(new)
    }

    /// Follows the signed log of `place`, before the read that starts it. Refused once the
    /// connection follows `MAX_FOLLOWS_PER_CONNECTION` logs, and while it does not work in the
    /// organization.
    pub async fn follow_log(&self, client: u64, place: Place) -> Result<(), ServerError> {
        let mut joined = self.joined.lock().await;
        if joined
            .organizations
            .get(&client)
            .is_none_or(|organizations| !organizations.contains_key(&place.organization))
        {
            return Ok(());
        }
        let follows = joined.log_follows.entry(client).or_default();
        if !follows.contains(&place) && follows.len() >= MAX_FOLLOWS_PER_CONNECTION {
            return Err(crate::limits::too_many(
                "logs one connection follows; unfollow some first",
                MAX_FOLLOWS_PER_CONNECTION,
            ));
        }
        follows.insert(place);
        joined
            .log_followers
            .entry(place)
            .or_default()
            .insert(client);
        Ok(())
    }

    /// Follows `places` as blocks the connection knows of (`Topic::Known`), before they are read
    /// (`known_read`), answering those it did not follow before: each is told of the next change
    /// from here on, one during the read too. Refused, following none of them, once the connection
    /// would follow more than `MAX_FOLLOWS_PER_CONNECTION`; none while it does not work in the
    /// organization.
    pub async fn follow_known(
        &self,
        client: u64,
        places: &[Place],
    ) -> Result<BTreeSet<Place>, ServerError> {
        let mut joined = self.joined.lock().await;
        let joined = &mut *joined;
        let Some(organizations) = joined.organizations.get(&client) else {
            return Ok(BTreeSet::new());
        };
        let follows = joined.known_follows.entry(client).or_default();
        let places = (places.iter().copied())
            .filter(|place| organizations.contains_key(&place.organization));
        let new: BTreeSet<Place> = places
            .clone()
            .filter(|place| !follows.contains_key(place))
            .collect();
        if follows.len() + new.len() > MAX_FOLLOWS_PER_CONNECTION {
            return Err(crate::limits::too_many(
                "known blocks one connection follows; unfollow some first",
                MAX_FOLLOWS_PER_CONNECTION,
            ));
        }
        for place in places {
            follows.entry(place).or_default().outstanding = false;
            let followers = joined.known_followers.entry(place).or_default();
            followers.insert(client);
        }
        Ok(new)
    }

    /// `client` read the summaries of blocks it follows as ones it knows of, with that follow:
    /// each is told of a change past what the read said. None, when it may not know of one, lets
    /// the follow go. A read that does not follow is none of this: what it took may not reach
    /// what the follow is for.
    pub(crate) async fn known_read(
        &self,
        client: u64,
        read: impl IntoIterator<Item = (Place, Option<crate::blocks::KnownState>)>,
    ) {
        let mut joined = self.joined.lock().await;
        for (place, state) in read {
            if state.is_none() {
                joined.unfollow_known(client, place);
            } else if let Some(told) = joined.known_told(client, place) {
                told.read = state;
            }
        }
    }

    pub async fn unfollow_known(&self, client: u64, place: Place) {
        self.joined.lock().await.unfollow_known(client, place);
    }

    /// The connections following any of `blocks` in `organization` as blocks they know of that
    /// have not been told of a change since their last read, with who each is there and what
    /// that read said: those a change on the path of `blocks` may have to tell.
    pub(crate) async fn known_followers(
        &self,
        organization: Uuid,
        blocks: &[Uuid],
    ) -> Vec<(u64, Identity, Place, Option<crate::blocks::KnownState>)> {
        let joined = self.joined.lock().await;
        let mut found = Vec::new();
        for block in blocks {
            let place = Place {
                organization,
                block: *block,
            };
            for client in joined.known_followers.get(&place).into_iter().flatten() {
                let Some(told) = joined
                    .known_follows
                    .get(client)
                    .and_then(|follows| follows.get(&place))
                else {
                    continue;
                };
                if told.outstanding {
                    continue;
                }
                if let Some(identity) = joined.identity(*client, organization) {
                    found.push((*client, identity, place, told.read));
                }
            }
        }
        found
    }

    /// Tells `client` that `place`, which it follows as a block it knows of, changed: once,
    /// until it reads the summary again (`follow_known`).
    pub async fn known_changed(&self, client: u64, place: Place) {
        let send = {
            let mut joined = self.joined.lock().await;
            let Some(told) = joined.known_told(client, place) else {
                return;
            };
            !std::mem::replace(&mut told.outstanding, true)
        };
        if send {
            self.send_to(client, Push::Known(place)).await;
        }
    }

    pub async fn unfollow_log(&self, client: u64, place: Place) {
        let mut joined = self.joined.lock().await;
        if let Some(follows) = joined.log_follows.get_mut(&client) {
            follows.remove(&place);
        }
        unindex(&mut joined.log_followers, place, client);
    }

    /// The connections following the signed log of `place`, with who each is there.
    pub async fn log_followers(&self, place: Place) -> Vec<(u64, Identity)> {
        let joined = self.joined.lock().await;
        joined
            .log_followers
            .get(&place)
            .into_iter()
            .flatten()
            .filter_map(|client| Some((*client, joined.identity(*client, place.organization)?)))
            .collect()
    }

    /// A read of the tree of `place` failed: the next change is told again, as after a read to
    /// the end.
    pub async fn unread(&self, client: u64, place: Place) {
        let mut joined = self.joined.lock().await;
        if let Some(told) = joined
            .follows
            .get_mut(&client)
            .and_then(|follows| follows.get_mut(&place))
        {
            *told = Told {
                read: told.read,
                ..Told::default()
            };
        }
    }

    /// `client` may no longer view `place`: it is told once more that the tree advanced, so
    /// it reads it and is refused, and it follows the entry no longer.
    pub async fn left(&self, client: u64, place: Place, sequence: u64) {
        self.unfollow(client, place).await;
        self.send_to(
            client,
            Push::TreeAdvanced {
                organization: place.organization,
                entry: place.block,
                sequence,
            },
        )
        .await;
    }

    pub async fn unfollow(&self, client: u64, place: Place) {
        let mut joined = self.joined.lock().await;
        if let Some(follows) = joined.follows.get_mut(&client) {
            follows.remove(&place);
        }
        unindex(&mut joined.followers, place, client);
    }

    /// The connections following any of `blocks` in `organization`, with the block each
    /// follows: those a change on the path of `blocks` may have to tell.
    pub async fn followers(
        &self,
        organization: Uuid,
        blocks: &[Uuid],
    ) -> Vec<(u64, Identity, Uuid)> {
        let joined = self.joined.lock().await;
        let mut found = Vec::new();
        for block in blocks {
            let place = Place {
                organization,
                block: *block,
            };
            for client in joined.followers.get(&place).into_iter().flatten() {
                if let Some(identity) = joined
                    .organizations
                    .get(client)
                    .and_then(|organizations| organizations.get(&organization))
                {
                    found.push((*client, *identity, *block));
                }
            }
        }
        found
    }

    /// Tells `client` that the tree of `place` advanced to `sequence`, unless it was told
    /// already and has not read it to the end since (`Told`).
    pub async fn advance(&self, client: u64, place: Place, sequence: u64) {
        let send = {
            let mut joined = self.joined.lock().await;
            let Some(told) = joined
                .follows
                .get_mut(&client)
                .and_then(|follows| follows.get_mut(&place))
            else {
                return;
            };
            if sequence <= told.read {
                return;
            }
            match told.outstanding {
                true => {
                    told.latest = Some(told.latest.unwrap_or_default().max(sequence));
                    false
                }
                false => {
                    told.outstanding = true;
                    true
                }
            }
        };
        if send {
            self.send_to(
                client,
                Push::TreeAdvanced {
                    organization: place.organization,
                    entry: place.block,
                    sequence,
                },
            )
            .await;
        }
    }

    /// `client` read the tree of `place` to its end, as of `sequence`: told of anything since,
    /// and otherwise told again of the next change. `sequence` and the one `advance` is given
    /// are both the organization's `change_sequence`, read under the store's one database
    /// connection, so a change at or before `sequence` is one the read took (`Told::read`).
    pub async fn read(&self, client: u64, place: Place, sequence: u64) {
        let send = {
            let mut joined = self.joined.lock().await;
            let Some(told) = joined
                .follows
                .get_mut(&client)
                .and_then(|follows| follows.get_mut(&place))
            else {
                return;
            };
            told.read = told.read.max(sequence);
            match told.latest.take().filter(|latest| *latest > sequence) {
                Some(latest) => Some(latest),
                None => {
                    told.outstanding = false;
                    None
                }
            }
        };
        if let Some(sequence) = send {
            self.send_to(
                client,
                Push::TreeAdvanced {
                    organization: place.organization,
                    entry: place.block,
                    sequence,
                },
            )
            .await;
        }
    }

    /// Tells the connections of `accounts` in `organization`, and its administrators', that
    /// their roots may have changed.
    pub async fn roots(&self, organization: Uuid, accounts: &BTreeSet<Uuid>) {
        let clients: Vec<u64> = self
            .audience(organization, accounts)
            .await
            .into_iter()
            .map(|(client, _)| client)
            .collect();
        self.send_every(&clients, &Push::Roots { organization })
            .await;
    }

    pub async fn join_account(&self, client: u64, account: Uuid) {
        let mut joined = self.joined.lock().await;
        if let Some(previous) = joined.accounts.insert(client, account) {
            unindex(&mut joined.by_account, previous, client);
        }
        joined.by_account.entry(account).or_default().insert(client);
    }

    pub async fn leave_account(&self, client: u64) {
        self.joined.lock().await.leave_account(client);
    }

    pub async fn send_account(
        &self,
        account: Uuid,
        from: u64,
        to: Option<u64>,
        message: &Push,
    ) -> usize {
        let targets: Vec<u64> = self
            .joined
            .lock()
            .await
            .by_account
            .get(&account)
            .into_iter()
            .flatten()
            .copied()
            .filter(|client| *client != from && to.is_none_or(|to| to == *client))
            .collect();
        let mut clients = self.clients.lock().await;
        let mut sent = 0;
        for target in targets {
            if deliver(&mut clients, target, message.clone()) {
                sent += 1;
            }
        }
        sent
    }

    /// `client` works in `identity.organization` as `identity` from now: it named the
    /// organization in a call it was let make. Joining again takes a changed role.
    pub async fn join_organization(&self, client: u64, identity: Identity) {
        let mut joined = self.joined.lock().await;
        let organization = identity.organization;
        if joined
            .organizations
            .get(&client)
            .and_then(|organizations| organizations.get(&organization))
            .is_some_and(|held| held.role != identity.role)
        {
            unindex(&mut joined.administrators, organization, client);
        }
        joined
            .organizations
            .entry(client)
            .or_default()
            .insert(organization, identity);
        joined
            .by_organization
            .entry(organization)
            .or_default()
            .insert(client);
        joined
            .by_member
            .entry((organization, identity.account))
            .or_default()
            .insert(client);
        if identity.role == OrganizationRole::Administrator {
            joined
                .administrators
                .entry(organization)
                .or_default()
                .insert(client);
        }
    }

    /// `account`'s role in `organization` changed: every connection of it there is who it is
    /// now, so the next call each makes is admitted by the new role.
    pub async fn set_role(&self, organization: Uuid, account: Uuid, role: OrganizationRole) {
        let mut joined = self.joined.lock().await;
        let clients: Vec<u64> = joined
            .by_member
            .get(&(organization, account))
            .into_iter()
            .flatten()
            .copied()
            .collect();
        for client in clients {
            if let Some(identity) = joined
                .organizations
                .get_mut(&client)
                .and_then(|organizations| organizations.get_mut(&organization))
            {
                identity.role = role;
            }
            match role {
                OrganizationRole::Administrator => {
                    joined
                        .administrators
                        .entry(organization)
                        .or_default()
                        .insert(client);
                }
                OrganizationRole::Editor | OrganizationRole::Guest => {
                    unindex(&mut joined.administrators, organization, client);
                }
            }
        }
    }

    pub async fn audience(
        &self,
        organization: Uuid,
        accounts: &BTreeSet<Uuid>,
    ) -> Vec<(u64, Identity)> {
        let joined = self.joined.lock().await;
        let mut clients: BTreeSet<u64> = joined
            .administrators
            .get(&organization)
            .into_iter()
            .flatten()
            .copied()
            .collect();
        for account in accounts {
            clients.extend(
                joined
                    .by_member
                    .get(&(organization, *account))
                    .into_iter()
                    .flatten()
                    .copied(),
            );
        }
        clients
            .into_iter()
            .filter_map(|client| Some((client, joined.identity(client, organization)?)))
            .collect()
    }

    /// Who `client` is in `organization`, once it works there.
    pub async fn identity(&self, client: u64, organization: Uuid) -> Option<Identity> {
        self.joined.lock().await.identity(client, organization)
    }

    pub async fn clients_of(&self, organization: Uuid, account: Uuid) -> Vec<(u64, Identity)> {
        let joined = self.joined.lock().await;
        joined
            .by_member
            .get(&(organization, account))
            .into_iter()
            .flatten()
            .filter_map(|client| Some((*client, joined.identity(*client, organization)?)))
            .collect()
    }

    /// Which of `accounts` have a live connection to `organization`: one that has joined it
    /// (`go_live`), not merely an open socket.
    pub async fn connected(&self, organization: Uuid, accounts: &[Uuid]) -> BTreeSet<Uuid> {
        let joined = self.joined.lock().await;
        accounts
            .iter()
            .filter(|account| {
                joined
                    .by_member
                    .get(&(organization, **account))
                    .is_some_and(|clients| !clients.is_empty())
            })
            .copied()
            .collect()
    }

    pub async fn drop_member(&self, organization: Uuid, account: Uuid) {
        let clients: Vec<u64> = {
            let mut joined = self.joined.lock().await;
            let clients: Vec<u64> = joined
                .by_member
                .get(&(organization, account))
                .into_iter()
                .flatten()
                .copied()
                .collect();
            for client in &clients {
                joined.leave_organization(*client, organization);
            }
            clients
        };
        let mut senders = self.clients.lock().await;
        for client in clients {
            senders.remove(&client);
        }
    }

    pub async fn announce(&self, organization: Uuid, message: Push) {
        let targets: Vec<u64> = self
            .joined
            .lock()
            .await
            .by_organization
            .get(&organization)
            .into_iter()
            .flatten()
            .copied()
            .collect();
        let mut clients = self.clients.lock().await;
        for target in targets {
            deliver(&mut clients, target, message.clone());
        }
    }

    pub async fn remove(&self, client: u64) {
        {
            let mut joined = self.joined.lock().await;
            joined.leave_account(client);
        }
        self.clients.lock().await.remove(&client);
    }

    pub async fn send_to(&self, client: u64, message: Push) {
        deliver(&mut *self.clients.lock().await, client, message);
    }

    /// Sends `message` to each of `clients`, the sender among them.
    pub async fn send_every(&self, clients: &[u64], message: &Push) {
        let mut senders = self.clients.lock().await;
        for client in clients {
            deliver(&mut senders, *client, message.clone());
        }
    }

    pub async fn send_all(&self, clients: &[u64], from: u64, message: &Push) {
        let mut senders = self.clients.lock().await;
        for client in clients {
            if *client != from {
                deliver(&mut senders, *client, message.clone());
            }
        }
    }
}

fn deliver(clients: &mut BTreeMap<u64, Sender<Push>>, client: u64, message: Push) -> bool {
    let Some(sender) = clients.get(&client) else {
        return false;
    };
    match sender.try_send(message) {
        Ok(()) => true,
        Err(TrySendError::Full(_)) => {
            tracing::warn!(
                client,
                "dropping a connection that is not reading what it is sent"
            );
            clients.remove(&client);
            false
        }
        Err(TrySendError::Closed(_)) => false,
    }
}
