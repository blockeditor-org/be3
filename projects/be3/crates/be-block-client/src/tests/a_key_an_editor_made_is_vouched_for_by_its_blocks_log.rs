use super::*;

/// An editor who is no contact makes a key: it is trusted by a log this device pinned the root
/// of, once it read it, which holds the head the key names. Never from one the log grants
/// nothing or View, nor by another key than the one it names for them.
#[test]
fn a_key_an_editor_made_is_vouched_for_by_its_blocks_log() {
    let case = JudgedKey::new();
    let device = case.device();
    device.absorb(case.from_sender(case.head()));
    assert!(!device.trusted(KEY), "before its log was read");
    case.read(&device, &case.log);
    assert!(device.trusted(KEY), "granted Edit");

    let stranger = RecoveryPhrase::generate().secret();
    for (what, from) in [
        ("granted nothing", (OTHER, &stranger)),
        ("sealed by another key", (SENDER, &stranger)),
    ] {
        let device = case.device();
        device.absorb(case.sealed(from, 7, case.head()));
        case.read(&device, &case.log);
        assert!(!device.trusted(KEY), "{what}");
    }

    let mut case = JudgedKey::new();
    case.lower_sender(Level::View);
    let device = case.device();
    device.absorb(case.from_sender(case.head()));
    case.read(&device, &case.log);
    assert!(!device.trusted(KEY), "granted View");
}
