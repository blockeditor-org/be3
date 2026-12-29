use super::*;

fn named(text: &str) -> Option<String> {
    TextBlock::of(text).name()
}

#[test]
fn a_text_is_named_as_its_first_line_with_something_to_read_reads() {
    let block = "http://localhost/#block/019cadec-23e0-7511-b8f8-a03c209f006c/019cadec-2ae8-725d-ab98-3573bb088332";
    for (text, name) in [
        ("Notes\nmore", "Notes"),
        ("\n \n  Notes  \n", "Notes"),
        ("# Plans for *May*", "Plans for May"),
        ("Title\n===\nmore", "Title"),
        ("**Bold** and `code` and ~~gone~~", "Bold and code and gone"),
        ("a snake_case_name * 2", "a snake_case_name * 2"),
        ("- [x] Milk\n- [ ] Bread", "Milk"),
        ("1. First", "First"),
        ("> quoted", "quoted"),
        ("- [ ] \nMilk", "Milk"),
        ("- [ ]", ""),
        ("---\n\nAfter", "After"),
        ("```rust\n\nfn main() {}\n```", "fn main() {}"),
        ("| Name | Age |\n| --- | --- |\n| Ada | 36 |", "Name Age"),
        ("[site](https://example.com) of ours", "site of ours"),
        ("![](https://example.com/a.png)\nA picture", "A picture"),
        (&format!("![Canvas]({block})\n"), "Canvas"),
        (
            &format!("See [my *old* canvas]({block}) here"),
            "See my old canvas here",
        ),
        (&format!("{block}\nbelow"), "below"),
        ("", ""),
        ("#", ""),
    ] {
        let expected = (!name.is_empty()).then(|| name.to_owned());
        assert_eq!(named(text), expected, "{text:?}");
    }

    let plain = TextBlock::new("\n# not a *heading*\n").with_language(TextLanguage::of("py"));
    assert_eq!(plain.content().name().as_deref(), Some("# not a *heading*"));
}
