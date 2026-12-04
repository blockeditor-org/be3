use super::*;

/// The host grants an app's instance an extension only where the app's manifest names it, and
/// only an extension: what the root asks is checked here, not taken on its word.
#[test]
fn an_extension_is_granted_only_to_an_app_that_names_it_on_a_host_that_offers_it() {
    assert!(
        grant(&app(&[]), "be3:desktop", 0, 0).is_err(),
        "the manifest names no extension"
    );
    assert!(
        grant(&app(&["be3:desktop"]), "be3:unknown", 0, 0).is_err(),
        "no such extension"
    );
    assert_eq!(
        grant(&app(&["be3:desktop"]), "be3:desktop", 0, 0).is_ok(),
        cfg!(target_os = "linux"),
        "granted where the host offers some of it: on Linux"
    );
}
