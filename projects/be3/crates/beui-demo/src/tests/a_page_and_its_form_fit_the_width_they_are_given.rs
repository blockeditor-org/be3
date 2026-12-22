use super::*;

#[test]
fn a_page_and_its_form_fit_the_width_they_are_given() {
    for (size, beside, name) in [(WIDE, true, "a_page"), (PHONE, false, "a_page_on_a_phone")] {
        let mut test = alone(size, Page::Layout);
        test.frame(Vec::new());
        reveal(&mut test, "demo.page.devices");
        let handle = test.rect_of("demo.page.handle");
        let you = test.rect_of("demo.page.you");
        assert_eq!(
            handle.left() > you.center().x,
            beside,
            "{name}: labels beside their controls"
        );
        test.snapshot(name);
    }
}
