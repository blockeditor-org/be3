use super::*;

#[test]
fn text_that_does_not_parse_is_kept_and_marked() {
    let labels = ValueLabels::new();
    let text = |text: &str| CellValue::Value(DatabaseValue::String(text.to_owned()));
    let number = field(DatabaseFieldType::Number);
    let typed = |text| typed_cell(text, &number, &CellStyle::default(), &labels).0;
    let about = typed("about 4");
    assert_eq!(about, Some(text("about 4")));
    assert_eq!(misfit(&about.unwrap(), &number), Some("Not a number"));
    let four = typed("4").unwrap();
    assert_eq!(four, CellValue::Value(DatabaseValue::Number(4.0)));
    assert_eq!(misfit(&four, &number), None);
    assert_eq!(typed(""), None);
}
