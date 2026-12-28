use super::*;

/// Every value was worked out by other implementations of what derives and seals it, so that no
/// change here takes from an account what an earlier build made with its phrase.
#[test]
fn what_a_phrase_makes_is_what_it_was_before() {
    let secret = phrase().secret();
    assert_eq!(
        hex::encode(secret.public().0),
        "17d976c13ad4606376d87c4b99b0aebe1bd796efa2fd254eaed94ebf88501b0e"
    );
    assert_eq!(
        hex::encode(secret.signing().0),
        "22aa581f12336dff9b6173f8fc5ff8db1b7f800cfcbb9ad7a2b4ac4cf4229622"
    );
    for (kind, sealed) in [
        (
            Own::Contact,
            "01000102030405060708090a0b0c0d0e0f1011121314151617c2a2537cc50a928d9691642cba4688f61d2d5059",
        ),
        (
            Own::Pin([5; 16]),
            "01000102030405060708090a0b0c0d0e0f1011121314151617c2a2537c6157f1ddfbc052414aec7b4b97213fd7",
        ),
    ] {
        let opened = secret.open_own(kind, &hex(sealed));
        assert_eq!(opened, Ok(b"kept".to_vec()), "{kind:?}");
    }

    // A key change from an account whose secret is 0x11 throughout, by an ephemeral one of 0x22.
    let from = Party {
        account: [1; 16],
        public: RecoverySecret::from_bytes([0x11; 32]).public(),
    };
    let sealed = "010faa684ed28867b97f4a6a2dee5df8ce974e76b7018e3f22a1c4cf2678570f20000102030405060708090a0b0c0d0e0f101112131415161775dcd53049bf2dd0859c662966cce258d1988b75";
    assert_eq!(
        secret.open_from(&from, [2; 16], KEY_CHANGE_INFO, &hex(sealed)),
        Ok(b"kept".to_vec())
    );
}
