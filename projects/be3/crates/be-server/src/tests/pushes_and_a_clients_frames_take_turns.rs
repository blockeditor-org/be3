/// With pushes and a client's frames both waiting, a connection takes one of each in turn, in
/// a fixed order: neither a flood of requests nor a stream of pushes waits behind every one of
/// the other.
#[test]
fn pushes_and_a_clients_frames_take_turns() {
    let (push, mut pushes) = tokio::sync::mpsc::channel::<u32>(8);
    let (send, mut arriving) = tokio::sync::mpsc::channel::<u32>(8);
    for at in 0..3 {
        push.try_send(at).unwrap();
        send.try_send(10 + at).unwrap();
    }
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    let mut taken = Vec::new();
    for turn in 0..6 {
        match crate::in_turn(
            &mut pushes,
            &mut arriving,
            true,
            turn % 2 == 0,
            &mut context,
        ) {
            std::task::Poll::Ready(crate::Turn::Pushed(Some(push))) => taken.push(push),
            std::task::Poll::Ready(crate::Turn::Arrived(Some(frame))) => taken.push(frame),
            _ => panic!("both have one waiting at turn {turn}"),
        }
    }
    assert_eq!(taken, [0, 10, 1, 11, 2, 12]);
    // A client the connection cannot send to is not read: pushes go on alone.
    push.try_send(3).unwrap();
    send.try_send(13).unwrap();
    assert!(matches!(
        crate::in_turn(&mut pushes, &mut arriving, false, false, &mut context),
        std::task::Poll::Ready(crate::Turn::Pushed(Some(3)))
    ));
}
