use super::*;

/// What a build of `text` is told, whose `Person` was frozen with a `name` alone.
fn keeps(text: &str) -> Result<(), String> {
    let first = "#[derive(Schema)] #[schema(frozen)] struct Person { name: String }";
    let old = lock_of(&[("a.rs", first)], &Lock::default()).unwrap();
    let input: syn::DeriveInput = syn::parse_str(text).unwrap();
    let entries = numbered(&input, &old).unwrap();
    keeps_what_it_gains(&input, &entries[0].1)
}

#[test]
fn a_frozen_struct_keeps_what_it_gains_or_says_why_not() {
    for (text, told) in [
        (
            "#[schema(frozen)] struct Person { name: String }",
            "a frozen struct",
        ),
        (
            "#[schema(frozen, gains_critical)] struct Person { name: String, age: Option<u32> }",
            "Person.age: an older build writes a Person back without it",
        ),
        (
            "#[schema(frozen, never_critical)]
             struct Person { name: String, #[schema(critical)] age: Option<u32> }",
            "Person.age: every build reads a Person",
        ),
    ] {
        let refused = keeps(text).unwrap_err();
        assert!(refused.contains(told), "{refused}");
    }
    for kept in [
        "#[schema(unfrozen)] struct Animal { name: String }",
        "#[schema(frozen)] struct Person { name: String, #[schema(unknown)] rest: Unknown }",
        "#[schema(frozen, drops_unknown = \"it is made once\")] struct Person { name: String }",
        "#[schema(frozen, gains_critical)]
         struct Person { name: String, #[schema(critical)] age: Option<u32> }",
        "#[schema(frozen)] struct Name(String);",
        "#[schema(frozen, closed)] enum Shape { Dot, Circle { width: u8 } }",
    ] {
        assert_eq!(keeps(kept), Ok(()), "{kept}");
    }
}
