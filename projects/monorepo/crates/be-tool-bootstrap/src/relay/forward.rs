//! Each of buck2's calls: answered here (results.rs, cas.rs), or made to the server and its answer passed on.

use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use http::{HeaderMap, HeaderValue, Response, StatusCode};
use http_body::Frame;
use http_body_util::BodyExt as _;

use super::body::{MessageReader, ReadBody, RelayBody, RequestBody, Spooled};
use super::cas::{CasCache, EXECUTE_PATH, Unary, WAIT_PATH, WRITE_PATH};
use super::grpc::*;
use super::log;
use super::results::{ActionResults, grpc_message, grpc_status};
use super::upstream::{UpRequest, Upstream, call};

/// The proxy also cuts every call five minutes after it starts, while the action an Execute asked for runs on. So
/// when an Execute's answer breaks off, the same Execute is made again: the server joins it to the action already
/// running, or answers from the cache once that has finished, and buck2 reads the rest of the answer on the call it
/// made. Each message in the answer is a whole account of the action, so a repeated one is harmless; only whole
/// messages are passed on, so a cut never leaves half of one.
const RESUMES: u32 = 24;

/// What the relay answers buck2 with.
pub type Answer = Response<RelayBody>;

/// What every call needs: the way to the server and what the relay keeps.
pub struct Relay {
    pub upstream: Arc<dyn Upstream>,
    pub cas: Arc<CasCache>,
    pub results: Arc<ActionResults>,
}

/// A gRPC answer with no messages: its status in the headers.
pub fn grpc_error(code: u32, message: &str) -> Answer {
    let mut response = Response::new(RelayBody::empty());
    let headers = response.headers_mut();
    headers.insert(
        http::header::CONTENT_TYPE,
        HeaderValue::from_static("application/grpc"),
    );
    headers.insert("grpc-status", HeaderValue::from(code));
    if let Ok(message) = HeaderValue::from_str(&encode_message(message)) {
        headers.insert("grpc-message", message);
    }
    response
}

/// A unary call's answer: its message, then status OK in the trailers.
pub fn write_unary(message: &[u8]) -> Answer {
    let mut trailers = HeaderMap::new();
    trailers.insert("grpc-status", HeaderValue::from_static("0"));
    let mut response = Response::new(RelayBody::with_trailers(frame(message), trailers));
    response.headers_mut().insert(
        http::header::CONTENT_TYPE,
        HeaderValue::from_static("application/grpc"),
    );
    response
}

/// A unary call's answer to pass on to buck2.
pub fn answer_unary(unary: Unary) -> Answer {
    match unary {
        Unary::Answer(message) => write_unary(&message),
        Unary::Status { code, message } => grpc_error(code, &message),
        Unary::Failed(failure) => grpc_error(CODE_UNAVAILABLE, &format!("re-relay: {failure}")),
    }
}

/// Makes a unary call: its one answer, unzipped if `compressed` allows it to be, its status, or why there was none.
pub async fn unary(
    upstream: &Arc<dyn Upstream>,
    path: &str,
    headers: &HeaderMap,
    body: RequestBody,
    compressed: bool,
) -> Unary {
    let request = UpRequest {
        path: path.to_owned(),
        headers: headers.clone(),
        body,
    };
    let response = match call(upstream, &request).await {
        Ok(response) => response,
        Err(failure) => return Unary::Failed(failure),
    };
    if let Some(code) = grpc_status(&response.headers) {
        return Unary::Status {
            code,
            message: grpc_message(&response.headers),
        };
    }
    let mut reader = MessageReader::new(response.body);
    let framed = match reader.message().await {
        Ok(Some(framed)) => framed,
        Ok(None) => return Unary::Failed("reading the answer: no message".to_owned()),
        Err(error) => return Unary::Failed(format!("reading the answer: {error}")),
    };
    reader.finish().await;
    let message = if framed[0] == 0 {
        framed.slice(5..)
    } else if compressed {
        match decompress(&framed) {
            Ok(message) => message.into(),
            Err(error) => return Unary::Failed(format!("reading the answer: {error}")),
        }
    } else {
        return Unary::Failed("a compressed answer".to_owned());
    };
    // A proxy that speaks HTTP/1.1 drops trailers; the answer came whole.
    match reader.trailers.as_ref().and_then(grpc_status) {
        Some(code) if code != 0 => Unary::Status {
            code,
            message: reader
                .trailers
                .as_ref()
                .map(grpc_message)
                .unwrap_or_default(),
        },
        _ => Unary::Answer(message),
    }
}

impl Relay {
    /// Makes, or answers, one of buck2's calls, and says how when the relay answered it itself.
    pub async fn relay(
        &self,
        path: &str,
        headers: &HeaderMap,
        body: ReadBody,
    ) -> (Answer, &'static str) {
        let unread = |error: String| {
            log(&format!("{path}: {error}"));
            (
                grpc_error(CODE_UNAVAILABLE, &format!("re-relay: {error}")),
                "",
            )
        };
        if path == WRITE_PATH {
            let upload = match Spooled::read(body).await {
                Ok(upload) => upload,
                Err(error) => return unread(error),
            };
            let request = RequestBody::Spooled(Arc::clone(&upload));
            let send = unary(&self.upstream, path, headers, request, false);
            return (answer_unary(self.cas.write(&upload, send).await), "");
        }
        let body = match body.collect().await {
            Ok(body) => body.to_bytes(),
            Err(error) => return unread(format!("reading the request: {error}")),
        };
        if let Some((answer, how)) = self
            .results
            .handle(&self.upstream, path, headers, &body)
            .await
        {
            return (answer_unary(answer), how);
        }
        let send = |body: Bytes| {
            unary(
                &self.upstream,
                path,
                headers,
                RequestBody::Held(body),
                false,
            )
        };
        if let Some(answer) = self.cas.handle(path, &body, send).await {
            return (answer_unary(answer), "");
        }
        (self.pass_on(path, headers, body).await, "")
    }

    /// Makes the call, and streams the server's answer back as it comes.
    async fn pass_on(&self, path: &str, headers: &HeaderMap, body: Bytes) -> Answer {
        let request = UpRequest {
            path: path.to_owned(),
            headers: headers.clone(),
            body: RequestBody::Held(body.clone()),
        };
        let response = match call(&self.upstream, &request).await {
            Ok(response) => response,
            Err(failure) => return grpc_error(CODE_UNAVAILABLE, &format!("re-relay: {failure}")),
        };
        // The answer may say a blob the cache took the server to hold is missing.
        let mut watch = self.cas.watch(path, &body);
        let mut answer_headers = HeaderMap::new();
        super::upstream::copy_headers(&mut answer_headers, &response.headers);
        if grpc_status(&response.headers).is_some() {
            if let Some(watch) = &mut watch {
                watch.ended(&response.headers);
            }
            let mut answer = Response::new(RelayBody::empty());
            *answer.headers_mut() = answer_headers;
            return answer;
        }
        let (sender, answer_body) = RelayBody::channel(16);
        let mut answer = Response::new(answer_body);
        *answer.status_mut() = StatusCode::OK;
        *answer.headers_mut() = answer_headers;
        let upstream = Arc::clone(&self.upstream);
        let resumable = path == EXECUTE_PATH || path == WAIT_PATH;
        tokio::spawn(async move {
            let mut reader = MessageReader::new(response.body);
            let mut resumed = 0;
            let trailers = loop {
                let message = tokio::select! {
                    message = reader.message() => message,
                    // buck2 stopped listening: letting go of the answer cancels the call to the server.
                    () = sender.closed() => return,
                };
                match message {
                    Ok(Some(message)) => {
                        if let Some(watch) = &mut watch {
                            watch.message(&message);
                        }
                        if sender.send(Frame::data(message)).await.is_err() {
                            return;
                        }
                    }
                    Ok(None) => {
                        let mut trailers = reader.trailers.take().unwrap_or_default();
                        if let Some(watch) = &mut watch {
                            watch.ended(&trailers);
                        }
                        if !trailers.contains_key("grpc-status") {
                            trailers.insert("grpc-status", HeaderValue::from_static("0"));
                        }
                        break trailers;
                    }
                    Err(error) => {
                        if !resumable || resumed == RESUMES {
                            break unavailable(&format!("re-relay: {error}"));
                        }
                        resumed += 1;
                        log(&format!(
                            "{} broke off ({error}), making it again ({resumed} of {RESUMES})",
                            request.path
                        ));
                        let again = tokio::select! {
                            again = call(&upstream, &request) => again,
                            () = sender.closed() => return,
                        };
                        let response = match again {
                            Ok(response) => response,
                            Err(failure) => break unavailable(&format!("re-relay: {failure}")),
                        };
                        if grpc_status(&response.headers).is_some() {
                            if let Some(watch) = &mut watch {
                                watch.ended(&response.headers);
                            }
                            let mut trailers = HeaderMap::new();
                            for key in ["grpc-status", "grpc-message", "grpc-status-details-bin"] {
                                if let Some(value) = response.headers.get(key) {
                                    trailers.insert(key, value.clone());
                                }
                            }
                            break trailers;
                        }
                        reader = MessageReader::new(response.body);
                    }
                }
            };
            let _ = sender.send(Frame::trailers(trailers)).await;
        });
        answer
    }
}

fn unavailable(message: &str) -> HeaderMap {
    let mut trailers = HeaderMap::new();
    trailers.insert("grpc-status", HeaderValue::from(CODE_UNAVAILABLE));
    if let Ok(message) = HeaderValue::from_str(&encode_message(message)) {
        trailers.insert("grpc-message", message);
    }
    trailers
}

/// How long buck2's calls took through the relay, by method, written to re-relay's log every 30 s that any were made:
/// which calls a build makes one after another, and which of them a way to the server makes slow.
#[derive(Default)]
pub struct Timings {
    calls: std::sync::Mutex<std::collections::BTreeMap<String, Vec<Duration>>>,
}

impl Timings {
    /// A call of `path` that took `took`; `how` says how the relay answered it itself, if it did.
    pub fn add(&self, path: &str, how: &str, took: Duration) {
        let mut method = short_path(path).to_owned();
        if !how.is_empty() {
            method.push_str(&format!(" ({how})"));
        }
        let mut calls = self.calls.lock().unwrap();
        let took_all = calls.entry(method).or_default();
        if took_all.len() < 1_000_000 {
            took_all.push(took);
        }
    }

    pub async fn report(self: Arc<Self>) {
        let mut ticks = tokio::time::interval(Duration::from_secs(30));
        ticks.tick().await;
        loop {
            ticks.tick().await;
            let calls = std::mem::take(&mut *self.calls.lock().unwrap());
            for (method, mut took) in calls {
                took.sort();
                let at = |fraction: f64| {
                    let index = ((fraction * took.len() as f64) as usize).min(took.len() - 1);
                    milliseconds(took[index])
                };
                log(&format!(
                    "calls {method}: {}, median {}, 90th {}, max {}",
                    took.len(),
                    at(0.5),
                    at(0.9),
                    milliseconds(took[took.len() - 1])
                ));
            }
        }
    }
}

fn milliseconds(took: Duration) -> String {
    format!("{}ms", took.as_millis())
}
