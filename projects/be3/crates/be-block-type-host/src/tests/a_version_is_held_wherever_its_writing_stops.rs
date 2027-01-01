use fleet::Carries;
use fleet::attaching::*;

use super::*;

/// Once a local account wrote that it holds a version of a repository, it does, wherever the
/// process ends after that: attached, the server has it.
#[test]
fn a_version_is_held_wherever_its_writing_stops() {
    let (mut writes, mut held) = (0, false);
    loop {
        let mut device = Attaching::new();
        device.elsewhere(make_own);
        let made = device
            .run(async |accounts| text(&accounts.local, "repository", BlockParent::Root).await);
        let repository = made.expect("a local account waits for no network");
        let (version, within) = device.run_until(writes, Carries::Everything, async |accounts| {
            hold_version(&accounts.local, repository).await
        });
        let version = version.expect("a local account waits for no network");
        device.run(async |accounts| accounts.attach().await);
        let there = device.elsewhere(async |online| {
            online.refresh_keys(None).await.expect("its keys are read");
            let fetched = online.try_fetch(version).await;
            fetched.expect("the server answers")
        });
        assert!(there || !held, "lost after {writes} writes");
        held |= there;
        if !within {
            break;
        }
        writes += 1;
    }
    assert!(held && writes > 2, "it wrote only {writes} times");
}
