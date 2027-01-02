use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use be_lib_layers::{LayerId, LayerList};
use be_lib_ui_types::window::{WindowId, WindowReport, WindowRequest};
use be_wasm_capabilities_api::host::{Fetching, Net, Socket, SocketEvents};
use be_wasm_capabilities_api::net::{Failure, Header, Request, Response};
use be_wasm_host::{Host, Stored};
use be_wasm_root_api::{Display, FrameDone, FrameRequest, ShownWindow, WindowSize};
use be_wasm_root_host::{Password, Root};
use be_wasm_sandbox_host::{Holds, Modules};

use crate::{MENU_BUTTON, dev_workspace_server};

mod a_change_to_the_displays_no_stack_takes_is_said_in_a_toast;
mod a_link_to_a_page_does_not_choose_the_dev_workspaces_server;
mod a_lock_screen_on_each_display_takes_its_presses_and_keeps_the_keyboard;
mod a_lock_screens_clock_follows_the_time_zone;
mod a_long_page_of_the_root_scrolls_under_what_covers_its_windows_edge;
mod a_question_about_what_failed_closes_as_something_else_fails;
mod a_root_asks_its_host_to_lock_on_super_l;
mod a_root_asks_to_keep_display_settings_its_host_changed;
mod a_root_describes_its_surfaces_as_they_open_and_close;
mod a_root_has_its_host_draw_at_the_scale_it_kept;
mod a_root_keeps_clear_of_what_covers_its_windows_edges;
mod a_root_keeps_its_palette_shut_while_locked_or_in_a_dialog;
mod a_root_locks_from_its_palette_while_its_host_can;
mod a_root_on_no_display_locks_in_two_frames_once_idle;
mod a_root_opens_a_window_on_each_further_display_and_locks_them_all;
mod a_root_reaching_no_settings_goes_by_the_defaults;
mod a_root_reads_the_apps_again_when_asked_to;
mod a_root_refuses_an_argument_it_does_not_know;
mod a_root_shows_its_hosts_failure_and_asks_before_deleting_its_local_copy;
mod a_root_shows_its_hosts_lock_screen;
mod a_root_shows_its_hosts_notices_as_toasts_hit_only_where_they_are;
mod a_root_takes_each_change_of_the_apps_lifecycle_and_waits_for_the_next;
mod a_root_whose_stack_does_not_start_says_so_until_it_does;
mod a_root_whose_stack_has_yet_to_name_its_session_says_that_it_loads;
mod a_root_whose_stack_never_answers_says_so;
mod a_roots_document_draws_a_character_its_fonts_lack_in_a_face_its_host_answers;
mod a_surface_of_a_roots_holds_a_texture_only_while_it_shows_something;
mod every_secret_on_a_protocol_marks_the_frame_that_carries_it;
mod the_palette_is_gone_from_the_frame_that_takes_in_the_escape_closing_it;
mod toasts_lie_above_what_they_would_cover_at_the_foot;
mod typing_through_the_input_method_reaches_the_palettes_field_and_the_clipboard_is_the_hosts;
mod what_a_root_hears_while_it_draws_a_frame_has_it_draw_another_at_once;

/// The name the tests' host ships be-root under.
const ENTRY: &str = "be_root.wasm";

/// be-root, linked against the base and beui libraries.
const BE_ROOT: &[u8] = include_bytes!(env!("BE_ROOT_WASM"));

const BASE_LIBRARY: &[u8] = include_bytes!(env!("BASE_LIBRARY_WASM"));

const BEUI_LIBRARY: &[u8] = include_bytes!(env!("BEUI_LIBRARY_WASM"));

/// An app that starts and answers nothing of what the root asks its block stack.
const SILENT_APP: &[u8] = include_bytes!(env!("SILENT_APP_WASM"));

/// The size of the window the root is drawn in, in points, a pixel to a point.
const WINDOW: (f32, f32) = (800.0, 600.0);

/// Where the page that says what failed has its Try again.
const TRY_AGAIN: be_lib_geometry::Pos2 = be_lib_geometry::pos2(225.0, 145.0);

/// The window the root draws in: 800 by 600 points.
fn window() -> be_wasm_root_api::WindowSize {
    let (width, height) = WINDOW;
    be_wasm_root_api::WindowSize {
        width,
        height,
        pixels_per_point: 1.0,
    }
}

/// Far enough off that a root that answers at all answers before it.
const PATIENT: Duration = Duration::from_secs(60);

/// What the root's menu offers, which `menu` picks by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Entry {
    Unsent,
    Contacts,
    ShareLink,
    Invite,
    Members,
    Invitations,
    Agents,
    Sessions,
    SwitchOrganization,
    NewRecoveryPhrase,
    ManageAccounts,
}

/// Shows the root `view` as its host would.
fn show_core(root: &mut Root, view: be_wasm_root_api::HostView) {
    root.show_core(view);
}

/// The rows the root's menu shows, in its order, each the entry it is or none for one that is
/// not an entry the tests pick: its status, the escrow warning and the blocks kept hosting. Each
/// is a stop of the menu's keyboard, disabled or not. The root reaches no stack's instance here,
/// so it shows the stack's view as it starts.
fn offered() -> Vec<Option<Entry>> {
    let stack = be_wasm_stack_api::CoreView::default();
    let mut rows = vec![None];
    if !stack.unsent.is_empty() {
        rows.push(Some(Entry::Unsent));
    }
    if stack.escrow_warning.is_some() {
        rows.push(None);
    }
    rows.extend(stack.hosting.iter().map(|_| None));
    if !stack.local {
        rows.extend([Some(Entry::Contacts), Some(Entry::ShareLink)]);
    }
    if stack.company {
        rows.push(Some(Entry::Invite));
    }
    if stack.administrator {
        rows.extend([Some(Entry::Members), Some(Entry::Invitations)]);
    }
    if !stack.local {
        rows.push(Some(Entry::Agents));
    }
    rows.extend([Entry::Sessions, Entry::SwitchOrganization].map(Some));
    if !stack.local {
        rows.push(Some(Entry::NewRecoveryPhrase));
    }
    rows.push(Some(Entry::ManageAccounts));
    // The host's panels, as `HostPanel::ALL` lists them, which the session's editor shows.
    rows.extend(be_sdk_api::HostPanel::ALL.map(|_| None));
    rows
}

/// be-root loaded as be-host loads a root, as an app is, started on this thread with beui's
/// text face and icons, drawing on a stand-in for the host's device. Its host ships no app and
/// gives it nothing more.
fn embedding() -> Root {
    embedding_beside(shipped)
}

/// `embedding`, of a host that ships what `shipped` answers.
fn embedding_beside(
    shipped: impl Fn(&str) -> Result<Stored, String> + Clone + Send + Sync + 'static,
) -> Root {
    let (device, queue) = wgpu::Device::noop(&wgpu::DeviceDescriptor::default());
    let display = be_wasm_host::Display::ready(device, queue);
    let app = Host::drawing(display.clone())
        .and_then(|host| host.load_from(ENTRY, shipped.clone()))
        .expect("the root loads, linked against its libraries");
    let files = std::env::temp_dir().join(format!("be-root-tests-{}", std::process::id()));
    // What the root grants its block stack (be_sdk_root::stack).
    let holds = Holds {
        modules: Modules::Shipped,
        instances: 1_000,
        memory: 1 << 40,
        net: Some(Arc::new(NoNet)),
        timers: true,
        files: Some(files),
        process: None,
        display: Some(display),
        ..Holds::nothing(be_wasm_sandbox_host::Host {
            shipped: Arc::new(shipped),
            platform: Arc::new(|_, _, _| None),
            recorder: None,
        })
    };
    Root::start(app, holds)
        .expect("the root starts")
        .with_fonts(fonts())
}

/// What the root's host ships: the root, its libraries, and an index of no app.
fn shipped(path: &str) -> Result<Stored, String> {
    let library = |bytes| be_wasm_dylink::library_file_name(&be_wasm_dylink::identity(bytes));
    match path {
        ENTRY => Ok(Stored::Bytes(BE_ROOT.to_vec())),
        be_sdk_manifest::staged::INDEX => Ok(Stored::Bytes(b"[]".to_vec())),
        _ if path == library(BASE_LIBRARY) => Ok(Stored::Bytes(BASE_LIBRARY.to_vec())),
        _ if path == library(BEUI_LIBRARY) => Ok(Stored::Bytes(BEUI_LIBRARY.to_vec())),
        _ => Err(format!("nothing is shipped as {path}")),
    }
}

type Answered = Box<dyn FnOnce(Result<Response, Failure>) + Send>;

/// The network of a host whose block stack reaches for none.
struct NoNet;

impl Net for NoNet {
    fn connect(&self, url: String, _: Vec<Header>, _: SocketEvents) -> Box<dyn Socket> {
        unreachable!("nothing connects to {url}")
    }

    fn fetch(&self, request: Request, _: Answered) -> Fetching {
        unreachable!("nothing asks for {}", request.url)
    }
}

/// What a host that stages a block stack too ships: `module` answers its module's bytes.
fn shipped_with_stack(
    path: &str,
    module: impl FnOnce() -> Result<Vec<u8>, String>,
) -> Result<Stored, String> {
    use be_wasm_stack_api::{STAGED_APP, STAGED_ENTRY};
    match path {
        be_sdk_manifest::staged::INDEX => Ok(Stored::Bytes(
            format!(r#"[{{"id": "{STAGED_APP}", "manifest": "{{}}"}}]"#).into_bytes(),
        )),
        STAGED_ENTRY => module().map(Stored::Bytes),
        _ => shipped(path),
    }
}

/// The fonts the tests' host gives its root: beui's text face and its icons, as be-host hands
/// its bundled fonts (be-sdk-api's `Fonts`, encoded).
fn fonts() -> Vec<u8> {
    let face = |role, data: &[u8]| be_sdk_api::FontFace {
        role,
        index: 0,
        data: data.to_vec(),
    };
    be_wasm_ops::encode(&be_sdk_api::Fonts {
        replace: true,
        faces: vec![
            face(be_sdk_api::FontRole::Text, beui_fonts::INTER_VARIABLE),
            face(be_sdk_api::FontRole::Icons, beui_fonts::ICONS),
        ],
    })
}

/// A frame asked for `time` in the host's one window, which is on no display.
fn request(time: u64) -> FrameRequest {
    FrameRequest {
        time,
        wall_clock: 0,
        utc_offset: 0,
        device: Default::default(),
        windows: vec![be_wasm_root_api::ShownWindow {
            window: None,
            size: window(),
            safe_area: Default::default(),
        }],
        reports: Vec::new(),
        held: None,
        presents_late: false,
        clock_stopped: false,
        host_popups: Vec::new(),
        displays: Vec::new(),
    }
}

/// The display right of the host's window's, half its size at two pixels a point.
fn second() -> Display {
    Display {
        placement: "second".to_owned(),
        id: "second".to_owned(),
        x: WINDOW.0,
        y: 100.0,
        size: WindowSize {
            width: 400.0,
            height: 300.0,
            pixels_per_point: 2.0,
        },
    }
}

/// Draws a frame for `time` with the host's window on the first display, `further` the others,
/// `opened` the windows shown on them, and `reports` of them.
fn frame_on(
    root: &mut Root,
    time: &mut u64,
    further: &[Display],
    opened: &[(WindowId, WindowSize)],
    reports: &[WindowReport],
) -> FrameDone {
    *time += 1;
    let first = Display {
        placement: "first".to_owned(),
        id: "first".to_owned(),
        x: 0.0,
        y: 0.0,
        size: window(),
    };
    let own = ShownWindow {
        window: None,
        size: window(),
        safe_area: Default::default(),
    };
    let opened = opened.iter().map(|(window, size)| ShownWindow {
        window: Some(window.raw()),
        size: size.clone(),
        safe_area: Default::default(),
    });
    root.frame(
        FrameRequest {
            windows: std::iter::once(own).chain(opened).collect(),
            reports: WindowReport::encode_all(reports),
            displays: std::iter::once(first)
                .chain(further.iter().cloned())
                .collect(),
            ..request(*time)
        },
        Instant::now() + PATIENT,
    )
    .expect("the root draws")
}

/// What the root asked of its windows with a frame.
fn asked(done: &FrameDone) -> Vec<WindowRequest> {
    WindowRequest::decode_all(&done.window_requests).expect("the root's window requests decode")
}

/// What the root painted of each of its own surfaces, by id, asked with a frame for `time`, the
/// time of the last.
fn own_paintings(root: &mut Root, time: u64) -> Vec<(u64, beui_paint_format::Painting)> {
    own_paintings_of(root, request(time))
}

/// `own_paintings`, asked with the frame `request`.
fn own_paintings_of(
    root: &mut Root,
    request: FrameRequest,
) -> Vec<(u64, beui_paint_format::Painting)> {
    root.ask_paintings().expect("the root runs");
    root.frame(request, Instant::now() + PATIENT)
        .expect("the root draws");
    let painted = root
        .take_paintings()
        .expect("the root answered with the frame it stepped through");
    let painted =
        beui_paint_format::ScreenPaintings::decode(&painted).expect("the root's paintings decode");
    painted.screens
}

/// What the root paints `surface` with, a few frames from `*time` on.
fn painting_of(root: &mut Root, time: &mut u64, surface: u32) -> beui_paint_format::Painting {
    for _ in 0..3 {
        *time += 1;
        step(root, *time);
    }
    own_paintings(root, *time)
        .into_iter()
        .find(|(id, _)| *id == u64::from(surface))
        .map(|(_, painting)| painting)
        .expect("the root paints the surface")
}

/// The ids of the layers a frame shows, bottom first.
fn shown(done: &FrameDone) -> Vec<LayerId> {
    LayerList::decode(
        done.layers
            .as_deref()
            .expect("the root host fills in the layers"),
    )
    .expect("the frame is a layer list")
    .windows
    .iter()
    .flat_map(|window| window.layers.iter().filter(|layer| layer.shown))
    .map(|layer| layer.id)
    .collect()
}

/// Draws a frame of the root for the frame clock's `time`.
fn step(root: &mut Root, time: u64) -> FrameDone {
    root.frame(request(time), Instant::now() + PATIENT)
        .expect("the root draws")
}

/// The layer `id` of a frame's one window, if it shows.
fn layer_of(done: &FrameDone, id: LayerId) -> Option<be_lib_layers::Layer> {
    LayerList::decode(
        done.layers
            .as_deref()
            .expect("the root host fills in the layers"),
    )
    .expect("the frame is a layer list")
    .windows
    .into_iter()
    .flat_map(|window| window.layers)
    .find(|layer| layer.id == id && layer.shown)
}

/// The key `key` pressed and let go, with `modifiers` held around it.
fn chord(
    key: be_lib_ui_types::Key,
    modifiers: be_lib_ui_types::Modifiers,
) -> Vec<be_lib_ui_types::input::Timed> {
    use be_lib_ui_types::input::{Input, Keystroke};
    let stroke = |pressed| {
        Input::Key(Keystroke {
            key: Some(key),
            pressed,
            ..Keystroke::default()
        })
        .into()
    };
    let held = modifiers != be_lib_ui_types::Modifiers::NONE;
    let mut events = Vec::new();
    if held {
        events.push(Input::Modifiers(modifiers).into());
    }
    events.extend([stroke(true), stroke(false)]);
    if held {
        events.push(Input::Modifiers(be_lib_ui_types::Modifiers::NONE).into());
    }
    events
}

/// A press and release of the primary button at `at`, in the window's points.
fn click(at: be_lib_geometry::Pos2) -> Vec<be_lib_ui_types::input::Timed> {
    use be_lib_ui_types::input::{Input, PointerButton};
    let button = |pressed| {
        Input::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
        }
        .into()
    };
    vec![Input::PointerMoved(at).into(), button(true), button(false)]
}

/// Hands the root `events`, then draws frames from `*time` on until `done` holds of one, which
/// it answers. Each comes as its host would draw it: at once if the last asked for it, else once
/// something wakes the root, as another thread that works for it (reading a module, say) takes as
/// long as it takes. The test fails saying `what` if nothing does.
fn until(
    root: &mut Root,
    time: &mut u64,
    events: Vec<be_lib_ui_types::input::Timed>,
    what: &str,
    done: impl Fn(&FrameDone) -> bool,
) -> FrameDone {
    let (wake, woken) = std::sync::mpsc::channel();
    root.on_wake(move || {
        let _ = wake.send(());
    });
    if !events.is_empty() {
        root.input(None, 1.0, be_lib_ui_types::input::encode(&events))
            .expect("the root takes input");
    }
    loop {
        *time += 1;
        let drawn = step(root, *time);
        if done(&drawn) {
            return drawn;
        }
        if drawn.next.is_none_or(|next| next > *time) {
            let woken = woken.recv_timeout(PATIENT);
            woken.unwrap_or_else(|_| panic!("nothing woke the root before {what}"));
        }
    }
}

/// Hands the root `events` and draws a few frames.
fn hand(root: &mut Root, time: &mut u64, events: Vec<be_lib_ui_types::input::Timed>) {
    if !events.is_empty() {
        root.input(None, 1.0, be_lib_ui_types::input::encode(&events))
            .expect("the root takes input");
    }
    for _ in 0..4 {
        *time += 1;
        step(root, *time);
    }
}

/// Where the root's menu button is, in the window's points: at its top right.
fn menu_button() -> be_lib_geometry::Pos2 {
    let (width, _) = WINDOW;
    be_lib_geometry::pos2(width - MENU_BUTTON / 2.0, MENU_BUTTON / 2.0)
}

/// How long after its first frame, in nanoseconds, a root whose session never comes shows its menu's
/// button (be-root's `STUCK`).
const NO_SESSION: u64 = 6_000_000_000;

/// Opens the root's menu with a press of its button, then picks `entry` from it with the
/// keyboard, as a person may, answering what it asked of the host itself.
fn menu(root: &mut Root, time: &mut u64, entry: Entry) -> Vec<be_wasm_root_api::HostCommand> {
    let at = offered()
        .iter()
        .position(|offered| *offered == Some(entry))
        .unwrap_or_else(|| panic!("the menu offers no {entry:?} for what the root was shown"));
    hand(root, time, click(menu_button()));
    for _ in 0..=at {
        hand(
            root,
            time,
            chord(
                be_lib_ui_types::Key::ArrowDown,
                be_lib_ui_types::Modifiers::NONE,
            ),
        );
    }
    hand(
        root,
        time,
        chord(
            be_lib_ui_types::Key::Enter,
            be_lib_ui_types::Modifiers::NONE,
        ),
    );
    taken(root)
}

/// What the root asked of the host itself since this was last called (`host.ask-host`).
fn taken(root: &mut Root) -> Vec<be_wasm_root_api::HostCommand> {
    root.take_host_commands()
}
