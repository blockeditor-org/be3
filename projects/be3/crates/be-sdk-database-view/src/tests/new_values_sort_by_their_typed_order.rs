use super::*;

#[test]
fn new_values_sort_by_their_typed_order() {
    let labels = BlockLabels::default();
    assert_eq!(
        order(
            &DatabaseValue::Boolean(false),
            &DatabaseValue::Boolean(true),
            &field(DatabaseFieldType::Boolean),
            &labels,
        ),
        Ordering::Less
    );
    assert_eq!(
        order(
            &DatabaseValue::Color(DatabaseColor {
                red: 0,
                green: 255,
                blue: 0,
                alpha: 255,
            }),
            &DatabaseValue::Color(DatabaseColor {
                red: 1,
                green: 0,
                blue: 0,
                alpha: 0,
            }),
            &field(DatabaseFieldType::Color),
            &labels,
        ),
        Ordering::Less
    );
    assert_eq!(
        order(
            &DatabaseValue::LocalDateTime(-1),
            &DatabaseValue::LocalDateTime(0),
            &field(DatabaseFieldType::LocalDateTime),
            &labels,
        ),
        Ordering::Less
    );
}
