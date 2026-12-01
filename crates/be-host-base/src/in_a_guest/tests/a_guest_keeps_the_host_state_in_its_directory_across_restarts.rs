use super::*;

#[test]
fn a_guest_keeps_the_host_state_in_its_directory_across_restarts() {
    let directory =
        std::env::temp_dir().join(format!("be-host-base-in-a-guest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the guest's directory is made");

    let (mut guest, woken) = spawn(directory.clone());
    let kept = report(&mut guest, &woken, "keep be3.notes");
    let client = kept
        .strip_prefix("kept ")
        .unwrap_or_else(|| panic!("the guest kept nothing: {kept}"))
        .to_owned();
    drop(guest);

    let (mut again, woken) = spawn(directory.clone());
    assert_eq!(
        report(&mut again, &woken, "read"),
        format!("read {client} be3.notes"),
        "a guest started again on the same directory reads what the last one kept"
    );
    assert_eq!(
        report(&mut again, &woken, "offset 3600"),
        "offset 3600",
        "a guest answers the UTC offset it was handed"
    );
    assert_eq!(
        report(&mut again, &woken, "request"),
        "requested",
        "a request is spawned on the guest's executor"
    );
    assert!(
        directory.join("host.sqlite3").is_file(),
        "the host state is a file in the directory granted"
    );
    let _ = std::fs::remove_dir_all(&directory);
}
