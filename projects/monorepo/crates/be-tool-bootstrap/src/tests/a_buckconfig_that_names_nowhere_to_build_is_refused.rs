use crate::server::says_where_to_build;

/// A person's .buckconfig.local replaces the generated file, so one that only sets something else
/// is refused before buck2 starts, rather than failing every action.
#[test]
fn a_buckconfig_that_names_nowhere_to_build_is_refused() {
    let refused = says_where_to_build("[monorepo]\nremote_priority = -300\n").unwrap_err();
    assert!(refused.starts_with(".buckconfig.local replaces target/build-server.buckconfig"));
    for theirs in [
        "[buck2_re_client]\nengine_address = build.example:443\n",
        "[build]\nexecution_platforms=root//projects/monorepo/buck/platforms:execution_platforms_local\n",
    ] {
        says_where_to_build(theirs).unwrap();
    }
}
