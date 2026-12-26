use super::*;

#[test]
fn a_paused_stream_holds_its_queue_and_a_cleared_one_drops_it() {
    let queue = Queue::new(
        Format {
            rate: 1000,
            channels: 1,
        },
        Box::new(|_| {}),
    );
    let mut queue = queue.lock().unwrap();
    let answered = Arc::new(Mutex::new(Vec::new()));
    let room = |name: &'static str| -> Room {
        let answered = Arc::clone(&answered);
        Box::new(move |room| answered.lock().unwrap().push((name, room)))
    };
    assert!(queue.write(vec![0.1; 300], room("first")).is_some());
    assert!(queue.write(vec![0.2; 100], room("second")).is_none());

    queue.paused = true;
    let mut chunk = Vec::new();
    queue.take(100, &mut chunk);
    assert!(chunk.is_empty(), "a paused stream hands the device nothing");
    assert_eq!(queue.played, 0, "and plays nothing");

    for room in queue.clear() {
        room(Ok(()));
    }
    assert_eq!(
        *answered.lock().unwrap(),
        [("second", Ok(()))],
        "a write waiting on what was cleared is answered"
    );
    queue.paused = false;
    queue.take(100, &mut chunk);
    assert!(chunk.is_empty(), "nothing is left to play");
    assert!(
        queue.write(vec![0.3; 10], room("third")).is_some(),
        "a write after a clear has nothing ahead of it"
    );
}
