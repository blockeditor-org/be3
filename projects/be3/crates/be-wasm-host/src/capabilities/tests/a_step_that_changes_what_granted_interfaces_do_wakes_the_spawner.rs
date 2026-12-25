use super::*;

/// A step that sent nothing reaches the spawner as a quiet `Event::Ran`, which wakes no one; when
/// it changed what the guest's granted interfaces are doing (a type module settled), the spawner
/// must hear of it, so the step counts as woken.
#[test]
fn a_step_that_changes_what_granted_interfaces_do_wakes_the_spawner() {
    let work = Arc::new(Mutex::new(None));
    let make: MakeInterface = {
        let work = Arc::clone(&work);
        Arc::new(move |_| Box::new(Working(Arc::clone(&work))))
    };
    let granted = Granted::default();
    let mut guest = Capable::new(
        Quiet,
        false,
        Grants {
            extensions: vec![("working".to_owned(), make)],
            ..Grants::default()
        },
        Clock::default(),
        Arc::clone(&granted),
        Regrants::default(),
    );

    guest.step(Vec::new()).unwrap();
    assert!(!guest.take_wake(), "nothing changed");

    *work.lock().unwrap() = Some("a type module's step is in flight");
    guest.step(Vec::new()).unwrap();
    assert!(guest.take_wake(), "the interface's work began");
    assert_eq!(
        granted.lock().unwrap().unsettled,
        Some("a type module's step is in flight")
    );
    guest.step(Vec::new()).unwrap();
    assert!(
        !guest.take_wake(),
        "it is still under way, which the spawner knows"
    );

    *work.lock().unwrap() = None;
    guest.step(Vec::new()).unwrap();
    assert!(guest.take_wake(), "the interface's work ended");
    assert_eq!(granted.lock().unwrap().unsettled, None);
}
