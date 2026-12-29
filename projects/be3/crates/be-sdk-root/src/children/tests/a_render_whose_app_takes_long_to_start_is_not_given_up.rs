use super::*;
use thumbnails::Progress;

/// An app may take long to start (its module downloads, the machine is slow): that says nothing of
/// the block, whose picture would not be drawn again before its content changes.
#[test]
fn a_render_whose_app_takes_long_to_start_is_not_given_up() {
    let child = queued(1);
    let block = Uuid::from_bytes([1; 16]);
    assert!(thumbnails::start_next(Duration::ZERO).is_some());

    // Longer than a render may take, and the root settles rarely meanwhile.
    let slow = thumbnails::RENDER_TIMEOUT * 3;
    assert!(!thumbnails::gave_up(
        &child.editor,
        slow,
        Progress::Starting
    ));
    let runs = slow * 2;
    assert!(!thumbnails::gave_up(&child.editor, runs, Progress::Loaded));
    assert_eq!(gives_up_next(), Some(runs + thumbnails::RENDER_TIMEOUT));
    assert_eq!(thumbnails::running(), 1, "it has its turn still");

    // Its time starts as its app runs, and anew as what it shows has come.
    let loads = runs + thumbnails::RENDER_TIMEOUT / 2;
    assert!(!thumbnails::gave_up(
        &child.editor,
        loads,
        Progress::Loading
    ));
    let came = loads + thumbnails::RENDER_TIMEOUT / 2;
    assert!(!thumbnails::gave_up(&child.editor, came, Progress::Loaded));
    let late = came + thumbnails::RENDER_TIMEOUT;
    let before = late - Duration::from_millis(1);
    assert!(!thumbnails::gave_up(
        &child.editor,
        before,
        Progress::Loaded
    ));
    assert!(!thumbnails::failed(block, &[1]));
    assert!(thumbnails::gave_up(&child.editor, late, Progress::Loaded));
    assert!(thumbnails::failed(block, &[1]));
}
