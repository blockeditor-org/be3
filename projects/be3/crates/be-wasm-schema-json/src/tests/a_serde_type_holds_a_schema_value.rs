use super::*;

#[test]
fn a_serde_type_holds_a_schema_value() {
    let outer = Outer {
        name: "a".into(),
        settings: Settings {
            size: 2,
            zoom: Some(3),
            ..Settings::default()
        },
    };
    let text = serde_json::to_string(&outer).unwrap();
    assert_eq!(text, r#"{"name":"a","settings":{"size":2}}"#);
    assert_eq!(serde_json::from_str::<Outer>(&text).unwrap(), outer);
    let error = serde_json::from_str::<Outer>(r#"{"name":"a","settings":{"sise":2}}"#).unwrap_err();
    assert!(
        error
            .to_string()
            .starts_with("sise: there is no such field")
    );
}
