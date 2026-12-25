use std::time::Instant;

use super::*;
use be_lib_window_system::app::{SafeArea, Setup, Waker};
use be_lib_window_system::platform::PlatformHandle;
use beui_runner::Runner;
use beui_runner::renderer::Loaded;

use crate::keyboard::styled::key_center;
use crate::keyboard::unstyled::{Layer, Value};
use crate::primitives::*;

struct Window;

impl PlatformHandle for Window {}

/// Takes all of its window's input itself, as be-host's root does.
struct Routing {
    document: Document,
    taken: Rc<RefCell<Vec<Input>>>,
}

impl Program for Routing {
    fn update(&mut self, context: &Context, rect: Rect) {
        self.document.show(context, rect);
    }

    fn input(
        &mut self,
        _window: WindowId,
        input: &Input,
        _scale: f32,
        _time: Option<Instant>,
    ) -> bool {
        self.taken.borrow_mut().push(input.clone());
        true
    }
}

#[test]
fn a_program_that_takes_its_input_leaves_the_on_screen_keyboard_its_own() {
    let taken = Rc::<RefCell<Vec<Input>>>::default();
    let program = Routing {
        document: build_node(|| {
            view! {
                <Frame width=20.0 height=20.0 />
            }
        }),
        taken: Rc::clone(&taken),
    };
    let mut runner = Runner::new(context(), Box::new(program));
    runner
        .start(
            Loaded {
                renderer: Box::new(crate::native::testing::Screen(VIEWPORT)),
                fonts: None,
            },
            Setup::new(Waker::new(|| {})),
        )
        .expect("the renderer loads");
    let mut window = Window;
    runner.frame(&mut window, SafeArea::default());
    runner.context().software_keyboard().toggle();
    runner.frame(&mut window, SafeArea::default());
    let keyboard = runner
        .context()
        .software_keyboard()
        .rect()
        .expect("the keyboard is open");
    let key = |letter| key_center(keyboard, Layer::Text, Value::Char(letter)).expect("a letter");
    let mut hears = |inputs: Vec<Input>| {
        for input in inputs {
            runner.push(input);
        }
        // A press and its release each run a frame, and what the keys type is a later one's input.
        for _ in 0..8 {
            runner.frame(&mut window, SafeArea::default());
        }
        taken.take()
    };
    let typed = |heard: &[Input]| -> String {
        let texts = heard.iter().filter_map(|input| match input {
            Input::Key(stroke) => stroke.text.as_deref(),
            _ => None,
        });
        texts.collect()
    };
    let points = |heard: &[Input]| {
        heard.iter().any(|input| {
            matches!(
                input,
                Input::Touch { .. } | Input::PointerMoved(_) | Input::PointerButton { .. }
            )
        })
    };
    let touch = |finger, phase, pos| Input::Touch {
        id: TouchId { device: 1, finger },
        phase,
        pos,
        force: None,
    };
    let above = pos2(20.0, 20.0);

    // A finger on a key types, while another above the keyboard stays the program's.
    let heard = hears(vec![
        touch(1, TouchPhase::Start, above),
        touch(0, TouchPhase::Start, key('h')),
        touch(1, TouchPhase::Move, key('i')),
        touch(0, TouchPhase::End, key('h')),
        touch(1, TouchPhase::End, key('i')),
    ]);
    assert_eq!(typed(&heard), "h");
    let fingers: Vec<_> = heard
        .iter()
        .filter_map(|input| match input {
            Input::Touch { id, .. } => Some(id.finger),
            _ => None,
        })
        .collect();
    assert_eq!(fingers, [1, 1, 1]);

    // A mouse leaves the program for the keyboard, and comes back.
    let press = |pressed| Input::PointerButton {
        pos: key('i'),
        button: PointerButton::Primary,
        pressed,
    };
    assert_eq!(
        hears(vec![Input::PointerMoved(above)]),
        [Input::PointerMoved(above)]
    );
    let heard = hears(vec![
        Input::PointerMoved(key('i')),
        press(true),
        press(false),
    ]);
    assert_eq!(heard[0], Input::PointerLeft);
    assert_eq!(typed(&heard), "i");
    assert!(!points(&heard), "{heard:?}");
    assert_eq!(
        hears(vec![Input::PointerMoved(above)]),
        [Input::PointerMoved(above)]
    );
}
