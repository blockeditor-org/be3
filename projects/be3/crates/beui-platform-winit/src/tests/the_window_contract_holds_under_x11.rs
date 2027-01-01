use super::*;
use crate::xvfb::{Watchdog, Xvfb};
use be_lib_window_conformance::unix::{System, in_a_process_of_its_own};
use be_lib_window_conformance::{CASES, Record, Recorder, Seen, Step};
use x11rb::CURRENT_TIME;
use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{
    BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT, ClientMessageEvent, ConfigureWindowAux,
    ConnectionExt as _, EventMask, InputFocus, KEY_PRESS_EVENT, KEY_RELEASE_EVENT,
    MOTION_NOTIFY_EVENT, Window as XWindow,
};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

/// The window contract's conformance cases (be-lib-window-conformance) put in at X11's side
/// through XTEST, as a person's keyboard and mouse would, and a window manager's resize and close.
#[test]
fn the_window_contract_holds_under_x11() {
    in_a_process_of_its_own(holds);
}

fn holds() {
    let Some(server) = Xvfb::start() else {
        return;
    };
    let _watchdog = Watchdog::start(&server);
    let system = System::new();
    // Nothing else runs in the process yet.
    // unsafe(env)
    unsafe {
        std::env::set_var("DISPLAY", &server.display);
        std::env::set_var("WINIT_X11_SCALE_FACTOR", "1");
        std::env::remove_var("WAYLAND_DISPLAY");
    }
    let record = Record::default();
    let platform = std::thread::spawn({
        let record = record.clone();
        move || {
            let mut builder = EventLoop::builder();
            winit::platform::x11::EventLoopBuilderExtX11::with_x11(&mut builder);
            run_on(builder, Box::new(Recorder::new(record))).map_err(|error| error.to_string())
        }
    });
    let window = record
        .ready()
        .expect("the window shows")
        .expect("the window is an X11 window") as XWindow;
    let (connection, screen) = x11rb::connect(Some(&server.display)).expect("XTEST connects");
    let root = connection.setup().roots[screen].root;
    // The pointer starts outside the window, at the screen's middle: moved in, and the window
    // focused, as a person clicking into it would leave it.
    put(&connection, root, window, Step::Move(1, 1));
    connection
        .set_input_focus(InputFocus::PARENT, window, CURRENT_TIME)
        .expect("focus");
    connection.flush().expect("flush");
    record
        .settle(&Seen::Moved(1, 1))
        .expect("the pointer comes in");
    let mut failures = Vec::new();
    for case in CASES {
        for step in case.steps {
            if !system.put(&record, *step) {
                put(&connection, root, window, *step);
            }
        }
        connection.flush().expect("flush");
        if let Err(failure) = record.check(case) {
            failures.push(failure);
        }
    }
    let ran = platform.join().expect("the platform's thread ends");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert_eq!(ran, Ok(()));
}

fn put(connection: &RustConnection, root: XWindow, window: XWindow, step: Step) {
    let fake = |kind: u8, detail: u8, x: i16, y: i16| {
        connection
            .xtest_fake_input(kind, detail, CURRENT_TIME, root, x, y, 0)
            .expect("XTEST");
    };
    match step {
        Step::Key { evdev, .. } => {
            // An X keycode is the evdev code plus eight.
            let code = (evdev + 8) as u8;
            fake(KEY_PRESS_EVENT, code, 0, 0);
            fake(KEY_RELEASE_EVENT, code, 0, 0);
        }
        Step::Move(x, y) => {
            let on_root = connection
                .translate_coordinates(window, root, x as i16, y as i16)
                .expect("translate")
                .reply()
                .expect("where the window is");
            fake(MOTION_NOTIFY_EVENT, 0, on_root.dst_x, on_root.dst_y);
        }
        Step::Press => fake(BUTTON_PRESS_EVENT, 1, 0, 0),
        Step::Release => fake(BUTTON_RELEASE_EVENT, 1, 0, 0),
        Step::WheelDown => {
            fake(BUTTON_PRESS_EVENT, 5, 0, 0);
            fake(BUTTON_RELEASE_EVENT, 5, 0, 0);
        }
        Step::Resize(width, height) => {
            connection
                .configure_window(
                    window,
                    &ConfigureWindowAux::new()
                        .width(width as u32)
                        .height(height as u32),
                )
                .expect("resize");
        }
        Step::Close => {
            let atom = |name: &str| {
                connection
                    .intern_atom(false, name.as_bytes())
                    .expect("intern")
                    .reply()
                    .expect("an atom")
                    .atom
            };
            let protocols = atom("WM_PROTOCOLS");
            let delete = atom("WM_DELETE_WINDOW");
            let message = ClientMessageEvent::new(32, window, protocols, [delete, 0, 0, 0, 0]);
            connection
                .send_event(false, window, EventMask::NO_EVENT, message)
                .expect("close");
        }
        Step::OpenLink | Step::TimeZone { .. } | Step::Open | Step::Stop => {
            unreachable!("the system's")
        }
    }
}
