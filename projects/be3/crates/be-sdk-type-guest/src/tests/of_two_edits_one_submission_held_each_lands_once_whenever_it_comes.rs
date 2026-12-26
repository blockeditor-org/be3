use super::*;

/// Two edits typed behind one on its way go out as one submission, and the replica is opened
/// again (as after a crash) before it hears of it. Given both again, it submits the first alone,
/// then the second. The copy that holds both reaches the server before either, between them, or
/// after both: every replica passes over whichever holds an edit the order has, one opening later
/// on the journal or on a seal of it too, and each edit lands once.
#[test]
fn of_two_edits_one_submission_held_each_lands_once_whenever_it_comes() {
    for before in 0..3 {
        let mut sim = Sim::<CounterContent>::new(4, counter_module);
        sim.keeps_edits = true;
        for device in 0..2 {
            sim.open(device);
            sim.attach(device, 1, true);
        }
        sim.stalled_submits = true;
        for by in [1, 10, 100] {
            sim.operate(1, 1, Counter::add(by));
        }
        sim.settle();
        let number_held = |sim: &mut Sim<CounterContent>| {
            let Some((
                _,
                Call::Submit {
                    submission, reply, ..
                },
            )) = sim.held.pop()
            else {
                panic!("the replica submitted");
            };
            sim.number(1, submission);
            sim.to(1, |host| {
                reply.send(host, &be_sdk_type_api::host::Submitted::Held)
            });
            sim.settle();
        };
        number_held(&mut sim);
        let Some((_, Call::Submit { submission, .. })) = sim.held.pop() else {
            panic!("the two edits behind it were submitted");
        };
        let held = Submitted::decode(&submission.payload).expect("a submission decodes");
        assert_eq!(
            (held.first, held.through),
            (2, 3),
            "one submission holds both"
        );

        sim.errors.clear();
        sim.reopen_after_stop(1, 0);
        for _ in 0..before {
            number_held(&mut sim);
        }
        sim.number(1, submission);
        sim.settle();
        sim.stalled_submits = false;
        while !sim.held.is_empty() {
            number_held(&mut sim);
        }
        sim.open(2);
        for _ in 0..3 {
            sim.advance(crate::QUIET_INTERVAL);
            sim.settle();
        }
        sim.open(3);
        assert_eq!(
            count(&sim.head_content()),
            111,
            "once each ({before} before)"
        );
        for device in 0..4 {
            assert_eq!(count(&sim.content(device)), 111, "device {device}");
        }
        assert!(sim.devices[1].status.clean, "the edits settled");
        assert!(sim.errors.is_empty(), "{:?}", sim.errors);
    }
}
