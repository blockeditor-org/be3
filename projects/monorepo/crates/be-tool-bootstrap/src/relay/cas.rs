//! What the build server already holds, so a slow link carries each blob once and asks about it once.
//!
//! buck2 asks FindMissingBlobs for every action's inputs and uploads what is missing, and actions that share inputs
//! (every action of a crate reads its sources) ask at the same moment, all hear "missing" and all upload the same
//! blobs. Over a link with a quarter of a second between question and answer that was most of a cold build's time: a
//! crate's 2 MB of sources went up once per action. So the relay that carries those calls keeps:
//!
//! - the blobs the server said it has, or accepted, answering FindMissingBlobs about them itself; and
//! - the blobs some caller was just told are missing, which it is uploading: another caller asking about one waits for
//!   that upload instead of hearing "missing" and sending it again.
//!
//! A blob is remembered for `PRESENT_FOR`, after which the server is asked again, in case it lost it. A caller told a
//! blob is missing holds the others back for `START_FOR`, and once its upload starts, until it ends or for at most
//! `PENDING_FOR`. A caller can be told a blob is missing and never upload it: buck2 asks about a download's digest only
//! to learn whether it can skip the download, and asks again before it uploads the file; a build can also fail or be
//! cancelled. Held back for long, that second question would wait on itself.
//!
//! A FindMissingBlobs the relay answers itself does not reach the server, so does not keep the blob from its eviction;
//! but its cache is 450 GB (re-storage's --max-gb, projects/monorepo/servers/build/default.nix), far more than goes through it in
//! `PRESENT_FOR`, and an action that reads a blob keeps it anyway.
//!
//! When the server lost a blob sooner (it evicted it, or its disk was wiped), the cache would go on answering that it
//! holds it, buck2 would not upload it, and every Execute naming it would fail until `PRESENT_FOR` ran out. So the
//! relay watches the server's answers for word that a blob is missing and forgets what it believed (`forget`): an
//! Execute or WaitExecution that ends FAILED_PRECONDITION, in its status or in the Operation it streams (naming the
//! blobs in a PreconditionFailure's MISSING violations), and a read answered NOT_FOUND. buck2's next attempt asks the
//! server again and uploads.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use base64::Engine as _;
use bytes::Bytes;
use http::HeaderMap;
use tokio::sync::Notify;

use super::body::Spooled;
use super::grpc::*;

pub const FIND_MISSING_PATH: &str =
    "/build.bazel.remote.execution.v2.ContentAddressableStorage/FindMissingBlobs";
pub const BATCH_UPDATE_PATH: &str =
    "/build.bazel.remote.execution.v2.ContentAddressableStorage/BatchUpdateBlobs";
pub const WRITE_PATH: &str = "/google.bytestream.ByteStream/Write";
pub const READ_PATH: &str = "/google.bytestream.ByteStream/Read";
pub const BATCH_READ_PATH: &str =
    "/build.bazel.remote.execution.v2.ContentAddressableStorage/BatchReadBlobs";
pub const EXECUTE_PATH: &str = "/build.bazel.remote.execution.v2.Execution/Execute";
pub const WAIT_PATH: &str = "/build.bazel.remote.execution.v2.Execution/WaitExecution";
pub const PRESENT_FOR: Duration = Duration::from_secs(10 * 60);
pub const START_FOR: Duration = Duration::from_secs(15);
pub const PENDING_FOR: Duration = Duration::from_secs(5 * 60);
/// FindMissingBlobsResponse's missing_blob_digests.
const MISSING_DIGESTS_FIELD: u32 = 2;

/// The relay's clock, which a test moves on.
#[derive(Default)]
pub struct Clock {
    ahead: Mutex<Duration>,
}

impl Clock {
    pub fn now(&self) -> Instant {
        Instant::now() + *self.ahead.lock().unwrap()
    }

    pub fn advance(&self, by: Duration) {
        *self.ahead.lock().unwrap() += by;
    }
}

/// A blob some caller was told is missing: `done` once its upload ends, either way, and nobody waits for it past
/// `until`, which an upload starting moves on (the cache's lock guards it).
pub struct Upload {
    done: Notify,
    finished: std::sync::atomic::AtomicBool,
    until: Mutex<Instant>,
}

impl Upload {
    fn new(until: Instant) -> Arc<Self> {
        Arc::new(Self {
            done: Notify::new(),
            finished: std::sync::atomic::AtomicBool::new(false),
            until: Mutex::new(until),
        })
    }

    fn finish(&self) {
        self.finished
            .store(true, std::sync::atomic::Ordering::SeqCst);
        self.done.notify_waiters();
    }
}

#[derive(Default)]
struct Held {
    /// Until when the server is taken to hold each.
    present: HashMap<BlobKey, Instant>,
    pending: HashMap<BlobKey, Arc<Upload>>,
}

pub type Forgetting = Box<dyn Fn(&[BlobKey]) + Send + Sync>;

pub struct CasCache {
    pub clock: Arc<Clock>,
    held: Mutex<Held>,
    /// re-relay's log.
    pub log: Box<dyn Fn(&str) + Send + Sync>,
    /// Told of what is forgotten, as `forget`'s keys: results.rs's answers that name it go too.
    pub on_forget: Mutex<Option<Forgetting>>,
}

impl CasCache {
    pub fn new(clock: Arc<Clock>) -> Arc<Self> {
        Arc::new(Self {
            clock,
            held: Mutex::new(Held::default()),
            log: Box::new(super::log),
            on_forget: Mutex::new(None),
        })
    }

    fn is_present(&self, held: &mut Held, key: &str) -> bool {
        match held.present.get(key) {
            Some(until) if self.clock.now() > *until => {
                held.present.remove(key);
                false
            }
            Some(_) => true,
            None => false,
        }
    }

    pub fn holds(&self, key: &str) -> bool {
        let mut held = self.held.lock().unwrap();
        self.is_present(&mut held, key)
    }

    fn end(held: &mut Held, key: &str) {
        if let Some(pending) = held.pending.remove(key) {
            pending.finish();
        }
    }

    /// The server holds these: remember them, and release whoever waits on their upload.
    pub fn mark_present(&self, keys: &[BlobKey]) {
        let mut held = self.held.lock().unwrap();
        let until = self.clock.now() + PRESENT_FOR;
        for key in keys {
            held.present.insert(key.clone(), until);
            Self::end(&mut held, key);
        }
    }

    /// The server said it lacks these: whoever asks about them next asks the server. With no keys, it lacks something
    /// it did not name, and everything is forgotten.
    pub fn forget(&self, why: &str, keys: &[BlobKey]) {
        let forgot = {
            let mut held = self.held.lock().unwrap();
            if keys.is_empty() {
                let all = held.present.len();
                held.present.clear();
                format!("forgot all {all} blobs the server was taken to hold: {why}")
            } else {
                for key in keys {
                    held.present.remove(key);
                }
                format!("forgot {}: {why}", keys.join(", "))
            }
        };
        (self.log)(&forgot);
        if let Some(on_forget) = self.on_forget.lock().unwrap().as_ref() {
            on_forget(keys);
        }
    }

    /// An upload of these is starting: whoever asks about them waits for it to end, for at most `PENDING_FOR`. Dropping
    /// what this returns ends it, however the upload went.
    #[must_use]
    pub fn uploading(&self, keys: Vec<BlobKey>) -> Claimed<'_> {
        let mut held = self.held.lock().unwrap();
        let until = self.clock.now() + PENDING_FOR;
        for key in &keys {
            match held.pending.get(key) {
                Some(pending) => *pending.until.lock().unwrap() = until,
                None => {
                    held.pending.insert(key.clone(), Upload::new(until));
                }
            }
        }
        Claimed { cache: self, keys }
    }

    /// Nobody is uploading these after all: whoever waits on them asks the server itself.
    pub fn release(&self, keys: &[BlobKey]) {
        let mut held = self.held.lock().unwrap();
        for key in keys {
            Self::end(&mut held, key);
        }
    }

    /// Sorts what a caller asks about: what the server is known to hold, what to ask it (each now pending on this
    /// caller), and the uploads others are making that the caller waits for first.
    pub fn claim(&self, keys: &[BlobKey]) -> (Vec<BlobKey>, Vec<(BlobKey, Arc<Upload>)>) {
        let mut held = self.held.lock().unwrap();
        let now = self.clock.now();
        let mut ask = Vec::new();
        let mut waits = Vec::new();
        for key in keys {
            if self.is_present(&mut held, key) {
                continue;
            }
            if let Some(pending) = held.pending.get(key) {
                if now < *pending.until.lock().unwrap() {
                    waits.push((key.clone(), Arc::clone(pending)));
                    continue;
                }
                // Its uploader never finished: this caller asks instead.
                Self::end(&mut held, key);
            }
            held.pending
                .insert(key.clone(), Upload::new(now + START_FOR));
            ask.push(key.clone());
        }
        (ask, waits)
    }

    /// Waits until an upload ends, or its deadline passes, which may move on while it waits.
    async fn wait_for(&self, pending: &Upload) {
        loop {
            let notified = pending.done.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if pending.finished.load(std::sync::atomic::Ordering::SeqCst) {
                return;
            }
            let until = *pending.until.lock().unwrap();
            let now = self.clock.now();
            if until <= now {
                return;
            }
            tokio::select! {
                () = notified => return,
                () = tokio::time::sleep(until - now) => {}
            }
        }
    }

    /// Waits for the uploads others are making; returns the ones that did not end with the server holding the blob,
    /// for the caller to ask about itself.
    async fn await_uploads(&self, waits: Vec<(BlobKey, Arc<Upload>)>) -> Vec<BlobKey> {
        let mut again = Vec::new();
        for (key, pending) in waits {
            self.wait_for(&pending).await;
            if !self.holds(&key) {
                again.push(key);
            }
        }
        again
    }

    /// The relay's answer to FindMissingBlobs: from the cache where it can, the server for the rest. A caller told a
    /// blob is missing is expected to upload it; others asking meanwhile wait for that. Dropping the future while it
    /// waits lets go of what it claimed.
    pub async fn find_missing<F, Fut>(&self, request: &[u8], ask: F) -> Result<Vec<u8>, String>
    where
        F: FnOnce(Vec<u8>) -> Fut,
        Fut: Future<Output = Result<Vec<u8>, String>>,
    {
        let (fields, digests) = split_repeated(request, 2)?;
        let mut by_key: HashMap<BlobKey, &[u8]> = HashMap::new();
        let mut keys = Vec::new();
        for digest in digests {
            let key = parse_digest(digest)?;
            if by_key.insert(key.clone(), digest).is_none() {
                keys.push(key);
            }
        }
        let (mut unknown, mut waits) = self.claim(&keys);
        let mut claimed = Claimed {
            cache: self,
            keys: unknown.clone(),
        };
        while !waits.is_empty() {
            // Uploads by others: once each ends, a blob it did not leave on the server is asked about again.
            let again = self.await_uploads(waits).await;
            let more;
            (more, waits) = self.claim(&again);
            claimed.keys.extend(more.iter().cloned());
            unknown.extend(more);
        }
        if unknown.is_empty() {
            claimed.keys.clear();
            return Ok(Vec::new());
        }
        let mut forwarded = fields;
        for key in &unknown {
            append_bytes_field(&mut forwarded, 2, by_key[key]);
        }
        let answer = ask(forwarded).await?;
        let (_, missing_digests) = split_repeated(&answer, MISSING_DIGESTS_FIELD)?;
        let mut missing = HashSet::new();
        for digest in missing_digests {
            missing.insert(parse_digest(digest)?);
        }
        let held: Vec<BlobKey> = unknown
            .into_iter()
            .filter(|key| !missing.contains(key))
            .collect();
        self.mark_present(&held);
        // The rest are this caller's to upload: they stay pending on it.
        claimed.keys.clear();
        Ok(answer)
    }

    /// Takes part in the calls the cache takes part in: the answer, or `None` for a call that is the relay's to make
    /// as it is. `send` makes the call to the server with a body.
    pub async fn handle<F, Fut>(&self, path: &str, body: &[u8], send: F) -> Option<Unary>
    where
        F: Fn(Bytes) -> Fut,
        Fut: Future<Output = Unary>,
    {
        if ![FIND_MISSING_PATH, BATCH_UPDATE_PATH].contains(&path) {
            return None;
        }
        // Not one this understands: passed on as it is.
        let messages = split_messages(body).ok()??;
        let first = *messages.first()?;
        match path {
            FIND_MISSING_PATH => {
                if messages.len() != 1 {
                    return None;
                }
                let mut status = None;
                let answer = self
                    .find_missing(first, |request| {
                        let call = send(frame(&request));
                        let status = &mut status;
                        async move {
                            match call.await {
                                Unary::Answer(reply) => Ok(reply.to_vec()),
                                Unary::Failed(failure) => Err(failure),
                                Unary::Status { code, message } => {
                                    *status = Some(code);
                                    Err(message)
                                }
                            }
                        }
                    })
                    .await;
                Some(match answer {
                    Ok(answer) => Unary::Answer(answer.into()),
                    Err(message) => match status {
                        Some(code) => Unary::Status { code, message },
                        None => Unary::Failed(message),
                    },
                })
            }
            _ => {
                if messages.len() != 1 {
                    return None;
                }
                let keys = batch_update_keys(first).ok()?;
                let _claimed = self.uploading(keys);
                let reply = send(Bytes::copy_from_slice(body)).await;
                if let Unary::Answer(answer) = &reply {
                    // What it accepted is held; the rest, refused or left out of the answer, nobody is uploading any
                    // more.
                    let (accepted, _) = batch_update_accepted(answer).unwrap_or_default();
                    self.mark_present(&accepted);
                }
                Some(reply)
            }
        }
    }

    /// Makes a Write with `send`, which sends `upload`, and remembers the blob once the server says it took all of it.
    pub async fn write(&self, upload: &Spooled, send: impl Future<Output = Unary>) -> Unary {
        // Not one this understands: passed on as it is.
        let Ok((key, compressed)) = write_key(&upload.first) else {
            return send.await;
        };
        let _claimed = self.uploading(vec![key.clone()]);
        let reply = send.await;
        if let Unary::Answer(answer) = &reply
            && write_committed(&key, compressed, &upload.last, answer)
        {
            self.mark_present(&[key]);
        }
        reply
    }

    /// Watches what the server answers a call the cache does not take for word that a blob it was taken to hold is
    /// missing; `None` for a call that cannot carry such word.
    pub fn watch(self: &Arc<Self>, path: &str, body: &[u8]) -> Option<AnswerWatch> {
        if ![EXECUTE_PATH, WAIT_PATH, READ_PATH, BATCH_READ_PATH].contains(&path) {
            return None;
        }
        let messages = split_messages(body).ok()??;
        Some(AnswerWatch {
            cache: Arc::clone(self),
            path: path.to_owned(),
            request: messages.first()?.to_vec(),
            named: false,
        })
    }
}

/// What a caller claimed and has not settled: let go of if it stops waiting, so others ask for themselves.
pub struct Claimed<'a> {
    cache: &'a CasCache,
    keys: Vec<BlobKey>,
}

impl Drop for Claimed<'_> {
    fn drop(&mut self) {
        if !self.keys.is_empty() {
            self.cache.release(&self.keys);
        }
    }
}

/// A unary call's one answer, its status, or why there was none.
pub enum Unary {
    Answer(Bytes),
    Status { code: u32, message: String },
    Failed(String),
}

/// What a BatchUpdateBlobs request uploads.
pub fn batch_update_keys(request: &[u8]) -> Result<Vec<BlobKey>, String> {
    let (_, requests) = split_repeated(request, 2)?;
    requests
        .into_iter()
        .map(|entry| parse_digest(first_bytes_field(entry, 1)?))
        .collect()
}

/// What a BatchUpdateBlobs answer says the server took, and what it refused.
pub fn batch_update_accepted(answer: &[u8]) -> Result<(Vec<BlobKey>, Vec<BlobKey>), String> {
    let (_, responses) = split_repeated(answer, 1)?;
    let mut accepted = Vec::new();
    let mut refused = Vec::new();
    for entry in responses {
        let key = parse_digest(first_bytes_field(entry, 1)?)?;
        let status = first_bytes_field(entry, 2).unwrap_or_default();
        if varint_field(status, 1).unwrap_or(0) == 0 {
            accepted.push(key);
        } else {
            refused.push(key);
        }
    }
    Ok((accepted, refused))
}

/// The blob a ByteStream Write or Read is about, from its first message's resource name (field 1 of both requests).
pub fn write_key(first_message: &[u8]) -> Result<(BlobKey, bool), String> {
    let name = first_bytes_field(first_message, 1)?;
    resource_key(&String::from_utf8_lossy(name))
}

/// Whether a Write's answer says the server holds the whole blob: committed_size is its size, or for a compressed
/// upload -1 (the server had it already) or every byte sent, with the write finished. A call cut short, or a server
/// that took only part of it, says less.
fn write_committed(key: &str, compressed: bool, last: &[u8], reply: &[u8]) -> bool {
    let Ok(committed) = varint_field(reply, 1) else {
        return false;
    };
    if !compressed {
        return key
            .split_once('/')
            .is_some_and(|(_, size)| size == committed.to_string());
    }
    if committed as i64 == -1 {
        return true;
    }
    let finished = varint_field(last, 3).unwrap_or(0);
    let offset = varint_field(last, 2).unwrap_or(0);
    let data = first_bytes_field(last, 4).unwrap_or_default();
    finished == 1 && committed == offset + data.len() as u64
}

/// What the server answers a call the cache does not take, watched for word that a blob it was taken to hold is
/// missing.
pub struct AnswerWatch {
    cache: Arc<CasCache>,
    path: String,
    /// The call's one request message.
    request: Vec<u8>,
    /// Already forgot what an Operation or the status named: once is enough.
    named: bool,
}

impl AnswerWatch {
    /// One whole message of the answer, framed.
    pub fn message(&mut self, framed: &[u8]) {
        if framed.len() < 5 || framed[0] != 0 {
            return;
        }
        let message = &framed[5..];
        match self.path.as_str() {
            EXECUTE_PATH | WAIT_PATH => {
                // An Operation: its error (4), or its response (5), an Any holding an ExecuteResponse whose status is
                // 3.
                if let Ok(status) = first_bytes_field(message, 4) {
                    self.status(status, "its Operation's error");
                }
                if let Ok(response) = first_bytes_field(message, 5)
                    && let Ok(value) = first_bytes_field(response, 2)
                    && let Ok(status) = first_bytes_field(value, 3)
                {
                    self.status(status, "its ExecuteResponse");
                }
            }
            BATCH_READ_PATH => {
                // Responses (1), each a digest (1) and a status (3).
                let (_, responses) = split_repeated(message, 1).unwrap_or_default();
                let mut lost = Vec::new();
                for entry in responses {
                    let status = first_bytes_field(entry, 3).unwrap_or_default();
                    if varint_field(status, 1).unwrap_or(0) != u64::from(CODE_NOT_FOUND) {
                        continue;
                    }
                    if let Ok(digest) = first_bytes_field(entry, 1)
                        && let Ok(key) = parse_digest(digest)
                    {
                        lost.push(key);
                    }
                }
                if !lost.is_empty() {
                    self.cache.forget(
                        &format!("{} answered NOT_FOUND", short_path(&self.path)),
                        &lost,
                    );
                }
            }
            _ => {}
        }
    }

    /// A google.rpc.Status found in an Operation.
    fn status(&mut self, status: &[u8], place: &str) {
        let code = varint_field(status, 1).unwrap_or(0);
        if code != u64::from(CODE_FAILED_PRECONDITION) || self.named {
            return;
        }
        self.named = true;
        let message =
            String::from_utf8_lossy(first_bytes_field(status, 2).unwrap_or_default()).into_owned();
        let details = split_repeated(status, 3).map(|(_, details)| details);
        let named = details
            .map(|details| missing_subjects(&details))
            .unwrap_or_default();
        self.missing(
            named,
            &format!(
                "{} answered FAILED_PRECONDITION in {place}: {message}",
                short_path(&self.path)
            ),
        );
    }

    /// The call's end: the headers or trailers that carry its grpc-status.
    pub fn ended(&mut self, headers: &HeaderMap) {
        if self.named {
            return;
        }
        let Some(code) = headers
            .get("grpc-status")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<u32>().ok())
        else {
            return;
        };
        let message = headers
            .get("grpc-message")
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default();
        let why = format!(
            "{} answered {}: {message}",
            short_path(&self.path),
            code_name(code)
        );
        if code == CODE_FAILED_PRECONDITION && (self.path == EXECUTE_PATH || self.path == WAIT_PATH)
        {
            self.named = true;
            let named = headers
                .get("grpc-status-details-bin")
                .and_then(|value| value.to_str().ok())
                .and_then(|value| {
                    base64::engine::general_purpose::STANDARD_NO_PAD
                        .decode(value.trim_end_matches('='))
                        .ok()
                })
                .and_then(|status| {
                    split_repeated(&status, 3)
                        .ok()
                        .map(|(_, details)| missing_subjects(&details))
                })
                .unwrap_or_default();
            self.missing(named, &why);
        } else if code == CODE_NOT_FOUND
            && self.path == READ_PATH
            && let Ok((key, _)) = write_key(&self.request)
        {
            self.cache.forget(&why, &[key]);
        }
    }

    /// Forgets the blobs the server named, and an Execute's Action, which it needs first; or, when it named none,
    /// all.
    fn missing(&self, mut named: Vec<BlobKey>, why: &str) {
        if !named.is_empty()
            && self.path == EXECUTE_PATH
            && let Ok(digest) = first_bytes_field(&self.request, 6)
            && let Ok(key) = parse_digest(digest)
            && !named.contains(&key)
        {
            named.push(key);
        }
        self.cache.forget(why, &named);
    }
}

/// The blobs a google.rpc.Status's details (each an Any: type_url 1, value 2) name as missing: a PreconditionFailure's
/// violations (1), each a type (1) and a subject (2), "blobs/HASH/SIZE" for a MISSING one.
fn missing_subjects(details: &[&[u8]]) -> Vec<BlobKey> {
    let mut keys = Vec::new();
    for detail in details {
        let type_url = first_bytes_field(detail, 1).unwrap_or_default();
        if !type_url.ends_with(b"google.rpc.PreconditionFailure") {
            continue;
        }
        let value = first_bytes_field(detail, 2).unwrap_or_default();
        let (_, violations) = split_repeated(value, 1).unwrap_or_default();
        for violation in violations {
            let kind = first_bytes_field(violation, 1).unwrap_or_default();
            let subject = first_bytes_field(violation, 2).unwrap_or_default();
            if kind != b"MISSING" {
                continue;
            }
            if let Ok((key, _)) = resource_key(&String::from_utf8_lossy(subject)) {
                keys.push(key);
            }
        }
    }
    keys
}
