use super::*;

/// Another app's file on Android is open and cannot be opened again by any path, as one unlinked.
#[test]
fn an_open_file_whose_path_is_gone_is_read_by_range_and_closed_once_let_go() {
    use std::io::Read;
    use std::os::fd::OwnedFd;

    let path = std::env::temp_dir().join(format!("an_open_file.{}", std::process::id()));
    std::fs::write(&path, b"a picture").expect("the file is written");
    let file = std::fs::File::open(&path).expect("the file opens");
    std::fs::remove_file(&path).expect("the file goes");
    let source = FileSource::Open(file.into());
    assert_eq!(size(&source), Some(9));
    let (answers, answered) = std::sync::mpsc::channel();
    let read_range = |offset, length| {
        let answers = answers.clone();
        read(source.clone(), offset, length, move |read| {
            answers.send(read).expect("the test waits");
        });
        answered.recv().expect("it is read")
    };
    // Out of order, as nothing of one read is left for the next.
    assert_eq!(read_range(2, 100), Ok(b"picture".to_vec()));
    assert_eq!(read_range(0, 1), Ok(b"a".to_vec()));
    assert_eq!(read_range(9, 4), Ok(Vec::new()));

    // A pipe is no file read by range, and is closed with the last who holds it.
    let (mut other, held) = std::io::pipe().expect("a pipe");
    let source = FileSource::Open(std::fs::File::from(OwnedFd::from(held)).into());
    assert_eq!(size(&source), None);
    let clone = source.clone();
    let_go(source);
    let_go(clone);
    let mut rest = Vec::new();
    other.read_to_end(&mut rest).expect("the pipe ends");
    assert_eq!(rest, b"");
}
