use super::*;

#[test]
fn what_the_text_has_of_markdowns_signs_is_no_sign() {
    for text in [
        "1. a",
        "12) a",
        "- a",
        "+ a",
        "# a #",
        "=== a",
        "--- ",
        ":--",
        "*a* _b_ `c` ~~d~~",
        "[a](b) ![c](d) [e]",
        "&lt;b> &amp;amp; &lt;!-- c -->",
        "a | b \\| \\",
        "| a |",
        "[ ] a",
        "&amp;copy;",
    ] {
        let read = text.replace("&lt;", "<").replace("&amp;", "&");
        let read = read.trim();
        let body = format!(
            "<p>{text}</p><p>a<br/>{text}</p><h2>{text}</h2><ul><li>{text}</li></ul>\
             <table><tr><td>{text}</td><td>a</td></tr><tr><td>a</td><td>{text}</td></tr></table>"
        );
        let chapter = chapter(&Made::new().chapter("a.xhtml", &body), 0);
        let arena = Arena::new();
        let root = parse_document(&arena, &chapter.markdown, &options());
        assert_eq!(
            root.children().map(super::text).collect::<Vec<_>>(),
            [
                read.to_owned(),
                format!("a\n{read}"),
                read.to_owned(),
                read.to_owned(),
                format!("{read}aa{read}"),
            ]
        );
    }
}
