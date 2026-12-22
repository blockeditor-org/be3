use super::*;

#[test]
fn a_text_that_is_not_the_type_says_where_and_why() {
    for (text, why) in [
        ("[]", "expected an object, found []"),
        (r#"{"size": -1}"#, "size: expected a u32, found -1"),
        (
            r#"{"size": 4294967296}"#,
            "size: expected a u32, found 4294967296",
        ),
        (
            r#"{"places": [{}, {"x": "left"}]}"#,
            "places.1.x: expected a number, found \"left\"",
        ),
        (
            r#"{"look": "Fancy"}"#,
            "look: Fancy is not one of Plain, Named, Spread",
        ),
        (
            r#"{"look": "Named"}"#,
            "look.Named: expected text, found null",
        ),
    ] {
        let error = from_text::<Settings>(text).unwrap_err();
        assert_eq!(error.to_string(), why);
    }
}
