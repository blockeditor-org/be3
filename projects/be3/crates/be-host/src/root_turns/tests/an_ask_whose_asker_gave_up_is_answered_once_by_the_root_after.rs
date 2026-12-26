use super::*;

#[test]
fn an_ask_whose_asker_gave_up_is_answered_once_by_the_root_after() {
    let turns = RootTurns::new();
    let (posts, posted) = mpsc::channel();
    let (ask, answered) = Ask::heard("a push", move |answer: &str| posts.send(answer).unwrap());
    assert!(turns.ask(ask), "nothing runs, so it runs a root");
    std::thread::scope(|scope| {
        let (runs, running) = mpsc::channel();
        let turns = &turns;
        scope.spawn(move || {
            turns.run(|asked| {
                runs.send(()).unwrap();
                while !turns.ends() {
                    std::thread::yield_now();
                }
                asked
            });
        });
        running.recv().unwrap();
        // The receiver's broadcast is done.
        drop(answered);
        turns.open_activity();
    });
    let mut asked = turns.take();
    let ask = asked.pop().expect("the activity's root is asked it");
    assert!(asked.is_empty() && turns.take().is_empty(), "and only once");
    assert_eq!(ask.kind, "a push");
    (ask.answering)("shown");
    assert_eq!(posted.try_iter().collect::<Vec<_>>(), ["shown"]);
}
