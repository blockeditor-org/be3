use std::{cell::RefCell, rc::Rc};

use be_wasm_ops::{
    Carried, Connection, Incoming, OpError, Outcome, STREAM_WINDOW, Side, guest, net::Peer,
};

use super::{
    desk,
    shelf::{self, embed::Call},
};

mod a_call_crosses_as_its_schema_bytes_and_is_answered;
mod a_client_calls_its_server_and_hears_its_stream;
mod a_detached_network_call_sends_no_cancel;
mod a_host_calls_what_a_guest_exports;
mod a_network_call_returns_its_typed_result_from_another_thread;
mod a_network_stream_grants_credit_as_it_is_read;
mod a_relay_reads_which_ops_are_open_and_which_are_awaited;
mod a_resource_is_made_and_its_methods_name_it;
mod a_secret_argument_refused_unread_is_zeroed;
mod a_stream_carries_each_item_as_its_schema_bytes;
mod a_watch_has_room_for_one_until_the_guest_asks_past_it;
mod arguments_named_like_the_generated_codes_own_reach_the_host;
mod dropping_a_network_call_cancels_it;
mod each_method_is_numbered_by_the_lockfile;

/// A guest that runs `task` when the host starts it, and the host's end.
fn guest_running(task: impl FnOnce() + 'static) -> (guest::Executor, Connection, Vec<Vec<u8>>) {
    let task = RefCell::new(Some(task));
    let executor = guest::Executor::new(Box::new(move |_, _| {
        if let Some(task) = task.borrow_mut().take() {
            task();
        }
        guest::Serve::Done(Outcome::returned(&()))
    }));
    let mut host = Connection::new(Side::Host);
    host.start(
        None,
        be_wasm_ops::Method {
            id: be_wasm_ops::method_id("test#run"),
            name: "test#run",
            op: be_wasm_ops::OpKind::Awaited,
        },
        Carried::of(&()),
    );
    (executor, host, Vec::new())
}

/// Steps the guest, and hands the host what it sent; what the host heard.
fn step(
    executor: &guest::Executor,
    host: &mut Connection,
    outbound: &mut Vec<Vec<u8>>,
) -> Vec<Incoming> {
    executor.step(host.take_outbound(), outbound).unwrap();
    for frame in outbound.drain(..) {
        host.receive(&frame).unwrap();
    }
    std::iter::from_fn(|| host.next_event()).collect()
}

/// The calls the host was started as, accepted.
fn calls(host: &mut Connection, heard: Vec<Incoming>) -> Vec<Call> {
    heard
        .into_iter()
        .filter_map(|incoming| match incoming {
            Incoming::Started(started) if Call::accepts(&started) => Call::accept(host, started),
            _ => None,
        })
        .collect()
}

/// What one end sent the other and it has yet to take.
type Queue = std::sync::Arc<std::sync::Mutex<std::collections::VecDeque<Vec<u8>>>>;

/// The two ends of a socket.
struct Pipe {
    client: Peer,
    server: Peer,
    to_client: Queue,
    to_server: Queue,
}

fn pipe() -> Pipe {
    let (to_client, to_server) = (Queue::default(), Queue::default());
    let sink = |queue: &Queue| {
        let queue = std::sync::Arc::clone(queue);
        move |frame| queue.lock().unwrap().push_back(frame)
    };
    Pipe {
        client: Peer::new(Side::Guest, sink(&to_server)),
        server: Peer::new(Side::Host, sink(&to_client)),
        to_client,
        to_server,
    }
}

impl Pipe {
    /// Hands each end what the other sent, until nothing is on its way: what the server heard.
    fn pump(&self) -> Vec<Incoming> {
        let mut events = Vec::new();
        loop {
            let to_server = self.to_server.lock().unwrap().pop_front();
            if let Some(frame) = to_server {
                events.extend(self.server.receive(&frame).unwrap());
                continue;
            }
            let to_client = self.to_client.lock().unwrap().pop_front();
            match to_client {
                Some(frame) => assert_eq!(self.client.receive(&frame).unwrap(), vec![]),
                None => return events,
            }
        }
    }

    /// The one call the client made.
    fn accept_one(&self) -> desk::embed::Call {
        let calls: [desk::embed::Call; 1] = self.accept().try_into().unwrap();
        let [call] = calls;
        call
    }

    /// The calls the client made.
    fn accept(&self) -> Vec<desk::embed::Call> {
        self.pump()
            .into_iter()
            .filter_map(|event| match event {
                Incoming::Started(started) => {
                    desk::embed::Call::accept(&mut self.server.lock(), started)
                }
                Incoming::Canceled { .. } => None,
                other => panic!("{other:?} arrived where a call was expected"),
            })
            .collect()
    }
}

fn poll<F: std::future::Future + Unpin>(future: &mut F) -> std::task::Poll<F::Output> {
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    std::pin::Pin::new(future).poll(&mut context)
}

type Shared<T> = Rc<RefCell<Vec<T>>>;
