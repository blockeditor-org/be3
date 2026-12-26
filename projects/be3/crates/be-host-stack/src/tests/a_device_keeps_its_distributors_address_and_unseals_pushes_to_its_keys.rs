use crate::accounts::AccountStore;

use crate::device_push::{self, Registration};

/// The stack, run where no browser decrypts pushes (Android's receiver, through the stack's
/// instance), keeps the address its distributor gave beside the keys it makes for this device,
/// answering the endpoint to register, and the address to forget once it is taken back; and
/// opens a push sealed to those keys once, dropping one shown already or one that does not
/// decrypt.
#[test]
fn a_device_keeps_its_distributors_address_and_unseals_pushes_to_its_keys() {
    let state = AccountStore::open(":memory:").expect("the accounts open");
    let address = "https://push.example.com/device".to_owned();

    let Registration::Register(endpoint) =
        device_push::keep_address(&state, Some(address.clone())).expect("the address is kept")
    else {
        panic!("an address given is registered");
    };
    let keys = device_push::keys(&state).expect("the keys were made");
    assert_eq!(
        (&endpoint.address, &endpoint.p256dh, &endpoint.auth),
        (&address, &keys.public(), &keys.auth().to_vec()),
        "registered with this device's keys"
    );

    let message = device_push::PushMessage {
        organization: uuid::Uuid::new_v4(),
        block: uuid::Uuid::new_v4(),
        sender: uuid::Uuid::new_v4(),
        sealed: vec![1; 64],
    };
    let body = be_lib_web_push::encrypt(&keys.public(), &keys.auth(), &message.encode(), 0)
        .expect("a push is sealed to the keys");
    let now = 1_700_000_000_000;
    assert_eq!(
        device_push::unseal(&state, &body),
        Some(message.clone()),
        "a push sealed to its keys opens"
    );
    assert_eq!(
        device_push::unseal(&state, &body),
        Some(message.clone()),
        "and again where what opened it ended before it was shown"
    );
    assert!(device_push::first_showing(&state, &message, now));
    assert!(
        !device_push::first_showing(&state, &message, now + 1),
        "one shown already is not shown again"
    );
    assert_eq!(
        device_push::unseal(&state, b"not a push"),
        None,
        "one that does not decrypt is dropped"
    );

    assert_eq!(
        device_push::keep_address(&state, None).expect("taken back"),
        Registration::Forget(address),
        "an address taken back is forgotten by the server"
    );
    assert_eq!(
        device_push::keep_address(&state, None).expect("taken back again"),
        Registration::Nothing,
        "and only once"
    );
}
