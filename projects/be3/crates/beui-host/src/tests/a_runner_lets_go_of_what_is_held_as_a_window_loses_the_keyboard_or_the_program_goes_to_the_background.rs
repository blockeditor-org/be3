use super::*;
use be_lib_window_system::app::Lifecycle;
use be_lib_window_system::app::SafeArea;
use be_lib_window_system::app::Setup;
use be_lib_window_system::app::Waker;
use be_lib_window_system::platform::PlatformHandle;
use beui_runner::Runner;
use beui_runner::renderer::Loaded;

struct Nowhere;

impl PlatformHandle for Nowhere {}

/// Takes its raw input itself, as be-host does, or leaves it to the document.
struct Hearing {
    takes: bool,
    heard: Signal<Vec<Input>>,
}

impl Program for Hearing {
    fn update(&mut self, _context: &Context, _rect: Rect) {}

    fn input(
        &mut self,
        _window: WindowId,
        input: &Input,
        _scale: f32,
        _time: Option<std::time::Instant>,
    ) -> bool {
        self.heard.update(|heard| heard.push(input.clone()));
        self.takes
    }
}

/// The key's release may never come: it went to another program, or a phone's keyboard sent Shift
/// with a key and nothing once it was let go.
#[test]
fn a_runner_lets_go_of_what_is_held_as_a_window_loses_the_keyboard_or_the_program_goes_to_the_background()
 {
    let _root = crate::reactive::RootScope::new();
    for takes in [true, false] {
        let heard = create_signal(Vec::new());
        let mut runner = Runner::new(context(), Box::new(Hearing { takes, heard }));
        let loaded = Loaded {
            renderer: Box::new(crate::native::testing::Screen(vec2(200.0, 100.0))),
            fonts: None,
        };
        runner
            .start(loaded, Setup::new(Waker::new(|| {})))
            .expect("the renderer loads");
        let hears = |runner: &mut Runner| {
            runner
                .frame(&mut Nowhere, SafeArea::default())
                .expect("a frame runs");
            heard.update(std::mem::take)
        };
        hears(&mut runner);

        runner.push(Input::Modifiers(Modifiers::SHIFT));
        runner.push(Input::Focus(false));
        assert_eq!(
            hears(&mut runner),
            [
                Input::Modifiers(Modifiers::SHIFT),
                Input::Modifiers(Modifiers::NONE),
                Input::Focus(false),
            ],
        );
        assert_eq!(runner.modifiers(), Modifiers::NONE);

        runner.push(Input::Modifiers(Modifiers::SHIFT));
        runner.lifecycle(Lifecycle::Background { may_end: false });
        assert_eq!(
            hears(&mut runner),
            [
                Input::Modifiers(Modifiers::SHIFT),
                Input::Modifiers(Modifiers::NONE),
                Input::PointersCancelled,
                Input::Back(beui::input::BackGesture::Cancelled),
            ],
        );
        assert_eq!(runner.modifiers(), Modifiers::NONE);
    }
}
