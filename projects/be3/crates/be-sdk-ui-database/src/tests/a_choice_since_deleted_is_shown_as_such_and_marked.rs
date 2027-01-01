use super::*;

#[test]
fn a_choice_since_deleted_is_shown_as_such_and_marked() {
    let gone = CellValue::Value(DatabaseValue::Enum(Uuid::new_v4()));
    let status = field(DatabaseFieldType::Enum);
    let labels = ValueLabels::new();
    assert_eq!(shown_text(&gone, &status, &labels), "Deleted choice");
    assert!(misfit(&gone, &status).is_some());
}
