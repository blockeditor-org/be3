use super::*;

use be_wasm_capabilities_api::net::{MAX_WAITING_SENDS, MESSAGE_WEIGHT};

/// A socket holds at most `MAX_WAITING_SENDS` of what it was sent and has not handed on: a send
/// past it, to a socket that never opens, is refused while the rest wait. And it holds at most
/// `MAX_WAITING_HEARD` of what it heard that its instance did not take: a socket that hears past
/// it ends, failed, once its instance took what it held.
#[test]
fn what_waits_on_a_socket_is_bounded() {
    let mut pump = Pump::granting(Capabilities {
        net: Some(Arc::new(Loopback)),
        ..Capabilities::default()
    });
    let bytes = 1 << 20;
    let fit = MAX_WAITING_SENDS / (bytes + MESSAGE_WEIGHT);
    let reported = pump.run(async move {
        let instance = guest::sandbox::Instance::new(
            capabilities_app(),
            Config {
                grants: vec![api::Grant::Net],
                ..app_config()
            },
        );
        reports(
            &instance,
            &[
                &format!("sends {} {bytes} wss://{SILENT}.example.com/", fit + 1),
                &format!("drain wss://{FLOOD}.example.com/"),
            ],
        )
        .await
    });
    assert_eq!(reported.len(), 2, "{reported:?}");
    assert!(
        reported[0].starts_with("refused"),
        "the send past the bound is refused: {reported:?}"
    );
    // The first, taken as it arrived, and the ones held.
    let heard = flood_fits() + 1;
    assert!(
        reported[1].starts_with(&format!("heard {heard} then failed")),
        "the socket that heard past the bound ended once what it held was taken: {reported:?}"
    );
}
