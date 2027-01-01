use super::*;

#[test]
fn links_lead_to_a_place_in_the_book_or_out_of_it() {
    let body = "<p><a href='#here'>a</a> <a href='text/b%20c.xhtml#n%20(1)'>b <i>c</i></a> \
        <a href='text/b%20c.xhtml'>d</a> <a href='gone.xhtml'>e</a> \
        <a href='https://a.b/?c=(1)&amp;d=2'>f]</a> <a href='javascript:f()'>g</a> \
        <a href='text/b%20c.xhtml#n' epub:type='noteref'><sup>1</sup></a></p><p id='here'>h</p>";
    let second = "<p>a</p><p>b <span id='n (1)'/>c</p><p><a name='old'/></p><p><a href='../a.xhtml'>d</a></p>\
        <div id='last'/>";
    let mut made = Made::new()
        .chapter("a.xhtml", body)
        .chapter("text/b c.xhtml", second);
    made.items = made
        .items
        .replace("href='text/b c.xhtml'", "href='text/b%20c.xhtml'");
    let first = chapter(&made, 0);
    assert_eq!(
        first.markdown,
        "[a](<#0/here>) [b *c*](<#1/n (1)>) [d](<#1/>) e \
         [f\\]](<https://a.b/?c=(1)\\&d=2>) g [<sup>1</sup>](<#1/n> \"note\")\n\nh"
    );
    assert_eq!(first.ids, [("here".to_owned(), 16)]);
    let second = chapter(&made, 1);
    assert_eq!(second.markdown, "a\n\nb c\n\n[d](<#0/>)");
    let ids = [("n (1)", 3), ("last", 4), ("old", 4)];
    assert_eq!(second.ids, ids.map(|(id, at)| (id.to_owned(), at)));

    let parts = "<table id='t'><tbody id='b'><tr id='r1'><td>ab</td><td>c</td></tr>\
        <tr id='r2'><td id='d'>d</td><td>e</td></tr></tbody></table>\
        <ul><li>f</li><a id='p' name='p'/><li id='l'>g</li></ul>\
        <pre id='c'>h<span id='s'>i</span></pre>";
    let parts = chapter(&Made::new().chapter("a.xhtml", parts), 0);
    let ids = [
        ("t", 0),
        ("b", 0),
        ("r1", 0),
        ("r2", 3),
        ("d", 3),
        ("p", 6),
        ("l", 6),
        ("c", 7),
        ("s", 7),
    ];
    assert_eq!(parts.ids, ids.map(|(id, at)| (id.to_owned(), at)));
}
