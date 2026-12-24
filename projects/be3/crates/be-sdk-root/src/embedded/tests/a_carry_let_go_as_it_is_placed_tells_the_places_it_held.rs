use std::cell::Cell;

use super::*;

/// An app whose one place is a number, and how often it was told of it.
#[derive(Default)]
struct App {
    places: HeldPlaces<i32>,
    place: i32,
    told: u32,
}

impl App {
    fn hold(&mut self, held: bool) {
        if self.places.hold(held, false, &self.place) {
            self.tell();
        }
    }

    fn moves(&mut self, by: i32) {
        let before = self.place;
        self.place += by;
        if !self.places.keep(false, before) {
            self.tell();
        }
    }

    fn tell(&mut self) {
        self.places.sent();
        self.told += 1;
    }
}

/// The dock lets go of a window in the frame that places it, after the root asked whether it
/// carries one. No frame need come after, so the app hears of its place in that one, once, and of
/// none if it is back where it was.
#[test]
fn a_carry_let_go_as_it_is_placed_tells_the_places_it_held() {
    let mut app = App::default();
    let carrying = Cell::new(true);
    let frame = |app: &mut App, by: i32, lets_go: bool| {
        place_carried(
            app,
            || carrying.get(),
            App::hold,
            |app| {
                app.moves(by);
                if lets_go {
                    carrying.set(false);
                }
                app.moves(by);
            },
        );
    };
    frame(&mut app, 1, false);
    frame(&mut app, 1, false);
    assert_eq!(app.told, 0, "nothing on the way");
    frame(&mut app, 1, true);
    assert_eq!(app.told, 1, "as it is let go");

    carrying.set(true);
    frame(&mut app, 2, false);
    frame(&mut app, -2, true);
    assert_eq!(app.told, 1, "it is where the app heard it was");
}
