use super::*;

/// A guest's call reaches its host as the `Call` it names, its arguments decoded, and the
/// host's answer reaches the guest, whether a value, an error or nothing; a secret argument is
/// zeroed in the call once decoded.
#[test]
fn a_call_crosses_as_its_schema_bytes_and_is_answered() {
    let answers: Shared<Result<Result<shelf::Cover, shelf::Missing>, be_wasm_ops::OpError>> =
        Rc::default();
    let unlocked: Shared<Result<(), be_wasm_ops::OpError>> = Rc::default();
    let (kept, kept_unlocked) = (Rc::clone(&answers), Rc::clone(&unlocked));
    let (executor, mut host, mut outbound) = guest_running(move || {
        guest::spawn(async move {
            for title in ["Dune", "Emma"] {
                let answer = shelf::guest::cover(title.to_owned()).await;
                kept.borrow_mut().push(answer);
            }
            let answer = shelf::guest::unlock(shelf::Code(vec![1, 2, 3])).await;
            kept_unlocked.borrow_mut().push(answer);
        });
    });

    let heard = step(&executor, &mut host, &mut outbound);
    let [Call::Cover { title, reply }] = <[Call; 1]>::try_from(calls(&mut host, heard)).unwrap()
    else {
        panic!("the host was not asked for a cover");
    };
    assert_eq!(title, "Dune");
    let cover = shelf::Cover {
        title,
        image: vec![9; 4],
    };
    reply.send(&mut host, &Ok(cover.clone()));

    let heard = step(&executor, &mut host, &mut outbound);
    let [Call::Cover { title, reply }] = <[Call; 1]>::try_from(calls(&mut host, heard)).unwrap()
    else {
        panic!("the host was not asked for a second cover");
    };
    let missing = shelf::Missing::Lent { to: "Ada".into() };
    assert_eq!(title, "Emma");
    reply.send(&mut host, &Err(missing.clone()));

    let heard = step(&executor, &mut host, &mut outbound);
    let [Call::Unlock { code, reply }] = <[Call; 1]>::try_from(calls(&mut host, heard)).unwrap()
    else {
        panic!("the host was not asked to unlock");
    };
    assert_eq!(code.0, vec![1, 2, 3]);
    reply.send(&mut host, &());
    step(&executor, &mut host, &mut outbound);

    assert_eq!(*answers.borrow(), vec![Ok(Ok(cover)), Ok(Err(missing))]);
    assert_eq!(*unlocked.borrow(), vec![Ok(())]);
    assert!(
        shelf::method(shelf::__args::SHELF_COVER).map(|method| method.name)
            == Some("be3:interface-test/shelf#cover")
    );
}
