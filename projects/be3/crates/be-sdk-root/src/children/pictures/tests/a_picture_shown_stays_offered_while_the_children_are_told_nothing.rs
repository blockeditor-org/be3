use super::*;

#[test]
fn a_picture_shown_stays_offered_while_the_children_are_told_nothing() {
    let (placer, child, instance) = (1, 5, 2);
    let size = PictureSize {
        width: 40,
        height: 30,
    };
    let picture = PreviewPicture {
        surface: Some(3),
        image: 10,
        offered: None,
    };
    named(placer, child, Some(instance), picture);
    let (wanted, _) = tell_and_settle();
    answered(placer, 10, wanted[0].asked, Some(size));
    named(placer, child, Some(instance), picture);
    assert_eq!(tell_and_settle(), (Vec::new(), Vec::new()));

    // A frame that changes nothing the children are told settles none of them.
    assert_eq!(settled(), (Vec::new(), Vec::new()));
    assert_eq!(shown(placer, child), Some(10));
    // Told again and naming it no more, it goes.
    assert_eq!(tell_and_settle(), (Vec::new(), vec![(placer, 10)]));
}
