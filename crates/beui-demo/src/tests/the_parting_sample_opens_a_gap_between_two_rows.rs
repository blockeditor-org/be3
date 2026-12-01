use super::*;

#[test]
fn the_parting_sample_opens_a_gap_between_two_rows() {
    let mut test = alone(WIDE, Page::Reordering);
    reveal(&mut test, "demo.parting.task.3");
    test.click("demo.parting.move");
    test.click("demo.parting.move");
    test.settle();
    let first = test.rect_of("demo.parting.task.0");
    let second = test.rect_of("demo.parting.task.1");
    assert!(
        second.top() - first.bottom() > first.height(),
        "the gap opens before the second row, a row high: {first:?} then {second:?}"
    );
    test.snapshot("the_parting_sample_opens_a_gap_between_two_rows");
}
