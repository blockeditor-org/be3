//! Helpers the relay's tests share: protobuf messages built by hand, a fake server, and calls through the relay.

use std::collections::HashSet;
use std::io::Write as _;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bytes::Bytes;
use http::{HeaderMap, HeaderName, HeaderValue};
use http_body_util::BodyExt as _;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;
use tokio::sync::mpsc;

use super::body::{RelayBody, read_body};
use super::cas::*;
use super::forward::Relay;
use super::grpc::*;
use super::results::*;
use super::upstream::{BoxFuture, Outer, UpRequest, UpResponse, Upstream};
use crate::relay::upstream::proxy_for;

mod a_blob_the_server_lacks_is_not_remembered_as_held;
mod a_call_buck2_cancels_lets_go_of_the_server;
mod a_claim_nobody_starts_uploading_is_taken_over_soon;
mod a_large_upload_is_not_held_in_memory;
mod a_lookup_waits_for_a_preload_under_way;
mod a_pending_upload_is_waited_for_only_until_its_deadline;
mod a_preloaded_result_and_its_blobs_are_answered_without_the_server;
mod a_read_ending_not_found_in_its_trailers_forgets_it;
mod a_read_of_a_blob_the_server_lacks_forgets_it;
mod a_replaced_relay_finishes_its_calls;
mod a_result_is_forgotten_with_a_blob_it_names;
mod a_result_not_preloaded_comes_with_its_blobs_in_one_call;
mod a_server_with_no_room_for_a_tunnel_is_asked_once;
mod a_server_without_relay_calls_is_asked_the_standard_ones;
mod a_targeted_forget_is_not_followed_by_forgetting_all;
mod a_tunnel_that_ends_gives_up_its_connections;
mod a_tunnel_that_failed_is_closed_at_the_server;
mod a_waiter_asks_itself_when_the_upload_fails;
mod an_execute_refused_for_a_missing_action_forgets_it;
mod an_execute_refused_without_naming_blobs_forgets_all;
mod an_operation_that_found_an_input_missing_forgets_it;
mod an_upload_buck2_gives_up_is_nobody_s;
mod an_upload_under_way_is_waited_for_past_the_start_deadline;
mod another_environment_is_another_version;
mod calls_that_wait_for_one_tunnel_share_its_failure;
mod concurrent_callers_upload_a_shared_blob_once;
mod find_missing_answers_from_what_the_server_said_it_has;
mod forgetting_logs_with_nothing_locked;
mod handle_answers_find_missing_blobs_over_grpc;
mod no_proxy_names_hosts_subdomains_and_ports;
mod only_a_replaced_relay_stops;
mod only_copies_no_relay_runs_from_are_deleted;
mod only_whole_uploads_are_remembered;
mod other_failures_forget_nothing;
mod rfc3339_names_the_time_in_utc;
mod the_environments_proxy_is_read_as_go_reads_it;
mod the_server_is_reached_by_tls_through_a_proxy;
mod unreadable_details_forget_all;
mod uploads_are_read_from_their_requests_and_answers;
mod what_the_server_has_is_forgotten_after_a_while;

pub fn digest(hash: &str, size: u64) -> Vec<u8> {
    let mut digest = Vec::new();
    append_bytes_field(&mut digest, 1, hash.as_bytes());
    append_varint_field(&mut digest, 2, size);
    digest
}

pub fn bytes_field(mut message: Vec<u8>, number: u32, value: &[u8]) -> Vec<u8> {
    append_bytes_field(&mut message, number, value);
    message
}

pub fn varint(mut message: Vec<u8>, number: u32, value: u64) -> Vec<u8> {
    append_varint_field(&mut message, number, value);
    message
}

pub fn find_missing_request(digests: &[Vec<u8>]) -> Vec<u8> {
    let mut request = bytes_field(Vec::new(), 1, b"main");
    for digest in digests {
        append_bytes_field(&mut request, 2, digest);
    }
    // digest_function SHA256
    varint(request, 4, 1)
}

/// The digests a message's repeated field `number` holds, as keys, sorted.
pub fn keys_of(message: &[u8], number: u32) -> Vec<String> {
    let (_, digests) = split_repeated(message, number).unwrap();
    let mut keys: Vec<String> = digests
        .into_iter()
        .map(|digest| parse_digest(digest).unwrap())
        .collect();
    keys.sort();
    keys
}

pub fn digests_of(keys: &[&str]) -> Vec<Vec<u8>> {
    keys.iter()
        .map(|key| {
            let (hash, size) = key.split_once('/').unwrap();
            digest(hash, size.parse().unwrap())
        })
        .collect()
}

/// A fake server for FindMissingBlobs: it holds `held`, answers with the rest (missing_blob_digests, field 2), and
/// records every key it was asked about.
#[derive(Default)]
pub struct FakeCas {
    pub held: HashSet<String>,
    pub asked: Mutex<Vec<String>>,
}

impl FakeCas {
    pub fn holding(keys: &[&str]) -> Arc<Self> {
        Arc::new(Self {
            held: keys.iter().map(|key| (*key).to_owned()).collect(),
            asked: Mutex::default(),
        })
    }

    pub fn answer(&self, request: &[u8]) -> Vec<u8> {
        let mut answer = Vec::new();
        let (_, digests) = split_repeated(request, 2).unwrap();
        for digest in digests {
            let key = parse_digest(digest).unwrap();
            if !self.held.contains(&key) {
                append_bytes_field(&mut answer, 2, digest);
            }
            self.asked.lock().unwrap().push(key);
        }
        answer
    }

    pub fn asked(&self) -> Vec<String> {
        let mut asked = self.asked.lock().unwrap().clone();
        asked.sort();
        asked
    }
}

/// A cache whose log is kept, with the server taken to hold `keys`.
pub fn cache_holding(keys: &[&str]) -> (Arc<CasCache>, Arc<Mutex<Vec<String>>>) {
    let mut cache = CasCache::new(Arc::default());
    let log = Arc::new(Mutex::new(Vec::new()));
    let lines = Arc::clone(&log);
    Arc::get_mut(&mut cache).unwrap().log =
        Box::new(move |line| lines.lock().unwrap().push(line.to_owned()));
    let keys: Vec<String> = keys.iter().map(|key| (*key).to_owned()).collect();
    cache.mark_present(&keys);
    (cache, log)
}

/// After whatever came first, a FindMissingBlobs about every one of `keys`: what reached the server, sorted.
pub async fn asked_after(cache: &CasCache, keys: &[&str]) -> Vec<String> {
    let server = FakeCas::holding(&[]);
    cache
        .find_missing(&find_missing_request(&digests_of(keys)), |request| {
            let answer = server.answer(&request);
            async move { Ok(answer) }
        })
        .await
        .unwrap();
    server.asked()
}

/// What a fake server answers a call: its headers, its messages, and its trailers, if any.
pub struct Reply {
    pub headers: Vec<(&'static str, String)>,
    pub messages: Vec<Bytes>,
    pub trailers: Option<Vec<(&'static str, String)>>,
}

impl Reply {
    /// Status `code` alone, in the headers.
    pub fn status(code: u32) -> Self {
        Self::status_with(code, &[])
    }

    pub fn status_with(code: u32, more: &[(&'static str, &str)]) -> Self {
        let mut headers = vec![("grpc-status", code.to_string())];
        headers.extend(
            more.iter()
                .map(|(name, value)| (*name, (*value).to_owned())),
        );
        Self {
            headers,
            messages: Vec::new(),
            trailers: None,
        }
    }

    /// `messages`, each framed, then status `code` and `more` in the trailers.
    pub fn messages(messages: &[&[u8]], code: u32, more: &[(&'static str, &str)]) -> Self {
        let mut trailers = vec![("grpc-status", code.to_string())];
        trailers.extend(
            more.iter()
                .map(|(name, value)| (*name, (*value).to_owned())),
        );
        Self {
            headers: Vec::new(),
            messages: messages.iter().map(|message| frame(message)).collect(),
            trailers: Some(trailers),
        }
    }

    /// One message, framed as it is given (compressed, say), then OK.
    pub fn framed(framed: Vec<u8>) -> Self {
        Self {
            headers: Vec::new(),
            messages: vec![framed.into()],
            trailers: Some(vec![("grpc-status", "0".to_owned())]),
        }
    }

    fn response(self) -> UpResponse {
        let mut headers = header_map(&self.headers);
        headers.insert(
            http::header::CONTENT_TYPE,
            HeaderValue::from_static("application/grpc"),
        );
        let data: Vec<u8> = self
            .messages
            .iter()
            .flat_map(|message| message.to_vec())
            .collect();
        let body = match self.trailers {
            Some(trailers) => RelayBody::with_trailers(data.into(), header_map(&trailers)),
            None => RelayBody::data(data.into()),
        };
        UpResponse {
            headers,
            body: read_body(body),
        }
    }
}

fn header_map(pairs: &[(&'static str, String)]) -> HeaderMap {
    let mut map = HeaderMap::new();
    for (name, value) in pairs {
        map.insert(
            HeaderName::from_static(name),
            HeaderValue::from_str(value).unwrap(),
        );
    }
    map
}

type Answering = dyn Fn(&str, &[u8]) -> BoxFuture<Reply> + Send + Sync;

/// A fake server: answers each call by its path and body, and records the paths it was called on.
pub struct FakeServer {
    answer: Box<Answering>,
    pub called: Mutex<Vec<String>>,
}

impl FakeServer {
    pub fn new(answer: impl Fn(&str, &[u8]) -> Reply + Send + Sync + 'static) -> Arc<Self> {
        Self::waiting(move |path, body| {
            let reply = answer(path, body);
            Box::pin(async move { reply })
        })
    }

    /// A server whose answers take as long as the future each returns.
    pub fn waiting(
        answer: impl Fn(&str, &[u8]) -> BoxFuture<Reply> + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            answer: Box::new(answer),
            called: Mutex::default(),
        })
    }

    pub fn calls(&self) -> Vec<String> {
        self.called.lock().unwrap().clone()
    }
}

impl Upstream for FakeServer {
    fn send(self: Arc<Self>, request: UpRequest) -> BoxFuture<Result<UpResponse, String>> {
        self.called.lock().unwrap().push(request.path.clone());
        Box::pin(async move {
            let body = request.body.stream().collect().await;
            let body = body.map_err(|error| error.to_string())?.to_bytes();
            Ok((self.answer)(&request.path, &body).await.response())
        })
    }
}

/// What the relay answered buck2: its headers, its messages' bytes, and its trailers.
pub struct Answered {
    pub headers: HeaderMap,
    pub body: Bytes,
    pub trailers: HeaderMap,
}

impl Answered {
    /// The status in the headers, else the trailers.
    pub fn status(&self) -> Option<String> {
        self.headers
            .get("grpc-status")
            .or_else(|| self.trailers.get("grpc-status"))
            .map(|value| value.to_str().unwrap().to_owned())
    }

    /// The one message of a unary answer, which must be OK.
    pub fn message(&self) -> Vec<u8> {
        assert_eq!(
            self.status().as_deref(),
            Some("0"),
            "answered {:?}",
            self.headers
        );
        let messages = split_messages(&self.body).unwrap().unwrap();
        assert_eq!(messages.len(), 1);
        messages[0].to_vec()
    }
}

pub async fn through(
    server: &Arc<FakeServer>,
    cache: &Arc<CasCache>,
    results: &Arc<ActionResults>,
    path: &str,
    body: &[u8],
) -> Answered {
    let upstream: Arc<dyn Upstream> = server.clone();
    let relay = Relay {
        upstream,
        cas: Arc::clone(cache),
        results: Arc::clone(results),
    };
    let (answer, _) = relay
        .relay(
            path,
            &HeaderMap::new(),
            read_body(RelayBody::data(Bytes::copy_from_slice(body))),
        )
        .await;
    let (parts, body) = answer.into_parts();
    let collected = body.collect().await.unwrap();
    let trailers = collected.trailers().cloned().unwrap_or_default();
    Answered {
        headers: parts.headers,
        body: collected.to_bytes(),
        trailers,
    }
}

/// A call through a relay of its own, with no results kept.
pub async fn through_cache(
    cache: &Arc<CasCache>,
    path: &str,
    body: &[u8],
    reply: impl Fn() -> Reply + Send + Sync + 'static,
) -> Answered {
    let server = FakeServer::new(move |_, _| reply());
    through(
        &server,
        cache,
        &ActionResults::new(Arc::clone(cache)),
        path,
        body,
    )
    .await
}

/// A google.rpc.Status of FAILED_PRECONDITION whose PreconditionFailure names these blobs MISSING, as Buildbarn's
/// worker sends.
pub fn missing_status(keys: &[&str]) -> Vec<u8> {
    let mut failure = Vec::new();
    for key in keys {
        let violation = bytes_field(
            bytes_field(Vec::new(), 1, b"MISSING"),
            2,
            format!("blobs/{key}").as_bytes(),
        );
        append_bytes_field(&mut failure, 1, &violation);
    }
    let detail = bytes_field(
        bytes_field(
            Vec::new(),
            1,
            b"type.googleapis.com/google.rpc.PreconditionFailure",
        ),
        2,
        &failure,
    );
    let mut status = varint(Vec::new(), 1, u64::from(CODE_FAILED_PRECONDITION));
    append_bytes_field(
        &mut status,
        2,
        b"Action is missing from CAS; client should re-upload it and retry",
    );
    if !keys.is_empty() {
        append_bytes_field(&mut status, 3, &detail);
    }
    status
}

pub fn execute_request(action: &[u8]) -> Bytes {
    frame(&bytes_field(bytes_field(Vec::new(), 1, b"main"), 6, action))
}

pub fn base64(bytes: &[u8]) -> String {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD_NO_PAD.encode(bytes)
}

/// An ActionResult with one output directory whose Tree is `tree`, and `stderr` as its stderr.
pub fn action_result(tree: &[u8], stderr: &[u8]) -> Vec<u8> {
    let directory = bytes_field(bytes_field(Vec::new(), 1, b"out"), 3, tree);
    bytes_field(bytes_field(Vec::new(), 3, &directory), 8, stderr)
}

pub fn blob_message(digest: &[u8], data: &str) -> Vec<u8> {
    bytes_field(bytes_field(Vec::new(), 1, digest), 2, data.as_bytes())
}

/// A ResultWithBlobs: the action's digest, its result, and blobs.
pub fn result_with_blobs(action: &[u8], result: &[u8], blobs: &[Vec<u8>]) -> Vec<u8> {
    let mut message = bytes_field(bytes_field(Vec::new(), 1, action), 2, result);
    for blob in blobs {
        append_bytes_field(&mut message, 3, blob);
    }
    message
}

pub fn get_result_request(action: &[u8]) -> Bytes {
    frame(&bytes_field(bytes_field(Vec::new(), 1, b"main"), 2, action))
}

pub fn batch_read_request(digests: &[Vec<u8>]) -> Bytes {
    let mut request = bytes_field(Vec::new(), 1, b"main");
    for digest in digests {
        append_bytes_field(&mut request, 2, digest);
    }
    frame(&request)
}

/// A gRPC message compressed with gzip, framed with its flag set.
pub fn gzipped(message: &[u8]) -> Vec<u8> {
    let mut writer = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    writer.write_all(message).unwrap();
    let zipped = writer.finish().unwrap();
    let mut out = vec![1];
    out.extend_from_slice(&(zipped.len() as u32).to_be_bytes());
    out.extend_from_slice(&zipped);
    out
}

/// The blobs a BatchReadBlobsResponse answers, by key.
pub fn blobs_read(response: &[u8]) -> std::collections::HashMap<String, String> {
    let (_, responses) = split_repeated(response, 1).unwrap();
    responses
        .into_iter()
        .map(|entry| {
            let key = parse_digest(first_bytes_field(entry, 1).unwrap()).unwrap();
            let data = String::from_utf8_lossy(first_bytes_field(entry, 2).unwrap_or_default())
                .into_owned();
            (key, data)
        })
        .collect()
}

pub fn keys(keys: &[&str]) -> Vec<String> {
    keys.iter().map(|key| (*key).to_owned()).collect()
}

const SERVER: &str = "nl.example.com:443";

/// What a fake server's end of the tunnel is asked.
pub struct Front {
    pub saying: mpsc::UnboundedReceiver<String>,
    said: Vec<String>,
}

impl Front {
    /// Waits until it has been asked for `path`, or `path` "ended": its connection went before it was answered.
    pub async fn said(&mut self, path: &str) {
        while !self.said.iter().any(|said| said == path) {
            let next = tokio::time::timeout(Duration::from_secs(10), self.saying.recv()).await;
            let next = next.unwrap_or_else(|_| panic!("{path} was not said, only {:?}", self.said));
            self.said.push(next.unwrap());
        }
    }
}

/// A server, by plain HTTP, that answers each path with a status, or never.
pub async fn front(answer: fn(&str) -> Option<&'static str>) -> (Arc<Outer>, Front) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let outer = Outer::plain(&listener.local_addr().unwrap().to_string());
    let (said, saying) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        while let Ok((mut connection, _)) = listener.accept().await {
            let said = said.clone();
            tokio::spawn(async move {
                let mut head = Vec::new();
                while let Ok(byte) = connection.read_u8().await {
                    head.push(byte);
                    if !head.ends_with(b"\r\n\r\n") {
                        continue;
                    }
                    let asked = String::from_utf8_lossy(&head).into_owned();
                    head.clear();
                    let path = asked.split([' ', '?']).nth(1).unwrap();
                    let _ = said.send(path.to_owned());
                    let Some(status) = answer(path) else {
                        while connection.read(&mut [0; 1024]).await.is_ok_and(|n| n > 0) {}
                        let _ = said.send(format!("{path} ended"));
                        return;
                    };
                    let answer = format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\n\r\n");
                    let _ = connection.write_all(answer.as_bytes()).await;
                }
            });
        }
    });
    let front = Front {
        saying,
        said: Vec::new(),
    };
    (outer, front)
}
