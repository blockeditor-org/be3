use super::*;
use std::time::Duration;

fn says(test: &DocumentTest, label: &str) -> bool {
    test.document()
        .accessibility_view()
        .expect("an accessibility tree")
        .nodes()
        .any(|node| node.label() == Some(label))
}

#[test]
fn a_list_with_nothing_offers_a_start_and_shows_a_bar_once_loading_takes_long() {
    let mut test = alone(WIDE, Page::Rows);
    reveal(&mut test, "demo.empty.import");
    test.snapshot("a_list_with_nothing_offers_a_start");
    test.click("demo.empty.import");
    test.pause(Duration::from_millis(100));
    assert!(
        !says(&test, "Importing recipes"),
        "what comes quickly has no bar flash up before it"
    );
    test.pause(Duration::from_millis(400));
    assert!(says(&test, "Importing recipes"));
    test.snapshot("a_list_that_loads_long_shows_a_bar");
}
