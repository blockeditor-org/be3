use be_sdk_worker::HELD_FILES;

use super::*;

#[test]
fn a_book_is_sent_once_until_others_take_its_place() {
    let data = Made::new().chapter("a.xhtml", "a").zip();
    let mut converter = Converter::default();
    let mut job = |client, revision, sent: bool| {
        let answer = converter.run(Job {
            book: HeldFile { client, revision },
            data: sent.then(|| data.clone()),
            task: Task::Chapter(0),
        });
        answer.map(|_| ())
    };
    let unopened = Err(Unconverted::Unopened);
    assert_eq!(job(1, 1, false), unopened);
    assert_eq!(job(1, 1, true), Ok(()));
    assert_eq!(job(1, 1, false), Ok(()));
    assert_eq!(job(1, 2, true), Ok(()));
    assert_eq!(job(1, 1, false), unopened);
    for client in 2..=HELD_FILES as u64 {
        assert_eq!(job(client, 1, true), Ok(()));
    }
    assert_eq!(job(1, 2, false), Ok(()));
    assert_eq!(job(9, 1, true), Ok(()));
    assert_eq!(job(2, 1, false), unopened);
    assert_eq!(job(1, 2, false), Ok(()));
}
