use super::*;

/// A picture of a surface, by the number of its present.
#[derive(Debug, PartialEq)]
struct Picture(u32, u64);

impl Presented for Picture {
    fn surface(&self) -> u32 {
        self.0
    }
}

#[test]
fn a_picture_shows_once_the_frames_it_came_with_were_handed_on() {
    let mut presents = Presents::default();
    presents.came([Picture(1, 1), Picture(2, 1)]);
    assert_eq!(presents.take_heard(), []);
    presents.handed_on();
    presents.came([Picture(1, 2)]);
    assert_eq!(presents.take_heard(), [Picture(1, 1), Picture(2, 1)]);
    assert_eq!(presents.take_heard(), []);

    // The latest of each surface, and none of one let go of.
    presents.handed_on();
    presents.came([Picture(1, 3), Picture(2, 2)]);
    presents.handed_on();
    presents.forget(2);
    assert!(presents.holds(1) && !presents.holds(2));
    assert_eq!(presents.take_heard(), [Picture(1, 3)]);
}
