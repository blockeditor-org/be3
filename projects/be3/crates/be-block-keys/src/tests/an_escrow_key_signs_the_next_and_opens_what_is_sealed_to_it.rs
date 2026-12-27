use super::*;

#[test]
fn an_escrow_key_signs_the_next_and_opens_what_is_sealed_to_it() {
    let first = EscrowSecret::generate();
    let second = EscrowSecret::generate();
    let kept = EscrowSecret::from_bytes(first.to_bytes());
    assert_eq!(kept.public(), first.public());
    assert_ne!(first.public(), second.public());

    let maker = RecoveryPhrase::generate().secret();
    let epoch = |public: RecoveryPublic, previous: u8| Statement::Escrow {
        organization: ORGANIZATION,
        previous: [previous; 16],
        maker: [1; 16],
        id: [2; 16],
        epoch: 2,
        public: public.0,
        head: [3; 32],
    };
    let next = epoch(second.public(), 1);
    let signature = maker.sign(&next);
    let signing = maker.signing();
    assert!(signing.verifies(&next, &signature));
    let other = RecoveryPhrase::generate().secret().signing();
    assert!(!other.verifies(&next, &signature));
    assert!(!signing.verifies(&epoch(first.public(), 1), &signature));
    assert!(
        !signing.verifies(&epoch(second.public(), 9), &signature),
        "it follows the epoch it was chained to"
    );

    let sender = RecoveryPhrase::generate().secret();
    let from = Party {
        account: [1; 16],
        public: sender.public(),
    };
    let to = Party {
        account: [7; 16],
        public: first.public(),
    };
    let sealed = sender
        .seal_for(from.account, &to, b"key", &[9u8; 32])
        .unwrap();
    assert_eq!(
        first.open_from(&from, to.account, b"key", &sealed).unwrap(),
        [9u8; 32]
    );
    assert!(
        second
            .open_from(&from, to.account, b"key", &sealed)
            .is_err()
    );
    let other = Party {
        account: [2; 16],
        public: RecoveryPhrase::generate().secret().public(),
    };
    assert!(
        first
            .open_from(&other, to.account, b"key", &sealed)
            .is_err(),
        "a wrap opens only as from the sender who sealed it"
    );
}
