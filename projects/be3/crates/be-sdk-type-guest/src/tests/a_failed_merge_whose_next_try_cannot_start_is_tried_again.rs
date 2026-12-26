use super::*;

/// A merge the server could not be given is tried again on a timer. A try that ends before it
/// has a merge to send, as the host cannot say what to merge or read a commit of it, sets the
/// timer for another, so the edits are saved with nothing else heard.
#[test]
fn a_failed_merge_whose_next_try_cannot_start_is_tried_again() {
    let cannot: [fn(&mut Sim<ChecklistContent>); 2] =
        [|sim| sim.fail_resumes = 1, |sim| sim.not_yet_loads = 1];
    for cannot in cannot {
        let mut sim = Sim::<ChecklistContent>::new(1, checklist_module);
        sim.open(0);
        sim.attach(0, 1, true);
        sim.operate(0, 1, add("ours"));
        sim.settle();
        let mut theirs = ChecklistContent::default();
        theirs.apply(&add("theirs"));
        sim.fail_publishes = 1;
        sim.publish_elsewhere(&theirs);
        assert_eq!(sim.failed_publishes, 1);

        cannot(&mut sim);
        for _ in 0..4 {
            sim.advance(5_000);
        }
        assert_eq!(sim.fail_resumes + sim.not_yet_loads, 0, "nothing failed");
        let mut saved = texts(&sim.head_content());
        saved.sort();
        assert_eq!(saved, ["ours", "theirs"]);
        assert!(sim.devices[0].status.clean);
        assert_eq!(sim.errors.len(), 1, "{:?}", sim.errors);
    }
}
