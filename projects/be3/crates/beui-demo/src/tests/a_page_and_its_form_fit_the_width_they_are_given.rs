use super::*;

/// A small phone, whose page leaves a form too little room for labels beside controls.
const NARROW: Vec2 = Vec2::new(320.0, 640.0);

#[test]
fn a_page_and_its_form_fit_the_width_they_are_given() {
    for (size, beside, name) in [(WIDE, true, "a_page"), (NARROW, false, "a_page_on_a_phone")] {
        let mut test = alone(size, Page::Layout);
        test.frame(Vec::new());
        reveal(&mut test, "demo.page.devices");
        let handle = test.rect_of("demo.page.handle");
        let you = test.rect_of("demo.page.you");
        assert_eq!(
            handle.left() > you.left() + 50.0,
            beside,
            "{name}: labels beside their controls"
        );
        test.snapshot(name);
    }
}
