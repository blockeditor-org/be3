use super::*;

/// Another app holds the frames up, so a late app's pictures come in their own: they show in it, and
/// each frame after waits for its own too, rather than show nothing new.
#[test]
fn a_late_app_whose_pictures_come_in_their_own_frames_shows_them_there() {
    let mut app = Moving::new();
    for at in 0..50 {
        app.draw(slow(at), false);
    }
    app.late.clear();
    app.stood.clear();
    for _ in 0..200 {
        app.draw(3_000, true);
    }
    assert_eq!(app.late, [0; 200]);
    assert!(!app.stood.contains(&true));
}
