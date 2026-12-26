use std::sync::{Arc, Mutex};

use be_wasm_capabilities_api::net::{Header, Request};
use be_wasm_host::capabilities::{Net, SocketEvent};

use super::*;

/// What the network the test host grants hears of the server in process: a socket's events,
/// once it greeted the server, and a fetch's status and body.
fn heard(run: Run) -> (Vec<String>, Option<(u16, Vec<u8>)>) {
    let seams = Seams::new(&Setup {
        run,
        ..Setup::default()
    })
    .expect("the seams are made");
    let events = Arc::new(Mutex::new(Vec::new()));
    let fetched = Arc::new(Mutex::new(None));
    let url = seams.server().url();
    let mut socket = {
        let events = Arc::clone(&events);
        seams.net().connect(
            format!("{}/", url.replacen("http", "ws", 1)),
            Vec::new(),
            Box::new(move |event| {
                events.lock().unwrap().push(match event {
                    SocketEvent::Opened(opened) => format!("opened {opened:?}"),
                    SocketEvent::Message(message) => format!("message {message:?}"),
                    SocketEvent::Ended(ended) => format!("ended {ended:?}"),
                })
            }),
        )
    };
    socket.send(
        be_block_protocol::hello("a test build", &be_block_protocol::Greeting::default()),
        Box::new(|_| {}),
    );
    // Held until it is answered: dropped, it would be cancelled.
    let _fetching = {
        let fetched = Arc::clone(&fetched);
        seams.net().fetch(
            Request {
                method: "GET".to_owned(),
                url: format!("{url}/auth"),
                headers: vec![Header {
                    name: "accept".to_owned(),
                    value: "application/json".to_owned(),
                }],
                body: Vec::new(),
                limit: 1 << 20,
                cookies: false,
            },
            Box::new(move |answer| {
                *fetched.lock().unwrap() = Some(
                    answer
                        .map(|response| (response.status, response.body))
                        .expect("the server answers the fetch"),
                );
            }),
        )
    };
    let mut advance = seams.advance();
    for frame in 1..=10 {
        advance(FRAME * frame);
        seams.run_rounds().expect("the rounds end");
    }
    let events = events.lock().unwrap().clone();
    let fetched = fetched.lock().unwrap().take();
    (events, fetched)
}

/// The network the test host grants reaches the server in process over streams in memory: a
/// socket opens and hears the server's greeting, and a fetch is answered, the same whether its
/// rounds run their steps one at a time or all at once.
#[test]
fn the_network_reaches_the_server_alike_one_at_a_time_and_in_parallel() {
    let expected = heard(Run::OneAtATime);
    assert!(
        expected
            .0
            .first()
            .is_some_and(|event| event == "opened Ok(())"),
        "the socket opens: {:?}",
        expected.0
    );
    assert!(
        expected.0.iter().any(|event| event.starts_with("message ")),
        "the server greets the socket: {:?}",
        expected.0
    );
    assert!(expected.1.is_some(), "the fetch is answered");
    for _ in 0..3 {
        assert_eq!(heard(Run::Parallel), expected, "in parallel, the same");
    }
}
