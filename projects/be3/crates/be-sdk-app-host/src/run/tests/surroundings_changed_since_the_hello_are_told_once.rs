use super::*;

#[test]
fn surroundings_changed_since_the_hello_are_told_once() {
    let mut run: Run<()> = Run::new(Session::new("Test", None));
    let now = Surroundings {
        utc_offset: 3600,
        ..Surroundings::default()
    };
    assert_eq!(run.surround(now), None, "its hello is answered with them");
    connect(&mut run);
    assert_eq!(run.surround(Surroundings::default()), None);
    assert_eq!(run.surround(now), Some(AppCall::Surroundings(now)));
    assert_eq!(run.surround(now), None);
}
