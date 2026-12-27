use super::*;
use be_wasm_host::tape::Answer;

/// The guest sends the clock it read, so a clock changed in its third step has that step send
/// something else than it had.
#[test]
fn a_changed_answer_is_noticed_at_the_step_that_took_it() {
    let module = guest("(call $clock) (call $send)");
    let run = Run::new("a_changed_answer_is_noticed_at_the_step_that_took_it");
    let mut app = recorded(&module, &run);
    app.start().unwrap();
    for _ in 0..4 {
        app.step().unwrap();
    }

    let recording = run.recording();
    let (mut reader, header) = Reader::new(recording).unwrap();
    let (mut changed, mut clocks) = (Vec::new(), 0);
    header.write(&mut changed);
    while let Some(mut entry) = reader.next().unwrap() {
        if let Entry::Answered {
            answer: Answer::Number(clock),
            ..
        } = &mut entry
        {
            clocks += 1;
            if clocks == 4 {
                *clock += 1;
            }
        }
        entry.write(&mut changed);
    }

    let mut replay = replay(changed, &module);
    for _ in 0..3 {
        assert!(matches!(
            replay.step(),
            Ok(Some(Step {
                end: End::Returned,
                ..
            }))
        ));
    }
    assert_eq!(
        replay.step(),
        Err("the guest called or sent something else than it had".to_owned())
    );
}
