use super::*;

#[test]
fn what_a_code_makes_is_what_it_was_before() {
    let code = InviteCode::parse("000G40R40M30E209185GR38E1W8124GK2GAHC5RR").unwrap();
    assert_eq!(code.to_bytes(), std::array::from_fn(|at| at as u8));
    assert_eq!(
        hex::encode(code.lookup()),
        "0c8368b8aaeca4b008721a638e60b9e8"
    );
    assert_eq!(
        hex::encode(code.invitation_key([5; 16]).0),
        "eaa183330a354be85ed3251ba625f0317509d885f35e0080d9c2329e435d2789"
    );
    assert_eq!(
        hex::encode(code.share_key([5; 16]).0),
        "e0b80d6e7da668ccf7618dac0dea29ff00cf49338a490395bf6de0d72cd7fdb0"
    );

    let kept = Ok(b"kept".to_vec());
    let share = "01000102030405060708090a0b0c0d0e0f101112131415161767808aad40a5f22e83d3ee44ae9c2c16391f03cb";
    assert_eq!(code.open_share([5; 16], &hex(share)), kept);
    let escrow = "01000102030405060708090a0b0c0d0e0f10111213141516179d545bc4fed2087816ff09340008adcda07d8c13";
    assert_eq!(code.open_escrow([5; 16], &hex(escrow)), kept);
    for (role, sealed) in [
        (
            CardRole::Owner,
            "01000102030405060708090a0b0c0d0e0f10111213141516171dcd12e6df33ea77bc815d18221377100d8f40c7",
        ),
        (
            CardRole::Accepter,
            "01000102030405060708090a0b0c0d0e0f10111213141516172644a707b5de2d7b8ab05c266aeada459ac08cb3",
        ),
    ] {
        assert_eq!(code.open(role.context(), &hex(sealed)), kept, "{role:?}");
    }
}
