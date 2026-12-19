use super::*;

/// The host serves an instance what its root grants it, of any app: the root decides from the
/// app's manifest, and the host refuses only a name that is no extension. One it offers nothing
/// of is granted as nothing, which the app runs without.
#[test]
fn an_extension_is_served_as_granted_where_the_host_offers_it() {
    assert!(
        grant("be3:unknown", fresh_root(), 1, false).is_err(),
        "no such extension"
    );
    let granted = grant("be3:desktop", fresh_root(), 1, false);
    assert!(granted.is_ok(), "granted by the root, it is served");
    assert_eq!(
        granted.is_ok_and(|interface| interface.is_some()),
        cfg!(target_os = "linux"),
        "an interface where the host offers some of it, on Linux; elsewhere none, which the \
         app runs without"
    );
}
