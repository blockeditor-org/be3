use super::*;

#[test]
fn a_local_accounts_stack_runs_in_a_guest_and_keeps_what_it_made_across_restarts() {
    let directory =
        std::env::temp_dir().join(format!("be-host-stack-in-a-guest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the guest's directory is made");
    let organization = uuid::Uuid::new_v4();
    let block = uuid::Uuid::new_v4();

    let (mut guest, woken) = spawn(directory.clone(), None);
    assert_eq!(
        report(&mut guest, &woken, &format!("apps {COUNTER_APP}")),
        "adopted"
    );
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
        guest.granted_holds(),
        1,
        "the stack runs the counter's type module"
    );
    assert_eq!(
        report(
            &mut guest,
            &woken,
            &format!("restart {organization} {block}")
        ),
        "restarted",
    );
    assert_eq!(
        report(&mut guest, &woken, &format!("count {block} 0 5")),
        "counted 5",
        "a stack started again in the same guest while the last one worked waits for the last \
         one's loop to end (or the guest fails), and then opens the store it kept"
    );
    assert_eq!(
        guest.granted_holds(),
        1,
        "the stopped stack's type module went with it, and the new stack runs its own"
    );
    drop(guest);

    let (mut again, woken) = spawn(directory.clone(), None);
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
    let _ = std::fs::remove_dir_all(&directory);
}
