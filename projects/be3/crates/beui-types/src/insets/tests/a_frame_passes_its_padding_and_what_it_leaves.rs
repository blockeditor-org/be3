use super::*;

/// A frame offers its padding and what it leaves of what it is offered, a surface only its
/// padding, or of it what it takes where it does, one with a length of its own none from outside along it, and padding that undoes what
/// is around it leaves none of it.
#[test]
fn a_frame_passes_its_padding_and_what_it_leaves() {
    let offered = Sides::new(8.0, 4.0, 8.0, 2.0);
    let frame = FrameInsets {
        padding: Sides::all(10.0),
        takes: InsetSides::HORIZONTAL,
        ..FrameInsets::default()
    };
    assert_eq!(frame.takes.of(offered), Sides::new(8.0, 0.0, 8.0, 0.0));
    assert_eq!(frame.passed(offered), Sides::new(10.0, 14.0, 10.0, 12.0));
    let surface = FrameInsets {
        surface: true,
        takes: InsetSides::NONE,
        ..frame
    };
    assert_eq!(surface.passed(offered), Sides::all(10.0));
    let reaching = FrameInsets {
        surface: true,
        ..frame
    };
    assert_eq!(reaching.passed(offered), Sides::new(8.0, 0.0, 8.0, 0.0));
    let short = FrameInsets {
        width: Extent::fraction(0.5),
        ..FrameInsets::default()
    };
    assert_eq!(short.passed(offered), Sides::new(0.0, 4.0, 0.0, 2.0));
    let low = FrameInsets {
        width: Extent::fraction(1.0),
        height: Extent::px(20.0),
        ..FrameInsets::default()
    };
    assert_eq!(low.passed(offered), Sides::new(8.0, 0.0, 8.0, 0.0));
    let undone = FrameInsets {
        padding: Sides::horizontal(-8.0),
        ..FrameInsets::default()
    };
    assert_eq!(undone.passed(offered), Sides::new(0.0, 4.0, 0.0, 2.0));
}
