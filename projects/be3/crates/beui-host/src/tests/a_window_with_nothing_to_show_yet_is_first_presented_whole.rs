use super::*;
use crate::native::Document;
use be_lib_window_dummy::Simulation;
use be_lib_window_system::app::{SafeArea, Setup, Waker};
use be_lib_window_system::window::{Readiness, WindowSize};
use beui_runner::Runner;
use beui_runner::renderer::{Loaded, Renderer};
use std::cell::RefCell;
use std::rc::Rc;

/// Notes the text of each frame it is given to draw, and of the one it presents.
struct Screen {
    drawn: String,
    presented: Rc<RefCell<Vec<String>>>,
}

impl Renderer for Screen {
    fn info(&self) -> RendererInfo {
        RendererInfo::default()
    }

    fn resize(&mut self, _width: u32, _height: u32) {}

    fn physical(&self) -> Option<Vec2> {
        Some(vec2(200.0, 100.0))
    }

    fn prepare(
        &mut self,
        output: &crate::native::WindowOutput,
        _scale: f32,
        _background: Color32,
    ) -> bool {
        self.drawn = output.window.appearance.title.clone().unwrap_or_default();
        true
    }

    fn note(&mut self, _output: &crate::native::WindowOutput, _scale: f32, _background: Color32) {}

    fn present(&mut self, _background: Color32) -> bool {
        self.presented.borrow_mut().push(self.drawn.clone());
        false
    }
}

struct Starting {
    document: Document,
    seen: Rc<RefCell<Vec<bool>>>,
}

impl Program for Starting {
    fn update(&mut self, context: &Context, rect: Rect) {
        self.seen.borrow_mut().push(context.pacing().seen());
        self.document.show(context, rect);
    }
}

#[test]
fn a_window_with_nothing_to_show_yet_is_first_presented_whole() {
    let _root = crate::reactive::RootScope::new();
    let mut signals = None;
    let document = build(|| {
        let title = create_signal("half".to_owned());
        let ready = create_signal(Readiness::Nothing);
        signals = Some((title, ready));
        view! {
            <beui_view::primitives::Root clear_color={Color32::BLACK} title ready>
                <Text color=Color32::WHITE>{title}</Text>
            </beui_view::primitives::Root>
        }
    });
    let (title, ready) = signals.expect("the signals are made while the document is built");
    let presented = Rc::default();
    let seen = Rc::default();
    let mut runner = Runner::new(
        context(),
        Box::new(Starting {
            document,
            seen: Rc::clone(&seen),
        }),
    );
    let mut window = Simulation::new(
        WindowSize {
            size: vec2(200.0, 100.0),
            scale: 1.0,
        },
        None,
        runner.windows()[0].reports.clone(),
    );
    assert_eq!(
        runner.windows()[0].state.appearance.readiness,
        Readiness::Nothing,
        "a window has nothing to show before its program's first frame"
    );
    runner
        .start(
            Loaded {
                renderer: Box::new(Screen {
                    drawn: String::new(),
                    presented: Rc::clone(&presented),
                }),
                fonts: None,
            },
            Setup::new(Waker::new(|| {})),
        )
        .expect("the renderer loads");
    let mut step = |title_now: &str, ready_now: Readiness| {
        title.set(title_now.to_owned());
        ready.set(ready_now);
        let frame = runner.frame(&mut window, SafeArea::default());
        // A platform presents where the frame has something pending, and whenever the system asks.
        runner.present();
        (
            frame.expect("the program goes on").pending,
            runner.windows()[0].state.appearance.readiness,
            std::mem::take(&mut *presented.borrow_mut()),
        )
    };

    assert_eq!(
        step("half", Readiness::Nothing),
        (false, Readiness::Nothing, Vec::<String>::new())
    );
    assert_eq!(
        step("more", Readiness::Nothing),
        (false, Readiness::Nothing, Vec::<String>::new())
    );
    assert_eq!(
        step("whole", Readiness::Ready),
        (true, Readiness::Ready, vec!["whole".to_owned()])
    );
    // It was seen, so it stays.
    assert_eq!(
        step("later", Readiness::Nothing),
        (true, Readiness::Nothing, vec!["later".to_owned()])
    );
    assert_eq!(
        *seen.borrow(),
        [true; 4],
        "the program draws for a window that is about to show"
    );
}
