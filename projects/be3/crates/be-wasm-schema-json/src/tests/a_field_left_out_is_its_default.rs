use super::*;

#[test]
fn a_field_left_out_is_its_default() {
    let settings = Settings {
        zoom: Some(3),
        ..Settings::default()
    };
    assert_eq!(text_of(settings.clone()), "{}");
    for text in ["{}", r#"{"size": 0, "places": [], "look": null}"#] {
        assert_eq!(from_text(text).and_then(Text::exact), Ok(settings.clone()));
    }
}
