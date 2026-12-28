use super::*;
use be_type_image::ImageHeader;

/// Another build found another type, size or thumbhash for the same bytes.
#[test]
fn opening_an_image_that_was_measured_writes_nothing() {
    let mut editor: BeuiTest<ImageRoot> = BeuiTest::editing(Uuid::new_v4());
    let measured = ImageHeader {
        source_name: "picture.png".to_owned(),
        media_type: "image/x-png".to_owned(),
        width: 9,
        height: 4,
        thumbhash: Some(vec![1, 2, 3]),
        ..ImageHeader::default()
    };
    editor.hold(None, ImageContent::new(measured.clone(), png(8, 4)));

    editor.run();
    editor.run();

    assert!(editor.rect_of("image.picture").is_positive());
    assert_eq!(editor.content::<ImageContent>(None).header(), &measured);
    assert_eq!(editor.store().applied(None), 0);
}
