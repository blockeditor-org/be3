use super::*;

/// A device whose wall clock reads eight months past its server's cannot have what it makes
/// taken, as the server refuses commits stamped far past its clock and the device does not
/// believe a server clock that far behind its own (`be_block_commit::trusts_measurement`). Its
/// files open and stay usable, and a toast over them says why nothing made there is sent.
#[test]
fn a_device_whose_clock_runs_ahead_of_its_server_says_so_over_its_files() {
    let ahead = WALL + Duration::from_secs(8 * 30 * 24 * 60 * 60);
    let mut running = in_host_at(Setup::default(), true, None, ahead, false);
    let host = &mut running.host;
    host.drive(&["settle"]);
    let tree = host.drive(&["tree"]);
    assert!(tree.contains("My files"), "its files show:\n{tree}");
    assert!(
        tree.contains(
            "This device's clock is about 8 months ahead of the server's. Your changes are kept \
             on this device and are not sent until you set the date and time."
        ),
        "it says why nothing made here is sent:\n{tree}"
    );
}
