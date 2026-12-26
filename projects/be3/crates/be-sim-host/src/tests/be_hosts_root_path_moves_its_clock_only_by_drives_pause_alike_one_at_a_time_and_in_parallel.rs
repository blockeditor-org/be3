use super::*;

/// The window's painting once settled, again after another settle, and after drive's `pause`
/// past the time the caret of the field it is in shows for, half its blink.
fn painted(
    run: Run,
) -> (
    beui::native::painting::Painting,
    beui::native::painting::Painting,
    beui::native::painting::Painting,
) {
    let mut running = in_host(run);
    let host = &mut running.host;
    host.drive(&["settle"]);
    host.drive(&["click", "Button \"Add account\""]);
    host.drive(&["click", "#account.local"]);
    host.drive(&["click", "#account.name"]);
    host.drive(&["settle"]);
    let settled = host.painting();
    host.drive(&["settle"]);
    let again = host.painting();
    host.drive(&["pause", "600"]);
    let paused = host.painting();
    (settled, again, paused)
}

/// be-host's root path in process keeps its clock stopped but for drive: settling again draws
/// the same, however many frames it took, and only `pause` reaches be-root's timer that blinks
/// its field's caret; the same whether the rounds run their
/// steps one at a time or all at once.
#[test]
fn be_hosts_root_path_moves_its_clock_only_by_drives_pause_alike_one_at_a_time_and_in_parallel() {
    let expected = painted(Run::OneAtATime);
    assert!(expected.0 == expected.1, "settling again moves no clock");
    assert!(
        expected.1 != expected.2,
        "the pause reaches the root's timer"
    );
    let parallel = painted(Run::Parallel);
    assert!(
        parallel.0 == expected.0 && parallel.2 == expected.2,
        "in parallel, the same paintings"
    );
}
