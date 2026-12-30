use super::*;

/// The sender takes a new phrase, and whoever holds the old one seals a key by it, naming the
/// head after. The server shows the change reduced, so that it does not tell whose it is: the key
/// waits, and the whole log refuses it. Where the change hidden was another's, an honest key
/// waits too, and the whole log vouches for it.
#[test]
fn a_key_waits_while_the_log_hides_whose_phrase_was_replaced() {
    let mut case = JudgedKey::new();
    let old = case.sender.clone();
    case.sender = case.retire(SENDER, &old);
    let hidden = case.log.len() - 1;
    let device = case.device();
    device.absorb(case.sealed((SENDER, &old), 7, case.head()));
    case.read(&device, &case.reduced(hidden));
    assert!(!device.trusted(KEY), "the log hides whose it was");
    case.read(&device, &case.log);
    assert!(!device.trusted(KEY), "sealed by a replaced phrase");

    let mut case = JudgedKey::new();
    let victim = case.victim.clone();
    case.retire(VICTIM, &victim);
    let hidden = case.log.len() - 1;
    let device = case.device();
    device.absorb(case.from_sender(case.head()));
    case.read(&device, &case.reduced(hidden));
    assert!(!device.trusted(KEY), "the log hides whose it was");
    case.read(&device, &case.log);
    assert!(device.trusted(KEY), "it was not the sender's");
}
