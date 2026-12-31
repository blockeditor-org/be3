//! An app's `network` interface: its fetches and the links it opens.
//!
//! A fetch is the app's `fetch` resource. The host sends its request with `http::send`, which
//! reads the whole answer: the head then answers `response`, and the body waits here in chunks
//! until the app's `body` stream has credit for each.

use std::collections::VecDeque;
use std::pin::pin;

use be_lib_stable_hash::HashMap;
use be_sdk_api::EditorInstanceId;
use be_sdk_api::Failure;
use be_sdk_api::network::ResponseHead;
use be_sdk_api::network::embed::Call;
use be_sdk_api::ops::Carried;
use be_sdk_api::ops::OpError;
use be_sdk_api::ops::OpId;
use be_sdk_api::ops::Outcome;
use be_sdk_api::ops::Reply;
use futures_util::future::{Either, select};
use tokio::sync::oneshot;

use super::{Serving, ServingHost, http};

type BodyItem = Result<Vec<u8>, Failure>;

/// The most bytes one body chunk carries.
const CHUNK_BYTES: usize = 64 * 1024;

/// What a fetch's request posts: its fetch's resource, the epoch it was sent in, and what was
/// answered.
pub struct Arrived {
    epoch: u64,
    fetch: OpId,
    answered: Result<(ResponseHead, Vec<u8>), Failure>,
}

#[derive(Default)]
pub struct Fetches {
    held: HashMap<OpId, Fetching>,
}

struct Fetching {
    instance: EditorInstanceId,
    /// Its request on its way, which dropping cancels.
    _sending: Option<oneshot::Sender<()>>,
    /// The head once it arrived, or why none did.
    head: Option<Result<ResponseHead, Failure>>,
    asked: Option<Reply<Result<ResponseHead, Failure>>>,
    /// The `body` stream, once the app asked for it.
    body: Option<OpId>,
    /// Encoded body items not yet yielded.
    items: VecDeque<Carried>,
    /// The body is whole, or failed: once `items` drains, the stream completes.
    ended: bool,
}

impl Fetching {
    fn new(instance: EditorInstanceId) -> Self {
        Self {
            instance,
            _sending: None,
            head: None,
            asked: None,
            body: None,
            items: VecDeque::new(),
            ended: false,
        }
    }

    fn answer_head(&mut self, answers: &mut Vec<(OpId, Outcome)>) {
        if let Some(head) = &self.head
            && let Some(reply) = self.asked.take()
        {
            answers.push(reply.answer(head));
        }
    }

    /// The request failed, or the rest of its body did not arrive: the body ends with why.
    fn fail(&mut self, failure: Failure) {
        if self.ended {
            return;
        }
        let item: BodyItem = Err(failure.clone());
        self.items.push_back(Carried::of::<BodyItem>(&item));
        self.head.get_or_insert(Err(failure));
        self.ended = true;
    }

    /// Ends whatever the app still waits on, as canceled.
    fn cancel(mut self, answers: &mut Vec<(OpId, Outcome)>) {
        if let Some(reply) = self.asked.take() {
            answers.push((reply.into_op(), Outcome::Err(OpError::Canceled)));
        }
        if let Some(body) = self.body.take() {
            answers.push((body, Outcome::Err(OpError::Canceled)));
        }
    }
}

impl Serving {
    pub fn network(&mut self, host: &impl ServingHost, instance: EditorInstanceId, call: Call) {
        if !self.blocks.contains_key(&instance) {
            let refused = call.refuse(OpError::Canceled);
            self.services.answers.push(refused);
            return;
        }
        // What a read of the network answers says nothing of a block.
        let reads = |method: &str| {
            ["GET", "HEAD"]
                .iter()
                .any(|read| method.eq_ignore_ascii_case(read))
        };
        match &call {
            Call::FetchNew { request, .. } if reads(&request.method) => {}
            Call::FetchResponse { .. } | Call::FetchBody { .. } => {}
            Call::FetchNew { .. } | Call::OpenUrl { .. } => self.given_other(instance),
        }
        match call {
            Call::OpenUrl { reply, .. }
                if self.previewing(instance) || self.hosting(instance).is_some() =>
            {
                self.services
                    .answers
                    .push(reply.answer(&Err(Failure::Denied)));
            }
            Call::FetchNew { resource, request } => {
                let op = resource.op();
                let mut fetching = Fetching::new(instance);
                let refused = self.previewing(instance) && !reads(&request.method);
                if refused {
                    fetching.fail(Failure::Denied);
                    self.fetches.held.insert(op, fetching);
                    return;
                }
                let post = self.mail.fetched.1.clone();
                let epoch = self.epoch;
                let hosts = self.network.clone();
                let (sending, canceled) = oneshot::channel();
                fetching._sending = Some(sending);
                be_host_stack::spawn_request(async move {
                    let answer = pin!(http::send(request, &hosts));
                    if let Either::Left((answered, _)) = select(answer, canceled).await {
                        post.send(Arrived {
                            epoch,
                            fetch: op,
                            answered,
                        });
                    }
                });
                self.fetches.held.insert(op, fetching);
            }
            Call::FetchResponse { this, reply } => {
                let Some(fetching) = self.fetches.held.get_mut(&this.op()) else {
                    self.services
                        .answers
                        .push((reply.into_op(), Outcome::Err(OpError::Canceled)));
                    return;
                };
                if let Some(earlier) = fetching.asked.replace(reply) {
                    self.services
                        .answers
                        .push((earlier.into_op(), Outcome::Err(OpError::Canceled)));
                }
                fetching.answer_head(&mut self.services.answers);
            }
            Call::FetchBody { this, stream } => {
                let Some(fetching) = self.fetches.held.get_mut(&this.op()) else {
                    self.services
                        .answers
                        .push((stream.op(), Outcome::Err(OpError::Canceled)));
                    return;
                };
                if let Some(earlier) = fetching.body.replace(stream.op()) {
                    self.services
                        .answers
                        .push((earlier, Outcome::Err(OpError::Canceled)));
                }
            }
            Call::OpenUrl { reply, url } => {
                let opened = host.open_link(instance, &url).map_err(Failure::Failed);
                self.services.answers.push(reply.answer(&opened));
            }
        }
    }

    /// Yields what each fetch's body stream has credit for (`send` answers whether it had),
    /// and answers the streams whose body is whole.
    pub fn stream_fetches(
        &mut self,
        mut send: impl FnMut(OpId, &Carried) -> bool,
    ) -> Vec<(OpId, Outcome)> {
        let mut finished = Vec::new();
        for fetching in self.fetches.held.values_mut() {
            let Some(body) = fetching.body else {
                continue;
            };
            while let Some(item) = fetching.items.front() {
                if !send(body, item) {
                    break;
                }
                fetching.items.pop_front();
            }
            if fetching.ended && fetching.items.is_empty() {
                fetching.body = None;
                finished.push((body, Outcome::ended()));
            }
        }
        finished
    }

    /// The app dropped a fetch, or gave up on its response or body: the request stops.
    /// Answers whether `op` was one.
    pub(super) fn fetch_ended(&mut self, op: OpId) -> bool {
        let fetch = self.fetches.held.iter().find_map(|(fetch, fetching)| {
            let asked = fetching.asked.as_ref().map(Reply::op);
            (*fetch == op || asked == Some(op) || fetching.body == Some(op)).then_some(*fetch)
        });
        let Some(fetching) = fetch.and_then(|fetch| self.fetches.held.remove(&fetch)) else {
            return false;
        };
        fetching.cancel(&mut self.services.answers);
        true
    }

    pub fn forget_fetches(&mut self, instance: Option<EditorInstanceId>) {
        let ended: Vec<OpId> = self
            .fetches
            .held
            .iter()
            .filter(|(_, fetching)| instance.is_none_or(|instance| fetching.instance == instance))
            .map(|(fetch, _)| *fetch)
            .collect();
        for fetch in ended {
            if let Some(fetching) = self.fetches.held.remove(&fetch) {
                fetching.cancel(&mut self.services.answers);
            }
        }
    }
}

impl Serving {
    pub(super) fn arrived(&mut self, arrived: Arrived) {
        if arrived.epoch != self.epoch {
            return;
        }
        let Some(fetching) = self.fetches.held.get_mut(&arrived.fetch) else {
            return;
        };
        match arrived.answered {
            Ok((head, body)) => {
                fetching.head = Some(Ok(head));
                fetching.items.extend(
                    body.chunks(CHUNK_BYTES)
                        .map(|chunk| Carried::of::<BodyItem>(&Ok(chunk.to_vec()))),
                );
                fetching.ended = true;
            }
            Err(failure) => fetching.fail(failure),
        }
        fetching.answer_head(&mut self.services.answers);
    }
}
