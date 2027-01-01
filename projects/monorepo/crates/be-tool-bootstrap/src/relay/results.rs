//! Action results the relay answers itself, so a cache hit costs no round trip over the slow link.
//!
//! A cache-warm build asks GetActionResult for every action, and on each hit reads the Trees of the result's output
//! directories with BatchReadBlobs: two round trips, one after the other, per action. buck2 cannot ask about an action
//! before it has its dependencies' results, so along the dependency chain the round trips add up: 40 hits in a row on a
//! verify's critical path took 21 of its 32 s at 160 ms between question and answer. re-storage has calls only the
//! relay makes (projects/monorepo/crates/be-tool-re-storage/proto/relay.proto) that save those round trips:
//!
//! - Preload streams the current results clients were given within the server's window, each with its Trees. The
//!   relay asks for it as buck2 first calls, which is before buck2 asks about any action, and again once what it holds
//!   is older than `RESULTS_FOR`. A GetActionResult for a preloaded action is answered here, and the BatchReadBlobs that
//!   follows from the Trees that came with it.
//! - Relay/GetActionResult answers GetActionResult with the Trees, for an action that was not preloaded: one round trip
//!   per hit instead of two.
//!
//! An action result's key is the hash of the action, so a preloaded answer is the one the server would give; what
//! could make it wrong is an output the server dropped since. The server counts every output it sends as used when it
//! sends it, and keeps what was used within its window (90 minutes, re-storage's --window-minutes), so a result is
//! answered from here for at most `RESULTS_FOR`: buck2 then takes its outputs to be held for its cas_ttl_secs (an hour,
//! .buckconfig), and the two together stay inside the window. And when the server says a blob is missing, every result
//! naming it is forgotten with it (`forget_naming`). A miss is never kept: the server is asked every time. A server
//! without these calls answers UNIMPLEMENTED, and the relay makes the standard ones.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bytes::Bytes;
use http::{HeaderMap, HeaderValue};
use tokio::sync::watch;

use super::body::{MessageReader, RequestBody};
use super::cas::{BATCH_READ_PATH, CasCache, Unary};
use super::grpc::*;
use super::upstream::{UpResponse, Upstream};

pub const GET_RESULT_PATH: &str = "/build.bazel.remote.execution.v2.ActionCache/GetActionResult";
pub const RELAY_RESULT_PATH: &str = "/be3.relay.v1.Relay/GetActionResult";
pub const PRELOAD_PATH: &str = "/be3.relay.v1.Relay/Preload";
/// How long a result the server sent is answered from here without asking it again: with buck2's cas_ttl_secs after
/// it, inside re-storage's window.
pub const RESULTS_FOR: Duration = Duration::from_secs(20 * 60);
/// The most bytes of results and blobs held at once; past it, what the server sends is not kept.
const HELD_BYTES: usize = 512 << 20;

struct HeldResult {
    /// The ActionResult as the server sent it.
    result: Bytes,
    /// The blobs it names itself: output files, Trees, stdout and stderr.
    outputs: Vec<BlobKey>,
    until: Instant,
}

#[derive(Default)]
struct Held {
    results: HashMap<BlobKey, HeldResult>,
    blobs: HashMap<BlobKey, Bytes>,
    bytes: usize,
    /// When the last preload started; `None` while none has, or the last failed before buck2 gave the relay its
    /// Authorization header, which a call then brings.
    preloaded: Option<Instant>,
    /// The last preload failed when the relay had no Authorization header to send.
    unauthorized: bool,
    /// True once the preload under way ends; `None` while none is under way.
    loading: Option<watch::Receiver<bool>>,
}

/// How a call was answered here, for the log's timings.
pub const HERE: &str = "here";
pub const IN_PART: &str = "in part";
pub const RELAY_CALL: &str = "relay call";

pub struct ActionResults {
    cas: Arc<CasCache>,
    held: Mutex<Held>,
    /// Set once the server answers a relay call UNIMPLEMENTED: it is an older one.
    unsupported: AtomicBool,
}

impl ActionResults {
    pub fn new(cas: Arc<CasCache>) -> Arc<Self> {
        Arc::new(Self {
            cas,
            held: Mutex::new(Held::default()),
            unsupported: AtomicBool::new(false),
        })
    }

    fn now(&self) -> Instant {
        self.cas.clock.now()
    }

    /// A result held and not yet past its time.
    pub fn result(&self, action: &str) -> Option<Bytes> {
        let held = self.held.lock().unwrap();
        let result = held.results.get(action)?;
        (self.now() <= result.until).then(|| result.result.clone())
    }

    /// Keeps what the server sent, each a ResultWithBlobs: the action's digest (1), its ActionResult (2) and blobs
    /// (3), each a digest (1) and its data (2). Returns the ActionResults, in order.
    pub fn keep(&self, sent: &[&[u8]]) -> Result<Vec<Bytes>, String> {
        let until = self.now() + RESULTS_FOR;
        let mut results = Vec::with_capacity(sent.len());
        let mut outputs = Vec::new();
        let kept = (|| {
            let mut held = self.held.lock().unwrap();
            for message in sent {
                let action = parse_digest(first_bytes_field(message, 1)?)?;
                let result = Bytes::copy_from_slice(first_bytes_field(message, 2)?);
                let named = result_outputs(&result)?;
                results.push(result.clone());
                outputs.extend(named.iter().cloned());
                let (_, blobs) = split_repeated(message, 3)?;
                if held.bytes + result.len() > HELD_BYTES {
                    continue;
                }
                if let Some(old) = held.results.remove(&action) {
                    held.bytes -= old.result.len();
                }
                held.bytes += result.len();
                held.results.insert(
                    action,
                    HeldResult {
                        result,
                        outputs: named,
                        until,
                    },
                );
                for blob in blobs {
                    let key = parse_digest(first_bytes_field(blob, 1)?)?;
                    let data = first_bytes_field(blob, 2).unwrap_or_default();
                    if held.blobs.contains_key(&key) || held.bytes + data.len() > HELD_BYTES {
                        continue;
                    }
                    held.bytes += data.len();
                    held.blobs.insert(key, Bytes::copy_from_slice(data));
                }
            }
            Ok::<_, String>(())
        })();
        // The server sent them as held, and counts them used.
        self.cas.mark_present(&outputs);
        kept.map(|()| results)
    }

    /// Answers a call from what the server sent ahead, or with a relay call in its place, and says how; `None` for a
    /// call that is the relay's to make.
    pub async fn handle(
        &self,
        upstream: &Arc<dyn Upstream>,
        path: &str,
        headers: &HeaderMap,
        body: &Bytes,
    ) -> Option<(Unary, &'static str)> {
        if path != GET_RESULT_PATH && path != BATCH_READ_PATH {
            return None;
        }
        let messages = split_messages(body).ok()??;
        if messages.len() != 1 {
            return None;
        }
        if path == BATCH_READ_PATH {
            return self.batch_read(upstream, headers, messages[0]).await;
        }
        let action = parse_digest(first_bytes_field(messages[0], 2).ok()?).ok()?;
        if let Some(result) = self.result(&action) {
            return Some((Unary::Answer(result), HERE));
        }
        // While a preload streams in, what buck2 asks about first is likely on its way: waiting for it costs less
        // than asking the server about each, all at once. It takes a few seconds, and the relay starts it before buck2
        // asks about any action.
        let loading = self.held.lock().unwrap().loading.clone();
        if let Some(mut loading) = loading {
            let _ = loading.wait_for(|done| *done).await;
            if let Some(result) = self.result(&action) {
                return Some((Unary::Answer(result), HERE));
            }
        }
        if self.unsupported.load(Ordering::SeqCst) {
            return None;
        }
        let mut accept = headers.clone();
        accept.insert("grpc-accept-encoding", HeaderValue::from_static("gzip"));
        let reply = super::forward::unary(
            upstream,
            RELAY_RESULT_PATH,
            &accept,
            RequestBody::Held(body.clone()),
            true,
        )
        .await;
        match reply {
            Unary::Status { code, .. } if code == CODE_UNIMPLEMENTED => {
                self.unsupported.store(true, Ordering::SeqCst);
                (self.cas.log)("the server has no relay calls: making the standard ones");
                None
            }
            Unary::Answer(answer) => match self.keep(&[&answer]) {
                Ok(results) if results.len() == 1 => Some((
                    Unary::Answer(results.into_iter().next().unwrap()),
                    RELAY_CALL,
                )),
                other => Some((
                    Unary::Status {
                        code: CODE_INTERNAL,
                        message: format!("re-relay: the server's answer: {:?}", other.err()),
                    },
                    RELAY_CALL,
                )),
            },
            failed => Some((failed, RELAY_CALL)),
        }
    }

    /// Answers a BatchReadBlobs: instance name (1), digests (2), acceptable compressors (3), digest function (4). The
    /// blobs held are answered from here and the rest asked of the server, all in one answer: responses (1), each a
    /// digest (1), its data (2), a status (3) and a compressor (4), left out as identity.
    async fn batch_read(
        &self,
        upstream: &Arc<dyn Upstream>,
        headers: &HeaderMap,
        request: &[u8],
    ) -> Option<(Unary, &'static str)> {
        let (rest, digests) = split_repeated(request, 2).ok()?;
        let mut answer = Vec::new();
        let mut missing = Vec::new();
        let mut asked = 0;
        {
            let held = self.held.lock().unwrap();
            for digest in &digests {
                let key = parse_digest(digest).ok()?;
                let Some(data) = held.blobs.get(&key) else {
                    append_bytes_field(&mut missing, 2, digest);
                    asked += 1;
                    continue;
                };
                let mut response = Vec::new();
                append_bytes_field(&mut response, 1, digest);
                append_bytes_field(&mut response, 2, data);
                // OK.
                append_bytes_field(&mut response, 3, &[]);
                append_bytes_field(&mut answer, 1, &response);
            }
        }
        if asked == digests.len() {
            // None held: the relay makes the call as it is.
            return None;
        }
        if asked == 0 {
            return Some((Unary::Answer(answer.into()), HERE));
        }
        let mut request = rest;
        request.extend_from_slice(&missing);
        let reply = super::forward::unary(
            upstream,
            BATCH_READ_PATH,
            headers,
            RequestBody::Held(frame(&request)),
            false,
        )
        .await;
        let Unary::Answer(reply) = reply else {
            return Some((reply, IN_PART));
        };
        // Its NOT_FOUNDs are word that a blob is gone, as when the relay passes the call on.
        if let Some(mut watch) = self.cas.watch(BATCH_READ_PATH, &frame(&request)) {
            watch.message(&frame(&reply));
        }
        answer.extend_from_slice(&reply);
        Some((Unary::Answer(answer.into()), IN_PART))
    }

    /// Forgets the results naming any of these blobs, which the server said it lacks; with none named, every result.
    pub fn forget_naming(&self, keys: &[BlobKey]) {
        let mut held = self.held.lock().unwrap();
        if keys.is_empty() {
            held.results.clear();
            held.blobs.clear();
            held.bytes = 0;
            return;
        }
        let lost: HashSet<&BlobKey> = keys.iter().collect();
        for key in keys {
            if let Some(data) = held.blobs.remove(key) {
                held.bytes -= data.len();
            }
        }
        let gone: Vec<BlobKey> = held
            .results
            .iter()
            .filter(|(_, result)| result.outputs.iter().any(|output| lost.contains(output)))
            .map(|(action, _)| action.clone())
            .collect();
        for action in gone {
            if let Some(result) = held.results.remove(&action) {
                held.bytes -= result.result.len();
            }
        }
    }

    /// Starts a preload in the background unless one started within `RESULTS_FOR`, or the server has no relay calls.
    /// A preload that failed is tried again after `RESULTS_FOR`, or as soon as the relay has an Authorization header if
    /// it had none: buck2 brings one with its first call.
    pub fn maybe_preload(
        self: &Arc<Self>,
        upstream: &Arc<dyn Upstream>,
        headers: HeaderMap,
        authorized: bool,
    ) {
        if self.unsupported.load(Ordering::SeqCst) {
            return;
        }
        let now = self.now();
        let done = {
            let mut held = self.held.lock().unwrap();
            let again = held.unauthorized && authorized;
            if !again
                && held
                    .preloaded
                    .is_some_and(|preloaded| now.duration_since(preloaded) < RESULTS_FOR)
            {
                return;
            }
            held.preloaded = Some(now);
            held.unauthorized = false;
            let (done, loading) = watch::channel(false);
            held.loading = Some(loading);
            done
        };
        let this = Arc::clone(self);
        let upstream = Arc::clone(upstream);
        tokio::spawn(async move {
            let (count, size, error) = this.preload(&upstream, headers).await;
            this.held.lock().unwrap().loading = None;
            let _ = done.send(true);
            let took = this.now().duration_since(now);
            let took = format!("{:.3}s", took.as_secs_f64());
            match error {
                None => (this.cas.log)(&format!(
                    "preloaded {count} action results ({size} bytes compressed) in {took}"
                )),
                Some(error) => {
                    (this.cas.log)(&format!(
                        "preloaded {count} action results ({size} bytes compressed) in {took}, then: {error}"
                    ));
                    if !authorized {
                        this.held.lock().unwrap().unauthorized = true;
                    }
                }
            }
        });
    }

    /// Asks for the server's results, and keeps them as they come: how many, their size, and why it stopped early.
    pub async fn preload(
        &self,
        upstream: &Arc<dyn Upstream>,
        mut headers: HeaderMap,
    ) -> (usize, usize, Option<String>) {
        headers.insert("grpc-accept-encoding", HeaderValue::from_static("gzip"));
        // PreloadRequest: max_bytes (1), the most this keeps.
        let mut request = Vec::new();
        append_varint_field(&mut request, 1, HELD_BYTES as u64);
        let call = super::upstream::UpRequest {
            path: PRELOAD_PATH.to_owned(),
            headers,
            body: RequestBody::Held(frame(&request)),
        };
        let answer = tokio::time::timeout(Duration::from_secs(600), async {
            let response = super::upstream::call(upstream, &call).await?;
            self.read_preload(response).await
        })
        .await;
        match answer {
            Ok(Ok((count, size, error))) => (count, size, error),
            Ok(Err(error)) => (0, 0, Some(error)),
            Err(_) => (0, 0, Some("it took more than ten minutes".to_owned())),
        }
    }

    async fn read_preload(
        &self,
        response: UpResponse,
    ) -> Result<(usize, usize, Option<String>), String> {
        if let Some(status) = grpc_status(&response.headers) {
            if status == CODE_UNIMPLEMENTED {
                self.unsupported.store(true, Ordering::SeqCst);
            }
            return Err(format!(
                "the server answered {status}: {}",
                grpc_message(&response.headers)
            ));
        }
        let mut reader = MessageReader::new(response.body);
        let (mut count, mut size) = (0, 0);
        loop {
            let framed = match reader.message().await {
                Ok(Some(framed)) => framed,
                Ok(None) => break,
                Err(error) => return Ok((count, size, Some(error))),
            };
            let message = match decompress(&framed) {
                Ok(message) => message,
                Err(error) => return Ok((count, size, Some(error))),
            };
            // PreloadResponse: results (1).
            let sent = match split_repeated(&message, 1) {
                Ok((_, sent)) => sent,
                Err(error) => return Ok((count, size, Some(error))),
            };
            if let Err(error) = self.keep(&sent) {
                return Ok((count, size, Some(error)));
            }
            count += sent.len();
            size += framed.len();
        }
        if let Some(trailers) = &reader.trailers
            && let Some(status) = grpc_status(trailers)
            && status != 0
        {
            return Ok((
                count,
                size,
                Some(format!(
                    "the server answered {status}: {}",
                    grpc_message(trailers)
                )),
            ));
        }
        Ok((count, size, None))
    }
}

pub fn grpc_status(headers: &HeaderMap) -> Option<u32> {
    headers
        .get("grpc-status")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse().ok())
}

pub fn grpc_message(headers: &HeaderMap) -> String {
    headers
        .get("grpc-message")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned()
}

/// The blobs an ActionResult names itself: output files (2, each with a digest 2), output directories' Trees (3, each
/// with a tree digest 3), and its stdout (6) and stderr (8).
fn result_outputs(result: &[u8]) -> Result<Vec<BlobKey>, String> {
    let mut keys = Vec::new();
    for field in fields(result)? {
        let digest = match field.number {
            2 => first_bytes_field(field.value, 2).ok(),
            3 => first_bytes_field(field.value, 3).ok(),
            6 | 8 => Some(field.value),
            _ => None,
        };
        if let Some(digest) = digest {
            keys.push(parse_digest(digest)?);
        }
    }
    Ok(keys)
}
