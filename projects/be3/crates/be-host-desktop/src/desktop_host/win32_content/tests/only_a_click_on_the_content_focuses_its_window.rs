use super::*;

#[test]
fn only_a_click_on_the_content_focuses_its_window() {
    let mut content = Content::default();
    let at = Pos2::new(120.0, 80.0);
    let away = Pos2::new(220.0, 80.0);

    assert_eq!(heard(&mut content, vec![Input::PointerMoved(at)]), []);
    assert!(
        content.hovered(),
        "a hover is heard, for the note that says to click, but focuses nothing"
    );
    assert_eq!(
        heard(&mut content, vec![Input::Focus(true)]),
        [],
        "nor does the shell giving the window the keyboard (a press on its grab handle or \
         space's chrome, be-host coming back to the front)"
    );
    heard(&mut content, vec![Input::PointerLeft]);
    assert!(!content.hovered());

    assert_eq!(
        heard(
            &mut content,
            vec![Input::PointerMoved(at), button(at, false)]
        ),
        [],
        "nor a press on the grab handle let go over the content"
    );
    assert_eq!(
        heard(
            &mut content,
            vec![
                button(at, true),
                Input::PointerMoved(away),
                button(away, false)
            ]
        ),
        [],
        "nor a press on the content that moves into a drag"
    );
    assert_eq!(
        heard(&mut content, vec![button(at, true), button(at, false)]),
        [Act::Click(at)],
        "a click on the content focuses its window, at the point clicked"
    );
}
