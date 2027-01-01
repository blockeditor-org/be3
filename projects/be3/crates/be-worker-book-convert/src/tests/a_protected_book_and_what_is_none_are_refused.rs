use super::*;

#[test]
fn a_protected_book_and_what_is_none_are_refused() {
    let made = || Made::new().chapter("a.xhtml", "a");
    let refused = |data: Vec<u8>| match run(data, Task::Open) {
        Err(Unconverted::Failed(why)) => why,
        other => panic!("{other:?}"),
    };
    let protected = "This book is copy-protected, so it can't be read here.";
    for file in ["rights.xml", "sinf.xml", "license.lcpl"] {
        let made = made().file(&format!("META-INF/{file}"), "<rights/>");
        assert_eq!(refused(made.zip()), protected);
    }
    let encrypted = |methods: &[&str]| {
        let data = methods.iter().map(|method| {
            format!("<enc:EncryptedData><enc:EncryptionMethod Algorithm='{method}'/></enc:EncryptedData>")
        });
        let xml = format!("<encryption>{}</encryption>", data.collect::<String>());
        made().file("META-INF/encryption.xml", xml)
    };
    let fonts = [
        "http://www.idpf.org/2008/embedding",
        "http://ns.adobe.com/pdf/enc#RC",
    ];
    let aes = "http://www.w3.org/2001/04/xmlenc#aes128-cbc";
    assert_eq!(refused(encrypted(&[fonts[0], aes]).zip()), protected);
    assert_eq!(opened(&encrypted(&fonts)).chapters.len(), 1);

    let other = "This file is not an EPUB, so it can't be read here.";
    assert_eq!(refused(b"%PDF-1.7".to_vec()), other);
    assert_eq!(refused(Vec::new()), other);
    assert_eq!(
        refused(zipped([("a.txt", "a".as_bytes())].into_iter())),
        other
    );
    assert_eq!(refused(Made::new().zip()), other);
}
