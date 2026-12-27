use super::*;

/// The recording is read, from another thread, as the guest's gpu call or sleep might hang: here
/// it ends after the clock the step read first.
#[test]
fn a_recording_read_within_a_step_replays_up_to_there() {
    let module = guest("(call $clock) (call $random) (call $send)");
    let run = Run::new("a_recording_read_within_a_step_replays_up_to_there");
    let mut app = recorded(&module, &run);
    app.start().unwrap();
    app.step().unwrap();

    let recording = run.recording();
    let (mut reader, header) = Reader::new(&recording).unwrap();
    let (mut cut, mut answered) = (Vec::new(), 0);
    header.write(&mut cut);
    while answered < 2 {
        let entry = reader.next().unwrap().expect("two clocks were read");
        answered += usize::from(matches!(entry, Entry::Answered { .. }));
        entry.write(&mut cut);
    }

    let steps = steps(&mut replay(cut, &module));
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[0].end, End::Returned);
    assert_eq!(steps[1].end, End::Unfinished);
    assert_eq!(steps[1].sent, Vec::<Vec<u8>>::new());
}
