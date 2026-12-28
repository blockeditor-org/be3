use super::*;

/// Pictures that don't fit come one a refresh, each one refresh late, and no refresh is said to
/// stand still. It lasts for as long as the app moves, even once its pictures would fit.
#[test]
fn a_moving_app_that_does_not_fit_shows_one_picture_a_refresh() {
    let mut app = Moving::new();
    for at in 0..500 {
        app.draw(slow(at), false);
    }
    let uneven = app.late[..20].windows(2).filter(|pair| pair[0] != pair[1]);
    assert!(uneven.count() <= 10, "{:?}", &app.late[..20]);
    assert_eq!(app.late[20..], [1; 480]);
    assert!(app.stood[..20].contains(&true));
    assert!(!app.stood[20..].contains(&true));

    app.late.clear();
    for _ in 0..200 {
        app.draw(1_500, false);
    }
    assert_eq!(app.late, [1; 200]);
    app.rest();
    app.rest();
    app.late.clear();
    for _ in 0..200 {
        app.draw(1_500, false);
    }
    assert_eq!(app.late, [0; 200], "it rested");
}
