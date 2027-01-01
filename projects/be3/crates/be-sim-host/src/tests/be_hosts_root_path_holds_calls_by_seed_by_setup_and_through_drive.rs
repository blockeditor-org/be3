use be_sim::Hold;

use super::*;

/// What be-root comes to once its workspace on the test's server was open and in step, and its
/// files were filtered, on seams `setup` makes, with the holds its rounds made, by the call each
/// held; `held` holds back, through drive before the filter is typed, the next call of its
/// guest's of its method, as many rounds as it says. Of the holds `setup` asks for, just those
/// whose call came are made.
fn started(setup: Setup, held: Option<&Hold>) -> (String, Vec<Hold>) {
    let mut asked = setup.holds.clone();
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
    host.drive(&["click", "#file-tree.search"]);
    host.drive(&["wait", "#picker.search"]);
    host.drive(&["type", "no such file"]);
    host.drive(&["synced"]);
    let tree = host.drive(&["tree"]);
    // By call, not in the order they were made: a seed ends some frames early as well
    // (`Schedule::frame_rounds`), which holds asked for do not, so guests' steps interleave
    // otherwise.
    let mut made = running.seams.rounds().holds_made();
    made.sort_by_key(ToString::to_string);
    if !asked.is_empty() {
        let rounds = running.seams.rounds();
        asked.retain(|hold| rounds.calls(&hold.guest, &hold.method) >= hold.call);
        asked.sort_by_key(ToString::to_string);
        assert_eq!(made, asked, "each hold asked for whose call came is made");
    }
    (tree, made)
}

/// be-host's root path in process holds its apps' calls back as a test's rounds say. A seeded
/// schedule holds some; the holds it made, held on the canonical schedule (`Setup::holds`), are
/// made again where their calls come, and come to the same tree, alike one at a time and in
/// parallel; and drive's `hold` holds back a call an app has yet to make, which the run comes to
/// all the same. Not every call comes again: a seed ends some frames early too, and a replica
/// that waits longer for its edit in flight submits what was edited meanwhile as one.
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
    let held = |run| {
        let setup = Setup {
            run,
            holds: seeded.1.clone(),
            ..Setup::default()
        };
        started(setup, None)
    };
    let one = held(Run::OneAtATime);
    assert_eq!(one.0, canonical.0, "the seed's holds, held, change nothing");
    assert!(!one.1.is_empty(), "calls the seed held come again");
    assert_eq!(held(Run::Parallel), one, "held alike in parallel");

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
