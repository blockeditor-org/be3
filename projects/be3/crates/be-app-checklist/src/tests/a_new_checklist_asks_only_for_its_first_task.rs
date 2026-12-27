use super::*;

#[test]
fn a_new_checklist_asks_only_for_its_first_task() {
    let mut checklist = Harness::new(&[]);
    checklist.snapshot("a_new_checklist_asks_only_for_its_first_task");
}
