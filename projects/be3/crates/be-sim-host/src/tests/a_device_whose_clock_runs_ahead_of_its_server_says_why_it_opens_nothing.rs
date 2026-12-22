use super::*;

/// A device whose wall clock reads eight months past its server's cannot have what it makes
/// taken, as the server refuses commits stamped far past its clock and the device does not
/// believe a server clock that far behind its own (`be_block_commit::trusts_measurement`): where
/// its files would be, it says why, rather than showing nothing.
#[test]
fn a_device_whose_clock_runs_ahead_of_its_server_says_why_it_opens_nothing() {
    let ahead = WALL + Duration::from_secs(8 * 30 * 24 * 60 * 60);
    let mut running = in_host_at(be_host::BE_ROOT, Setup::default(), true, None, ahead);
    let host = &mut running.host;
    host.drive(&["settle"]);
    let tree = host.drive(&["tree"]);
    assert!(
        tree.contains("Your files could not open")
            && tree.contains(
                "This device's clock is about 8 months ahead of the server's. Set the date and \
                 time, then sign in again."
            ),
        "it says why it opens nothing:\n{tree}"
    );
}
