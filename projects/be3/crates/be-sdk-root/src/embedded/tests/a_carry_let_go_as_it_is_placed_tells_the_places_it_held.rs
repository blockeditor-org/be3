use std::cell::Cell;

use super::*;

/// An app's places, and how often it was told of them.
#[derive(Default)]
struct App {
    places: HeldPlaces,
    told: u32,
}

impl App {
    fn hold(&mut self, held: bool) {
        if self.places.hold(held, false) {
            self.tell();
        }
    }

    fn moved(&mut self) {
        if !self.places.keep(false) {
            self.tell();
        }
    }

    fn tell(&mut self) {
        self.places.sent();
        self.told += 1;
    }
}

/// The dock lets go of a window in the frame that places it, after the root asked whether it
/// carries one. No frame need come after, so the app hears of its place in that one, once.
#[test]
fn a_carry_let_go_as_it_is_placed_tells_the_places_it_held() {
    let mut app = App::default();
    let carrying = Cell::new(true);
    let frame = |app: &mut App, lets_go: bool| {
        place_carried(
            app,
            || carrying.get(),
            App::hold,
            |app| {
                app.moved();
                if lets_go {
                    carrying.set(false);
                }
                app.moved();
            },
        );
    };
    frame(&mut app, false);
    frame(&mut app, false);
    assert_eq!(app.told, 0, "nothing on the way");
    frame(&mut app, true);
    assert_eq!(app.told, 1, "as it is let go");
}
