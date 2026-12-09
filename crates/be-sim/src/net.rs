//! A network for guests in rounds (plans/a_deterministic_test_host.md, Capabilities on the
//! scheduler): every answer it gives comes in the step that asked for it, on the guest's own
//! thread, so which round a guest hears it in depends only on the guest's steps, never on how
//! fast another thread ran.

use be_wasm_capabilities_api::{
    host::{Net, Socket, SocketEvent, SocketEvents},
    net::{Failure, Header, Request, Response},
};

/// An in-memory peer that echoes: a socket opens at once and hears back each message it sends,
/// and a fetch is answered with its own headers and body, status 200.
#[derive(Clone, Copy, Debug, Default)]
pub struct Echo;

impl Net for Echo {
    fn connect(
        &self,
        _url: String,
        _headers: Vec<Header>,
        mut events: SocketEvents,
    ) -> Box<dyn Socket> {
        events(SocketEvent::Opened(Ok(())));
        Box::new(Echoing { events })
    }

    fn fetch(&self, request: Request, done: Box<dyn FnOnce(Result<Response, Failure>) + Send>) {
        done(Ok(Response {
            status: 200,
            headers: request.headers,
            body: request.body,
        }));
    }
}

struct Echoing {
    events: SocketEvents,
}

impl Socket for Echoing {
    fn send(&mut self, message: Vec<u8>, done: Box<dyn FnOnce(Result<(), String>) + Send>) {
        done(Ok(()));
        (self.events)(SocketEvent::Message(message));
    }
}
