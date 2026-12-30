use super::*;

/// A stranger seals another secret, or another head, under the id of a key a contact made. What
/// the contact sealed stands, whether the stranger's was taken before it, waited meanwhile or
/// came after.
#[test]
fn a_strangers_secret_never_replaces_a_vouched_key_under_its_id() {
    for order in ["taken first", "waiting", "after"] {
        let mut case = JudgedKey::new();
        let made = case.head();
        case.lower_sender(Level::View);
        let hidden = case.log.len() - 1;
        let maker = RecoveryPhrase::generate().secret();
        case.grant(OTHER, maker.identity(), Level::Edit);
        let genuine = case.sealed((OWNER, &case.owner), 1, made);
        let forged = case.sealed((OTHER, &maker), 9, case.head());
        let device = case.device();
        device.set_contacts([(OWNER, case.owner.public())]);
        // It hides whom it lowered, so it vouches for no stranger's key, which is only read with.
        case.read(&device, &case.reduced(hidden));
        let take = || device.take_escrowed(KEY, case.root(), false, false);
        if order != "after" {
            device.absorb(forged.clone());
        }
        if order == "taken first" {
            take();
            assert!(device.has(KEY) && !device.trusted(KEY));
        }
        device.absorb(genuine);
        device.absorb(forged);
        take();
        assert!(device.trusted(KEY));
        let held = device.ring().get(KEY).expect("it is held");
        let sealed = held == be_block_store::ContentKey::from_bytes([1; 32]);
        assert!(
            sealed && device.outdated(KEY, BLOCK),
            "the stranger's {order}"
        );
    }
}
