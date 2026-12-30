use be_block_model::Misread;

use super::*;

#[test]
fn clearing_a_damaged_component_value_leaves_the_others_theirs() {
    let [schema_id, field_id] = std::array::from_fn(|_| Uuid::new_v4());
    let ids: [Uuid; 3] = std::array::from_fn(|_| Uuid::new_v4());
    let mut entities = ids.map(entity);
    let selected = HashSet::from(ids);
    attach_component(&mut entities, &selected, schema_id);
    let value = CellValue::from(DatabaseValue::String("alpha".to_owned()));
    (entities[0].components[0].values).insert(field_id, value.clone());
    (entities[1].components[0].unread).insert(field_id, Misread::Damaged);
    (entities[2].components[0].unread).insert(field_id, Misread::Newer);

    clear_damaged_value(&mut entities, &selected, schema_id, field_id);
    let held = |at: usize| &entities[at].components[0];
    assert_eq!(held(0).values.get(&field_id), Some(&value));
    assert!(held(1).unread.is_empty());
    assert_eq!(held(2).unread.get(&field_id), Some(&Misread::Newer));
}
