use super::*;

fn paint(started: u64) -> Launch {
    Launch {
        process_id: Some(101),
        started: Some(started),
        program: Some("Paint".to_owned()),
        command: Vec::new(),
        launch: None,
        target: None,
    }
}

#[test]
fn a_launch_whose_process_exits_or_whose_pid_is_reused_is_let_go() {
    let desktop = FakeDesktop::new();
    desktop.started.borrow_mut().insert(101, 5);
    let mut model = Model::new();
    model.launched(paint(5));
    model.update(&desktop, &[Event::Tick]);
    assert_eq!(model.processes(), [101].into(), "awaited while it runs");

    desktop.exited.borrow_mut().insert(101);
    model.update(&desktop, &[Event::Tick]);
    assert!(
        !model.watching() && model.processes().is_empty(),
        "a launch that handed over to a running instance and exited without a window is let go"
    );

    desktop.exited.borrow_mut().clear();
    model.launched(paint(5));
    desktop.started.borrow_mut().insert(101, 9);
    desktop.add(window(1, "someone else's"));
    model.update(&desktop, &[Event::Created(Handle(1))]);
    assert!(
        model.snapshot().entries.is_empty() && !model.watching(),
        "nor is a process that got its pid afterwards taken for it"
    );

    model.launched(Launch {
        started: None,
        ..paint(0)
    });
    model.update(&desktop, &[Event::Tick]);
    assert!(
        !model.watching(),
        "and a launch whose start is unknown cannot be told from a stranger, so it is let go"
    );
}
