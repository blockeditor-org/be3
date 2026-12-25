use std::task::Poll;

use super::*;

/// A network interface's client calls its server over the frames of a socket, a call answered
/// once and a stream item by item, each in the format.
#[test]
fn a_client_calls_its_server_and_hears_its_stream() {
    let pipe = pipe();
    let mut found = desk::client::find(&pipe.client, "Emma".to_owned());
    let mut arrivals = desk::client::arrivals(&pipe.client);
    for call in pipe.accept() {
        let mut connection = pipe.server.lock();
        match call {
            desk::embed::Call::Find { reply, title } => {
                reply.send(&mut connection, &Some(format!("{title}'s shelf")));
            }
            desk::embed::Call::Arrivals { stream } => {
                stream
                    .send(&mut connection, &"Persuasion".to_owned())
                    .unwrap();
                stream.finish(&mut connection);
            }
        }
    }
    pipe.pump();
    assert_eq!(
        poll(&mut found),
        Poll::Ready(Ok(Some("Emma's shelf".to_owned())))
    );
    assert_eq!(
        poll(&mut arrivals.recv()),
        Poll::Ready(Some("Persuasion".to_owned()))
    );
    assert_eq!(poll(&mut arrivals.recv()), Poll::Ready(None));
}
