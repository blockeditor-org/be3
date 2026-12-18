use super::*;
use be_lib_window_system::app::SafeArea;
use beui_host::WindowHandle;
use beui_host::styled::Window;
use beui_host::{WindowId, WindowReport};
use beui_runner::renderer::{Loaded, Renderer};
use be_lib_window_system::app::MainWindow;
use beui_runner::{Launch, Runner};

struct Screen;

impl Renderer for Screen {
    fn info(&self) -> RendererInfo {
        RendererInfo::default()
    }

    fn resize(&mut self, _width: u32, _height: u32) {}

    fn physical(&self) -> Option<Vec2> {
        Some(vec2(400.0, 300.0))
    }

    fn prepare(
        &mut self,
        _output: &beui_host::native::WindowOutput,
        _scale: f32,
        _background: Color32,
    ) -> bool {
        false
    }

    fn present(&mut self, _background: Color32) -> bool {
        false
    }
}

struct Nowhere;

impl be_lib_window_system::platform::PlatformHandle for Nowhere {}

#[test]
fn the_space_host_opens_a_programs_window_as_a_panel_at_the_pointer_and_clicks_reach_it() {
    let _root = beui_host::reactive::RootScope::new();
    let window = WindowId::next();
    let heard = create_signal(Vec::<WindowReport>::new());
    let clicks = create_signal(0);
    let document = build_node(move || {
        let press = beui_components_styled::Press::new()
            .on_click(move || clicks.update(|clicks| *clicks += 1));
        view! {
            <Window
                id={window}
                size={vec2(200.0, 100.0)}
                on_report={move |report: WindowReport| heard.update(|heard| heard.push(report))}
            >|_: WindowHandle|
                <Interactive presses={press.presses()} on_pointer={press.on_pointer()}>
                    <Frame width=200.0 height=100.0 />
                </Interactive>
            </Window>
        }
    });
    let context = context();
    let mut runner = Runner::new(Launch {
        main_window: MainWindow::default(),
        context: context.clone(),
        program: Box::new(beui_host::native::testing::Showing(document)),
        layers: vec![Box::new(crate::Space::new())],
    });
    runner
        .start(
            Loaded {
                renderer: Box::new(Screen),
                fonts: None,
            },
            Setup::new(Waker::new(|| {})),
        )
        .expect("the renderer loads");
    for _ in 0..3 {
        runner.frame(&mut Nowhere, SafeArea::default());
    }

    let heard = heard.get_untracked();
    assert!(
        heard.contains(&WindowReport::Resized {
            window,
            size: vec2(200.0, 100.0)
        }),
        "the host opens the window at its size: {heard:?}"
    );
    let placement = context
        .windows()
        .placement(window)
        .expect("the host places the window");
    assert!(
        placement.0.starts_with("space "),
        "at a pose of its own: {placement:?}"
    );

    let middle = pos2(200.0, 150.0);
    runner.push(Input::PointerMoved(middle));
    for pressed in [true, false] {
        runner.push(Input::PointerButton {
            pos: middle,
            button: PointerButton::Primary,
            pressed,
        });
    }
    runner.frame(&mut Nowhere, SafeArea::default());
    assert_eq!(
        clicks.get_untracked(),
        1,
        "a click where the window opened, at the pointer, reaches it"
    );
}
