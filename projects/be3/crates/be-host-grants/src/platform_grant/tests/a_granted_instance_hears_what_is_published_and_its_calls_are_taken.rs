use be_sdk_api::{PowerAction, requested};

use super::*;

/// An instance granted `be3:desktop` hears a watch's value as it opens it and each change the
/// host publishes after, its calls reach the platform's parts (`watches::take_calls`), and the
/// shell's own watches are refused it while it is not the shell. Its interface let go, the host
/// forgets what it watched. Linux only: the host offers nothing of the extension elsewhere.
#[test]
fn a_granted_instance_hears_what_is_published_and_its_calls_are_taken() {
    if !cfg!(target_os = "linux") {
        return;
    }
    let power = be_sdk_app_host::published::watching(be_sdk_api::PowerWatch::OPEN).unwrap();
    be_host_base::watches::publish_encoded(power.open, vec![1]);
    let mut ends = Ends::granted("be3:desktop");

    let (open, accepted) = ends.start(None, power.open, Vec::new());
    assert!(accepted, "its watch is the grant's");
    assert!(be_host_base::watches::watched::<be_sdk_api::PowerWatch>());
    let (next, _) = ends.start(Some(open), power.next, Vec::new());
    let completed = ends.completed();
    assert!(
        matches!(completed.as_slice(), [(op, Outcome::Ok(value))] if *op == next && value.as_ref() == [1]),
        "told what was published as it opened: {completed:?}"
    );

    let (next, _) = ends.start(Some(open), power.next, Vec::new());
    assert!(ends.completed().is_empty(), "nothing new yet");
    be_host_base::watches::publish_encoded(power.open, vec![2]);
    let completed = ends.completed();
    assert!(
        matches!(completed.as_slice(), [(op, Outcome::Ok(value))] if *op == next && value.as_ref() == [2]),
        "told each change: {completed:?}"
    );

    let args = be_sdk_api::ops::wire::encode::<be_sdk_api::ops::wire::Schema, _>(
        &be_sdk_api::desktop::power::__args::PowerRequestArgs {
            action: PowerAction::Lock,
        },
    );
    let (call, accepted) = ends.start(
        None,
        be_sdk_api::desktop::power::__args::POWER_REQUEST,
        args,
    );
    assert!(accepted);
    assert!(
        matches!(ends.completed().as_slice(), [(op, Outcome::Ok(_))] if *op == call),
        "the call is answered at once"
    );
    assert_eq!(
        be_host_base::watches::take_calls(requested::power),
        [PowerAction::Lock]
    );

    let screen = be_sdk_app_host::published::watching(be_sdk_api::ScreenInputWatch::OPEN).unwrap();
    let (refused, _) = ends.start(None, screen.open, Vec::new());
    assert!(
        matches!(ends.completed().as_slice(), [(op, Outcome::Err(OpError::Denied))] if *op == refused),
        "the shell's own watch is not its"
    );

    drop(ends);
    assert!(
        !be_host_base::watches::watched::<be_sdk_api::PowerWatch>(),
        "let go, it is forgotten"
    );
}
