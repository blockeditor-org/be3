use super::*;

/// A `settled` the guest gives up on is the sandbox's to cancel, and one it waits on goes with the
/// instance it drops, as its `next` does: neither is served after.
#[test]
fn a_settled_waited_on_an_instance_the_guest_drops_is_canceled() {
    let mut server = idle_server();
    let mut connection = Connection::new(Side::Host);
    let mut served = stopped_served(Vec::new(), false);
    // Still running as far as `poll` knows: it is not polled here.
    served.settling = vec![
        (
            5,
            Box::new(|_: &()| (5, Outcome::returned_as::<be_wasm_ops::wire::Plain, _>(&()))),
        ),
        (
            6,
            Box::new(|_: &()| (6, Outcome::returned_as::<be_wasm_ops::wire::Plain, _>(&()))),
        ),
    ];
    server.instances.insert(1, served);
    assert!(server.serves(5) && server.serves(6));

    assert!(
        server.canceled(6, &mut connection),
        "a settled given up on is the sandbox's"
    );
    assert!(!server.serves(6) && server.serves(5));
    assert!(
        server.canceled(1, &mut connection),
        "the instance the guest dropped"
    );
    assert!(!server.serves(5), "its settled went with it");
}
