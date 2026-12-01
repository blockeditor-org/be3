use super::*;

#[test]
fn a_local_accounts_stack_runs_in_a_guest_and_keeps_what_it_made_across_restarts() {
    let directory =
        std::env::temp_dir().join(format!("be-host-stack-in-a-guest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the guest's directory is made");
    let organization = uuid::Uuid::new_v4();
    let block = uuid::Uuid::new_v4();

    let (mut guest, woken) = spawn(directory.clone());
    assert_eq!(report(&mut guest, &woken, &format!("apps {COUNTER_APP}")), "adopted");
    assert_eq!(
        report(&mut guest, &woken, &format!("start {organization}")),
        "started"
    );
    assert_eq!(
        report(&mut guest, &woken, &format!("count {block} 2 2")),
        "counted 2",
        "the stack's worker ran on the guest's executor, started the counter's type module through \
         the sandbox, and its copy reached the reader"
    );
    assert_eq!(
        report(&mut guest, &woken, &format!("count {block} 3 5")),
        "counted 5"
    );
    assert_eq!(
        report(&mut guest, &woken, &format!("start {organization}")),
        "started",
        "a stack started again in the same guest waits for the last one's loop to end"
    );
    assert_eq!(
        report(&mut guest, &woken, &format!("count {block} 0 5")),
        "counted 5",
        "and then opens the store the last one kept"
    );
    drop(guest);

    let (mut again, woken) = spawn(directory.clone());
    report(&mut again, &woken, &format!("apps {COUNTER_APP}"));
    report(&mut again, &woken, &format!("start {organization}"));
    assert_eq!(
        report(&mut again, &woken, &format!("count {block} 0 5")),
        "counted 5",
        "a stack started again on the same directory has what the last one saved"
    );
    assert!(
        directory.join("be-objects").is_dir(),
        "the objects are in the directory granted"
    );
}
