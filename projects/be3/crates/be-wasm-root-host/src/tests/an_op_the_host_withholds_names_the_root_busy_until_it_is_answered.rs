use be_lib_ui_types::{Modifiers, clipboard::formats};
use be_wasm_root_testing::PASTES;

use super::*;

/// What names the root's paste while it is open (`Root::awaited`).
const PASTE: &str = "the root awaits its host's answer to be3:root/host#paste";

/// An op the root started of its host is open from its start until its answer, as the frames
/// between them say: while the host withholds its answer to a paste the root asked for,
/// `Root::awaited`, which a host reports as busy, names it by who waits on whom and the method,
/// and once the host answers it is gone (projects/be3/guides/test_host.md, Settled, from the
/// executor).
#[test]
fn an_op_the_host_withholds_names_the_root_busy_until_it_is_answered() {
    be_host_base::ops::install_method_names([]);
    let mut root = root();
    step(&mut root, 1);
    press_key(&mut root, PASTES, Modifiers::NONE);
    step(&mut root, 2);
    let pastes = root.take_pastes();
    let [(id, read_as)] = &pastes[..] else {
        panic!("one paste is asked for: {pastes:?}");
    };
    assert_eq!(read_as, &[formats::TEXT.to_owned()]);
    for time in 3..6 {
        step(&mut root, time);
        let awaited = root.awaited(None);
        assert!(
            awaited.iter().any(|reason| reason == PASTE),
            "the paste the host withholds is named while it is open, not only {awaited:?}"
        );
    }

    root.answer_paste(*id, None);
    step(&mut root, 6);
    let awaited = root.awaited(None);
    assert!(
        !awaited.iter().any(|reason| reason.contains("#paste")),
        "once answered, the paste is no longer named: {awaited:?}"
    );
}
