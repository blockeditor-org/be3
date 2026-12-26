use super::*;

/// A device types, its submissions come late or never, and it stops, losing its last edits,
/// again and again, beside a device that never does. Whatever the order the copies come in, no
/// edit lands twice, only those lost as the device stopped may be missing, and every replica,
/// one opening at the end too, holds the same.
#[test]
fn seeded_stops_and_late_copies_land_each_edit_once() {
    for seed in 1..=60 {
        stops_and_late_copies(seed);
    }
}

fn stops_and_late_copies(seed: u64) {
    let mut state = seed;
    let mut below = move |bound: u64| {
        // xorshift64
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % bound
    };
    let mut sim = Sim::<CounterContent>::new(3, counter_module);
    sim.keeps_edits = true;
    for device in 0..2 {
        sim.open(device);
        sim.attach(device, 1, true);
    }
    sim.stalled_from = Some(1);
    // Each edit adds a digit of its own in base four, so a sum says how often each landed.
    let (mut typed, mut kept, mut lost) = (0, Vec::new(), Vec::new());
    // Copies on their way whose replica is gone, or that it was not answered for.
    let mut late = Vec::new();
    for _ in 0..60 {
        match below(10) {
            0..=3 if typed < 28 => {
                sim.operate(1, 1, Counter::add(1 << (2 * typed)));
                kept.push(typed);
                typed += 1;
            }
            4 => sim.operate(0, 1, Counter::add(1 << 56)),
            5 | 6 => deliver(&mut sim),
            7 if !late.is_empty() => {
                let copy = late.swap_remove(below(late.len() as u64) as usize);
                sim.number(1, copy);
            }
            8 => {
                for (device, call) in std::mem::take(&mut sim.held) {
                    if let (1, Call::Submit { submission, .. }) = (device, call) {
                        late.push(submission);
                    }
                }
                let held = sim.devices[1].status.journaled_taken as usize;
                let unheld = sim.devices[1].kept.len() - held;
                let losing = below(1 + unheld.min(2) as u64) as usize;
                lost.extend(kept.split_off(kept.len() - losing));
                sim.reopen_after_stop(1, losing);
            }
            9 => sim.advance(crate::QUIET_INTERVAL),
            _ => {}
        }
        sim.settle();
    }
    sim.stalled_from = None;
    for copy in late {
        sim.number(1, copy);
    }
    sim.settle();
    while !sim.held.is_empty() {
        deliver(&mut sim);
        sim.settle();
    }
    for _ in 0..3 {
        sim.advance(crate::QUIET_INTERVAL);
        sim.settle();
    }
    sim.open(2);
    let sum = count(&sim.content(1));
    for edit in 0..typed {
        let landed = sum >> (2 * edit) & 3;
        assert!(
            landed == 1 || landed == 0 && lost.contains(&edit),
            "seed {seed}: edit {edit} landed {landed} times, lost {lost:?}"
        );
    }
    for device in [0, 2] {
        assert_eq!(
            count(&sim.content(device)),
            sum,
            "seed {seed}: device {device}"
        );
    }
    assert_eq!(count(&sim.head_content()), sum, "seed {seed}: the head");
    assert!(
        sim.devices[1].status.clean,
        "seed {seed}: the edits settled"
    );
}

/// The server numbers what the device sent last, and says so.
fn deliver(sim: &mut Sim<CounterContent>) {
    if let Some((
        _,
        Call::Submit {
            submission, reply, ..
        },
    )) = sim.held.pop()
    {
        sim.number(1, submission);
        sim.to(1, |host| {
            reply.send(host, &be_sdk_type_api::host::Submitted::Held)
        });
    }
}
