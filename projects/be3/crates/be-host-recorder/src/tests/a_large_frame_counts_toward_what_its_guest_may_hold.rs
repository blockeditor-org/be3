use super::*;

#[test]
fn a_large_frame_counts_toward_what_its_guest_may_hold() {
    let run = Run::new("a_large_frame_counts_toward_what_its_guest_may_hold");
    let module = guest("(call $send)");
    let mut app = recorded(&module, &run);
    app.start().unwrap();
    for seed in 0..5 {
        assert!(run.reports.kept().left_out.is_empty(), "{seed}");
        app.deliver(vec![noise(seed, 8_000_000)]);
        app.step().unwrap();
        run.reports.finish();
    }
    let left_out = run.reports.kept().left_out;
    assert!(left_out[0].contains("too long"), "{left_out:?}");
}
