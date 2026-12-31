use super::fleet::{Step::*, *};

/// The server holds a device's first edit in a seal and never answered its next. The device crashes
/// offline: connected again it joins the session, where the edit it kept is sent.
#[test]
fn a_block_whose_last_edit_was_never_answered_joins_after_a_crash() {
    let steps = [Add(0), Settle, Add(0), Away(0, true), Crash(0)];
    if let Err(why) = run(&steps) {
        panic!("{why}");
    }
}
