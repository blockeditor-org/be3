use super::*;
use crate::login_session::{ScreenLock, Trigger};
use be_host_base::host_state::HostStateStore;

/// The root routes input over the layers it drew last, so what is typed between the lock and the
/// frame that draws the lock screen would reach what is beneath it.
#[test]
fn input_waits_while_the_lock_screen_is_not_drawn_yet() {
    let store = HostStateStore::open(":memory:").expect("the host state opens");
    let mut core = Platform::new(store);
    core.screen_lock = Some(ScreenLock::start());
    let mut shown = Shown::default();
    assert!(!shown.holds_input(&core), "unlocked, none waits");

    let lock = core.screen_lock.as_mut().expect("a lock");
    lock.lock(Trigger::Root);
    assert!(shown.holds_input(&core));
    shown.lock_drawn = true;
    assert!(!shown.holds_input(&core), "the lock screen takes it");
}
