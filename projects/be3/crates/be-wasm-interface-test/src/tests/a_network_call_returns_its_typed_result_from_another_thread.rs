use super::*;

fn send<T: Send + 'static>(value: T) -> T {
    value
}

#[test]
fn a_network_call_returns_its_typed_result_from_another_thread() {
    let pipe = pipe();
    let mut found = send(desk::client::find(&pipe.client, "Book 7".to_owned()));
    let mut missing = desk::client::find(&pipe.client, "Book 8".to_owned());
    assert_eq!(poll(&mut found), std::task::Poll::Pending);

    let calls = send(pipe.accept());
    let server = pipe.server.clone();
    std::thread::spawn(move || {
        for call in calls {
            let desk::embed::Call::Find { reply, title } = call else {
                panic!("{call:?} is not a find");
            };
            let answer = match title.as_str() {
                "Book 7" => Some("Shelf 7".to_owned()),
                _ => None,
            };
            reply.send(&mut server.lock(), &answer);
        }
    })
    .join()
    .unwrap();
    pipe.pump();

    assert_eq!(
        poll(&mut found),
        std::task::Poll::Ready(Ok(Some("Shelf 7".to_owned())))
    );
    assert_eq!(poll(&mut missing), std::task::Poll::Ready(Ok(None)));
}
