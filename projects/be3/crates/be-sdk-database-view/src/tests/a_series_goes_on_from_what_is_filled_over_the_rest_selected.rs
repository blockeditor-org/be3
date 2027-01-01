use super::*;

#[test]
fn a_series_goes_on_from_what_is_filled_over_the_rest_selected() {
    let (mut harness, fields) = table(&[
        ("A", DatabaseFieldType::Number),
        ("B", DatabaseFieldType::String),
    ]);
    let rows: &[&[&str]] = &[
        &["1234567890123456", "Week 1"],
        &["1234567890123457", ""],
        &["", ""],
        &["", "end"],
    ];
    fill(&mut harness, &fields, rows);
    harness.click(cell(0, fields[0]));
    let shift = Modifiers::SHIFT;
    let ctrl_shift = Modifiers {
        ctrl: true,
        ..shift
    };
    (0..2).for_each(|_| harness.key(Key::ArrowDown, shift));
    harness.key(Key::D, ctrl_shift);
    harness.run();
    assert_eq!(
        said(&harness),
        "1234567890123456|Week 1\n1234567890123457|\n1234567890123458|\n|end"
    );
    undo(&mut harness);

    fill(
        &mut harness,
        &fields[..1],
        &[&["0.1"], &["0.3"], &[""], &[""]],
    );
    harness.click(cell(0, fields[1]));
    harness.key(Key::ArrowLeft, Modifiers::NONE);
    (0..3).for_each(|_| harness.key(Key::ArrowDown, shift));
    harness.key(Key::D, ctrl_shift);
    harness.run();
    assert_eq!(said(&harness), "0.1|Week 1\n0.3|\n0.5|\n0.7|end");
}
