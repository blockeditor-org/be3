use super::*;

#[test]
    fn a_grid_offers_a_side_to_the_cells_at_it() {
        let offered = Sides::new(1.0, 2.0, 3.0, 4.0);
        let spans = [1, 1, 2, 1];
        assert_eq!(
            collected(|offer| pass_to_cells(2, offered, spans.into_iter().enumerate(), offer)),
            [
                Sides::new(1.0, 2.0, 0.0, 0.0),
                Sides::new(0.0, 2.0, 3.0, 0.0),
                Sides::new(1.0, 0.0, 3.0, 0.0),
                Sides::new(1.0, 0.0, 0.0, 4.0),
            ]
        );
    }
