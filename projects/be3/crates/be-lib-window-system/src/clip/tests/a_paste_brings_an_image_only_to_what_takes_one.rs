use super::*;

#[test]
fn a_paste_brings_an_image_only_to_what_takes_one() {
    let wanted = |formats: &[&str]| -> Vec<String> {
        formats.iter().map(|format| (*format).to_owned()).collect()
    };
    let field = wanted(&[formats::TEXT_FRAGMENT, formats::TEXT]);
    let document = wanted(&[formats::PNG, formats::TEXT_FRAGMENT, formats::TEXT]);
    let plain = wanted(&[formats::TEXT]);
    let blocks = wanted(&[formats::BLOCKS, formats::PNG]);
    let copied = ClipItem::text("copied");
    let text = |format: &str| (format == formats::TEXT).then(|| copied.clone());
    let nothing = |_: &str| None;
    let image = Some("image");

    assert_eq!(brought(&document, nothing, image), Brought::Image("image"));
    assert_eq!(brought(&document, text, image), Brought::Image("image"));
    assert_eq!(
        brought(&document, text, None::<&str>),
        Brought::Held(copied.clone())
    );
    assert_eq!(brought(&field, text, image), Brought::Held(copied.clone()));
    assert_eq!(brought(&field, nothing, image), Brought::NotTaken);
    assert_eq!(brought(&plain, nothing, image), Brought::Nothing);
    assert_eq!(brought(&field, nothing, None::<&str>), Brought::Nothing);
    let block = ClipItem::new(formats::BLOCKS, Vec::new());
    let held = |format: &str| (format == formats::BLOCKS).then(|| block.clone());
    assert_eq!(brought(&blocks, held, image), Brought::Held(block.clone()));
}
