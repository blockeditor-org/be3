use super::*;

/// How many frames the window and the root's passes ran from be-host's start until be-root's
/// workspace on the test's server was open and in step, on seams `setup` makes, with drive's
/// `holds within-frame` when `within`; and how many calls its rounds held back.
fn frames(setup: Setup, within: bool) -> (Vec<String>, usize) {
    let mut running = in_host_with(setup, true);
    if within {
        running.host.drive(&["holds", "within-frame"]);
    }
    running.host.drive(&["frames"]);
    opened(&mut running);
    // Each line's count, without the wall time of its longest frame.
    let counted = running
        .host
        .drive(&["frames"])
        .lines()
        .filter(|line| line.starts_with("window") || line.starts_with("root passes"))
        .map(|line| {
            line.split(", the longest")
                .next()
                .unwrap_or(line)
                .to_owned()
        })
        .collect();
    (counted, running.seams.rounds().holds_made().len())
}

/// be-host's root path takes drive's `holds within-frame`, which on the canonical schedule,
/// holding nothing, counts the frames it counted without, and under each seed counts the same
/// frames and root passes as the canonical schedule, though each seed holds calls back (the
/// rounds they take differ: a hold lets one guest's steps overlap another's); and `holds`
/// refuses anything but within-frame and across-frames.
#[test]
fn be_hosts_root_path_takes_drives_holds_within_frame_and_counts_frames_as_it_did() {
    let (canonical, _) = frames(Setup::default(), false);
    assert_eq!(
        frames(Setup::default(), true),
        (canonical.clone(), 0),
        "holding nothing, holds within the frame change no count"
    );
    // Each seed starts a be-host of its own, the most a run of this crate's tests spends.
    for seed in 1..=4 {
        let seeded = Setup {
            schedule: Schedule::Seeded(seed),
            ..Setup::default()
        };
        let (counted, held) = frames(seeded, true);
        assert!(held > 0, "seed {seed} holds calls back");
        assert_eq!(
            counted, canonical,
            "seed {seed}, with its holds within the frame"
        );
    }
    let mut running = in_host_with(Setup::default(), false);
    let refused = running.host.ask(&["holds", "sometimes"]);
    assert!(
        refused.is_err_and(|why| why.contains("within-frame or across-frames")),
        "holds takes within-frame or across-frames"
    );
}
