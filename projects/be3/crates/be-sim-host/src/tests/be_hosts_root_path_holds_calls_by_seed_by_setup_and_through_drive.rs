use be_sim::Hold;

use super::*;

/// What be-root comes to once its workspace on the test's server was open and in step, and its
/// files were filtered, on seams `setup` makes, with the holds its rounds made, by the call each
/// held; `held` holds back, through drive before the filter is typed, the next call of its
/// guest's of its method, as many rounds as it says.
fn started(setup: Setup, held: Option<&Hold>) -> (String, Vec<Hold>) {
    let mut running = in_host_with(setup, true);
    opened(&mut running);
    if let Some(held) = held {
        let call = running.seams.rounds().calls(&held.guest, &held.method) + 1;
        let hold = Hold {
            call,
            ..held.clone()
        }
        .to_string();
        let words: Vec<&str> = std::iter::once("hold").chain(hold.split(' ')).collect();
        running.host.drive(&words);
    }
    let host = &mut running.host;
    host.drive(&["click", "TextInput \"Filter files\""]);
    host.drive(&["type", "no such file"]);
    host.drive(&["synced"]);
    let tree = host.drive(&["tree"]);
    // By call, not in the order they were made: a seed ends some frames early as well
    // (`Schedule::frame_rounds`), which holds asked for do not, so guests' steps interleave
    // otherwise.
    let mut made = running.seams.rounds().holds_made();
    made.sort_by_key(ToString::to_string);
    (tree, made)
}

/// be-host's root path in process holds its apps' calls back as a test's rounds say. A seeded
/// schedule holds some; the holds it made, held on the canonical schedule (`Setup::holds`), make
/// the same again and come to the same tree, one at a time and in parallel; and drive's `hold`
/// holds back a call an app has yet to make, which the run comes to all the same.
#[test]
fn be_hosts_root_path_holds_calls_by_seed_by_setup_and_through_drive() {
    let canonical = started(Setup::default(), None);
    assert!(
        canonical.1.is_empty(),
        "the canonical schedule holds nothing"
    );
    let seeded = started(
        Setup {
            schedule: Schedule::Seeded(3),
            ..Setup::default()
        },
        None,
    );
    assert!(!seeded.1.is_empty(), "the seed holds calls back");
    assert_eq!(
        seeded.0, canonical.0,
        "a held call changes what it comes to in no way"
    );
    for run in [Run::OneAtATime, Run::Parallel] {
        assert_eq!(
            started(
                Setup {
                    run,
                    holds: seeded.1.clone(),
                    ..Setup::default()
                },
                None,
            ),
            seeded,
            "the seed's holds, held, make the same again, {run:?}"
        );
    }

    // The files ask for a frame of theirs as they are typed into.
    let held = Hold {
        guest: "be3.file-tree".to_owned(),
        method: "be3:app/host#frame_needed".to_owned(),
        call: 0,
        rounds: 2,
    };
    let driven = started(Setup::default(), Some(&held));
    assert_eq!(
        driven.0, canonical.0,
        "a call held through drive changes nothing it comes to"
    );
    assert!(
        driven
            .1
            .iter()
            .any(|hold| hold.guest == held.guest && hold.method == held.method && hold.rounds == 2),
        "the next call after {held}, was held: {:?}",
        driven.1
    );
}
