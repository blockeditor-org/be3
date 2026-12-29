use super::*;

#[test]
fn every_editor_hears_that_the_shell_lays_out_as_on_a_phone() {
    let unframed = placed(rect((0.0, 0.0), (200.0, 100.0)), ChildMode::Live);
    let framed = ChildPlacement {
        own_frame: true,
        ..unframed.clone()
    };
    for on_phone in [false, true] {
        crate::embedded::set_phone(on_phone);
        for placement in [None, Some(&unframed), Some(&framed)] {
            let shown = shown_within(EditorShown::default(), placement);
            assert_eq!(shown.on_phone, on_phone);
        }
    }
}
