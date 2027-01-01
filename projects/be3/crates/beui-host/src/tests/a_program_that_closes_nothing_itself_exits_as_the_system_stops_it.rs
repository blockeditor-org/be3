use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use super::*;
use crate::native::testing::Stepped;
use crate::native::{Context, Program};
use be_lib_window_system::window::WindowSize;

struct Plain(Rc<Cell<bool>>);

impl Program for Plain {
    fn update(&mut self, _context: &Context, _rect: Rect) {}

    fn exiting(&mut self, failed: bool) {
        assert!(!failed, "its stop is no failure");
        self.0.set(true);
    }
}

#[test]
fn a_program_that_closes_nothing_itself_exits_as_the_system_stops_it() {
    let told = Rc::new(Cell::new(false));
    let window = WindowSize {
        size: VIEWPORT,
        scale: 1.0,
    };
    let mut program = Stepped::new(context(), Plain(Rc::clone(&told)), window, None);
    program.frame(Vec::new());
    program.runner().stopped(Duration::from_secs(10));
    assert!(program.runner().exited(), "at once, with time left");
    assert!(told.get(), "it hears that it exits");
}
