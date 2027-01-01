use super::*;

#[test]
fn text_that_does_not_parse_is_kept_and_marked() {
    let labels = ValueLabels::new();
    let text = |text: &str| CellValue::Value(DatabaseValue::String(text.to_owned()));
    let number = field(DatabaseFieldType::Number);
    let typed = typed_cell("about 4", &number, &labels);
    assert_eq!(typed, Some(text("about 4")));
    assert_eq!(misfit(&typed.unwrap(), &number), Some("Not a number"));
    let typed = typed_cell("4", &number, &labels).unwrap();
    assert_eq!(typed, CellValue::Value(DatabaseValue::Number(4.0)));
    assert_eq!(misfit(&typed, &number), None);
    assert_eq!(typed_cell("", &number, &labels), None);
}
