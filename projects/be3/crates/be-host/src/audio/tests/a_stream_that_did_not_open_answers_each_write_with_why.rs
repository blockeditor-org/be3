use super::*;

#[test]
fn a_stream_that_did_not_open_answers_each_write_with_why() {
    let mut stream = Opened(Err("no output".to_owned()));
    let (answer, answered) = std::sync::mpsc::channel();
    stream.write(
        vec![0.0],
        Box::new(move |room| answer.send(room).expect("the test waits for it")),
    );
    assert_eq!(answered.try_recv(), Ok(Err("no output".to_owned())));
    assert_eq!(stream.played(), 0);
}
