//! A push notification as this device shows it (projects/be3/guides/blocks/client.md). The web build's
//! browser decrypts a push and hands the page a `PushMessage` (be-host's `web_push`); a device
//! with no browser to do that (Android's UnifiedPush receiver) is handed the RFC 8291 body
//! itself, which the stack's instance decrypts with the keys it keeps in its account store
//! (`unseal`, `open-push`'s `ReceivedPush::Sealed`) and opens through its stack, or from the
//! refs database where its stack does not run in the push's organization (`open_offline`).

use uuid::Uuid;

/// What a notification naming nothing says: the push could not be opened, or named nothing
/// this device knows.
pub const GENERIC_TITLE: &str = "New message";

/// A notification to show, and the block pressing it opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub title: String,
    pub body: String,
    /// The organization and block it is about; `None` for one naming nothing.
    pub opens: Option<(Uuid, Uuid)>,
}

impl Shown {
    pub fn generic() -> Self {
        Self {
            title: GENERIC_TITLE.to_owned(),
            body: String::new(),
            opens: None,
        }
    }

    /// The notification for a push this device opened: titled with the block's name and the
    /// text said by the sender's, both as this device knows them (`sender` from its contacts,
    /// `block` from its graph), never from what the sender wrote.
    pub fn opened(
        opened: be_block_client::OpenedNotification,
        sender: Option<String>,
        block: Option<String>,
    ) -> Self {
        Self {
            title: block.unwrap_or_else(|| GENERIC_TITLE.to_owned()),
            body: match sender {
                Some(sender) => format!("{sender}: {}", opened.text),
                None => opened.text,
            },
            opens: Some((opened.organization, opened.block)),
        }
    }
}

/// The notification for a push the running stack opened, naming its sender and block as the
/// stack knows them (its contacts, its graph).
pub fn named_by_stack(opened: be_block_client::OpenedNotification) -> Shown {
    let sender = crate::contacts()
        .into_iter()
        .find(|contact| contact.account == opened.sender)
        .map(|contact| contact.display_name);
    let block = crate::node(opened.block).and_then(|node| node.metadata.name());
    Shown::opened(opened, sender, block)
}

pub use receiving::*;

mod receiving {
    use std::path::Path;

    use crate::accounts::{AccountStore, ServerLocation};
    use be_block_client::{Credentials, OpenedNotification, Peer, PeerConfig};
    use be_block_protocol::PushService;
    pub use be_block_protocol::{PushEndpoint, PushMessage};
    use be_lib_web_push::DeviceKeys;

    use super::Shown;

    /// This device's push keys, made and kept the first time.
    pub fn keys(state: &AccountStore) -> Result<DeviceKeys, String> {
        let failed = |error: be_host_base::host_state::HostStateError| error.to_string();
        if state.push_keys().map_err(failed)?.is_none() {
            let mut made = DeviceKeys::generate().to_bytes();
            let kept = state.keep_push_keys(&made);
            be_lib_web_push::forget(&mut made);
            kept.map_err(failed)?;
        }
        let mut kept = state
            .push_keys()
            .map_err(failed)?
            .ok_or_else(|| "the push keys were not kept".to_owned())?;
        let keys = DeviceKeys::from_bytes(&kept);
        be_lib_web_push::forget(&mut kept);
        keys.ok_or_else(|| "the kept push keys are corrupt".to_owned())
    }

    /// The endpoint to register with the server for each organization the host opens: the one
    /// the distributor gave, while pushes are on here.
    pub fn registration(state: &AccountStore) -> Result<Option<PushEndpoint>, String> {
        let Some(address) = state.push_endpoint().map_err(|error| error.to_string())? else {
            return Ok(None);
        };
        Ok(Some(endpoint(&keys(state)?, address)))
    }

    /// What the server is to be told of this device's endpoint once the distributor gave it one
    /// (`address`), or took it back (none): the endpoint with this device's keys to register, or
    /// the address it registered before to forget, kept here either way.
    pub fn keep_address(
        state: &AccountStore,
        address: Option<String>,
    ) -> Result<Registration, String> {
        match address {
            Some(address) => {
                // Made first: the endpoint is kept beside them.
                keys(state)?;
                state
                    .set_push_endpoint(Some(&address))
                    .map_err(|error| error.to_string())?;
                Ok(registration(state)?.map_or(Registration::Nothing, Registration::Register))
            }
            None => Ok(turn_off(state)?.map_or(Registration::Nothing, Registration::Forget)),
        }
    }

    /// What the server is told of this device's endpoint (`keep_address`).
    #[derive(Debug, PartialEq, Eq)]
    pub enum Registration {
        Register(PushEndpoint),
        /// The address registered before.
        Forget(String),
        Nothing,
    }

    /// Turning pushes off here: forgets the endpoint, so no organization registers it again,
    /// and answers its address, for the server to forget where it can now.
    pub fn turn_off(state: &AccountStore) -> Result<Option<String>, String> {
        let address = state.push_endpoint().map_err(|error| error.to_string())?;
        state
            .set_push_endpoint(None)
            .map_err(|error| error.to_string())?;
        Ok(address)
    }

    /// The endpoint a distributor gave this device, as the server registers it: a Web Push URL
    /// with this device's keys.
    pub fn endpoint(keys: &DeviceKeys, address: String) -> PushEndpoint {
        PushEndpoint {
            service: PushService::WebPush,
            address,
            p256dh: keys.public(),
            auth: keys.auth().to_vec(),
        }
    }

    /// The message a push the distributor handed this device holds, decrypted with this
    /// device's keys, or `None` for one that does not decrypt to a `PushMessage`, which is
    /// dropped, as a browser drops it.
    pub fn unseal(state: &AccountStore, body: &[u8]) -> Option<PushMessage> {
        let mut kept = state.push_keys().ok().flatten()?;
        let keys = DeviceKeys::from_bytes(&kept);
        be_lib_web_push::forget(&mut kept);
        PushMessage::decode(&keys?.open(body)?)
    }

    /// Whether `message` was not shown here before, and is now: the server can send one again within
    /// `MAX_NOTIFICATION_AGE_MILLISECONDS`. Asked as its notification is handed out and no sooner:
    /// one whose instance ends before that is opened anew by the next. `now` is in Unix
    /// milliseconds.
    pub fn first_showing(state: &AccountStore, message: &PushMessage, now: i64) -> bool {
        let digest: [u8; 32] = <sha2::Sha256 as sha2::Digest>::digest(&message.sealed).into();
        let forget_before = now.saturating_sub(be_block_client::MAX_NOTIFICATION_AGE_MILLISECONDS);
        // A store that cannot be read shows it: it may show twice.
        (state.first_showing(&digest, now, forget_before)).unwrap_or(true)
    }

    /// Opens the push with no stack and no network: a peer built from the refs database for
    /// each account saved here that has kept the push's organization, with an object store of
    /// its own, since opening reads only the keys and summaries the refs database holds. The
    /// database is the one handle the process shares (`refs_in`), so a stack that starts
    /// meanwhile reads and writes through it too.
    /// The notification for `message` opened with no stack (`from_refs`), or one naming
    /// nothing where no account saved here can open it: what a push its stack could not open
    /// shows.
    pub fn open_offline(state: &AccountStore, data_dir: &Path, message: &PushMessage) -> Shown {
        from_refs(state, data_dir, message).unwrap_or_else(Shown::generic)
    }

    fn from_refs(state: &AccountStore, data_dir: &Path, message: &PushMessage) -> Option<Shown> {
        let refs = crate::refs_in(data_dir).ok()?;
        for account in state.accounts().ok()? {
            // An account on the server this device embeds has none to push while it is
            // closed.
            let ServerLocation::Remote(server) = &account.server else {
                continue;
            };
            let url = crate::accounts::socket_url(server);
            if !refs
                .knows(&url, account.id, message.organization)
                .unwrap_or(false)
            {
                continue;
            }
            let Some(identity) = state.identity(&account).ok().flatten() else {
                continue;
            };
            let config = PeerConfig::new(
                url,
                be_block_keys::RecoverySecret::from_bytes(identity),
                Credentials::Token(account.token.clone()),
            )
            .organization(Some(message.organization))
            .refs(refs.clone());
            let Ok(peer) = Peer::cached(config, account.id, be_block_store::MemoryStore::new())
            else {
                continue;
            };
            let Ok(opened) = peer.open_notification(message) else {
                continue;
            };
            return Some(named(&peer, opened));
        }
        None
    }

    fn named<S: be_block_store::ObjectStore>(peer: &Peer<S>, opened: OpenedNotification) -> Shown {
        let sender = peer.contact_name(opened.sender);
        let block = peer.kept_name(opened.block);
        Shown::opened(opened, sender, block)
    }
}
