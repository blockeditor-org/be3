use super::*;

#[test]
fn what_markdown_has_signs_for_is_written_with_them() {
    for (body, expected) in [
        ("<h1>One</h1><h3>Two</h3>", "# One\n\n### Two"),
        (
            "<h2>CHAPTER I<br/>The\n Start</h2>",
            "## CHAPTER I<br>The Start",
        ),
        (
            "<p>a <em>b</em> and <strong>c</strong></p>",
            "a *b* and **c**",
        ),
        ("<p><b>a <i>b</i> c</b></p>", "**a** ***b*** **c**"),
        ("<p>un<i>believ</i>able</p>", "un*believ*able"),
        // A `*` between a word and a sign would be read as one.
        ("<p>a<i>“b”</i>c, <i>d, </i>e</p>", "a“*b*”c, *d,* e"),
        ("<p>a<br/>b</p>", "a\\\nb"),
        ("<p>a<br/><br/>b</p>", "a\n\nb"),
        ("<p>a</p><hr/><p>b</p>", "a\n\n***\n\nb"),
        ("<p>Press <code>a`b</code></p>", "Press ``a`b``"),
        ("<pre>\n a\n\n  <b>b</b>\n</pre>", "```\n a\n\n  b\n```"),
        ("<blockquote><p>a</p><p>b</p></blockquote>", "> a\n>\n> b"),
        (
            "<ul><li>a</li><li>b<ul><li>c</li></ul></li></ul>",
            "- a\n- b\n  - c",
        ),
        (
            "<ol start='3'><li>a</li><li><p>b</p><p>c</p></li></ol>",
            "3. a\n\n4. b\n\n   c",
        ),
        // The second list would go on the first.
        ("<ul><li>a</li></ul><ul><li>b</li></ul>", "- a\n\n+ b"),
        ("<p>He said <q>no</q>.</p>", "He said “no”."),
    ] {
        assert_eq!(markdown(body), expected);
    }
}
