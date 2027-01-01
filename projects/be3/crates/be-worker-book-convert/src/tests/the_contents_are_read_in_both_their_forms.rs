use super::*;

#[test]
fn the_contents_are_read_in_both_their_forms() {
    let nav = "<html><body><nav epub:type='landmarks'><ol><li><a href='a.xhtml'>No</a></li></ol></nav>\
        <nav epub:type='toc'><h1>Contents</h1><ol><li><a href='a.xhtml'>One</a></li>\
        <li><span>Part</span><ol><li><a href='text/b.xhtml#x'>Two\n <i>and</i> more</a></li></ol></li>\
        <li><a href='gone.xhtml'>Gone</a></li></ol></nav></body></html>";
    let ncx = "<ncx:ncx><ncx:navMap><ncx:navPoint><ncx:navLabel><ncx:text>One</ncx:text></ncx:navLabel>\
        <ncx:content src='a.xhtml'/></ncx:navPoint><ncx:navPoint><ncx:navLabel><ncx:text>Part</ncx:text>\
        </ncx:navLabel><ncx:navPoint><ncx:navLabel><ncx:text>Two and more</ncx:text></ncx:navLabel>\
        <ncx:content src='text/b.xhtml#x'/></ncx:navPoint></ncx:navPoint></ncx:navMap></ncx:ncx>";
    let entry = |label: &str, depth, chapter, id: Option<&str>| be_worker_book::Entry {
        label: label.to_owned(),
        depth,
        chapter,
        id: id.map(str::to_owned),
    };
    let expected = [
        entry("One", 0, 0, None),
        entry("Part", 0, 1, Some("x")),
        entry("Two and more", 1, 1, Some("x")),
    ];
    let made = || {
        Made::new()
            .chapter("a.xhtml", "a")
            .chapter("text/b.xhtml", "b")
    };
    let new = || made().item("nav.xhtml", "properties='scripted nav'", nav);
    let media = "media-type='application/x-dtbncx+xml'";
    assert_eq!(opened(&new()).contents, expected);
    assert_eq!(
        opened(&made().item("toc.ncx", media, ncx)).contents,
        expected
    );
    let mut named = made().item("toc.xml", "media-type='text/xml'", ncx);
    named.spine_attributes = "toc='toc.xml'".to_owned();
    assert_eq!(opened(&named).contents, expected);
    // EPUB 3's comes first, unless there is nothing in it.
    let other = ncx.replace("One", "Other");
    assert_eq!(
        opened(&new().item("toc.ncx", media, other)).contents,
        expected
    );
    let both = made()
        .item("nav.xhtml", "properties='nav'", "<nav/>")
        .item("toc.ncx", media, ncx);
    assert_eq!(opened(&both).contents, expected);
}
