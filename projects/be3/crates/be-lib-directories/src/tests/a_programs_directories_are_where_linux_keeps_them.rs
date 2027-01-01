use super::*;

/// The environment the directories are read from is the process's, so this is the crate's only
/// test.
#[test]
fn a_programs_directories_are_where_linux_keeps_them() {
    let set = |name: &str, value: &str| {
        // unsafe(env)
        unsafe { std::env::set_var(name, value) }
    };
    let directories = |configuration: &str, data: &str, state: &str| {
        Some(Directories {
            configuration: configuration.into(),
            data: data.into(),
            state: state.into(),
        })
    };
    set("HOME", "/home/ada");
    // One that is not absolute is as if it were not set.
    for name in ["XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_STATE_HOME"] {
        set(name, "here");
    }
    assert_eq!(
        Directories::of("Be-Host"),
        directories(
            "/home/ada/.config/be-host",
            "/home/ada/.local/share/be-host",
            "/home/ada/.local/state/be-host",
        )
    );
    set("XDG_CONFIG_HOME", "/configuration");
    set("XDG_DATA_HOME", "/data");
    set("XDG_STATE_HOME", "/state");
    assert_eq!(
        Directories::of("be-host"),
        directories("/configuration/be-host", "/data/be-host", "/state/be-host")
    );
}
