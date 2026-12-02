use super::*;

/// A banner in the warning tone leads with a warning sign on the shade, its message in the
/// ordinary text colour, and goes once its button is pressed.
#[test]
fn a_warning_banner_leads_with_a_warning_sign() {
    let mut test = alone(WIDE, Page::Overlays);
    reveal(&mut test, "demo.warning_banner.dismiss");
    test.snapshot("a_warning_banner_leads_with_a_warning_sign");
    test.click("demo.warning_banner.dismiss");
    test.frame(Vec::new());
    assert!(!test.shown("demo.warning_banner"));
}
