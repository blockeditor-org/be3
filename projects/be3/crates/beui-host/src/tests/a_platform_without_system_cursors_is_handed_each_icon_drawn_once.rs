use super::*;
use std::cell::Cell;
use std::sync::Arc;

use be_lib_window_system::app::MainWindow;
use be_lib_window_system::app::SafeArea;
use be_lib_window_system::platform::PlatformHandle;
use be_lib_window_system::window::{CursorPixels, WindowState};
use beui_core::program::Program;
use beui_runner::renderer::{Loaded, Renderer};
use beui_runner::{Launch, Runner};

/// Draws each icon as one pixel whose red is the icon's place in `CursorIcon::ALL`, and
/// counts what it was asked to draw.
struct Screen(Rc<RefCell<Vec<(CursorIcon, f32)>>>);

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
        _output: &crate::native::WindowOutput,
        _scale: f32,
        _background: Color32,
    ) -> bool {
        false
    }

    fn present(&mut self, _background: Color32) -> bool {
        false
    }

    fn cursor(&mut self, icon: CursorIcon, scale: f32) -> Option<CursorPixels> {
        self.0.borrow_mut().push((icon, scale));
        let place = CursorIcon::ALL.iter().position(|each| *each == icon)?;
        Some(CursorPixels {
            width: 1,
            height: 1,
            hotspot: (0, 0),
            rgba: Arc::from([place as u8, 0, 0, 255]),
        })
    }
}

struct Pointing(Rc<Cell<CursorIcon>>);

impl Program for Pointing {
    fn update(&mut self, context: &Context, _rect: crate::Rect) {
        context.set_cursor_icon(self.0.get());
    }
}

/// A platform that shows what it is handed, with system cursors or without.
struct Displays {
    system: bool,
    shown: Option<CursorPixels>,
}

impl PlatformHandle for Displays {
    fn has_system_cursors(&self) -> bool {
        self.system
    }

    fn show_window(&mut self, window: &WindowState, _shown: &WindowState) {
        self.shown.clone_from(&window.cursor_image);
    }
}

fn red(pixels: &Option<CursorPixels>) -> Option<u8> {
    pixels.as_ref().map(|pixels| pixels.rgba[0])
}

fn place(icon: CursorIcon) -> Option<u8> {
    CursorIcon::ALL
        .iter()
        .position(|each| *each == icon)
        .map(|place| place as u8)
}

#[test]
fn a_platform_without_system_cursors_is_handed_each_icon_drawn_once() {
    for system in [false, true] {
        let icon = Rc::new(Cell::new(CursorIcon::Text));
        let drawn = Rc::new(RefCell::new(Vec::new()));
        let mut runner = Runner::new(Launch {
            main_window: MainWindow::default(),
            context: context(),
            program: Box::new(Pointing(Rc::clone(&icon))),
            layers: Vec::new(),
        });
        runner
            .start(
                Loaded {
                    renderer: Box::new(Screen(Rc::clone(&drawn))),
                    fonts: None,
                },
                Setup::new(Waker::new(|| {})),
            )
            .expect("the renderer loads");
        let mut platform = Displays {
            system,
            shown: None,
        };
        let mut show = |shown: CursorIcon| {
            icon.set(shown);
            runner.frame(&mut platform, SafeArea::default());
            red(&platform.shown)
        };

        if system {
            assert_eq!(
                show(CursorIcon::Text),
                None,
                "a platform with system cursors is handed the icon alone"
            );
            assert!(drawn.borrow().is_empty(), "and nothing is drawn for it");
            continue;
        }
        assert_eq!(show(CursorIcon::Text), place(CursorIcon::Text));
        assert_eq!(show(CursorIcon::Default), place(CursorIcon::Default));
        assert_eq!(
            show(CursorIcon::Text),
            place(CursorIcon::Text),
            "an icon shown again is the picture drawn before"
        );
        assert_eq!(
            show(CursorIcon::None),
            None,
            "a hidden cursor has no picture"
        );
        assert_eq!(
            *drawn.borrow(),
            [(CursorIcon::Text, 1.0), (CursorIcon::Default, 1.0)],
            "each icon is drawn once at the window's scale, and a hidden one never"
        );
    }
}
