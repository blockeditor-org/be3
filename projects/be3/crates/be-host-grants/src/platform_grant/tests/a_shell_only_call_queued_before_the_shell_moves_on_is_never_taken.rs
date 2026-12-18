use be_sdk_api::{ScreenInput, requested};

use super::*;

fn set_screen_input() -> Vec<u8> {
    be_sdk_api::ops::wire::encode::<be_sdk_api::ops::wire::Schema, _>(
        &be_sdk_api::desktop::displays::__args::DisplaysSetScreenInputArgs {
            input: ScreenInput {
                walls: Vec::new(),
                regions: Vec::new(),
            },
        },
    )
}

/// The shell's own call is queued only while the instance is the shell, checked under its part's
/// lock, and one queued before the shell moves on is dropped as it does, before the platform
/// takes it: a demoted instance has none of the shell's calls taken.
#[test]
fn a_shell_only_call_queued_before_the_shell_moves_on_is_never_taken() {
    if !cfg!(target_os = "linux") {
        return;
    }
    naming_the_shell();
    let root = fresh_root();
    let mut ends = Ends::granted_as("be3:desktop", &desktop(), root, 1);
    let method = be_sdk_api::desktop::displays::__args::DISPLAYS_SET_SCREEN_INPUT;

    grant_shell(&desktop(), root, 1, true);
    let (queued, _) = ends.start(None, method, set_screen_input());
    assert!(
        matches!(ends.completed().as_slice(), [(op, Outcome::Ok(_))] if *op == queued),
        "the shell's call is queued"
    );
    grant_shell(&desktop(), root, 1, false);
    assert!(
        be_host_base::watches::take_calls(requested::set_screen_input).is_empty(),
        "dropped as the shell moved on, before the platform took it"
    );

    let (refused, _) = ends.start(None, method, set_screen_input());
    assert!(
        matches!(ends.completed().as_slice(), [(op, Outcome::Err(OpError::Denied))] if *op == refused),
        "no longer the shell, it is refused"
    );
    assert!(be_host_base::watches::take_calls(requested::set_screen_input).is_empty());
}
