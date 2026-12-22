use be_lib_ui_types::Modifiers;
use be_wasm_painter_testing::SURFACE;

use super::*;

#[test]
fn a_root_names_what_its_child_presented_only_by_handle() {
    let rounds = rounds();
    let mut root = root_unpaced().paced(Arc::clone(&rounds) as _);
    step(&mut root, 1);
    press_key(&mut root, PAINTS, Modifiers::NONE);
    let done = step(&mut root, 2);
    assert_eq!(
        shown(&done),
        vec![ROOT_LAYER, PAINTER_LAYER],
        "the frame waited for the painter, so it shows the painter's surface over the root"
    );
    assert!(
        rounds.sent().keys().any(|(guest, _)| guest == "painter"),
        "the painter the root spawned for a key it was handed between frames steps in the rounds"
    );
    let list = LayerList::decode(
        done.layers
            .as_deref()
            .expect("the root host fills in the layers"),
    )
    .expect("the frame is a layer list");
    let painted = list.windows[0].layers[1].surface;
    let Surface::Screen { instance, surface } = painted else {
        panic!("the painter's layer shows a screen, not {painted:?}");
    };
    assert_eq!(surface, SURFACE);

    let presented = root
        .surface(instance, surface)
        .expect("the host holds what the root's child presented, by the handle the root named");
    assert_eq!(presented.surface, SURFACE);
    assert_eq!(
        presented.size,
        be_wasm_painter_testing::SIZE,
        "it is the texture the painter configured, on the host's device"
    );
    assert!(
        root.surface(instance, SURFACE + 1).is_none(),
        "a surface the child never presented names nothing"
    );
    assert!(
        root.surface(instance + 1, SURFACE).is_none(),
        "nor does an instance the root never spawned"
    );
}
