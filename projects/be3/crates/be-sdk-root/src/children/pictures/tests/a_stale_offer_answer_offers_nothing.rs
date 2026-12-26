use super::*;

fn presented(image: u64) -> PreviewPicture {
    PreviewPicture {
        surface: Some(3),
        image,
        offered: None,
    }
}

/// An offer's answer counts only for the offer it answers: a picture withdrawn while asked for
/// and asked for again is not marked offered by the first answer. A picture no child names any
/// more, as an ended session's, is withdrawn at the next settle.
#[test]
fn a_stale_offer_answer_offers_nothing() {
    let (placer, child, instance) = (1, 5, 2);
    let size = PictureSize {
        width: 40,
        height: 30,
    };

    named(placer, child, Some(instance), presented(10));
    let (wanted, _) = tell_and_settle();
    let first = wanted[0].asked;
    // Named by nothing: withdrawn, then named and asked for again.
    assert_eq!(tell_and_settle(), (Vec::new(), vec![(placer, 10)]));
    named(placer, child, Some(instance), presented(10));
    let (wanted, _) = tell_and_settle();
    let second = wanted[0].asked;
    assert_ne!(first, second);
    answered(placer, 10, first, Some(size));
    let told = named(placer, child, Some(instance), presented(10));
    assert_eq!(told.offered, None, "the first answer is stale");
    answered(placer, 10, second, Some(size));
    let told = named(placer, child, Some(instance), presented(10));
    assert_eq!(told.offered, Some(size));
    assert_eq!(tell_and_settle(), (Vec::new(), Vec::new()));

    // The session ends: nothing names it, and it goes.
    assert_eq!(tell_and_settle(), (Vec::new(), vec![(placer, 10)]));
}
