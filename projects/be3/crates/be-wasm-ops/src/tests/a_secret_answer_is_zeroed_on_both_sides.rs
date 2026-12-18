use std::{cell::RefCell, rc::Rc};

use super::*;

/// An answer may hold a secret (`make-secret`'s): the side that answers zeroes it once framed,
/// and the side that asked once decoded, or once nobody will decode it, an answer to a call
/// already dropped and an executor dropped with an answer unread among them, so nothing either
/// side frees still holds it.
#[test]
fn a_secret_answer_is_zeroed_on_both_sides() {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let kept = Rc::clone(&heard);
    let executor = guest::Executor::new(Box::new(move |_, _| {
        let heard = Rc::clone(&kept);
        guest::spawn(async move {
            let answer =
                guest::call::<Vec<u8>, wire::Plain, _>(method_id("test#secret"), &()).await;
            // What the guest decoded into, which its own type would zero (a `Password`).
            let mut answer = answer.unwrap();
            heard.borrow_mut().push(answer == SENTINEL);
            scrub(&mut answer);
            // An answer to a call dropped first, as `make-secret`'s with its dialog closed.
            drop(guest::call::<Vec<u8>, wire::Plain, _>(
                method_id("test#secret"),
                &(),
            ));
            // An answer never read: its call outlives the executor.
            let unread = guest::call::<Vec<u8>, wire::Plain, _>(method_id("test#secret"), &());
            std::future::pending::<()>().await;
            drop(unread);
        });
        guest::Serve::Done(Outcome::returned_as::<wire::Plain, _>(&()))
    }));
    let mut host = Connection::new(Side::Host);
    host.start(None, method_id("test#run"), encode(&()));
    let mut outbound = Vec::new();
    executor.step(host.take_outbound(), &mut outbound).unwrap();
    let asked = |outbound: &mut Vec<Vec<u8>>, host: &mut Connection| {
        for frame in outbound.drain(..) {
            host.receive(&frame).unwrap();
        }
        events(host)
            .into_iter()
            .filter_map(|event| match event {
                Incoming::Started(started) if started.method == method_id("test#secret") => {
                    Some(started.op)
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let [first] = asked(&mut outbound, &mut host)[..] else {
        panic!("the guest asks for the secret");
    };

    let secret = SENTINEL.to_vec();
    assert!(
        !frees_the_sentinel_unzeroed(|| {
            host.complete(first, Outcome::returned_as::<wire::Plain, _>(&secret));
            executor.step(host.take_outbound(), &mut outbound).unwrap();
        }),
        "the answer is zeroed once framed, and once decoded"
    );
    assert_eq!(*heard.borrow(), [true]);

    let [dropped, second] = asked(&mut outbound, &mut host)[..] else {
        panic!("the guest asks twice, dropping the first call");
    };
    assert!(
        !frees_the_sentinel_unzeroed(|| {
            host.complete(dropped, Outcome::returned_as::<wire::Plain, _>(&secret));
            executor.step(host.take_outbound(), &mut outbound).unwrap();
        }),
        "an answer to a call already dropped is zeroed"
    );
    assert!(
        !frees_the_sentinel_unzeroed(|| {
            host.complete(second, Outcome::returned_as::<wire::Plain, _>(&secret));
            executor.step(host.take_outbound(), &mut outbound).unwrap();
            drop(executor);
        }),
        "an answer nobody decoded is zeroed when its executor goes"
    );
    let mut secret = secret;
    scrub(&mut secret);
}
