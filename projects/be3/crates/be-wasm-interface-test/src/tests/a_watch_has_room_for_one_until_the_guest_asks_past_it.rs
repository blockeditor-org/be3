use super::*;

/// A guest busy with one item of a watch has no room for another, so its host merges what comes
/// meanwhile into the next.
#[test]
fn a_watch_has_room_for_one_until_the_guest_asks_past_it() {
    let counts: Shared<u64> = Rc::default();
    let kept = Rc::clone(&counts);
    let (executor, mut host, mut outbound) = guest_running(move || {
        guest::spawn(async move {
            let mut count = shelf::guest::count();
            while let Some(books) = count.recv().await {
                kept.borrow_mut().push(books);
                shelf::guest::unlock(shelf::Code(Vec::new())).await.unwrap();
            }
        });
    });

    let heard = step(&executor, &mut host, &mut outbound);
    let [Call::Count { stream }] = <[Call; 1]>::try_from(calls(&mut host, heard)).unwrap() else {
        panic!("the host was not asked for the count");
    };
    stream.send(&mut host, &1).unwrap();
    assert!(!stream.ready(&host), "it has room for one");
    let heard = step(&executor, &mut host, &mut outbound);
    let [Call::Unlock { reply, .. }] = <[Call; 1]>::try_from(calls(&mut host, heard)).unwrap()
    else {
        panic!("the guest did not go on with the count");
    };
    assert_eq!(*counts.borrow(), [1]);
    assert!(!stream.ready(&host), "the guest is busy with it");

    reply.send(&mut host, &());
    step(&executor, &mut host, &mut outbound);
    assert!(stream.ready(&host), "the guest asked for the next");
    stream.send(&mut host, &4).unwrap();
    step(&executor, &mut host, &mut outbound);
    assert_eq!(*counts.borrow(), [1, 4]);
}
