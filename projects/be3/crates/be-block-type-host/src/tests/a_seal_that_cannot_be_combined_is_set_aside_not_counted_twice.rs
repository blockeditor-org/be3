use super::fleet::*;

/// A device's seal waits to be sent as the device goes over to a build that cannot read the
/// entries it holds. Another device's seal holds some of them, so a merge that does not know which
/// would count those twice: the seal is set aside among the unsent edits instead. A device with no
/// seal waiting goes over too: what it numbered and never sealed is lost with the formats
/// (projects/be3/decisions/a_journal_is_tagged_by_its_formats.md), and nothing counts twice. Once
/// every device went over, the next edit is saved.
#[test]
fn a_seal_that_cannot_be_combined_is_set_aside_not_counted_twice() {
    let mut failed = Vec::new();
    let (mut waited, mut set_aside) = (0, 0);
    for (what, steps) in TWO_SEALS {
        for device in 0..DEVICES {
            let mut fleet = Fleet::new(DEVICES);
            let mut edits = Edits::default();
            edits.take(&mut fleet, steps);
            if fleet.runs(device) {
                fleet.settle();
            }
            let seal_waits = fleet.devices[device].shown.lock().unwrap().waiting > 0;
            waited += usize::from(seal_waits);
            if fleet.runs(device) {
                fleet.stop(device);
            }
            fleet.devices[device].formats = Some("a later build's");
            bring_back(&mut fleet);
            for _ in 0..12 {
                round(&mut fleet);
            }
            set_aside += fleet.set_aside();
            // No session is of two builds: every device starts again on the later one.
            for device in 0..DEVICES {
                fleet.stop(device);
                fleet.devices[device].formats = Some("a later build's");
            }
            bring_back(&mut fleet);
            for _ in 0..4 {
                round(&mut fleet);
            }
            edits.take(&mut fleet, &[Step::Add(device)]);
            for _ in 0..4 {
                round(&mut fleet);
            }
            let server = times(fleet.on_the_server(), edits.made);
            let twice = server.iter().any(|count| *count > 1);
            let lost = seal_waits && server.contains(&0) && fleet.set_aside() == 0;
            let saved = server.last() == Some(&1);
            if twice || lost || !saved {
                failed.push(format!(
                    "{what}, device {device} on another build: server {server:?}\n{}",
                    fleet.statuses()
                ));
            }
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n\n"));
    assert!(waited > 0, "no seal waited as its device went over");
    assert!(set_aside > 0, "no seal was set aside");
}
