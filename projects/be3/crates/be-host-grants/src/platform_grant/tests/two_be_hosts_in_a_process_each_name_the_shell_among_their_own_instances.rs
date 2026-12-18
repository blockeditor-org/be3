use std::sync::Barrier;

use super::*;

/// Whether `ends` may open the shell's own watch now: opened, answered nothing yet.
fn opens_the_shell_s(ends: &mut Ends) -> bool {
    let screen = be_sdk_app_host::published::watching(be_sdk_api::ScreenInputWatch::OPEN).unwrap();
    ends.start(None, screen.open, Vec::new());
    ends.completed().is_empty()
}

/// Two be-hosts in one process (`be_host_base::shell`), each on its own thread, whose roots count
/// alike: each names the instance of the same root and handle its shell, and neither takes the
/// other's away, as each be-host's instances are its own; taking one's back leaves the other's.
#[test]
fn two_be_hosts_in_a_process_each_name_the_shell_among_their_own_instances() {
    if !cfg!(target_os = "linux") {
        return;
    }
    let root = fresh_root();
    let named = Arc::new(Barrier::new(2));
    let checked = Arc::new(Barrier::new(2));
    let cleared = Arc::new(Barrier::new(2));
    let host = |clears: bool| {
        let (named, checked, cleared) = (
            Arc::clone(&named),
            Arc::clone(&checked),
            Arc::clone(&cleared),
        );
        std::thread::spawn(move || {
            naming_the_shell();
            let mut shell = Ends::granted_as("be3:desktop", &desktop(), root, 1);
            grant_shell(&desktop(), root, 1, true);
            // Both named theirs before either looks.
            named.wait();
            let holds = opens_the_shell_s(&mut shell);
            checked.wait();
            if clears {
                grant_shell(&desktop(), root, 1, false);
            }
            cleared.wait();
            (holds, opens_the_shell_s(&mut shell))
        })
    };
    let (clearing, keeping) = (host(true), host(false));
    let clearing = clearing.join().expect("the first be-host runs");
    let keeping = keeping.join().expect("the second be-host runs");
    assert_eq!(
        (clearing.0, keeping.0),
        (true, true),
        "each holds the shell it named, though the other named the same root and handle"
    );
    assert_eq!(
        (clearing.1, keeping.1),
        (false, true),
        "taking one's shell back leaves the other's"
    );
}
