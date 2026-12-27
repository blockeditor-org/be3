use super::*;

#[test]
fn a_large_frame_is_written_once_for_all_it_is_given_to() {
    let run = Run::new("a_large_frame_is_written_once_for_all_it_is_given_to");
    let module = guest("(nop)");
    let fonts = vec![0; 100_000];
    for _ in 0..2 {
        let mut app = recorded(&module, &run);
        app.deliver(vec![fonts.clone()]);
        app.start().unwrap();
        app.step().unwrap();
    }
    let recordings = run.recordings();
    let logs = std::fs::read_dir(run.data.0.join("reports/logs")).unwrap();
    assert_eq!(logs.count(), 3, "one of each guest and one of the frame");
    assert_eq!(recordings.len(), 2);
    for (_, recording) in recordings {
        let steps = steps(&mut replay(recording, &module));
        assert_eq!(steps[0].delivered, [fonts.clone()]);
    }
}
