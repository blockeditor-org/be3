use super::*;

use be_sdk_api::PowerAction;

/// A published interface (be3:desktop's) is an `#[interface]` protocol, so the host acknowledges
/// a call of it in that protocol's encoding: an app that awaits the acknowledgement, rather than
/// detaching it, hears it.
#[test]
fn a_published_call_is_acknowledged_in_its_protocols_encoding() {
    crate::run_as_desktop(true);
    let mut instances = placed();
    instances.set_shell(Some(INSTANCE));
    instances.next_screens(PASS);
    instances.take_answers();

    assert!(host_call(
        &mut instances,
        be_sdk_api::desktop::power::__args::POWER_REQUEST,
        &be_sdk_api::desktop::power::__args::PowerRequestArgs {
            action: PowerAction::Suspend,
        },
    ));
    let [(_, outcome)]: [_; 1] = instances
        .take_answers()
        .try_into()
        .expect("the call is acknowledged once");
    assert_eq!(
        outcome.decode_as::<be_sdk_api::ops::wire::Schema, ()>(),
        Ok(()),
        "the acknowledgement decodes as the app's ticket reads it"
    );
}
