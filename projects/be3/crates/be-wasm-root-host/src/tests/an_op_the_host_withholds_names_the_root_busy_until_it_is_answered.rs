use be_lib_geometry::pos2;
use be_lib_ui_types::ClipItem;
use be_sdk_root_testing::{ORIGIN, SCREEN_SIZE};

use super::a_paste_an_editor_asks_for_is_read_for_it_only_while_it_has_the_keyboard::ask_with_p;
use super::*;

/// What names the root's paste while it is open (`Root::awaited`).
const PASTE: &str = "the root awaits its host's answer to be3:root/host#paste";

/// An op the root started of its host is open from its start until its answer, as the frames
/// between them say: while the host withholds its answer to the paste the triangle asked for,
/// `Root::awaited`, which a host reports as busy, names it by who waits on whom and the method,
/// and once the host answers it is gone (projects/be3/guides/test_host.md, Settled, from the
/// executor).
#[test]
fn an_op_the_host_withholds_names_the_root_busy_until_it_is_answered() {
    be_host_base::ops::install_method_names([]);
    let mut root = embedding();
    let mut time = 1;
    until(
        &mut root,
        &mut time,
        Vec::new(),
        "the triangle shows",
        |done| shown(done).len() >= 3,
    );
    // A press gives the triangle's screen the keyboard.
    let on_triangle = pos2(ORIGIN.0 + 10.0, ORIGIN.1 + SCREEN_SIZE.1 as f32 / 2.0);
    root.input(
        None,
        1.0,
        be_lib_ui_types::input::encode(&click(on_triangle)),
    )
    .expect("the root takes input");
    for _ in 0..4 {
        time += 1;
        step(&mut root, time);
    }

    let id = ask_with_p(&mut root, &mut time);
    for _ in 0..3 {
        time += 1;
        step(&mut root, time);
        let awaited = root.awaited(None);
        assert!(
            awaited.iter().any(|reason| reason == PASTE),
            "the paste the host withholds is named while it is open, not only {awaited:?}"
        );
    }

    root.answer_paste(id, Some(be_wasm_ops::encode(&ClipItem::text("pasted"))));
    time += 1;
    step(&mut root, time);
    let awaited = root.awaited(None);
    assert!(
        !awaited.iter().any(|reason| reason.contains("#paste")),
        "once answered, the paste is no longer named: {awaited:?}"
    );
}
