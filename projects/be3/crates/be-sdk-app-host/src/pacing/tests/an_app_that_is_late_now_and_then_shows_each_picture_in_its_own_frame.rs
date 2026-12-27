use super::*;

/// One that takes long now and then keeps showing each picture in its own frame.
#[test]
fn an_app_that_is_late_now_and_then_shows_each_picture_in_its_own_frame() {
    let mut app = Moving::new();
    for at in 0..1000 {
        app.draw(if at % 50 == 49 { 6_000 } else { 1_500 }, false);
    }
    assert!(!app.pacing.behind());
    assert_eq!(app.late.iter().filter(|late| **late > 0).count(), 20);
    assert_eq!(app.stood.iter().filter(|stood| **stood).count(), 20);
}
