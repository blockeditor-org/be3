use super::*;

#[test]
fn a_panic_replays_as_it_was_recorded() {
    let module = guest("(call $random) (call $send) unreachable");
    let run = Run::new("a_panic_replays_as_it_was_recorded");
    let mut app = recorded(&module, &run);
    app.start().unwrap();
    app.take_outbound();
    let why = app.step().unwrap_err();
    let sent = app.take_outbound();

    let steps = steps(&mut replay(run.recording(), &module));
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[1].end, End::Failed(why));
    assert_eq!(steps[1].sent, sent);
}
