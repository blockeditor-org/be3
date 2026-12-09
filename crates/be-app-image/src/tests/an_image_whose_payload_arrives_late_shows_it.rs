use super::*;

/// An image whose payload is in a part of its own reads it by range, which may be answered
/// frames later (a busy store): it shows the image once it arrives.
#[test]
fn an_image_whose_payload_arrives_late_shows_it() {
    let mut editor: BeuiTest<ImageRoot> = BeuiTest::editing(Uuid::new_v4());
    editor
        .store()
        .hold_parts(None, ImageFile::from_file("picture.png", png(8, 4)));
    editor.store().hold_reads(true);
    editor.run();
    assert_eq!(editor.content::<ImageContent>(None).header().width, 0);

    assert!(editor.store().release_read(), "the payload was asked for");
    editor.settle_until("the image to be decoded", |editor| {
        editor.content::<ImageContent>(None).header().width == 8
    });
    let header = editor.content::<ImageContent>(None).header().clone();
    assert_eq!(
        (header.width, header.height),
        (8, 4),
        "the image is decoded"
    );
}
