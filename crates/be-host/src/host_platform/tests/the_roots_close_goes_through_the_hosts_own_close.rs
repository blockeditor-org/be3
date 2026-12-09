use beui::native::Context;
use beui_host::native::SkrifaFonts;

use super::*;

/// The root's Close (`ask-host`'s `close`) is the host's own close, which asks the login
/// session's power (`Platform::close_requested`), so a login session logs out first, and then
/// closes the window; it asks the person nothing more about changes not saved, which the root
/// asked about already.
#[test]
fn the_roots_close_goes_through_the_hosts_own_close() {
    let mut platform =
        Platform::new(HostStateStore::open(":memory:").expect("the host state opens"));
    platform.discard_answered = true;
    let context = Context::new(SkrifaFonts::default());

    let output = context.run(|context| {
        platform.ask_host(context, be_wasm_root_api::HostCommand::Close);
    });

    assert!(
        output.close_requested,
        "with no login session to log out of, the window closes"
    );
    assert!(
        !platform.discard_answered,
        "the next close asks again, as a log out cancelled would"
    );
}
