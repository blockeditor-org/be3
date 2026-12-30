use super::*;

/// A key an editor who does not administer the organization sealed to its escrow is judged by the
/// block's log as one sealed to this account is: trusted from one the log grants Edit as of the
/// head it names, once it shows that openly, and never from another.
#[test]
fn a_key_an_editor_escrowed_is_vouched_for_by_its_blocks_log() {
    let escrowed = |case: &JudgedKey, by: &RecoverySecret, head: EntryHash| {
        let device = case.device();
        let (escrow, _) = device.mint_escrow(case.root()).unwrap();
        let to = Party {
            account: escrow.id.into_bytes(),
            public: RecoveryPublic(escrow.public),
        };
        let heads = Heads {
            block: Some(head),
            organization: None,
        };
        let under = (WrappedBy::Key(escrow.id), to);
        device.absorb(case.wrapped((SENDER, by), under, 7, heads));
        device
    };
    let case = JudgedKey::new();
    let device = escrowed(&case, &case.sender, case.head());
    assert!(!device.trusted(KEY), "before its log was read");
    case.read(&device, &case.log);
    assert!(device.trusted(KEY), "granted Edit");

    let stranger = RecoveryPhrase::generate().secret();
    let device = escrowed(&case, &stranger, case.head());
    case.read(&device, &case.log);
    assert!(!device.trusted(KEY), "sealed by another key");

    let mut case = JudgedKey::new();
    let short = case.log.clone();
    case.lower_sender(Level::None);
    let device = escrowed(&case, &case.sender, case.head());
    case.read(&device, &short);
    assert!(!device.trusted(KEY), "the revocation is withheld");
    case.read(&device, &case.reduced(short.len()));
    assert!(!device.trusted(KEY), "the revocation is hidden");
    case.read(&device, &case.log);
    assert!(!device.trusted(KEY), "its sender was revoked");
}
