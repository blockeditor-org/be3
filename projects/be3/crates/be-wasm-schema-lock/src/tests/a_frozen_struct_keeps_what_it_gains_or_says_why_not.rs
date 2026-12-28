use super::*;

#[test]
fn a_frozen_struct_keeps_what_it_gains_or_says_why_not() {
    let keeps = |text: &str| keeps_what_it_gains(&syn::parse_str(text).unwrap());
    let refused = keeps("#[schema(frozen)] struct Person { name: String }").unwrap_err();
    assert!(refused.contains("Person: a frozen struct"), "{refused}");
    for kept in [
        "#[schema(unfrozen)] struct Person { name: String }",
        "#[schema(frozen)] struct Person { name: String, #[schema(unknown)] rest: Unknown }",
        "#[schema(frozen, drops_unknown = \"it is made once\")] struct Person { name: String }",
        "#[schema(frozen)] struct Name(String);",
        "#[schema(frozen, closed)] enum Shape { Dot, Circle { width: u8 } }",
    ] {
        assert_eq!(keeps(kept), Ok(()), "{kept}");
    }
}
