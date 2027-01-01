use super::*;

/// The frames the window, the apps and the root's passes ran for each of three keys typed into
/// the switcher's search, until each settled, on seams `setup` makes, with drive's `holds
/// within-frame` when `within`; and how many calls its rounds held back.
fn frames(setup: Setup, within: bool) -> (Vec<String>, usize) {
    let mut running = in_host_with(setup, true);
    let refused = running.host.ask(&["holds", "sometimes"]);
    assert!(
        refused.is_err_and(|why| why.contains("within-frame or across-frames")),
        "holds takes within-frame or across-frames"
    );
    if within {
        running.host.drive(&["holds", "within-frame"]);
    }
    opened(&mut running);
    let host = &mut running.host;
    host.drive(&["click", "#file-tree.search"]);
    host.drive(&["wait", "#picker.search"]);
    host.drive(&["synced"]);
    host.drive(&["clock", "stop"]);
    host.drive(&["step", "on"]);
    host.drive(&["frames"]);
    let counted = ["a", "b", "c"]
        .into_iter()
        .flat_map(|key| {
            host.drive(&["type", key]);
            // Each line's count, without the wall time of its longest frame, or how long input took.
            host.drive(&["frames"])
                .lines()
                .filter(|line| !line.starts_with("input: "))
                .map(|line| {
                    line.split(", the longest")
                        .next()
                        .unwrap_or(line)
                        .to_owned()
                })
                .collect::<Vec<_>>()
        })
        .collect();
    (counted, running.seams.rounds().holds_made().len())
}

/// be-host's root path takes drive's `holds within-frame`, which on the canonical schedule,
/// holding nothing, counts the frames it counted without, and under a seed counts the same
/// frames as the canonical schedule, though the seed holds calls back; without it, the seed's
/// holds land in later frames and change the count.
#[test]
fn be_hosts_root_path_takes_drives_holds_within_frame_and_counts_frames_as_it_did() {
    let (canonical, _) = frames(Setup::default(), false);
    assert_eq!(
        frames(Setup::default(), true),
        (canonical.clone(), 0),
        "holding nothing, holds within the frame change no count"
    );
    let seeded = |seed| Setup {
        schedule: Schedule::Seeded(seed),
        ..Setup::default()
    };
    for seed in 1..=2 {
        let (counted, held) = frames(seeded(seed), true);
        assert!(held > 0, "seed {seed} holds calls back");
        assert_eq!(
            counted, canonical,
            "seed {seed}, with its holds within the frame"
        );
    }
    assert_ne!(
        frames(seeded(1), false).0,
        canonical,
        "seed 1 no longer moves a frame here, so pick another seed, or type more keys: this is not a product failure"
    );
}
