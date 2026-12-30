use super::*;

/// The server shows an editor the sender's revocation reduced, so that it does not tell whose it
/// is, and the sender, a contact or not, seals a key naming the head after it. Presence alone is
/// relayed under it, and the whole log refuses it. An honest key that waited so, as another's
/// lowering was hidden, is trusted by the whole log, as for a reader who may edit since. What a
/// restarted device kept of a path doesn't say what that hid: a contact's key goes no further by it.
#[test]
fn a_key_waits_while_the_log_hides_whom_it_lowered() {
    for contact in [false, true] {
        for restarted in [false, true] {
            let at = format!("a contact {contact}, restarted {restarted}");
            // A device shown `path`, and then the key.
            let shown = |case: &JudgedKey, path: &[Step]| {
                let start = |kept| {
                    let device = case.device();
                    device.set_kept_logs(kept);
                    if contact {
                        device.set_contacts([(SENDER, case.sender.public())]);
                    }
                    device
                };
                let device = start(None);
                let kept = device.note_log(BLOCK, &case.check(path), path, device.marks());
                let device = match restarted {
                    true => start(Some((BLOCK, kept.expect("a first log is kept")))),
                    false => device,
                };
                device.absorb(case.from_sender(case.head()));
                device
            };

            let mut case = JudgedKey::new();
            case.lower_sender(Level::None);
            let hidden = case.log.len() - 1;
            case.grant(Uuid::from_u128(8), case.owner.identity(), Level::View);
            let path = case.reduced(hidden);
            let device = shown(&case, &path);
            let relays = contact || !restarted;
            assert!(!device.trusted(KEY), "the revocation is hidden: {at}");
            assert_eq!(device.relays(KEY), relays, "for presence: {at}");
            case.read(&device, &case.log);
            assert!(!device.trusted(KEY), "its sender was revoked: {at}");
            assert!(!device.relays(KEY), "nor for presence: {at}");

            let mut case = JudgedKey::new();
            let other = RecoveryPhrase::generate().secret().identity();
            case.grant(OTHER, other, Level::Edit);
            case.grant(OTHER, other, Level::None);
            let hidden = case.log.len() - 1;
            case.grant(Uuid::from_u128(8), case.owner.identity(), Level::View);
            let mut path = case.reduced(hidden);
            path[hidden - 1] = Step::Reduced(path[hidden - 1].entry().unwrap().reduced());
            let device = shown(&case, &path);
            assert!(!device.trusted(KEY), "it hides whom it lowered: {at}");
            assert_eq!(device.relays(KEY), relays, "for presence: {at}");
            case.read(&device, &case.log);
            assert!(device.trusted(KEY), "its sender edits: {at}");
            assert!(!device.relays(KEY), "it is good for all: {at}");
        }
    }
}
