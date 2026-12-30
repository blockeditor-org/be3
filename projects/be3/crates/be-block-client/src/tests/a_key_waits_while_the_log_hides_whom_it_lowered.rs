use super::*;

/// The server shows an editor the sender's revocation reduced, so that it does not tell whose it
/// is, and the sender seals a key naming the head after it. It waits, and the whole log refuses
/// it. An honest key that waited so, as another's lowering was hidden, is trusted by the whole
/// log, as for a reader who may edit since.
#[test]
fn a_key_waits_while_the_log_hides_whom_it_lowered() {
    let mut case = JudgedKey::new();
    case.lower_sender(Level::None);
    let hidden = case.log.len() - 1;
    let device = case.device();
    device.absorb(case.from_sender(case.head()));
    case.read(&device, &case.reduced(hidden));
    assert!(
        !device.trusted(KEY),
        "the log hides its sender's revocation"
    );
    case.read(&device, &case.log);
    assert!(!device.trusted(KEY), "its sender was revoked");

    let mut case = JudgedKey::new();
    let other = RecoveryPhrase::generate().secret().identity();
    case.grant(OTHER, other, Level::Edit);
    case.grant(OTHER, other, Level::None);
    let hidden = case.log.len() - 1;
    let mut path = case.reduced(hidden);
    path[hidden - 1] = Step::Reduced(path[hidden - 1].entry().unwrap().reduced());
    let device = case.device();
    device.absorb(case.from_sender(case.head()));
    case.read(&device, &path);
    assert!(!device.trusted(KEY), "the log hides whom it lowered");
    case.read(&device, &case.log);
    assert!(device.trusted(KEY), "the whole log shows its sender edits");
}
