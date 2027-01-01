use super::*;

#[test]
fn a_broken_document_is_read_as_far_as_it_can_be() {
    for (body, expected) in [
        ("<p>a<p>b<div>c</div>", "a\n\nb\n\nc"),
        (
            "<p>a <b>b <i>c</b> d</i> e</p></section><p>f",
            "a **b** ***c*** d e\n\nf",
        ),
        ("<ul><li>a<li>b</ul><p>c</p>", "- a\n- b\n\nc"),
        (
            "<table><tr><td>a<td>b<tr><td>c<td>d</table>",
            "| a | b |\n| --- | --- |\n| c | d |",
        ),
        ("<p>a<br>b<img alt='c'>d</p>", "a\\\nbcd"),
        (
            "<p>a&nbsp;&mdash;&hellip; b & c &gone; &#x41;&#0;</p>",
            "a\u{a0}—… b \\& c \\&gone; A\\&\\#0;",
        ),
        ("<P CLASS=x>a</P>", "a"),
        (
            "<p>a</p><p>\u{a0}</p><p></p><div><div> </div></div><ul><li/></ul><blockquote/>",
            "a",
        ),
        ("<p>so\u{ad}ft</p>", "soft"),
        (
            "<p>a < b</p><p>1 <2, 3 << 4 </ 5</p><p>c <!-- d < --> <=/> e</p>",
            "a \\< b\n\n1 \\<2, 3 \\<\\< 4\n\nc \\<=/\\> e",
        ),
        // Of a list and a table, what is in no item and no cell.
        (
            "<ul><p>a <b>b</b></p>c<li>d</li>e <i>f</i><ul><li>g</li></ul></ul>",
            "- a **b**\n\n  c\n\n- d\n\n  e *f*\n\n  - g",
        ),
        (
            "<table>a<tr><td>b</td>c<td>d</td></tr><tr><td>e</td><td>f</td></tr></table>",
            "a\n\nc\n\n| b | d |\n| --- | --- |\n| e | f |",
        ),
    ] {
        assert_eq!(markdown(body), expected);
    }

    let deep = format!("{}a{}b", "<div><i>".repeat(5000), "</i></div>".repeat(5000));
    assert_eq!(markdown(&deep), "*a*\n\nb");
    let quotes = format!("{}a", "<blockquote><ul><li>".repeat(1000));
    assert_eq!(markdown(&quotes), format!("{}a", "> - ".repeat(6)));

    let wide = "\u{feff}<html><body><p>é</p></body></html>";
    let wide: Vec<u8> = wide.encode_utf16().flat_map(u16::to_be_bytes).collect();
    let mut made = Made::new().chapter("a.xhtml", "");
    made.files[0].1 = wide;
    assert_eq!(chapter(&made, 0).markdown, "é");
}
