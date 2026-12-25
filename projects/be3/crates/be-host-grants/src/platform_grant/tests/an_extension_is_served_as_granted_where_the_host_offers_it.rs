use super::*;

/// The host serves an instance what its spawner grants it, of any app: the root decides from the
/// app's manifest. An extension it offers nothing of is granted as nothing, which the app runs
/// without.
#[test]
fn an_extension_is_served_as_granted_where_the_host_offers_it() {
    let offers = |extension| platform()(extension, fresh_instance(), false).is_some();
    assert!(!offers("be3:unknown"), "no host offers it");
    assert_eq!(
        offers("be3:desktop"),
        cfg!(target_os = "linux"),
        "an interface where the host offers some of it, on Linux; elsewhere none, which the \
         app runs without"
    );
}
