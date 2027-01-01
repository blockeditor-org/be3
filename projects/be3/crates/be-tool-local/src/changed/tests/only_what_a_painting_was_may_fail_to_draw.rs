use super::*;

/// The browser painting can't be drawn, as the tests give no rasterizer.
#[test]
fn only_what_a_painting_was_may_fail_to_draw() {
    let browser = BrowserSnapshot::new([2, 2], "<html></html>");
    let browser = browser.encode().unwrap();
    let was_unreadable = drawn("was", &browser, &native(&[RED]), None);
    assert_eq!(was_unreadable, (Ok(1), vec!["0.after.png".to_owned()]));
    assert!(drawn("is", &native(&[RED]), &browser, None).0.is_err());
}
