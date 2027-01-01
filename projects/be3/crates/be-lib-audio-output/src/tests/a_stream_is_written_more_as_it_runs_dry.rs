use super::*;

/// What hears that everything has played, and that a write has room, may use the stream: the
/// device's thread holds nothing of it then.
#[test]
fn a_stream_is_written_more_as_it_runs_dry() {
    let format = Format {
        rate: 1000,
        channels: 1,
    };
    let queue = Queue::new(format, LEAD);
    let stream = Arc::new(Stream(Arc::clone(&queue)));
    let mut more = vec![0.2, 0.3];
    let reading = Reading::new(queue, format, {
        let stream = Arc::clone(&stream);
        move || {
            if let Some(sample) = more.pop() {
                let played = Arc::clone(&stream);
                stream.write(&[sample], move || assert!(played.played() > 0));
            }
        }
    });
    stream.write(&[0.1], || {});
    assert_eq!(
        reading.take(3).collect::<Vec<_>>(),
        [0.1, 0.3, 0.2],
        "each sample written as the last ran out plays after it"
    );
}
