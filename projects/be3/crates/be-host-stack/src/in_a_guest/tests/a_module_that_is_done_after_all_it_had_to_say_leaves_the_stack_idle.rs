use super::*;

/// A type module says it is done with what it was sent on its own, after all it had to say of it.
/// Nothing may come after that, so what waits for the stack to be idle, as a drive's `settle`
/// does, would wait for good were it not taken in.
#[test]
fn a_module_that_is_done_after_all_it_had_to_say_leaves_the_stack_idle() {
    let directory = std::env::temp_dir().join(format!("be-host-stack-idle-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("the guest's directory is made");
    let block = uuid::Uuid::new_v4();
    let (mut guest, woken) = spawn(directory.clone(), None);
    report(&mut guest, &woken, &format!("apps {COUNTER_APP}"));
    let organization = uuid::Uuid::new_v4();
    report(&mut guest, &woken, &format!("start {organization}"));
    // Each is answered once the edit is written, long after the module took it.
    for to in 1..=2 {
        assert_eq!(
            report(&mut guest, &woken, &format!("count {block} 1 {to}")),
            format!("counted {to}")
        );
        assert_eq!(report(&mut guest, &woken, "busy"), "busy ");
    }
    let _ = std::fs::remove_dir_all(&directory);
}
