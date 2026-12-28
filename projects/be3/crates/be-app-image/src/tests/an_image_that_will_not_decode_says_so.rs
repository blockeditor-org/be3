use super::*;

/// It says so while it is open and writes nothing: another build may decode it.
#[test]
fn an_image_that_will_not_decode_says_so() {
    let mut editor = editor(b"not an image".to_vec());

    editor.run();

    assert!(editor.rect_of("image.error").is_positive());
    assert_eq!(editor.store().applied(None), 0);
}
