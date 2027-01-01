use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::native::testing::{Stepped, build_node};
use crate::native::{Context, Program};
use be_lib_window_system::app::App as _;
use be_lib_window_system::event::Event;
use be_lib_window_system::window::WindowSize;

struct Takes(Rc<RefCell<Vec<Opened>>>);

impl Program for Takes {
    fn update(&mut self, _context: &Context, _rect: Rect) {}

    fn opened(&mut self, opened: &Opened) -> bool {
        self.0.borrow_mut().push(opened.clone());
        true
    }
}

fn link(link: &str) -> Opened {
    Opened {
        window: None,
        with: vec![OpenedWith::Link(link.to_owned())],
    }
}

#[test]
fn a_program_takes_what_it_is_opened_with_or_its_document_hears_it() {
    let window = WindowSize {
        size: VIEWPORT,
        scale: 1.0,
    };
    let taken = Rc::new(RefCell::new(Vec::new()));
    let mut program = Stepped::new(context(), Takes(Rc::clone(&taken)), window, None);
    program
        .runner()
        .event(Event::Opened(link("https://example.com/1")));
    program.frame(Vec::new());
    assert_eq!(*taken.borrow(), [link("https://example.com/1")]);

    let heard = Rc::new(RefCell::new(Vec::new()));
    let hears = Rc::clone(&heard);
    let document = build_node(move || {
        on_opened(move |opened| hears.borrow_mut().push(opened));
        view! {
            <Frame />
        }
    });
    let mut test = Stepped::new(context(), document, window, None);
    test.runner()
        .event(Event::Opened(link("https://example.com/2")));
    test.frame(Vec::new());
    test.frame(Vec::new());
    assert_eq!(
        *heard.borrow(),
        [link("https://example.com/2")],
        "the document alone, and not what the program before it took"
    );
}
