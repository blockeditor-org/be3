use be_wasm_root_api::{PushAnswer, PushAskKind};

use super::*;

/// The distributor's address, as the server pushes to it.
const ADDRESS: &str = "https://fcm.googleapis.com/fcm/send/device";

/// The distributor's address given while the server is away is kept but not registered; once the
/// stack's instance connects again, it registers the address it kept by itself, as it does for each
/// organization it opens, with no ask of the platform's (`PushSync::Subscribe`, which Android's host
/// ignores).
#[test]
fn a_root_run_without_a_ui_registers_the_distributors_endpoint_again_once_its_stack_connects() {
    let mut running = in_host_as(be_host::BE_ROOT, Setup::default(), true, Some(Vec::new()));
    let account = running.account.expect("it started signed in");
    running.host.drive(&["settle"]);
    running.seams.server().offline(true);
    running.host.drive(&["offline"]);

    running
        .host
        .program_mut()
        .ask_push(PushAskKind::Address(Some(ADDRESS.to_owned())));
    running.host.drive(&["settle"]);
    let answers = running.host.program_mut().take_push_answers();
    assert!(
        matches!(answers.as_slice(), [(_, PushAnswer::Done(Err(_)))]),
        "with the server away, the address is kept but not registered: {answers:?}"
    );
    assert!(
        running.seams.server().push_addresses(account).is_empty(),
        "the server holds no endpoint yet"
    );

    running.seams.server().offline(false);
    running.host.drive(&["network"]);
    running.host.drive(&["settle"]);
    assert_eq!(
        running.seams.server().push_addresses(account),
        [ADDRESS],
        "the instance registered the address it kept once it connected"
    );
}
