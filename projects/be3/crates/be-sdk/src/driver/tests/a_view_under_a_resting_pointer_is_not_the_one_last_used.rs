use super::*;
use be_sdk_api::Input;

/// A view that came under a pointer nobody moved is only hovered: the view last pointed at stays
/// the one last used, which the keyboard goes by.
#[test]
fn a_view_under_a_resting_pointer_is_not_the_one_last_used() {
    let mut driver = driven(Plain::default());
    let views = [shown(1), shown(2)];
    let hear = |driver: &mut Driver<Plain>, view: &ShownView, input| {
        let event = TimedInput {
            input,
            time_micros: None,
            over: None,
        };
        driver.input(view, &event, None);
        driver.frame(&views);
        driver.regions.active
    };
    let at = Pos2::new(5.0, 5.0);
    let first = Some(views[0].id());
    assert_eq!(hear(&mut driver, &views[0], Input::PointerMoved(at)), first);
    assert_eq!(
        hear(&mut driver, &views[1], Input::PointerRested(at)),
        first
    );
    assert_eq!(
        hear(&mut driver, &views[1], Input::PointerLeft),
        first,
        "nor is one the pointer left as something covered it"
    );
    assert_eq!(
        hear(&mut driver, &views[1], Input::PointerMoved(at)),
        Some(views[1].id())
    );
}
