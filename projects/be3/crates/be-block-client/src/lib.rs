use std::{error::Error, fmt};

use be_block_content::{ContentError, Misread};
use be_block_protocol::ErrorCode;
use be_block_store::StoreError;
use be_lib_parts::Hash;

pub mod clock;
pub mod connection;
pub mod contacts;
pub mod http;
#[cfg(not(target_arch = "wasm32"))]
mod in_a_guest;
pub mod keys;
pub mod peer;
#[cfg(not(target_arch = "wasm32"))]
mod posts;
pub mod refs;
pub mod share_links;
pub mod transfer;
mod transport;

pub use clock::{Alarm, Clock};
pub use connection::{Answer, Connection, Credentials, Event, ask, out_of_step};
pub use contacts::Contact;
pub use keys::{EscrowWarning, KeyBook};
pub use peer::account_block::AccountRecords;
pub use peer::entry_statement;
pub use peer::forks::{HeadVia, LogAgreement, Relayed, SignedLogHead};
pub use peer::former::FormerAccount;
pub use peer::hosted::{Admitted, Admitting, Joining};
pub use peer::journal::SharedJournal;
pub use peer::log::{Appended, ExportedEntry, LOG_SALT_BYTES, LogRead, LoggedEntry, Said};
pub use peer::{
    BlockRead, Drained, Failure, Listed, Lowering, MAX_NOTIFICATION_AGE_MILLISECONDS,
    MAX_NOTIFICATION_TEXT, NewContent, Notification, OpenedNotification, Peer, PeerConfig,
    PendingRotation, Reconciled, Resolver, Restored, Saved, Sealed, SealsJournal, SentSince,
    UPDATE_ATTEMPTS, Write,
};
#[cfg(not(target_arch = "wasm32"))]
pub use posts::Posts;
pub use refs::{
    Aside, ForkKind, HeadFrom, KeptCarried, KeptChange, KeptEdit, KeptLogHead, ListedBlock,
    ListedThrough, LogFork, OpenEdits, OpenEditsKept, PendingCounts, RefsDb, Scope, SetAside,
    Unsendable, UnsentBlock,
};
pub use share_links::ScopeOffer;

/// A server's address in the one form it is kept, compared and linked to in, however it was
/// written: `http` or `https`, its scheme and host in lower case, with no port that goes without
/// saying and no slash at its end. One written with no scheme is at `https`.
pub fn server_address(written: &str) -> String {
    let written = written.trim();
    if written.is_empty() {
        return String::new();
    }
    let (scheme, rest) = written.split_once("://").unwrap_or(("https", written));
    let (scheme, port) = match scheme.to_ascii_lowercase().as_str() {
        "http" | "ws" => ("http".to_owned(), ":80"),
        "https" | "wss" => ("https".to_owned(), ":443"),
        _ => return written.trim_end_matches('/').to_owned(),
    };
    let (host, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let host = host.to_ascii_lowercase();
    let host = host.strip_suffix(port).unwrap_or(&host);
    format!("{scheme}://{host}{}", path.trim_end_matches('/'))
}

pub fn socket_url(server_url: &str) -> String {
    let base = match server_url.split_once("://") {
        Some(("http", host)) => format!("ws://{host}"),
        Some(("https", host)) => format!("wss://{host}"),
        _ => server_url.to_owned(),
    };
    format!("{}/api/be", base.trim_end_matches('/'))
}

pub fn http_url(server_url: &str) -> String {
    let base = match server_url.split_once("://") {
        Some(("ws", host)) => format!("http://{host}"),
        Some(("wss", host)) => format!("https://{host}"),
        _ => server_url.to_owned(),
    };
    format!("{}/api/be/http", base.trim_end_matches('/'))
}

/// Where one-shot calls are posted (`call_once`).
pub fn call_url(server_url: &str) -> String {
    let base = match server_url.split_once("://") {
        Some(("ws", host)) => format!("http://{host}"),
        Some(("wss", host)) => format!("https://{host}"),
        _ => server_url.to_owned(),
    };
    format!("{}/api/be/call", base.trim_end_matches('/'))
}

/// Makes one call that needs no sign-in (beginning or polling a browser sign-in, or reading an
/// invitation) as a one-shot post: a greeting and the call, answered and closed. Signing in
/// holds no connection open while a person approves it in their browser. `gateway` is the token
/// for the gateway in front of the server, in place of the one held for it (`authorize`), which it
/// leaves alone.
pub async fn call_once<T, F>(
    server_url: &str,
    gateway: Option<&str>,
    start: impl FnOnce(&be_wasm_ops::net::Peer) -> F,
) -> Result<T, ClientError>
where
    F: Future<Output = Result<Result<T, be_block_protocol::Error>, be_wasm_ops::OpError>>,
{
    let ours = be_lib_build_id::current().map_err(ClientError::NoBuild)?;
    let (sending, sent) = std::sync::mpsc::channel();
    let peer = be_wasm_ops::net::Peer::new(be_wasm_ops::Side::Guest, move |frame| {
        let _ = sending.send(frame);
    });
    let pending = start(&peer);
    let mut body = transport::framed(&be_block_protocol::hello(
        ours,
        &be_block_protocol::Greeting::default(),
    ));
    while let Ok(frame) = sent.try_recv() {
        body.extend_from_slice(&transport::framed(&frame));
    }
    let url = call_url(server_url);
    let gateway = match gateway {
        Some(token) => Some(gateway_token(token)),
        None => gateway_header(&url),
    };
    let answer = transport::post_once(&url, gateway, &body).await?;
    let mut answer = answer.into_iter();
    let greeting = answer.next();
    let theirs = greeting
        .as_deref()
        .and_then(be_block_protocol::read_hello)
        .ok_or_else(|| ClientError::Disconnected("what answered is no server's greeting".into()))?
        .build;
    if !be_lib_build_id::compatible(ours, &theirs) {
        return Err(ClientError::Incompatible {
            ours: ours.to_owned(),
            theirs,
        });
    }
    for frame in answer {
        peer.receive(&frame)
            .map_err(|error| ClientError::Disconnected(error.to_string()))?;
    }
    peer.close();
    connection::ask(pending).await
}

static AUTHORIZATION: std::sync::Mutex<Vec<(String, String)>> = std::sync::Mutex::new(Vec::new());

/// Holds these tokens for the gateways in front of the servers at these addresses, in place of
/// every one held before.
pub fn authorize<'a>(gateways: impl IntoIterator<Item = (&'a str, &'a str)>) {
    let gateways = (gateways.into_iter())
        .map(|(server_url, token)| (origin(server_url), token.trim().to_owned()))
        .filter(|(_, token)| !token.is_empty())
        .collect();
    *AUTHORIZATION.lock().unwrap() = gateways;
}

/// The header a request to `url` carries for the gateway in front of its server, when this device
/// holds a token for it (`authorize`): on every socket and post. A browser sets none on a socket,
/// where the gateway's cookie stands for it (`Request::cookies`).
pub(crate) fn gateway_header(url: &str) -> Option<(String, String)> {
    let origin = origin(url);
    AUTHORIZATION
        .lock()
        .unwrap()
        .iter()
        .find(|(known, _)| *known == origin)
        .map(|(_, token)| gateway_token(token))
}

fn gateway_token(token: &str) -> (String, String) {
    ("be3-gateway-authorization".to_owned(), token.to_owned())
}

/// The origin a `url` is of, `ws` being `http` as `wss` is `https`: what a gateway's token goes
/// to, so never in the clear to a server reached over `https`.
fn origin(url: &str) -> String {
    let address = server_address(url);
    let host = address.find("://").map_or(0, |scheme| scheme + 3);
    let end = (address[host..].find(['/', '?', '#'])).map_or(address.len(), |end| host + end);
    address[..end].to_owned()
}

#[derive(Debug)]
pub enum ClientError {
    Refused(ErrorCode, String),
    Disconnected(String),
    /// The gateway in front of the server refused the token this device holds for it
    /// (`authorize`), or, with no `token` held, wants one.
    Gateway {
        token: bool,
    },
    TimedOut(&'static str),
    /// The server, though there, did not answer: it dropped what was asked, or let a read wait too
    /// long (`connection::READ_WAIT`).
    Unanswered,
    MissingObject(Hash),
    Tampered(Hash),
    Content(ContentError),
    Store(StoreError),
    Encoding(String),
    Contended,
    Locked(uuid::Uuid),
    /// The server served access records for the block that do not check back to the root
    /// this device pinned (projects/be3/guides/blocks/keys.md).
    Forged(uuid::Uuid),
    /// The access log of the block, or of the organization of this id, holds what a newer build
    /// signed and this one does not know (`KeyError::Newer`): not forged, but nothing is taken from
    /// it, or signed on it, until this device is updated.
    Newer(uuid::Uuid),
    /// The server served the block's access log (or, for the organization's id, the
    /// organization's) short of what this device checked of it before: it holds back history,
    /// so nothing is taken from it (projects/be3/guides/blocks/keys.md, "Epochs name their heads").
    Withheld(uuid::Uuid),
    /// The server served a head of the block's signed log that does not extend the head this
    /// device verified before: it cut, rewrote or forked the log (projects/be3/guides/blocks/keys.md, "Forks"), so
    /// nothing of it is taken.
    LogForked(uuid::Uuid),
    /// What would be sent of the block is sealed under a key epoch its access log shows
    /// outdated, which someone who lost access may hold: not sent (projects/be3/guides/blocks/keys.md, "Epochs
    /// name their heads").
    Outdated(uuid::Uuid),
    /// This device's edits to the block were discarded and it may not edit it: it keeps none
    /// (`Refs::keep_open_edits`).
    Discarded(uuid::Uuid),
    /// Only the block's edits that changed were given to keep, and the device keeps none of its
    /// edits to change (`Refs::keep_open_edits`): they are to be kept whole.
    NothingKept(uuid::Uuid),
    /// The block's replica found its head's objects not to be had now and waits to open
    /// again (`be_block_type_host::Replicas::not_yet`): a read or change of it fails at once.
    NotYet(uuid::Uuid),
    Unexpected,
    Incompatible {
        ours: String,
        theirs: String,
    },
    NoBuild(String),
}

impl fmt::Display for ClientError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(code, message) => {
                write!(formatter, "the server refused ({code}): {message}")
            }
            Self::Disconnected(reason) => write!(formatter, "the connection is gone: {reason}"),
            Self::Gateway { token: true } => {
                formatter.write_str("the server's gateway refused this device's token")
            }
            Self::Gateway { token: false } => {
                formatter.write_str("the server's gateway wants a token")
            }
            Self::TimedOut(what) => write!(formatter, "{what} timed out"),
            Self::Unanswered => formatter.write_str("the server did not answer"),
            Self::MissingObject(hash) => write!(formatter, "object {hash} is nowhere to be found"),
            Self::Tampered(hash) => {
                write!(
                    formatter,
                    "the server returned bytes that are not object {hash}"
                )
            }
            Self::Content(error) => write!(formatter, "{error}"),
            Self::Store(error) => write!(formatter, "{error}"),
            Self::Encoding(reason) => write!(formatter, "a request failed to encode: {reason}"),
            Self::Contended => {
                formatter.write_str("someone else kept changing the block at the same time")
            }
            Self::Locked(_) => formatter.write_str(
                "this block is locked: its key has not been shared with this account yet",
            ),
            Self::Forged(_) => {
                formatter.write_str("the server served access records its members did not sign")
            }
            Self::Newer(_) => formatter.write_str(
                "a newer version of be-host changed who may use this; update this device to open it",
            ),
            Self::Outdated(_) => formatter.write_str(
                "this edit was locked offline with a key someone who lost access may hold, so it was not sent",
            ),
            Self::LogForked(_) => formatter.write_str(
                "the server served this block's log without entries this device saw in it before",
            ),
            Self::Withheld(_) => formatter.write_str(
                "the server served less of this block's access history than this device saw before",
            ),
            Self::Discarded(_) => formatter.write_str(
                "this device's edits to this block were discarded, and it may not edit it",
            ),
            Self::NothingKept(_) => formatter.write_str(
                "this device no longer keeps this block's unsent edits, so they are kept again whole",
            ),
            Self::NotYet(_) => formatter.write_str("this file is not available yet"),
            Self::Unexpected => formatter.write_str("the server answered with the wrong message"),
            Self::Incompatible { ours, theirs } => write!(
                formatter,
                "the server runs another version of the app ({theirs}, this is {ours})"
            ),
            Self::NoBuild(why) => write!(formatter, "this program does not know its build: {why}"),
        }
    }
}

impl Error for ClientError {}

impl ClientError {
    /// Whether nothing was asked of the server, so this device goes on as when offline: a server
    /// of another build is as far away as one that cannot be reached.
    pub fn is_unreachable(&self) -> bool {
        matches!(
            self,
            Self::Disconnected(_)
                | Self::Gateway { .. }
                | Self::Incompatible { .. }
                | Self::TimedOut(_)
        )
    }

    /// Whether the server says that what was asked about is not there for this account.
    pub fn is_lost_access(&self) -> bool {
        matches!(self, Self::Refused(code, _) if peer::lost_access(*code))
    }

    /// Whether what is in the outbox stays there on this error, though nothing refused it: the
    /// server is out of reach, or a log to judge it by stops at what only a newer build knows.
    pub fn keeps_waiting(&self) -> bool {
        self.is_unreachable() || matches!(self, Self::Newer(_))
    }

    /// Why the bytes asked for do not read, where they were had and are at fault, so that reading
    /// them again fails the same.
    pub fn misread(&self) -> Option<Misread> {
        use StoreError::{ChunkTooLarge, Corrupt, Encoding, Newer};
        match self {
            Self::Content(error) => Some(error.misread()),
            Self::Store(Encoding(error)) => Some(Misread::of(error)),
            Self::Store(Newer) => Some(Misread::Newer),
            Self::Store(Corrupt | ChunkTooLarge) => Some(Misread::Damaged),
            _ => None,
        }
    }

    /// Whether asking the same again later may answer: the server is out of reach, did not answer,
    /// or refused for its own state (its store failed, a rate limit) rather than for what was asked
    /// (a limit on how much there may be, `ErrorCode::OverQuota`, is of what was asked), or
    /// a log stops at what only a newer build knows, which an update of the app reads. Until
    /// then what hangs on it cannot be judged, so it waits: it is never judged by less.
    pub fn is_for_now(&self) -> bool {
        self.keeps_waiting()
            || matches!(
                self,
                Self::Unanswered | Self::Refused(ErrorCode::Storage | ErrorCode::SlowDown, _)
            )
    }
}

impl From<be_wasm_ops::OpError> for ClientError {
    fn from(error: be_wasm_ops::OpError) -> Self {
        match error {
            be_wasm_ops::OpError::Canceled => Self::Disconnected("the connection closed".into()),
            be_wasm_ops::OpError::Unanswered => Self::Unanswered,
            be_wasm_ops::OpError::Unsupported => Self::Unexpected,
            be_wasm_ops::OpError::Denied => {
                Self::Refused(ErrorCode::PermissionDenied, error.to_string())
            }
        }
    }
}

impl From<be_block_protocol::Error> for ClientError {
    fn from(error: be_block_protocol::Error) -> Self {
        Self::Refused(error.code, error.message)
    }
}

impl From<StoreError> for ClientError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

impl From<ContentError> for ClientError {
    fn from(error: ContentError) -> Self {
        Self::Content(error)
    }
}

#[cfg(test)]
mod tests;
