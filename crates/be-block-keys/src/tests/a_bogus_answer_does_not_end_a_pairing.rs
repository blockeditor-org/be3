use super::*;

/// A side of a pairing tries each answer it hears: one from another code, or not a message at
/// all, fails without spending it, and the real answer still agrees the key. Its message is the
/// same each time, so sending it again asks the same question.
#[test]
fn a_bogus_answer_does_not_end_a_pairing() {
    let code = pairing_code();
    let (new_device, request) = Pairing::start(&code, b"account");
    assert_eq!(new_device.message(), request);
    let (existing, reply) = Pairing::start(&code, b"account");
    let sent = existing
        .finish(&request)
        .unwrap()
        .seal(b"the identity secret");

    let (_, bogus) = Pairing::start(&pairing_code(), b"account");
    assert!(
        new_device
            .finish(&bogus)
            .and_then(|key| key.open(&sent))
            .is_err()
    );
    assert!(new_device.finish(b"not a message").is_err());
    let received = new_device.finish(&reply).unwrap().open(&sent).unwrap();
    assert_eq!(received, b"the identity secret");
}
