use super::*;

#[test]
fn a_look_is_read_back_from_its_parameters_and_nothing_else_is_one() {
    let look = GlassLook {
        plate: Some([1, 2, 3]),
        stain: GlassStain::AtLeast(0.4),
        frost: 0.085,
        ..GlassLook::CLEAR
    };
    assert_eq!(GlassLook::of(&look.params()), Some(look));
    assert_eq!(GlassLook::of(&[1, 2, 3]), None);
}
