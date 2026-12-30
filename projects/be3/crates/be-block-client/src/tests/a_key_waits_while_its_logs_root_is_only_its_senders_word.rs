use super::*;

/// A root only the sender vouches for makes no key trusted. Once this device pins it by another
/// way, the key that waited is.
#[test]
fn a_key_waits_while_its_logs_root_is_only_its_senders_word() {
    let case = JudgedKey::new();
    let device = case.unpinned();
    device.pin_vouched(BLOCK, case.root());
    device.absorb(case.from_sender(case.head()));
    case.read(&device, &case.log);
    assert!(!device.trusted(KEY), "the root is weak");
    device.pin_root(BLOCK, case.root());
    device.absorb(KeySet::default());
    assert!(device.trusted(KEY), "the root is pinned");
}
