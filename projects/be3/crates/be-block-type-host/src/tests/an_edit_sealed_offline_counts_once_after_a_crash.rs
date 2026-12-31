use super::fleet::{Step::*, *};

/// A device that had no copy of the order seals an edit offline and
/// crashes: opened again, it takes the edit it kept as in that seal.
#[test]
fn an_edit_sealed_offline_counts_once_after_a_crash() {
    let steps = [Away(0, true), Settle, Add(0), Tell(0, Told::Seal), Crash(0)];
    if let Err(why) = run(&steps) {
        panic!("{why}");
    }
}
