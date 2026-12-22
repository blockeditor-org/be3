use std::{cell::RefCell, rc::Rc};

use be_wasm_ops::{Connection, Incoming, Outcome, Side, guest};

use super::shelf::{self, embed::Call};

mod a_call_crosses_as_its_schema_bytes_and_is_answered;
mod a_client_calls_its_server_and_hears_its_stream;
mod a_host_calls_what_a_guest_exports;
mod a_relay_reads_which_ops_are_open_and_which_are_awaited;
mod a_resource_is_made_and_its_methods_name_it;
mod a_secret_argument_refused_unread_is_zeroed;
mod a_stream_carries_each_item_as_its_schema_bytes;
mod arguments_named_like_the_generated_codes_own_reach_the_host;
mod each_method_is_numbered_by_the_lockfile;

/// A guest that runs `task` when the host starts it, and the host's end.
fn guest_running(task: impl FnOnce() + 'static) -> (guest::Executor, Connection, Vec<Vec<u8>>) {
    let task = RefCell::new(Some(task));
    let executor = guest::Executor::new(Box::new(move |_, _| {
        if let Some(task) = task.borrow_mut().take() {
            task();
        }
        guest::Serve::Done(Outcome::returned_as::<be_wasm_ops::wire::Schema, _>(&()))
    }));
    let mut host = Connection::new(Side::Host);
    host.start(
        None,
        be_wasm_ops::Method {
            id: be_wasm_ops::method_id("test#run"),
            name: "test#run",
            op: be_wasm_ops::OpKind::Awaited,
        },
        be_wasm_ops::encode(&()),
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

type Shared<T> = Rc<RefCell<Vec<T>>>;
