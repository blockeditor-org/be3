use super::*;

/// How many frames the window and the root's passes ran from pressing the key that adds an
/// account to the stack's instance coming in step, on seams `setup` makes, with drive's
/// `holds within-frame` when `within`.
fn frames(setup: Setup, within: bool) -> Vec<String> {
    let mut running = in_host_with(ROOT, setup, false);
    let host = &mut running.host;
    host.drive(&["settle"]);
    if within {
        host.drive(&["holds", "within-frame"]);
    }
    host.drive(&["frames"]);
    host.drive(&["key", "F6"]);
    host.drive(&["wait", &format!("{CORE_SHOWS}{STACK_ACCOUNT}")]);
    host.drive(&["wait", SESSION_SHOWN]);
    host.drive(&["synced"]);
    // Each line's count, without the wall time of its longest frame.
    host.drive(&["frames"])
        .lines()
        .filter(|line| line.starts_with("window") || line.starts_with("root passes"))
        .map(|line| {
            line.split(", the longest")
                .next()
                .unwrap_or(line)
                .to_owned()
        })
        .collect()
}

/// be-host's root path takes drive's `holds within-frame`, which on the canonical schedule,
/// holding nothing, counts the frames it counted without, and under every seed counts the same
/// frames and root passes as the canonical schedule, though each seed holds calls back (the
/// rounds they take differ: a hold lets one guest's steps overlap another's); and `holds`
/// refuses anything but within-frame and across-frames.
#[test]
fn be_hosts_root_path_takes_drives_holds_within_frame_and_counts_frames_as_it_did() {
    assert_eq!(
        frames(Setup::default(), true),
        frames(Setup::default(), false),
        "holding nothing, holds within the frame change no count"
    );
    let canonical = frames(Setup::default(), false);
    for seed in 1..=12 {
        let seeded = Setup {
            schedule: Schedule::Seeded(seed),
            ..Setup::default()
        };
        assert_eq!(
            frames(seeded, true),
            canonical,
            "seed {seed}, with its holds within the frame"
        );
    }
    let mut running = in_host_with(ROOT, Setup::default(), false);
    let refused = running.host.ask(&["holds", "sometimes"]);
    assert!(
        refused.is_err_and(|why| why.contains("within-frame or across-frames")),
        "holds takes within-frame or across-frames"
    );
}
