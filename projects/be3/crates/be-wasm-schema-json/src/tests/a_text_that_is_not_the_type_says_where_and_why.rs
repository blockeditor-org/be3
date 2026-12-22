use super::*;

fn why<T: for<'de> Decode<'de> + std::fmt::Debug>(text: &str) -> String {
    from_text::<T>(text).unwrap_err().to_string()
}

#[test]
fn a_text_that_is_not_the_type_says_where_and_why() {
    for (text, expected) in [
        ("[]", "expected an object, found []"),
        (r#"{"size": -1}"#, "size: expected a u32, found -1"),
        (r#"{"size": "5"}"#, "size: expected a u32, found \"5\""),
        (
            r#"{"size": 4294967296}"#,
            "size: expected a u32, found 4294967296",
        ),
        (
            r#"{"places": [{}, {"left": "far"}]}"#,
            "places.1.left: expected a u16, found \"far\"",
        ),
        (
            r#"{"places": [{}, {"right": 1}]}"#,
            "places.1.right: there is no such field",
        ),
        (
            r#"{"look": "Fancy"}"#,
            "look: Fancy is not one of Plain, Wide",
        ),
        (
            r#"{"look": {"Wide": null}}"#,
            "look: expected the name of a variant, found {\"Wide\":null}",
        ),
    ] {
        assert_eq!(why::<Settings>(text), expected);
    }
    assert_eq!(why::<Shown>("{}"), "view: it is missing");
    assert_eq!(
        why::<Vec<Shown>>(r#"[{"view": "Main"}, {}]"#),
        "1.view: it is missing"
    );
    for twice in [
        r#"{"size": 1, "size": 2}"#,
        r#"{"colour": 1, "colour": 2}"#,
        r#"{"places": [{"left": 1, "left": 1}]}"#,
    ] {
        assert!(why::<Settings>(twice).contains("is given twice"), "{twice}");
    }
}
