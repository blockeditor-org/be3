use super::*;

#[test]
fn a_paste_brings_an_image_only_to_what_takes_one() {
    let wanted = |formats: &[&str]| -> Vec<String> {
        formats.iter().map(|format| (*format).to_owned()).collect()
    };
    let field = wanted(&[formats::TEXT]);
    let document = wanted(&[formats::PNG, formats::TEXT]);
    let blocks = wanted(&[formats::BLOCKS, formats::PNG]);
    let text = |format: &str| format == formats::TEXT;
    let nothing = |_: &str| false;

    assert_eq!(brought(&document, nothing, true), Brought::Image);
    assert_eq!(brought(&document, text, true), Brought::Image);
    assert_eq!(
        brought(&document, text, false),
        Brought::Held(formats::TEXT)
    );
    assert_eq!(brought(&field, text, true), Brought::Held(formats::TEXT));
    assert_eq!(brought(&field, nothing, true), Brought::NotTaken);
    assert_eq!(brought(&field, nothing, false), Brought::Nothing);
    let held = |format: &str| format == formats::BLOCKS;
    assert_eq!(brought(&blocks, held, true), Brought::Held(formats::BLOCKS));
}
