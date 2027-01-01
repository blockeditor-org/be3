use super::*;
use be_sdk_beui::beui::Input;
use beui::clipboard::ClipItem;

#[test]
fn text_from_another_program_is_pasted_and_what_does_not_fit_is_marked() {
    let kinds = [
        ("A", DatabaseFieldType::String),
        ("B", DatabaseFieldType::Number),
    ];
    let (mut harness, fields) = table(&kinds);
    harness.click(cell(0, fields[0]));
    let text = "one\t1\r\n\"two\nlines\"\tabout 2\r\n\"say \"\"hi\"\"\"\t3\r\n";
    harness.step(vec![Input::Paste(ClipItem::text(text))]);
    harness.run();
    assert_eq!(said(&harness), "one|1\ntwo\nlines|about 2\nsay \"hi\"|3");
    let wrong = cell(1, fields[1]);
    assert_eq!(
        harness.accessible_description(&wrong).as_deref(),
        Some("Not a number")
    );
    assert_eq!(harness.accessible_description(&cell(0, fields[1])), None);
    harness.snapshot("text_in_a_column_of_numbers");
    assert_eq!(
        copied_text(&mut harness),
        ["one\t1\n\"two\nlines\"\tabout 2\nsay \"hi\"\t3"]
    );
}
