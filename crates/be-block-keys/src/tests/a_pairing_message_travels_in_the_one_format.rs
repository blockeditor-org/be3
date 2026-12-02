use super::*;

/// What pairing devices send is be-wasm-schema's bytes: each kind reads back as written, its
/// byte fields as one run each, and other bytes are refused.
#[test]
fn a_pairing_message_travels_in_the_one_format() {
    let (_, message) = Pairing::start("ABCD2345", b"account");
    for sent in [
        PairingMessage::Request {
            message: message.clone(),
            device: "Laptop".into(),
        },
        PairingMessage::Reply {
            message: message.clone(),
            sealed: vec![7; 48],
        },
    ] {
        let bytes = sent.encode();
        assert_eq!(PairingMessage::decode(&bytes), Ok(sent.clone()));
        assert_eq!(
            be_wasm_schema::decode_canonical::<PairingMessage>(&bytes),
            Ok(sent)
        );
        assert!(bytes.windows(message.len()).any(|run| run == message));
    }
    assert!(PairingMessage::decode(&[0xff]).is_err());
}
