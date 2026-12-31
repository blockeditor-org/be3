use super::*;
use be_block_content::Misread;

#[test]
fn a_status_says_some_is_unread_as_edits_take_it_and_bring_it_back() {
    let mut sim = Sim::<ChecklistContent>::new(1, checklist_module);
    sim.open(0);
    let misread = |sim: &Sim<ChecklistContent>| sim.devices[0].status.misread;
    let (item, newer) = a_pinned_checklist();
    assert!(sim.change(
        0,
        Change::Replace {
            bytes: newer.to_bytes(),
            restores: false
        }
    ));
    assert_eq!(misread(&sim), Some(Misread::Newer));

    sim.attach(0, 1, true);
    sim.operate(0, 1, ModelChange::remove(item).into());
    sim.settle();
    assert_eq!(misread(&sim), None, "all that is left reads");
    assert!(sim.change(0, Change::Undo));
    assert_eq!(misread(&sim), Some(Misread::Newer), "the item is back");
}
