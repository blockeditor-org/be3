use super::*;

#[test]
fn a_picture_file_becomes_an_image_and_back() {
    let module = crate::block_types();
    let claims = |name: &str, first: &[u8]| {
        let claimed = module.claims(name.into(), first.to_vec(), false, false);
        pollster::block_on(claimed) == Some(ImageContent::CONTENT_TYPE)
    };
    let jpeg = b"\xff\xd8\xff\xe0\0\x10JFIF";
    assert!(claims("logo.png", b"\x89PNG\r\n\x1a\n\0"));
    assert!(claims("photo.jfif", jpeg) && claims("photo", jpeg) && claims("photo.png", jpeg));
    assert!(claims("scan.bmp", b"BM\x46\0\0\0\0\0\0\0\x36\0"));
    assert!(claims("plain.pnm", b"P6\n1 1") && claims("old.tga", &[0, 0, 2]));
    assert!(claims("scan.tif", b"II*\0") && !claims("Red.nef", b"II*\0"));
    assert!(claims("old.bmp", b"BM\x46\0\0\0\x01\0\0\0"));
    assert!(claims("site", b"\0\0\x01\0\x02\0") && !claims("data", b"\0\0\x01\0\0\0"));
    assert!(!claims("logo.png", b"A text that is called a picture"));
    assert!(!claims("notes.txt", b"BMW, parked") && !claims("tasks", b"P1 first"));
    assert!(!claims("sound.webp", b"RIFF\0\0\0\0WAVE"));

    let Ok(Some(bytes)) = pollster::block_on(module.apply(
        ImageContent::CONTENT_TYPE,
        None,
        3,
        Change::FromFile(FileChange {
            name: "logo.png".into(),
            bytes: vec![1, 2, 3],
        }),
    )) else {
        panic!("a picture becomes an image");
    };
    let image = ImageContent::decode(&bytes).unwrap();
    assert_eq!(image.header().source_name, "logo.png");
    assert_eq!(image.header().media_type, "image/png");
    assert_eq!(
        pollster::block_on(module.to_file(ImageContent::CONTENT_TYPE, bytes)),
        Ok(Some(PlainFile {
            bytes: vec![1, 2, 3],
            name: Some("logo.png".to_owned()),
            extension: "png".to_owned(),
            media_type: "image/png".to_owned(),
        }))
    );
}
