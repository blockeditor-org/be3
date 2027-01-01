use super::*;

/// The writes a queue answered, in the order they came.
type Heard = Arc<Mutex<Vec<&'static str>>>;

fn hear(heard: &Heard, name: &'static str) -> Box<dyn Fn() + Send> {
    let heard = Arc::clone(heard);
    Box::new(move || heard.lock().unwrap().push(name))
}

/// A stream the device reads takes the frames written in order, counts them played, answers a
/// write once less than `LEAD` waits ahead of it, and says when everything written has played.
#[test]
fn a_stream_plays_what_is_written_and_answers_each_write_with_room() {
    // A thousand frames a second, stereo: `LEAD` is 250 frames.
    let heard = Heard::default();
    let queue = Queue::new(
        Format {
            rate: 1000,
            channels: 2,
        },
        LEAD,
    );
    let mut queue = queue.lock().unwrap();
    let frames = |count: usize, value: f32| vec![value; count * 2];

    let first = queue.write(&frames(200, 0.5), hear(&heard, "first"));
    assert!(first.is_some(), "nothing waits ahead of the first write");
    let second = queue.write(&frames(200, -0.5), hear(&heard, "second"));
    assert!(
        second.is_some(),
        "200 frames ahead of the second is less than the lead"
    );
    assert!(
        queue
            .write(&frames(100, 0.25), hear(&heard, "third"))
            .is_none(),
        "400 frames ahead of the third is past the lead"
    );

    let mut chunk = Vec::new();
    let (rooms, drained) = queue.take(100, &mut chunk);
    assert!(!drained);
    assert_eq!(
        chunk,
        frames(100, 0.5),
        "the device reads the frames as written"
    );
    assert!(rooms.is_empty(), "300 frames still wait ahead of the third");
    let (rooms, _) = queue.take(100, &mut chunk);
    assert_eq!(rooms.len(), 1, "200 frames wait ahead of the third now");
    for room in rooms {
        room();
    }
    assert_eq!(queue.played, 200);

    let (rooms, drained) = queue.take(1000, &mut chunk);
    assert!(rooms.is_empty());
    assert!(drained, "everything written has played");
    assert_eq!(chunk.len(), 300 * 2, "it reads what is left, and no more");
    assert_eq!(queue.played, 500);
    let (_, drained) = queue.take(100, &mut chunk);
    assert!(!drained, "it says so once");
    assert!(chunk.is_empty(), "an empty queue hands the device nothing");
    assert_eq!(
        *heard.lock().unwrap(),
        ["third"],
        "the third write had room once the device caught up"
    );
}
