use super::*;

#[test]
fn a_field_left_out_is_its_default() {
    assert_eq!(to_text(&Settings::default()).unwrap(), "{}");
    for text in ["{}", r#"{"size": 0, "places": [], "look": null}"#] {
        assert_eq!(
            from_text(text).and_then(Text::exact),
            Ok(Settings::default())
        );
    }
}
