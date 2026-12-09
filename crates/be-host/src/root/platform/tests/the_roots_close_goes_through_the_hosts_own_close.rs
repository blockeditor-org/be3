use super::*;

/// The root's Close is the host's own close (`UiCommand::CloseApp`), which asks the login
/// session's power, so a login session logs out, rather than the window closing outright.
#[test]
fn the_roots_close_goes_through_the_hosts_own_close() {
    let commands = host_command(HostCommand::Close);
    assert!(
        matches!(commands.as_slice(), [crate::ui::UiCommand::CloseApp]),
        "{commands:?}"
    );
}
