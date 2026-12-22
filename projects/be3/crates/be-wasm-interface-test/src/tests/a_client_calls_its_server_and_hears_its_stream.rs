use std::{
    pin::Pin,
    sync::mpsc::{Receiver, channel},
    task::{Context, Poll, Waker},
};

use be_wasm_ops::net::Peer;

use super::*;
use crate::desk;

fn peer(side: Side) -> (Peer, Receiver<Vec<u8>>) {
    let (sending, sent) = channel();
    let peer = Peer::new(side, move |frame| {
        let _ = sending.send(frame);
    });
    (peer, sent)
}

/// The server's `Call`s of what the client sent it.
fn calls(server: &Peer, sent: &Receiver<Vec<u8>>) -> Vec<desk::embed::Call> {
    let mut calls = Vec::new();
    while let Ok(frame) = sent.try_recv() {
        for event in server.receive(&frame).unwrap() {
            if let Incoming::Started(started) = event {
                calls.extend(desk::embed::Call::accept(&mut server.lock(), started));
            }
        }
    }
    calls
}

/// A network interface's client calls its server over the frames of a socket, a call answered
/// once and a stream item by item, each in the format.
#[test]
fn a_client_calls_its_server_and_hears_its_stream() {
    let (client, to_server) = peer(Side::Guest);
    let (server, to_client) = peer(Side::Host);
    let mut found = desk::client::find(&client, "Emma".to_owned());
    let mut arrivals = desk::client::arrivals(&client);

    for call in calls(&server, &to_server) {
        match call {
            desk::embed::Call::Find { reply, title } => {
                reply.send(&mut server.lock(), &Some(format!("{title}'s shelf")));
            }
            desk::embed::Call::Arrivals { stream } => {
                let mut connection = server.lock();
                stream
                    .send(&mut connection, &"Persuasion".to_owned())
                    .unwrap();
                stream.finish(&mut connection);
            }
        }
    }
    while let Ok(frame) = to_client.try_recv() {
        client.receive(&frame).unwrap();
    }

    let mut context = Context::from_waker(Waker::noop());
    assert_eq!(
        Pin::new(&mut found).poll(&mut context),
        Poll::Ready(Ok(Some("Emma's shelf".to_owned()))),
    );
    assert_eq!(
        arrivals.poll_recv(&mut context),
        Poll::Ready(Some("Persuasion".to_owned())),
    );
    assert_eq!(arrivals.poll_recv(&mut context), Poll::Ready(None));
}
