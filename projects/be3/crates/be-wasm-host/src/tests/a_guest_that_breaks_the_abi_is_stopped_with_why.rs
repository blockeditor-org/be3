use super::*;
use be_wasm_capabilities_testing::unruly;

/// The guest `unruly.wat`, stepped with the rule it breaks and then a frame.
fn stepped(rule: u8) -> (Result<(), String>, Vec<Vec<u8>>) {
    let mut app = Host::pure()
        .unwrap()
        .load_bytes(include_str!("unruly.wat").as_bytes())
        .unwrap();
    app.start().unwrap();
    app.deliver(vec![vec![rule], vec![7, 8]]);
    let outcome = app.step();
    (outcome, app.take_outbound())
}

/// be-wasm-root-web-testing's page holds the browser's hosts to the same.
#[test]
fn a_guest_that_breaks_the_abi_is_stopped_with_why() {
    for (rule, why) in unruly::STOPPED {
        let failure = stepped(rule).0.unwrap_err();
        assert!(failure.contains(why), "{rule}: {failure}");
    }
    let (outcome, sent) = stepped(unruly::GROWS);
    assert_eq!(outcome, Ok(()));
    assert_eq!(sent, [[7, 8]], "written where the grown memory has room");
}
