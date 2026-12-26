use super::*;

/// A live preview's picture as its editor presented it the `presents`th time.
fn presented(image: u64) -> PreviewPicture {
    PreviewPicture {
        surface: Some(3),
        image,
        offered: None,
    }
}

/// A live preview presented again goes on naming the picture offered before while the new one
/// is being offered, so its placer keeps drawing it; the old one is withdrawn once the new one is
/// answered, and a new one that could not be offered leaves it waiting.
#[test]
fn a_re_presented_preview_names_its_offered_picture_until_the_new_one_is_answered() {
    let (placer, child, instance) = (1, 5, 2);
    let size = PictureSize {
        width: 40,
        height: 30,
    };

    let wanted = |image, asked| Wanted {
        instance,
        surface: 3,
        placer,
        image,
        asked,
    };

    // First present: asked for, waiting meanwhile.
    let told = named(placer, child, Some(instance), presented(10));
    assert_eq!(told.offered, None);
    let (asked, gone) = tell_and_settle();
    assert_eq!(asked, vec![wanted(10, 1)]);
    assert!(gone.is_empty());
    answered(placer, 10, 1, Some(size));
    let told = named(placer, child, Some(instance), presented(10));
    assert_eq!((told.image, told.offered), (10, Some(size)));
    assert_eq!(tell_and_settle(), (Vec::new(), Vec::new()));

    // Presented again: the offered one stays named, and kept, until the new one is answered.
    let told = named(placer, child, Some(instance), presented(11));
    assert_eq!(
        (told.image, told.offered),
        (10, Some(size)),
        "no flash of waiting"
    );
    let (asked, gone) = tell_and_settle();
    assert_eq!(asked, vec![wanted(11, 2)]);
    assert!(gone.is_empty(), "the old picture is not withdrawn yet");
    let told = named(placer, child, Some(instance), presented(11));
    assert_eq!(told.image, 10, "still asking for the new one");
    assert_eq!(tell_and_settle(), (Vec::new(), Vec::new()));

    // Answered: the new one shows, and the old one goes.
    answered(placer, 11, 2, Some(size));
    let told = named(placer, child, Some(instance), presented(11));
    assert_eq!((told.image, told.offered), (11, Some(size)));
    assert_eq!(tell_and_settle(), (Vec::new(), vec![(placer, 10)]));

    // One that could not be offered: waiting, and the one before goes.
    named(placer, child, Some(instance), presented(12));
    tell_and_settle();
    answered(placer, 12, 3, None);
    let told = named(placer, child, Some(instance), presented(12));
    assert_eq!((told.image, told.offered), (12, None));
    assert_eq!(tell_and_settle(), (Vec::new(), vec![(placer, 11)]));
}
