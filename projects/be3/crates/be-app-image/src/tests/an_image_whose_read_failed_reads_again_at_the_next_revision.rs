use super::*;

use be_sdk_beui::be_block_content::LiveEdit;
use be_type_image::ImageOp;

/// An image whose payload is in a part of its own (a file dropped on a canvas and made a block
/// of) reads it by range: a read the store fails (a part not reached yet) leaves it undecoded,
/// and it reads again at the next revision, which may be what the read waited for, and shows
/// the image then.
#[test]
fn an_image_whose_read_failed_reads_again_at_the_next_revision() {
    let mut editor: BeuiTest<ImageRoot> = BeuiTest::editing(Uuid::new_v4());
    let image = ImageFile::from_file("picture.png", png(8, 4));
    let header = image.header().clone();
    editor.store().hold_parts(None, image);
    editor
        .store()
        .refuse_reads(Some("the part is not reached yet"));
    editor.settle();
    assert_eq!(
        editor.content::<ImageContent>(None).header().width,
        0,
        "nothing is decoded while the payload cannot be read"
    );

    editor.store().refuse_reads(None);
    editor.store().apply_elsewhere(
        None,
        ImageContent::encode_operation(&ImageOp::SetHeader(header)),
    );
    editor.settle_until("the image to be decoded", |editor| {
        editor.content::<ImageContent>(None).header().width == 8
    });
    let header = editor.content::<ImageContent>(None).header().clone();
    assert_eq!(
        (header.width, header.height),
        (8, 4),
        "read again at the next revision, the image is decoded"
    );
    assert!(editor.rect_of("image.picture").is_positive());
}
