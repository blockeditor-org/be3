use crate::behind::copies;
use beui_core::pixels::Shift;

/// A copy of a whole surface costs what painting it does, so only what is needed is copied.
#[test]
fn a_next_texture_copies_only_what_it_lacks_and_is_not_painted() {
    let in_place = |part: [u32; 4]| Shift {
        from: part,
        to: part,
    };
    // A fling: the frame before landed over all but its strip, which was painted. This one lands
    // over the same part and paints the strip, so what the texture lacks is copied over whole.
    let landed = [0, 0, 100, 90];
    let strip = [0, 90, 100, 10];
    let fling = Shift {
        from: [0, 10, 100, 90],
        to: landed,
    };
    assert_eq!(copies(Some(fling), &[strip, landed], &[strip]), [fling]);

    // What is painted anyway is not copied first.
    let whole = [0, 0, 100, 100];
    assert_eq!(copies(Some(fling), &[whole], &[whole]), []);
    assert_eq!(copies(None, &[whole], &[[0, 40, 100, 20]]).len(), 2);

    // A caret that blinks beside what a frame before changed.
    let lacked = [20, 20, 10, 10];
    assert_eq!(
        copies(None, &[lacked], &[[50, 50, 1, 10]]),
        [in_place(lacked)]
    );
    // What several frames' damage shares is copied once.
    assert_eq!(copies(None, &[lacked, lacked], &[]), [in_place(lacked)]);
}
