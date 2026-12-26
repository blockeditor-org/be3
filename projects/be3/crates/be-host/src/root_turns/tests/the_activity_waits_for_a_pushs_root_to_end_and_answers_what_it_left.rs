use super::*;

#[test]
fn the_activity_waits_for_a_pushs_root_to_end_and_answers_what_it_left() {
    let turns = RootTurns::new();
    std::thread::scope(|scope| {
        assert!(turns.ask("a push"), "nothing runs, so it runs a root");
        turns.ask_activity("a press");
        let (runs, running) = mpsc::channel();
        let (end, ending) = mpsc::channel::<()>();
        let turns = &turns;
        scope.spawn(move || {
            turns.run(|asked| {
                assert_eq!(asked, ["a push"], "the activity's ask is not its to answer");
                runs.send(()).unwrap();
                while !turns.ends() {
                    std::thread::yield_now();
                }
                runs.send(()).unwrap();
                ending.recv().unwrap();
                asked
            });
        });
        running.recv().unwrap();
        let (opens, opened) = mpsc::channel();
        scope.spawn(move || {
            turns.open_activity();
            opens.send(turns.take()).unwrap();
        });
        running.recv().unwrap();
        assert!(opened.try_recv().is_err(), "the push's root still runs");
        assert!(!turns.ask("a later push"), "it is the activity's to answer");
        end.send(()).unwrap();
        assert_eq!(
            opened.recv().unwrap(),
            ["a push", "a later push", "a press"]
        );
    });
}
