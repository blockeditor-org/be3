use std::sync::mpsc;

use super::*;

/// A step that never ends, after it read the clock and woke itself, is recorded as far as it got,
/// and hangs again when it is replayed.
#[test]
fn an_interrupted_step_replays_into_its_hang() {
    let module = guest("(call $clock) (call $send) (call $wake) (loop $spin (br $spin))");
    let run = Run::new("an_interrupted_step_replays_into_its_hang");
    let host = Host::on_demand(|| Err("no gpu".to_owned()))
        .unwrap()
        .with_recorder(Some(run.recorder().into()));
    let interrupter = host.interrupter();
    let (woken, wakes) = mpsc::channel();
    let hanging = module.clone();
    let hung = std::thread::spawn(move || {
        let mut app = host.load_bytes(&hanging).unwrap();
        app.on_wake(move || {
            let _ = woken.send(());
        });
        app.start().unwrap();
        app.step().unwrap_err();
    });
    wakes.recv().expect("the guest's step began");
    interrupter.interrupt();
    hung.join().unwrap();

    let recording = run.recording();
    let mut replay = replay(recording, &module);
    assert!(matches!(
        replay.step(),
        Ok(Some(Step {
            end: End::Returned,
            ..
        }))
    ));
    let interrupter = replay.interrupter();
    let (woken, wakes) = mpsc::channel();
    replay.app.on_wake(move || {
        let _ = woken.send(());
    });
    std::thread::scope(|scope| {
        scope.spawn(move || {
            wakes
                .recv()
                .expect("the replay reached the wake before the hang");
            interrupter.interrupt();
        });
        let step = replay.step().unwrap().expect("the step that hung");
        assert_eq!(step.end, End::Unfinished);
        assert_eq!(step.sent.len(), 1);
    });
}
