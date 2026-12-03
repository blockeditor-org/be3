use super::*;

/// Arguments named as the generated code names its own locals (`op`, `started`, `decoded`)
/// reach the host as given, and the host's answer reaches the call that asked, not another op.
#[test]
fn arguments_named_like_the_generated_codes_own_reach_the_host() {
    let answers: Shared<Result<u64, be_wasm_ops::OpError>> = Rc::default();
    let kept = Rc::clone(&answers);
    let (executor, mut host, mut outbound) = guest_running(move || {
        guest::spawn(async move {
            let answer = shelf::guest::shelve(7, 8, 9).await;
            kept.borrow_mut().push(answer);
        });
    });

    let heard = step(&executor, &mut host, &mut outbound);
    let [
        Call::Shelve {
            op,
            started,
            decoded,
            reply,
        },
    ] = <[Call; 1]>::try_from(calls(&mut host, heard)).unwrap()
    else {
        panic!("the host was not asked to shelve");
    };
    assert_eq!((op, started, decoded), (7, 8, 9));
    assert_ne!(
        reply.op(),
        op,
        "the answer goes to the call's op, not the argument's"
    );
    reply.send(&mut host, &(op + started + decoded));
    step(&executor, &mut host, &mut outbound);
    assert_eq!(*answers.borrow(), vec![Ok(24)]);
}
