//! The browser's network as a granted instance's worker reaches it: WebSockets and `fetch`, as
//! natively be-lib-net's `Native` serves the same calls, with what the browser allows a
//! page. A socket's handshake carries none of the headers the instance gives, since a page may
//! add none, and a `ws:` socket from an `https:` page is blocked. Of a request's headers, those
//! the browser sets itself are dropped here (`OWN_HEADERS`); a malformed name or value (a line
//! break in it) fails the request as `invalid`, as does a URL the browser cannot parse; and a
//! forbidden one (`Cookie`, `Origin`, `Sec-` names) the browser drops without saying so. Of a
//! response's headers, only those its server exposes to the page through CORS are read. A request
//! sends the page's cookies for its origin only when it asks to (`cookies`).
//!
//! Every JavaScript object stays on the worker's one thread, in `SOCKETS`; what the instance holds
//! names its socket by id.

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

use be_wasm_capabilities_api::{
    host::Fetching,
    net::{FETCH_TIMEOUT, Failure, Header, Request, Response},
};
use be_wasm_capabilities_host::{Net, Socket, SocketEvent, SocketEvents};
use js_sys::{Array, ArrayBuffer, Reflect, Uint8Array};
use wasm_bindgen::{JsCast, prelude::*};
use wasm_bindgen_futures::JsFuture;

use crate::scope;

/// The headers the browser sets on a request itself, which a page may not: dropped from what an
/// instance asks for, as be-block-client's web transport drops them.
const OWN_HEADERS: [&str; 4] = ["host", "content-length", "connection", "transfer-encoding"];

/// The browser's network, from the worker it serves.
pub(crate) struct Browser;

type Sent = Box<dyn FnOnce(Result<(), String>) + Send>;

thread_local! {
    static SOCKETS: RefCell<Sockets> = RefCell::default();
}

#[derive(Default)]
struct Sockets {
    next: u32,
    held: HashMap<u32, Held>,
}

struct Held {
    socket: web_sys::WebSocket,
    events: SocketEvents,
    /// Whether it opened yet, and what was sent before it did, sent once it does.
    opened: bool,
    waiting: Vec<(Vec<u8>, Sent)>,
    /// Whether it ended, after which it tells its instance nothing more.
    ended: bool,
    _handlers: Vec<Closure<dyn FnMut(web_sys::Event)>>,
    _on_message: Closure<dyn FnMut(web_sys::MessageEvent)>,
}

/// The socket `id` in `SOCKETS`, which dropping closes.
struct BrowserSocket(u32);

impl Socket for BrowserSocket {
    fn send(&mut self, message: Vec<u8>, done: Sent) {
        let id = self.0;
        // Answered outside the borrow of the sockets, which `done` may reach again; nothing to
        // answer yet while the socket waits to open.
        let answer = SOCKETS.with_borrow_mut(|sockets| match sockets.held.get_mut(&id) {
            Some(held) if !held.ended && !held.opened => {
                held.waiting.push((message, done));
                None
            }
            Some(held) if !held.ended => Some((done, send(&held.socket, &message))),
            _ => Some((done, Err("the socket closed".to_owned()))),
        });
        if let Some((done, sent)) = answer {
            done(sent);
        }
    }
}

impl Drop for BrowserSocket {
    fn drop(&mut self) {
        let held = SOCKETS.with_borrow_mut(|sockets| sockets.held.remove(&self.0));
        if let Some(held) = held {
            close(&held.socket);
            for (_, done) in held.waiting {
                done(Err("the socket closed".to_owned()));
            }
        }
    }
}

fn send(socket: &web_sys::WebSocket, message: &[u8]) -> Result<(), String> {
    socket
        .send_with_js_u8_array(&Uint8Array::from(message))
        .map_err(|error| describe(&error))
}

fn close(socket: &web_sys::WebSocket) {
    socket.set_onmessage(None);
    socket.set_onopen(None);
    socket.set_onerror(None);
    socket.set_onclose(None);
    let _ = socket.close();
}

/// What happened to the socket `id`, told its instance outside any borrow of the sockets.
enum Happened {
    Opened,
    Message(Vec<u8>),
    Failed,
    Closed,
}

fn happened(id: u32, what: Happened) {
    let told = SOCKETS.with_borrow_mut(|sockets| {
        let held = sockets.held.get_mut(&id)?;
        if held.ended {
            return None;
        }
        // The instance hears through `events`, which it is lent while the sockets are not
        // borrowed.
        let events = std::mem::replace(&mut held.events, Box::new(|_| ()));
        let (told, waiting) = match what {
            Happened::Opened => {
                held.opened = true;
                let waiting: Vec<_> = std::mem::take(&mut held.waiting)
                    .into_iter()
                    .map(|(message, done)| (send(&held.socket, &message), done))
                    .collect();
                (vec![SocketEvent::Opened(Ok(()))], waiting)
            }
            Happened::Message(message) => (vec![SocketEvent::Message(message)], Vec::new()),
            Happened::Failed | Happened::Closed => {
                held.ended = true;
                let why = "the socket did not open".to_owned();
                let waiting = std::mem::take(&mut held.waiting)
                    .into_iter()
                    .map(|(_, done)| (Err(why.clone()), done))
                    .collect();
                let told = match (held.opened, what) {
                    (false, _) => SocketEvent::Opened(Err(format!(
                        "could not connect to {}",
                        held.socket.url()
                    ))),
                    (true, Happened::Failed) => {
                        SocketEvent::Ended(Err("the connection failed".to_owned()))
                    }
                    (true, _) => SocketEvent::Ended(Ok(())),
                };
                (vec![told], waiting)
            }
        };
        Some((events, told, waiting))
    });
    let Some((mut events, told, waiting)) = told else {
        return;
    };
    for (sent, done) in waiting {
        done(sent);
    }
    for event in told {
        events(event);
    }
    SOCKETS.with_borrow_mut(|sockets| {
        if let Some(held) = sockets.held.get_mut(&id) {
            held.events = events;
        }
    });
}

impl Net for Browser {
    fn connect(
        &self,
        url: String,
        _headers: Vec<Header>,
        mut events: SocketEvents,
    ) -> Box<dyn Socket> {
        let socket = match web_sys::WebSocket::new(&url) {
            Ok(socket) => socket,
            Err(error) => {
                events(SocketEvent::Opened(Err(format!(
                    "could not connect to {url}: {}",
                    describe(&error)
                ))));
                return Box::new(BrowserSocket(u32::MAX));
            }
        };
        socket.set_binary_type(web_sys::BinaryType::Arraybuffer);
        let id = SOCKETS.with_borrow_mut(|sockets| {
            let id = sockets.next;
            sockets.next = sockets.next.wrapping_add(1) % u32::MAX;
            id
        });
        let on_message = Closure::<dyn FnMut(web_sys::MessageEvent)>::new(
            move |event: web_sys::MessageEvent| {
                // Only binary messages are the capability's; a text message is dropped.
                if let Ok(buffer) = event.data().dyn_into::<ArrayBuffer>() {
                    happened(id, Happened::Message(Uint8Array::new(&buffer).to_vec()));
                }
            },
        );
        socket.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
        let handler = |what: fn() -> Happened| {
            Closure::<dyn FnMut(web_sys::Event)>::new(move |_: web_sys::Event| happened(id, what()))
        };
        let on_open = handler(|| Happened::Opened);
        let on_error = handler(|| Happened::Failed);
        let on_close = handler(|| Happened::Closed);
        socket.set_onopen(Some(on_open.as_ref().unchecked_ref()));
        socket.set_onerror(Some(on_error.as_ref().unchecked_ref()));
        socket.set_onclose(Some(on_close.as_ref().unchecked_ref()));
        SOCKETS.with_borrow_mut(|sockets| {
            sockets.held.insert(
                id,
                Held {
                    socket,
                    events,
                    opened: false,
                    waiting: Vec::new(),
                    ended: false,
                    _handlers: vec![on_open, on_error, on_close],
                    _on_message: on_message,
                },
            )
        });
        Box::new(BrowserSocket(id))
    }

    fn fetch(
        &self,
        request: Request,
        done: Box<dyn FnOnce(Result<Response, Failure>) + Send>,
    ) -> Fetching {
        let controller = match web_sys::AbortController::new() {
            Ok(controller) => controller,
            Err(error) => {
                done(Err(Failure::Failed(describe(&error))));
                return Box::new(());
            }
        };
        let made = make(&request, &controller.signal());
        let id = FETCHES.with_borrow_mut(|fetches| {
            let id = fetches.next;
            fetches.next = fetches.next.wrapping_add(1);
            let timed_out = Rc::new(Cell::new(false));
            let fire = Closure::<dyn FnMut()>::new({
                let (controller, timed_out) = (controller.clone(), Rc::clone(&timed_out));
                move || {
                    timed_out.set(true);
                    controller.abort();
                }
            });
            let timeout = scope()
                .set_timeout_with_callback_and_timeout_and_arguments_0(
                    fire.as_ref().unchecked_ref(),
                    FETCH_TIMEOUT.as_millis() as i32,
                )
                .unwrap_or(-1);
            fetches.held.insert(
                id,
                Abort {
                    controller,
                    timeout,
                    timed_out,
                    _fire: fire,
                },
            );
            id
        });
        wasm_bindgen_futures::spawn_local(async move {
            let exchanged = match made {
                Ok(made) => exchange(made, request.limit).await,
                Err(why) => Err(Failure::Invalid(why)),
            };
            // One cancelled was let go of: no one waits for its answer.
            let Some(abort) = FETCHES.with_borrow_mut(|fetches| fetches.held.remove(&id)) else {
                return;
            };
            scope().clear_timeout_with_handle(abort.timeout);
            done(match abort.timed_out.get() {
                true => Err(Failure::Failed(format!(
                    "no answer came within {} s",
                    FETCH_TIMEOUT.as_secs_f64()
                ))),
                false => exchanged,
            });
        });
        Box::new(BrowserFetch(id))
    }
}

thread_local! {
    /// Each request on its way, by id, with what aborts it.
    static FETCHES: RefCell<Fetches> = RefCell::default();
}

#[derive(Default)]
struct Fetches {
    next: u32,
    held: HashMap<u32, Abort>,
}

struct Abort {
    controller: web_sys::AbortController,
    /// The timeout that aborts it once no answer came in time (`net::FETCH_TIMEOUT`).
    timeout: i32,
    timed_out: Rc<Cell<bool>>,
    _fire: Closure<dyn FnMut()>,
}

/// A request on its way, by its id in `FETCHES`: dropped, it is aborted.
struct BrowserFetch(u32);

impl Drop for BrowserFetch {
    fn drop(&mut self) {
        if let Some(abort) = FETCHES.with_borrow_mut(|fetches| fetches.held.remove(&self.0)) {
            scope().clear_timeout_with_handle(abort.timeout);
            abort.controller.abort();
        }
    }
}

/// `request` as the browser sends it, or why the browser refuses its URL or a header.
fn make(request: &Request, signal: &web_sys::AbortSignal) -> Result<web_sys::Request, String> {
    let headers = web_sys::Headers::new().map_err(|error| describe(&error))?;
    for Header { name, value } in &request.headers {
        if OWN_HEADERS.iter().any(|own| name.eq_ignore_ascii_case(own)) {
            continue;
        }
        headers
            .append(name, value)
            .map_err(|error| format!("the header {name:?}: {}", describe(&error)))?;
    }
    let init = web_sys::RequestInit::new();
    init.set_method(&request.method);
    init.set_mode(web_sys::RequestMode::Cors);
    init.set_credentials(match request.cookies {
        true => web_sys::RequestCredentials::Include,
        false => web_sys::RequestCredentials::Omit,
    });
    // It is for its own server alone, as are the headers it carries.
    if request.cookies {
        init.set_redirect(web_sys::RequestRedirect::Error);
    }
    init.set_headers(&headers);
    init.set_signal(Some(signal));
    if !request.body.is_empty() {
        init.set_body(&Uint8Array::from(request.body.as_slice()).into());
    }
    web_sys::Request::new_with_str_and_init(&request.url, &init).map_err(|error| describe(&error))
}

async fn exchange(request: web_sys::Request, limit: u64) -> Result<Response, Failure> {
    let url = request.url();
    let response: web_sys::Response = JsFuture::from(scope().fetch_with_request(&request))
        .await
        .map_err(|error| Failure::Failed(format!("could not reach {url}: {}", describe(&error))))?
        .unchecked_into();
    let mut headers = Vec::new();
    if let Ok(Some(pairs)) = js_sys::try_iter(&response.headers()) {
        for pair in pairs.flatten() {
            let pair: Array = pair.unchecked_into();
            if let (Some(name), Some(value)) = (pair.get(0).as_string(), pair.get(1).as_string()) {
                headers.push(Header { name, value });
            }
        }
    }
    let body = read_body(&response, usize::try_from(limit).unwrap_or(usize::MAX)).await?;
    Ok(Response {
        url: response.url(),
        status: response.status(),
        headers,
        body,
    })
}

/// Reads `response`'s body a chunk at a time, failing as `TooLarge` as soon as it is longer than
/// `limit`.
async fn read_body(response: &web_sys::Response, limit: usize) -> Result<Vec<u8>, Failure> {
    // An answer that says it is longer fails before any of it is read.
    let length = response
        .headers()
        .get("content-length")
        .ok()
        .flatten()
        .and_then(|length| length.trim().parse::<usize>().ok());
    if length.is_some_and(|length| length > limit) {
        return Err(Failure::TooLarge);
    }
    let Some(stream) = response.body() else {
        return Ok(Vec::new());
    };
    let reader: web_sys::ReadableStreamDefaultReader = stream.get_reader().unchecked_into();
    let mut body = Vec::new();
    loop {
        let chunk = JsFuture::from(reader.read())
            .await
            .map_err(|error| Failure::Failed(describe(&error)))?;
        if Reflect::get(&chunk, &"done".into())
            .ok()
            .and_then(|done| done.as_bool())
            .unwrap_or(true)
        {
            return Ok(body);
        }
        let value: Uint8Array = Reflect::get(&chunk, &"value".into())
            .map_err(|error| Failure::Failed(describe(&error)))?
            .unchecked_into();
        if value.length() as usize > limit - body.len() {
            let _ = reader.cancel();
            return Err(Failure::TooLarge);
        }
        body.extend_from_slice(&value.to_vec());
    }
}

fn describe(error: &JsValue) -> String {
    error
        .as_string()
        .or_else(|| Reflect::get(error, &"message".into()).ok()?.as_string())
        .unwrap_or_else(|| format!("{error:?}"))
}
