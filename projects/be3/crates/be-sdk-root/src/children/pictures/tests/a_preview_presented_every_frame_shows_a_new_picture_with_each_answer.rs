use super::*;

/// How many frames an offer takes to be answered.
const ANSWERED_AFTER: u64 = 3;

/// A preview whose editor presents every frame, faster than its pictures are offered, has one
/// offered at a time, never withdrawn before it showed, then the latest: so it goes on moving.
#[test]
fn a_preview_presented_every_frame_shows_a_new_picture_with_each_answer() {
    let (placer, child, instance) = (1, 5, 2);
    let size = PictureSize {
        width: 40,
        height: 30,
    };
    let mut asking: Option<(Wanted, u64)> = None;
    let (mut asked, mut shown, mut withdrawn) = (Vec::new(), Vec::new(), Vec::new());
    for frame in 1..=60 {
        if let Some((wanted, at)) = asking
            && frame == at + ANSWERED_AFTER
        {
            answered(placer, wanted.image, wanted.asked, Some(size));
            asking = None;
        }
        let told = named(
            placer,
            child,
            Some(instance),
            PreviewPicture {
                surface: Some(3),
                image: frame,
                offered: None,
            },
        );
        if told.offered.is_some() && shown.last() != Some(&told.image) {
            shown.push(told.image);
        }
        let (wanted, gone) = tell_and_settle();
        for wanted in wanted {
            assert!(asking.is_none(), "one offer at a time");
            assert_eq!(wanted.image, frame, "the latest is offered");
            asked.push(wanted.image);
            asking = Some((wanted, frame));
        }
        withdrawn.extend(gone.into_iter().map(|(_, image)| image));
    }
    assert_eq!(asked.len(), 20);
    assert_eq!(shown, asked[..19], "each offered shows");
    assert_eq!(withdrawn, shown[..18], "each goes once the next shows");
}
