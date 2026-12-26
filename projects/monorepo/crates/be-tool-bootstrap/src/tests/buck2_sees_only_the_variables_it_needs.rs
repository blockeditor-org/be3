use super::*;

#[test]
fn buck2_sees_only_the_variables_it_needs() {
    let own = |names: &[&str]| {
        names
            .iter()
            .map(|name| ((*name).into(), "here".into()))
            .collect::<Vec<(std::ffi::OsString, std::ffi::OsString)>>()
    };
    let names = |environment: Vec<(std::ffi::OsString, std::ffi::OsString)>| {
        environment
            .into_iter()
            .map(|(name, value)| format!("{}={}", name.display(), value.display()))
            .collect::<Vec<_>>()
    };
    let set = own(&[
        "HOME",
        "PATH",
        "CFLAGS",
        "CARGO_ENCODED_RUSTFLAGS",
        "PKG_CONFIG",
        "BE3_AGENT_CREDENTIALS",
        "GH_TOKEN",
        "https_proxy",
        "SystemRoot",
    ]);
    assert_eq!(
        names(buck2::environment(set.clone().into_iter(), false)),
        [
            "HOME=here",
            "https_proxy=here",
            "PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"
        ]
    );
    assert_eq!(
        names(buck2::environment(set.into_iter(), true)),
        [
            "HOME=here",
            "PATH=here",
            "https_proxy=here",
            "SystemRoot=here"
        ]
    );
}
