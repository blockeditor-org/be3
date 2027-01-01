use super::*;

#[test]
fn a_book_says_what_it_is_and_either_way_what_its_cover_is() {
    let made = || {
        let mut made = Made::new().chapter("a.xhtml", "a").chapter("b.xhtml", "b");
        made.metadata =
            "<dc-metadata><dc:title>\n A &eacute;  book</dc:title><dc:title>Second</dc:title>\
            <dc:language>ja</dc:language></dc-metadata><meta name='cover' content='old.png'/>"
                .to_owned();
        made.spine_attributes = "page-progression-direction='rtl'".to_owned();
        made.item("old.png", "media-type='image/png'", png(1, 1))
    };
    let said = opened(&made());
    assert_eq!(said.title.as_deref(), Some("A é book"));
    assert_eq!(said.language.as_deref(), Some("ja"));
    assert_eq!(said.cover.as_deref(), Some("OPS/old.png"));
    assert!(said.right_to_left);
    assert!(said.contents.is_empty());
    let sizes = made().files.into_iter().take(2);
    let sizes: Vec<u64> = sizes.map(|(_, bytes)| bytes.len() as u64).collect();
    assert_eq!(said.chapters, sizes);

    let new = made().item("new.png", "properties='cover-image'", png(1, 1));
    assert_eq!(opened(&new).cover.as_deref(), Some("OPS/new.png"));

    let bare = opened(&Made::new().chapter("a.xhtml", "a"));
    assert_eq!(
        (bare.title, bare.cover, bare.right_to_left),
        (None, None, false)
    );
}
