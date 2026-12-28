use sha2::Digest;

use super::*;

const COMPANY: [u8; 16] = [5; 16];
const BLOCK: [u8; 16] = [5; 16];

fn recorded(text: &str) -> Vec<u8> {
    hex::decode(text).unwrap()
}

fn phrase() -> RecoveryPhrase {
    let words = "legal winner thank year wave sausage worth useful legal winner thank yellow";
    RecoveryPhrase::parse(words).unwrap()
}

/// The words of a phrase and the entropy they stand for are BIP 39's own: its English list, as it
/// is published, and one of its test vectors.
#[test]
fn the_words_of_a_phrase_are_what_they_were_before() {
    let list: String = (bip39::Language::English.word_list().iter())
        .map(|word| format!("{word}\n"))
        .collect();
    assert_eq!(
        hex::encode(Sha256::digest(list)),
        "2f5eed53a4727b4bf8880d8f3f199efc90e58503646d9ff8eff3a2ed3b24dbda"
    );
    assert_eq!(phrase().entropy, [0x7f; 16]);
}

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
            Own::Pin(COMPANY),
            "01000102030405060708090a0b0c0d0e0f1011121314151617c2a2537c6157f1ddfbc052414aec7b4b97213fd7",
        ),
    ] {
        let opened = secret.open_own(kind, &recorded(sealed));
        assert_eq!(opened, Ok(b"kept".to_vec()), "{kind:?}");
    }

    // A key change from an account whose secret is 0x11 throughout, by an ephemeral one of 0x22.
    let from = Party {
        account: [1; 16],
        public: RecoverySecret::from_bytes([0x11; 32]).public(),
    };
    let sealed = "010faa684ed28867b97f4a6a2dee5df8ce974e76b7018e3f22a1c4cf2678570f20000102030405060708090a0b0c0d0e0f101112131415161775dcd53049bf2dd0859c662966cce258d1988b75";
    assert_eq!(
        secret.open_from(&from, [2; 16], KEY_CHANGE_INFO, &recorded(sealed)),
        Ok(b"kept".to_vec())
    );
}

#[test]
fn what_a_code_makes_is_what_it_was_before() {
    let code = InviteCode::parse("000G40R40M30E209185GR38E1W8124GK2GAHC5RR").unwrap();
    assert_eq!(code.to_bytes(), std::array::from_fn(|at| at as u8));
    assert_eq!(
        hex::encode(code.lookup()),
        "0c8368b8aaeca4b008721a638e60b9e8"
    );
    assert_eq!(
        hex::encode(code.invitation_key(COMPANY).0),
        "eaa183330a354be85ed3251ba625f0317509d885f35e0080d9c2329e435d2789"
    );
    assert_eq!(
        hex::encode(code.share_key(BLOCK).0),
        "e0b80d6e7da668ccf7618dac0dea29ff00cf49338a490395bf6de0d72cd7fdb0"
    );

    let kept = Ok(b"kept".to_vec());
    let share = "01000102030405060708090a0b0c0d0e0f101112131415161767808aad40a5f22e83d3ee44ae9c2c16391f03cb";
    assert_eq!(code.open_share(BLOCK, &recorded(share)), kept);
    let escrow = "01000102030405060708090a0b0c0d0e0f10111213141516179d545bc4fed2087816ff09340008adcda07d8c13";
    assert_eq!(code.open_escrow(COMPANY, &recorded(escrow)), kept);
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
        assert_eq!(code.open(role.context(), &recorded(sealed)), kept, "{role:?}");
    }
}
