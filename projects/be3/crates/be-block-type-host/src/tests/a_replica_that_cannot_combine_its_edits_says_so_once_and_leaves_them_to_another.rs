use super::fleet::*;

const COMBINED: &str = "cannot be combined";

/// Two devices come back at once with edits the server's journal holds, and one of them lost the
/// entries it would replay to merge its own with the head. Nothing of its waits to be set aside:
/// it says so once, and neither asks again nor gives up a later edit. The entries stay in the
/// server's journal, so the next holder saves them all, each once.
#[test]
fn a_replica_that_cannot_combine_its_edits_says_so_once_and_leaves_them_to_another() {
    let mut met = 0;
    for (what, steps) in TWO_SEALS {
        for device in 0..DEVICES {
            let mut fleet = Fleet::new(DEVICES);
            let mut edits = Edits::default();
            edits.take(&mut fleet, steps);
            bring_back(&mut fleet);
            fleet.tell(device, Told::Forget);
            for device in 0..DEVICES {
                fleet.tell(device, Told::Connect);
            }
            fleet.settle();
            let told = |fleet: &Fleet| {
                let told = fleet.told(device);
                told.iter().filter(|told| told.contains(COMBINED)).count()
            };
            if told(&fleet) == 0 {
                continue;
            }
            met += 1;
            assert_eq!(fleet.set_aside(), 0, "{what}, {device}: nothing waited");
            for _ in 0..4 {
                round(&mut fleet);
            }
            edits.take(&mut fleet, &[Step::Add(device)]);
            for _ in 0..4 {
                round(&mut fleet);
            }
            assert_eq!(told(&fleet), 1, "{what}, {device}: {}", fleet.statuses());

            fleet.stop(device);
            for _ in 0..4 {
                round(&mut fleet);
            }
            let once = vec![1; edits.made as usize];
            assert_eq!(
                times(fleet.on_the_server(), edits.made),
                once,
                "{what}, {device}: {}",
                fleet.statuses()
            );
        }
    }
    assert!(met > 0, "no replica met a head it could not combine with");
}
