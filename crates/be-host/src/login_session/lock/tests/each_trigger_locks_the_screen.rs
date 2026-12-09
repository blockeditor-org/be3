use super::*;

#[test]
fn each_trigger_locks_the_screen() {
    for trigger in [
        Trigger::Menu,
        Trigger::Root,
        Trigger::Logind,
        Trigger::Sleep,
        Trigger::Idle,
    ] {
        let mut lock = Lock::default();
        assert!(!lock.locked());
        assert!(lock.lock(trigger), "{trigger:?} locks");
        assert!(lock.locked());
        assert!(
            !lock.lock(Trigger::Root),
            "locking again changes nothing"
        );
        assert!(!lock.checking() && lock.refused().is_none());
    }
}
