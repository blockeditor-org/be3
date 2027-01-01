use super::*;
use crate::reactive::*;
use crate::styled::*;

#[test]
fn a_number_scrubbed_in_tenths_has_no_digits_of_reckoning() {
    let _root = crate::reactive::RootScope::new();
    let (document, [input]) = toolbar_of(|| {
        let value = create_signal(0.1);
        [view! {
            <NumberInput value={value} drag={NumberDrag::Linear { speed: 0.1 }} />
        }]
    });
    let mut harness = Harness::new(document);
    harness.frame(Vec::new());
    let middle = harness.center(input);
    harness.drag(middle, middle + Vec2::new(12.0, 0.0));
    harness.frame(Vec::new());
    let shown = harness.find("number.text");
    assert_eq!(text_of(harness.document(), shown), "1.3");
}
