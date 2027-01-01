use super::*;

#[test]
fn of_the_styles_only_italic_bold_hidden_and_preformatted_count() {
    let css = "@import 'other.css'; /* .i { font-weight: bold } */
        .i, .also { font-style: italic; color: red }
        .b { FONT-WEIGHT: 700 !important }
        span.not { font-style: normal }
        @media print { .b { display: none } }
        .gone { display: none }
        div.code { white-space: pre-wrap }
        .deep .i { font-weight: bold }
        h2 { font-weight: bold }";
    let body = "<p><span class='i'>a</span> <span class='x b'>b</span> \
        <span class='also'>c <span class='i not'>d</span></span> \
        <span style='font: italic bold 12px serif'>e</span></p>\
        <p class='gone'>f</p><p hidden='hidden'>g</p><h2>h</h2><div class='code'>i\n  j</div>";
    let made = Made::new()
        .chapter("a.xhtml", body)
        .file("OPS/book.css", css);
    assert_eq!(
        chapter(&made, 0).markdown,
        "*a* **b** *c* d ***e***\n\n## h\n\n```\ni\n  j\n```"
    );
}
