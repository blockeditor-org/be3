use super::*;

#[test]
fn templates_keep_their_order_and_take_their_editors_defaults() {
    let manifest = manifest_from_json(DOCUMENT).expect("the document is valid");
    let editor = &manifest.editors[0];
    let ids: Vec<_> = editor
        .templates
        .iter()
        .map(|template| template.id.as_str())
        .collect();
    assert_eq!(ids, ["main", "zero", "another"]);
    let main = editor.template("main").expect("main is declared");
    assert_eq!(main.name, "Counter");
    assert_eq!(main.icon, "\u{e0ef}");
    assert_eq!(main.category, TemplateCategory::Regular);
    assert_eq!(main.common, Some(3));
    assert!(main.debug);
    assert_eq!(Some(main.block_type), editor.edits.block_type());
    assert_eq!(main.file, None);
    let zero = editor.template("zero").expect("zero is declared");
    assert_eq!(zero.name, "Zero");
    assert_eq!(zero.icon, "\u{e167}");
    assert_eq!(zero.category, TemplateCategory::Template);
    assert_eq!(zero.common, None);
    let another = editor.template("another").expect("another is declared");
    let files = another.file.as_ref().expect("another is made of a file");
    assert_eq!(files.extensions, ["png"]);
    assert_eq!(
        another.block_type,
        Uuid::parse_str("00007072-6573-656e-7461-74696f6e0001").expect("a uuid")
    );
}
