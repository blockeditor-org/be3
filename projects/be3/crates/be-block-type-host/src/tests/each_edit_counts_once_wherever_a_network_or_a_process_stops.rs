use std::time::Duration;

use super::fleet::*;

/// How many runs, and how many steps each takes.
const RUNS: u64 = 100;
const STEPS: usize = 40;

/// Three devices edit one counter while each one's network goes, comes back, or stops in the
/// middle of an answer, processes end and start again, the lease is claimed, heads are written
/// beside the session, its content is replaced, and outboxes drain. What a device seals holds all
/// it shows, as a version command has it do; and once every device is back and has sent what it kept,
/// every device and the server count each edit once, but for one a process that ended without
/// writing it had not sent, or that a replacement was made without, which counts everywhere or
/// nowhere.
#[test]
fn each_edit_counts_once_wherever_a_network_or_a_process_stops() {
    let failed: Vec<(u64, String)> = (0..RUNS)
        .filter_map(|seed| Some((seed, run(&steps(seed)).err()?)))
        .collect();
    if let Some((first, why)) = failed.first() {
        let seeds: Vec<u64> = failed.iter().map(|(seed, _)| *seed).collect();
        panic!(
            "runs {seeds:?} of {RUNS} failed; run {first}:\n{:#?}\n{why}",
            steps(*first)
        );
    }
}

fn steps(seed: u64) -> Vec<Step> {
    let mut draws = Draws(seed);
    let mut steps = Vec::new();
    for _ in 0..STEPS {
        let device = usize::try_from(draws.below(DEVICES as u64)).expect("a small number");
        steps.push(match draws.below(29) {
            0..=6 => Step::Add(device),
            7 => Step::Keep(device),
            8 | 9 => Step::PublishElsewhere,
            10 => Step::Tell(device, Told::Seal),
            11 => Step::Tell(device, Told::Claim),
            12 => Step::Tell(device, Told::Head),
            13 | 14 => Step::Away(device, true),
            15 | 16 => Step::Away(device, false),
            17 | 18 => Step::Carries(
                device,
                Carries::Next(draws.below(4)),
                Carries::Next(draws.below(4)),
            ),
            19 | 20 => Step::Carries(device, Carries::Everything, Carries::Everything),
            21 => Step::Stop(device),
            22 => Step::Crash(device),
            23 => Step::Start(device),
            24 => Step::Replace(device),
            25 | 26 => Step::Finish(device),
            27 => Step::Tell(device, Told::Grow),
            _ => Step::Wait(Duration::from_secs(3)),
        });
        if draws.below(4) != 0 {
            steps.push(Step::Settle);
        }
    }
    steps
}
