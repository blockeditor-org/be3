use super::*;

#[test]
fn a_date_and_numbered_words_alone_are_counted_on() {
    let kinds = [
        ("A", DatabaseFieldType::String),
        ("B", DatabaseFieldType::Date),
        ("C", DatabaseFieldType::Number),
    ];
    let (mut harness, fields) = table(&kinds);
    let held: &[&[&str]] = &[
        &["Week 09", "2027-02-27", "4"],
        &["", "", ""],
        &["", "", "9"],
    ];
    fill(&mut harness, &fields, held);
    harness.drag(cell(0, fields[0]), cell(0, fields[2]));
    harness.run();
    harness.drag("database-view.fill", cell(2, fields[2]));
    harness.run();
    assert_eq!(
        said(&harness),
        "Week 09|2027-02-27|4\nWeek 10|2027-02-28|4\nWeek 11|2027-03-01|4"
    );

    harness.drag(cell(1, fields[0]), cell(2, fields[0]));
    harness.key(Key::D, Modifiers::CTRL);
    harness.run();
    assert!(
        said(&harness).ends_with("Week 10|2027-03-01|4"),
        "the keys copy: {}",
        said(&harness)
    );
}
