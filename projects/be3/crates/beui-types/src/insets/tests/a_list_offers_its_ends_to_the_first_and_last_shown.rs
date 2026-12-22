use super::*;

#[test]
    fn a_list_offers_its_ends_to_the_first_and_last_shown() {
        let offered = Sides::new(1.0, 2.0, 3.0, 4.0);
        let shown = [false, true, true, true, false];
        let children = || shown.into_iter().enumerate();
        assert_eq!(
            collected(|offer| pass_along(Direction::Vertical, offered, children(), offer)),
            [
                Sides::ZERO,
                Sides::new(1.0, 2.0, 3.0, 0.0),
                Sides::new(1.0, 0.0, 3.0, 0.0),
                Sides::new(1.0, 0.0, 3.0, 4.0),
                Sides::ZERO,
            ]
        );
        assert_eq!(
            collected(|offer| pass_along(Direction::Horizontal, offered, [(0, true)], offer)),
            [offered],
            "an only child is first and last"
        );
    }
