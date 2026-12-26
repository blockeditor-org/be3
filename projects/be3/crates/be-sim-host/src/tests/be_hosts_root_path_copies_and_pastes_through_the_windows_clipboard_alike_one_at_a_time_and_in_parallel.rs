use super::*;

/// What be-root's field for a new account's name copies once it pasted the window's clipboard, through drive's
/// `clipboard`, and the tree then.
fn copied(run: Run) -> (String, String) {
    let mut running = in_host(run);
    let host = &mut running.host;
    host.drive(&["settle"]);
    host.drive(&["click", "Button \"Add account\""]);
    host.drive(&["click", "#account.local"]);
    host.drive(&["click", "#account.name"]);
    host.drive(&["clipboard", "pasted"]);
    host.drive(&["key", "ctrl+v"]);
    host.drive(&["clipboard", ""]);
    host.drive(&["key", "ctrl+a"]);
    host.drive(&["key", "ctrl+c"]);
    let copied = host.drive(&["clipboard"]).trim().to_owned();
    (copied, host.drive(&["tree"]))
}

/// be-host's root path in process takes the window's clipboard from beui's headless platform:
/// what drive puts there the root's field pastes (`host.paste`), and what it copies
/// (`host.copy`) drive reads back, the same whether the rounds run their steps one at a time or
/// all at once.
#[test]
fn be_hosts_root_path_copies_and_pastes_through_the_windows_clipboard_alike_one_at_a_time_and_in_parallel()
 {
    let expected = copied(Run::OneAtATime);
    assert_eq!(
        expected.0, "pasted",
        "the field copies what it pasted from the window's clipboard"
    );
    assert_eq!(copied(Run::Parallel), expected, "in parallel, the same");
}
