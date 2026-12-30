use super::*;

/// The server withholds the sender's revocation, and the key names it as the head, so that the
/// key would count as made after it once it is served. Neither a stranger's nor a contact's is
/// trusted by a log that does not reach the head it names, this run or as kept from an earlier
/// one; an honest key made on a newer log than this device read is, once it is read.
#[test]
fn a_key_naming_a_head_the_log_does_not_reach_waits_for_it() {
    for contact in [false, true] {
        for restarted in [false, true] {
            let start = |case: &JudgedKey, log: &[Step]| {
                let device = case.device();
                let kept = device.note_log(BLOCK, &case.check(log), log, device.marks());
                let device = match restarted {
                    true => {
                        let device = case.device();
                        device.set_kept_logs([(BLOCK, kept.expect("a first log is kept"))]);
                        device
                    }
                    false => device,
                };
                if contact {
                    device.set_contacts([(SENDER, case.sender.public())]);
                }
                device
            };
            let at = format!("a contact {contact}, restarted {restarted}");

            let mut case = JudgedKey::new();
            let short = case.log.clone();
            case.lower_sender(Level::None);
            let device = start(&case, &short);
            device.absorb(case.from_sender(case.head()));
            assert!(!device.trusted(KEY), "the revocation is withheld: {at}");
            case.read(&device, &case.log);
            assert!(!device.trusted(KEY), "its sender was revoked: {at}");

            let mut case = JudgedKey::new();
            let short = case.log.clone();
            let other = RecoveryPhrase::generate().secret().identity();
            case.grant(OTHER, other, Level::View);
            let device = start(&case, &short);
            device.absorb(case.from_sender(case.head()));
            assert!(!device.trusted(KEY), "its head is not read yet: {at}");
            case.read(&device, &case.log);
            assert!(device.trusted(KEY), "its head is read: {at}");

            let device = start(&case, &case.log);
            device.absorb(case.from_sender(case.head()));
            assert!(device.trusted(KEY), "its head was read before: {at}");
        }
    }
}
