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
/// more, as an ended session's, is withdrawn at the next settle. A host that passes no pictures
/// is asked to offer none.
#[test]
fn a_stale_offer_answer_or_a_host_that_passes_none_offers_nothing() {
    let (placer, child, instance) = (1, 5, 2);
    let size = PictureSize {
        width: 40,
        height: 30,
    };

    named(placer, child, Some(instance), presented(10));
    let (wanted, _) = settled();
    let first = wanted[0].4;
    // Named by nothing: withdrawn, then named and asked for again.
    assert_eq!(settled(), (Vec::new(), vec![(placer, 10)]));
    named(placer, child, Some(instance), presented(10));
    let (wanted, _) = settled();
    let second = wanted[0].4;
    assert_ne!(first, second);
    answered(placer, 10, first, Some(size));
    let told = named(placer, child, Some(instance), presented(10));
    assert_eq!(told.offered, None, "the first answer is stale");
    answered(placer, 10, second, Some(size));
    let told = named(placer, child, Some(instance), presented(10));
    assert_eq!(told.offered, Some(size));
    assert_eq!(settled(), (Vec::new(), Vec::new()));

    // The session ends: nothing names it, and it goes.
    assert_eq!(settled(), (Vec::new(), vec![(placer, 10)]));

    set_passes_pictures(false);
    let told = named(placer, child, Some(instance), presented(11));
    assert_eq!(told.offered, None);
    assert_eq!(settled(), (Vec::new(), Vec::new()), "nothing is asked for");
    set_passes_pictures(true);
}
