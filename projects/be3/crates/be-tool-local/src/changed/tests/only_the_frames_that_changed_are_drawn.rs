use super::*;

#[test]
fn only_the_frames_that_changed_are_drawn() {
    let (was, is) = (native(&[RED, RED]), native(&[RED, BLUE, BLUE]));
    let every = drawn("every", &was, &is, None);
    let second = ["1.after.png", "1.before.png", "1.changes.png"];
    let names = [&second[..], &["2.after.png"]].concat();
    assert_eq!(
        every,
        (Ok(2), names.iter().map(ToString::to_string).collect())
    );

    let (count, names) = drawn("asked", &was, &is, Some(0));
    assert_eq!(count, Ok(1));
    assert_eq!(names, ["0.after.png", "0.before.png", "0.changes.png"]);
    assert!(drawn("past", &was, &is, Some(3)).0.is_err());
    assert_eq!(drawn("same", &was, &was, None).0, Ok(0));
}
