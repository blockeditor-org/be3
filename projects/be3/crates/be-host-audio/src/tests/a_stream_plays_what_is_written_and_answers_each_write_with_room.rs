use super::*;

/// Events a queue sent, and writes it answered, in the order they came.
fn heard() -> (Arc<Mutex<Vec<String>>>, OutputEvents) {
    let heard = Arc::new(Mutex::new(Vec::new()));
    let events = {
        let heard = Arc::clone(&heard);
        Box::new(move |event: OutputEvent| heard.lock().unwrap().push(format!("{event:?}")))
    };
    (heard, events)
}

fn room(heard: &Arc<Mutex<Vec<String>>>, name: &'static str) -> Room {
    let heard = Arc::clone(heard);
    Box::new(move |room| heard.lock().unwrap().push(format!("{name} {room:?}")))
}

/// A stream the device reads takes the frames written in order, counts them played, answers a
/// write once less than `LEAD` waits ahead of it, and says when everything written has played.
#[test]
fn a_stream_plays_what_is_written_and_answers_each_write_with_room() {
    // A thousand frames a second, stereo: `LEAD` is 250 frames.
    let (heard, events) = heard();
    let queue = Queue::new(
        Format {
            rate: 1000,
            channels: 2,
        },
        events,
    );
    let mut queue = queue.lock().unwrap();
    let frames = |count: usize, value: f32| vec![value; count * 2];

    let first = queue.write(frames(200, 0.5), room(&heard, "first"));
    assert!(first.is_some(), "nothing waits ahead of the first write");
    let second = queue.write(frames(200, -0.5), room(&heard, "second"));
    assert!(
        second.is_some(),
        "200 frames ahead of the second is less than the lead"
    );
    assert!(
        queue
            .write(frames(100, 0.25), room(&heard, "third"))
            .is_none(),
        "400 frames ahead of the third is past the lead"
    );

    let mut chunk = Vec::new();
    let rooms = queue.take(100, &mut chunk);
    assert_eq!(
        chunk,
        frames(100, 0.5),
        "the device reads the frames as written"
    );
    assert!(rooms.is_empty(), "300 frames still wait ahead of the third");
    let rooms = queue.take(100, &mut chunk);
    assert_eq!(rooms.len(), 1, "200 frames wait ahead of the third now");
    for room in rooms {
        room(Ok(()));
    }
    assert_eq!(queue.played, 200);

    let rooms = queue.take(1000, &mut chunk);
    assert!(rooms.is_empty());
    assert_eq!(chunk.len(), 300 * 2, "it reads what is left, and no more");
    assert_eq!(queue.played, 500);
    queue.take(100, &mut chunk);
    assert!(chunk.is_empty(), "an empty queue hands the device nothing");
    assert_eq!(
        *heard.lock().unwrap(),
        ["third Ok(())", "Drained"],
        "the third write had room once the device caught up, and everything played once"
    );
}
