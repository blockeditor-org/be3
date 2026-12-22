//! The web's half of the root entry and of the sandbox in Chromium
//! (projects/be3/plans/host_as_platform_adapter.md, The sandbox API): the page be-wasm-root-host's `web` runs a root
//! on. `run`, which web/index.html calls with the group its page test names (web/linked.txt,
//! web/rest.txt), runs the pure root (be-wasm-root-testing) inline on the
//! page from `requestAnimationFrame`, as its native tests run it, with its child, the echo
//! guest as a staged app, in a web worker; and serves a guest on the page the sandbox
//! (be-wasm-sandbox-host's `Server`), which compiles the pure echo guest from bytes and talks to
//! an instance of it in a plain worker. Nothing here waits: every wait is a promise.

#![cfg(target_arch = "wasm32")]

use std::{
    cell::RefCell,
    future::Future,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use be_lib_layers::{LayerId, LayerList, Surface};
use be_wasm_capabilities_testing as capabilities;
use be_wasm_guest_host::Wake;
use be_wasm_ops::{Connection, Incoming, Side};
use be_wasm_root_api::{FrameDone, FrameRequest};
use be_wasm_root_host::{Root, Staged};
use be_wasm_root_testing::{
    CHILD, CHILD_ENTRY, CHILD_LAYER, HANGS_CHILD, ROOT_LAYER, SPINS, WAKES_ONCE,
};
use be_wasm_sandbox_api::{
    embed, guest,
    sandbox::{Config, FromBytes, Grant, SandboxGrant, Source, StagedModule},
};
use be_wasm_sandbox_host::{Capabilities, Server, Spawnable};
use js_sys::{Function, Promise};
use wasm_bindgen::{JsCast, prelude::*};
use wasm_bindgen_futures::JsFuture;

/// The root guest, staged beside the bundle by web/BUCK's page test.
const ROOT: &str = "../root.wasm";

/// The echo guest as a pure guest's module, which the sandbox compiles from its bytes.
const ECHO: &str = "../echo-pure.wasm";

/// The guest be-wasm-host's tests run natively (its src/tests/pure_wasi.wat), which imports every
/// WASI call a pure guest is answered, and one that would read a file.
const PURE_WASI: &str = "../pure-wasi.wasm";
const READS_A_FILE: &str = "../reads-a-file.wasm";

/// The root built on be-sdk-root (be-sdk-root-testing), linked against the base and beui
/// libraries, staged in the bundle beside app.js and the libraries it links.
const EMBEDDING_ROOT: &str = "./root_testing.wasm";

/// Far enough off that a child that answers at all answers before it.
const PATIENT: Duration = Duration::from_secs(30);

/// Runs the checks of `group`, answering what passed or why one failed: `linked`, those that
/// link the root built on be-sdk-root against the base and beui libraries, which take most of
/// the page's time; `rest`, the others. Each is a page test of its own (BUCK).
#[wasm_bindgen]
pub async fn run(group: String) -> Result<String, JsValue> {
    be_wasm_threads::initialize_page();
    let mut passed = Vec::new();
    match group.as_str() {
        "linked" => {
            // Linking the root and spawning its app is most of the group's time, so the
            // checks after the first share the root it starts last, its frames counting on.
            let (drew, root) = a_linked_root_draws_its_own_surface_on_the_page().await?;
            passed.push(drew);
            let mut linked = Linked { root, time: 0 };
            passed.push(
                an_app_a_linked_root_spawns_shows_on_a_canvas_what_its_frames_took_in(&mut linked)
                    .await?,
            );
            passed.push(
                a_page_pastes_into_the_app_with_the_keyboard_in_the_formats_it_takes(&mut linked)
                    .await?,
            );
            passed.push(
                a_window_taking_the_clipboard_keys_hears_ctrl_v_alone_from_its_page(&mut linked)
                    .await?,
            );
            passed.push(
                a_page_pastes_into_the_roots_own_dialog_with_the_keyboard(&mut linked).await?,
            );
        }
        "rest" => {
            passed.push(a_frame_waits_for_its_child_and_shows_it().await?);
            passed.push(a_frame_past_its_deadline_draws_without_the_child_it_waits_for().await?);
            passed.push(a_root_with_something_to_step_between_frames_wakes_its_page().await?);
            passed.push(a_root_that_keeps_waking_itself_stops_at_its_patience().await?);
            passed.push(a_root_that_keeps_waking_itself_lets_the_page_run_its_tasks().await?);
            passed.push(a_guest_compiles_a_module_and_talks_to_an_instance_of_it().await?);
            passed.push(an_app_compiles_a_module_and_talks_to_an_instance_of_it().await?);
            passed.push(a_module_that_imports_more_than_a_pure_guest_may_does_not_compile().await?);
            passed.push(an_instance_of_a_module_from_bytes_is_held_to_its_memory_limit().await?);
            passed.push(a_module_from_bytes_is_answered_a_pure_guests_wasi_as_natively().await?);
            passed.push(a_module_from_bytes_that_reads_a_file_does_not_compile().await?);
            passed.push(an_instance_granted_timers_sleeps_on_its_workers_clock().await?);
            passed.push(a_module_from_bytes_granted_anything_does_not_start().await?);
            passed
                .push(an_instance_granted_the_sandbox_compiles_and_spawns_from_its_worker().await?);
            passed.push(a_crashed_instance_lets_go_of_its_sockets().await?);
            passed.push(an_instance_granted_the_network_reaches_it_from_its_worker().await?);
            passed.push(an_instance_granted_sound_plays_it_through_the_page().await?);
            passed.push(
                a_running_instance_is_granted_the_network_and_sound_and_has_them_taken_back()
                    .await?,
            );
            passed.push(a_request_its_instance_lets_go_of_is_aborted().await?);
            passed.push(
                an_instance_granted_files_keeps_them_in_the_origin_private_file_system().await?,
            );
            passed.push(
                two_live_instances_granted_the_same_files_write_and_read_each_others().await?,
            );
        }
        _ => return Err(format!("no checks are named {group:?}").into()),
    }
    Ok(passed.join("; "))
}

/// Finds the staged modules, the echo app's entry point and be-wasm-capabilities-testing's, each
/// staged in the bundle with the base library it links.
fn staged(app: &str, module: &str) -> Result<Staged, String> {
    match (app, module) {
        (CHILD, CHILD_ENTRY) | (capabilities::APP_ID, capabilities::ENTRY) => {
            Ok(Staged::new(module.to_owned()))
        }
        _ => Err(format!("{app} stages no module named {module:?}")),
    }
}

/// be-sdk-root-testing's app, the triangle, staged in the bundle with the base library it links.
const TRIANGLE: &str = "be3.triangle";
const TRIANGLE_ENTRY: &str = "triangle.wasm";

/// Finds the triangle, the one app the linked root spawns.
fn triangle(app: &str, module: &str) -> Result<Staged, String> {
    if app != TRIANGLE || module != TRIANGLE_ENTRY {
        return Err(format!("{app} stages no module named {module:?}"));
    }
    Ok(Staged::new(TRIANGLE_ENTRY.to_owned()))
}

async fn root() -> Result<Root, String> {
    // A page delivers Ctrl+V as a paste from the browser's paste event, as every page that runs
    // a root does.
    Ok(Root::load(ROOT, Box::new(staged))
        .await?
        .with_paste_shortcut(true))
}

/// The page's window as the root is told it: the test root draws a fixed size anyway.
fn window() -> be_wasm_root_api::WindowSize {
    be_wasm_root_api::WindowSize {
        width: 400.0,
        height: 240.0,
        pixels_per_point: 1.0,
    }
}

/// One frame of `root`, started from the next `requestAnimationFrame` with its deadline `budget`
/// after it, as the page would draw one.
async fn frame(
    root: &Rc<Root>,
    time: u64,
    budget: Duration,
) -> Result<Result<FrameDone, String>, JsValue> {
    let (drawn, answer) = promised::<Result<FrameDone, String>>();
    let root = Rc::clone(root);
    let draw = Closure::once_into_js(move || {
        let deadline = Instant::now() + budget;
        let started = root.frame(
            FrameRequest {
                time,
                wall_clock: 0,
                utc_offset: 0,
                preferences: Default::default(),
                windows: vec![be_wasm_root_api::ShownWindow {
                    window: None,
                    size: window(),
                }],
                reports: Vec::new(),
                describe: false,
                held: None,
                presents_late: false,
                clock_stopped: false,
                host_popups: Vec::new(),
                displays: Vec::new(),
            },
            deadline,
            move |done| answer(done),
        );
        assert!(started, "no earlier frame is still being drawn");
    });
    web_sys::window()
        .ok_or("no window")?
        .request_animation_frame(draw.unchecked_ref())?;
    Ok(drawn.await)
}

/// The ids of the layers a frame shows, bottom first.
fn shown(done: &FrameDone) -> Result<Vec<LayerId>, String> {
    Ok(
        LayerList::decode(done.layers.as_deref().unwrap_or_default())
            .map_err(|error| format!("the frame is no layer list: {error}"))?
            .windows
            .iter()
            .flat_map(|window| window.layers.iter().map(|layer| layer.id))
            .collect(),
    )
}

fn check(holds: bool, why: impl FnOnce() -> String) -> Result<(), JsValue> {
    if holds { Ok(()) } else { Err(why().into()) }
}

/// The fonts the page gives the linked root: beui's text face and its icons, as be-host hands its
/// bundled fonts (be-sdk-api's `Fonts`, encoded).
fn fonts() -> Vec<u8> {
    let face = |role, data: &[u8]| be_sdk_api::FontFace {
        role,
        index: 0,
        data: data.to_vec(),
    };
    be_wasm_ops::encode(&be_sdk_api::Fonts {
        replace: true,
        faces: vec![
            face(be_sdk_api::FontRole::Text, beui_fonts::INTER_REGULAR),
            face(be_sdk_api::FontRole::Icons, beui_fonts::ICONS),
        ],
    })
}

/// The colour at the middle of what `canvas` shows, read back through a canvas of its own.
fn middle(canvas: &web_sys::OffscreenCanvas) -> Result<[u8; 4], JsValue> {
    let bitmap = canvas.transfer_to_image_bitmap()?;
    let (width, height) = (bitmap.width(), bitmap.height());
    let reader = web_sys::OffscreenCanvas::new(width, height)?;
    let context: web_sys::OffscreenCanvasRenderingContext2d = reader
        .get_context("2d")?
        .ok_or("no 2d context")?
        .unchecked_into();
    context.draw_image_with_image_bitmap(&bitmap, 0.0, 0.0)?;
    let pixel = context
        .get_image_data(f64::from(width / 2), f64::from(height / 2), 1.0, 1.0)?
        .data();
    Ok([pixel[0], pixel[1], pixel[2], pixel[3]])
}

/// A linked root the checks after the first share, and the time of the frame it drew last.
struct Linked {
    root: Rc<Root>,
    time: u64,
}

impl Linked {
    /// Draws the root's next frame, waiting for it as `frame` does.
    async fn frame(&mut self, budget: Duration) -> Result<Result<FrameDone, String>, JsValue> {
        self.time += 1;
        frame(&self.root, self.time, budget).await
    }
}

/// A linked root on the page, as the checks that share it want it.
async fn linked_root() -> Result<Root, String> {
    Ok(Root::load(EMBEDDING_ROOT, Box::new(triangle))
        .await?
        .with_fonts(fonts())
        .with_patience(PATIENT)
        .with_paste_shortcut(true))
}

/// Answers, beside what passed, the root it started once the first was dropped, which the
/// checks after it share.
async fn a_linked_root_draws_its_own_surface_on_the_page() -> Result<(String, Rc<Root>), JsValue> {
    // be-sdk-root-testing's, which the page does not link: the module is its guest's.
    const EMBEDDING_LAYER: LayerId = LayerId(0);
    const ROOT_SURFACE: u32 = 0;
    const ROOT_COLOR: [f64; 4] = [0.3, 0.1, 0.4, 1.0];
    const SIZE: (u32, u32) = (400, 240);
    let root = Rc::new(
        Root::load(EMBEDDING_ROOT, Box::new(triangle))
            .await?
            .with_fonts(fonts())
            .with_patience(PATIENT),
    );
    // The gpu shim serves one linked root a page: a second waits for the first to go.
    let second = Root::load(EMBEDDING_ROOT, Box::new(triangle)).await;
    check(second.is_err(), || {
        "a second linked root started on a page whose first still runs".to_owned()
    })?;
    let canvas = web_sys::OffscreenCanvas::new(SIZE.0, SIZE.1)?;
    root.show_surface(1, &canvas, ROOT_SURFACE);
    let done = frame(&root, 1, Duration::from_secs(2)).await??;
    let list = LayerList::decode(done.layers.as_deref().unwrap_or_default())
        .map_err(|error| format!("the frame is no layer list: {error}"))?;
    let own = list
        .windows
        .iter()
        .flat_map(|window| window.layers.iter())
        .find(|layer| layer.id == EMBEDDING_LAYER)
        .ok_or("the frame shows no layer of the root's own")?;
    check(own.surface == Surface::Root(ROOT_SURFACE), || {
        format!(
            "the root's layer shows {:?}, not its own surface",
            own.surface
        )
    })?;
    root.paint()?;
    let shown = middle(&canvas)?;
    // ROOT_COLOR, sRGB-encoded as the surface holds it, to the byte, give or take one.
    let wanted = ROOT_COLOR.map(|channel| (channel * 255.0).round() as u8);
    let close = shown
        .iter()
        .zip(wanted)
        .all(|(shown, wanted)| shown.abs_diff(wanted) <= 1);
    check(close, || {
        format!("the canvas showing the root's surface shows {shown:?}, not {wanted:?}")
    })?;
    drop(root);
    let again = linked_root().await.map_err(|error| {
        format!("a linked root could not start once the first was dropped: {error}")
    })?;
    Ok((
        "a linked root drew its own surface on the page's device, which a canvas showed; a \
        second waited for it to go"
            .to_owned(),
        Rc::new(again),
    ))
}

async fn an_app_a_linked_root_spawns_shows_on_a_canvas_what_its_frames_took_in(
    linked: &mut Linked,
) -> Result<String, JsValue> {
    let root = Rc::clone(&linked.root);
    // The first frame waits for the triangle to start and show its screen.
    let done = linked.frame(PATIENT).await??;
    let list = LayerList::decode(done.layers.as_deref().unwrap_or_default())
        .map_err(|error| format!("the frame is no layer list: {error}"))?;
    let screen = list
        .windows
        .iter()
        .flat_map(|window| window.layers.iter())
        .find(|layer| matches!(layer.surface, Surface::Screen { .. }))
        .ok_or("the frame shows no screen of the triangle's")?;
    let Surface::Screen { instance, surface } = screen.surface else {
        return Err("the triangle's layer shows no screen".into());
    };
    // A canvas on the page showing the pictures the triangle's worker takes of its presents, as
    // be-host's web host shows an app's screens.
    let document = web_sys::window()
        .and_then(|window| window.document())
        .ok_or("no document")?;
    let element: web_sys::HtmlCanvasElement = document.create_element("canvas")?.unchecked_into();
    document.body().ok_or("no body")?.append_child(&element)?;
    // Whatever the test finds, the canvas leaves the page with it.
    let shown = async {
        let context: web_sys::ImageBitmapRenderingContext = element
            .get_context("bitmaprenderer")?
            .ok_or("no bitmap renderer")?
            .unchecked_into();
        root.show_app_surface(2, instance, surface)?;
        // The app holds what it was shown on until it lets it go, and nothing else.
        check(root.holds_app_surface(instance, surface), || {
            "the triangle does not hold the surface the page shows".to_owned()
        })?;
        check(!root.holds_app_surface(instance, surface + 1), || {
            "the triangle holds a surface the page does not show".to_owned()
        })?;
        // Not before the root was stepped with the present: the page shows a present only with
        // the frame that took it in.
        check(root.take_pictures().is_empty(), || {
            "a picture came before the root heard of its present".to_owned()
        })?;
        // From its next step on, the worker sends a picture of what the triangle presents, which
        // the frame that took the present in hands over, never smaller than that frame's layer
        // lays the surface out at.
        let mut shown = [0; 4];
        for _ in 2..40 {
            let done = linked.frame(Duration::from_millis(500)).await??;
            let list = LayerList::decode(done.layers.as_deref().unwrap_or_default())
                .map_err(|error| format!("the frame is no layer list: {error}"))?;
            for (from, picture) in root.take_pictures() {
                if (from, picture.surface) != (instance, surface) {
                    continue;
                }
                let layer = list
                    .windows
                    .iter()
                    .flat_map(|window| window.layers.iter())
                    .find(|layer| layer.surface == Surface::Screen { instance, surface })
                    .ok_or("a picture came with a frame that shows no layer of its surface")?;
                let size = (picture.bitmap.width(), picture.bitmap.height());
                check(size.0 >= layer.size.0 && size.1 >= layer.size.1, || {
                    format!(
                        "a picture of {size:?} came with a frame laying its surface out at {:?}",
                        layer.size
                    )
                })?;
                element.set_width(size.0);
                element.set_height(size.1);
                context.transfer_from_image_bitmap(&picture.bitmap);
            }
            if element.width() > 0 {
                shown = middle_of(&element)?;
                if shown[3] != 0 {
                    break;
                }
            }
        }
        Ok::<_, JsValue>(shown)
    }
    .await;
    element.remove();
    let shown = shown?;
    check(shown[3] != 0, || {
        format!("the canvas showing the triangle's pictures shows nothing at its middle: {shown:?}")
    })?;
    Ok(
        "an app a linked root spawned showed its screen on a canvas from the pictures its frames \
        took in"
            .to_owned(),
    )
}

/// A page delivers the paste shortcut itself, from the browser's paste event, reading the
/// clipboard in the formats the root says its focused surface takes (`frame-done.main().pastes`): an
/// app's screen with the keyboard says the triangle's plain text, and the root reads nothing of
/// its own for the key. That the paste then reaches the editor is be-host-tests' to show, through
/// the stack's instance, which serves an editor's copies: this root spawns the triangle itself.
async fn a_page_pastes_into_the_app_with_the_keyboard_in_the_formats_it_takes(
    linked: &mut Linked,
) -> Result<String, JsValue> {
    use be_lib_ui_types::input::{Input, Keystroke, PointerButton, Timed, encode};
    use be_lib_ui_types::{ClipItem, Key, Modifiers, clipboard::formats};
    let root = Rc::clone(&linked.root);
    let done = linked.frame(PATIENT).await??;
    let list = LayerList::decode(done.layers.as_deref().unwrap_or_default())
        .map_err(|error| format!("the frame is no layer list: {error}"))?;
    let screen = list
        .windows
        .iter()
        .flat_map(|window| window.layers.iter())
        .find(|layer| matches!(layer.surface, Surface::Screen { .. }))
        .ok_or("the frame shows no screen of the triangle's")?;
    let mut at = screen.transform.origin();
    at.x += 10.0;
    at.y += 10.0;
    let button = |pressed| {
        Timed::from(Input::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
        })
    };
    let click = vec![Input::PointerMoved(at).into(), button(true), button(false)];
    root.input(None, 1.0, encode(&click))?;
    // The triangle has the keyboard: the frame says the formats it takes a paste in.
    let mut pastes = Vec::new();
    for _ in 0..12 {
        pastes = linked.frame(PATIENT).await??.main().pastes;
        if !pastes.is_empty() {
            break;
        }
    }
    check(pastes == [formats::TEXT.to_owned()], || {
        format!("the frame names the triangle's paste formats, not {pastes:?}")
    })?;
    // Ctrl+V: the page delivers the paste, so the root reads nothing for the key.
    let stroke = |pressed| {
        Timed::from(Input::Key(Keystroke {
            key: Some(Key::V),
            pressed,
            ..Keystroke::default()
        }))
    };
    let ctrl = Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    };
    let chord = vec![
        Input::Modifiers(ctrl).into(),
        stroke(true),
        stroke(false),
        Input::Modifiers(Modifiers::NONE).into(),
        Input::Paste(ClipItem::text("pasted")).into(),
    ];
    root.input(None, 1.0, encode(&chord))?;
    for _ in 0..12 {
        linked.frame(PATIENT).await??;
        check(root.take_pastes().is_empty(), || {
            "the root read the clipboard for a key its page delivers the paste of".to_owned()
        })?;
    }
    Ok(
        "a page delivered the paste for the app with the keyboard, in the formats it takes"
            .to_owned(),
    )
}

/// A window that takes the clipboard's keys itself (a terminal's) hears Ctrl+V alone, as
/// natively: the paste the page delivers for the key does not reach it, while the one after
/// Ctrl+Shift+V does, as a page without a root lets it (be-sdk-root's `page_paste_kept`). The
/// triangle's window takes them once K asked, and it then asks for a paste once its window says
/// so and once for each paste it hears, which the root reads for it (`take_pastes`).
async fn a_window_taking_the_clipboard_keys_hears_ctrl_v_alone_from_its_page(
    linked: &mut Linked,
) -> Result<String, JsValue> {
    use be_lib_ui_types::input::{Input, Keystroke, Timed, encode};
    use be_lib_ui_types::{ClipItem, Key, Modifiers};
    let root = Rc::clone(&linked.root);
    let stroke = |key, pressed| {
        Timed::from(Input::Key(Keystroke {
            key: Some(key),
            pressed,
            ..Keystroke::default()
        }))
    };
    // The triangle has the keyboard since the check before: K, and its window takes the keys.
    root.input(
        None,
        1.0,
        encode(&vec![stroke(Key::K, true), stroke(Key::K, false)]),
    )?;
    let mut asked = 0;
    for _ in 0..12 {
        linked.frame(PATIENT).await??;
        asked += root.take_pastes().len();
        if asked > 0 {
            break;
        }
    }
    check(asked == 1, || {
        format!("after K the triangle's window says it takes the keys once, not {asked} times")
    })?;
    // Its window's request reaches the root with the frame that said it.
    for _ in 0..4 {
        linked.frame(PATIENT).await??;
    }
    check(root.take_pastes().is_empty(), || {
        "the triangle asked for a paste it heard none for".to_owned()
    })?;
    let chord = |modifiers: Modifiers, pasted: &str| {
        vec![
            Input::Modifiers(modifiers).into(),
            stroke(Key::V, true),
            stroke(Key::V, false),
            Input::Modifiers(Modifiers::NONE).into(),
            Input::Paste(ClipItem::text(pasted)).into(),
        ]
    };
    // Ctrl+V, and the paste the page delivers for it: the triangle hears the key alone.
    let ctrl = Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    };
    root.input(None, 1.0, encode(&chord(ctrl, "for the key")))?;
    for _ in 0..8 {
        linked.frame(PATIENT).await??;
        let asked = root.take_pastes();
        check(asked.is_empty(), || {
            format!("the triangle heard the paste the page delivered for Ctrl+V: {asked:?}")
        })?;
    }
    // Ctrl+Shift+V, and its paste: that one reaches it.
    let plain = Modifiers {
        ctrl: true,
        shift: true,
        ..Modifiers::NONE
    };
    root.input(None, 1.0, encode(&chord(plain, "for the paste")))?;
    let mut asked = 0;
    for _ in 0..12 {
        linked.frame(PATIENT).await??;
        asked += root.take_pastes().len();
    }
    check(asked == 1, || {
        format!("the triangle heard the paste after Ctrl+Shift+V once, not {asked} times")
    })?;
    Ok(
        "a window taking the clipboard's keys heard Ctrl+V alone from its page, and the paste \
        after Ctrl+Shift+V"
            .to_owned(),
    )
}

/// A paste the page delivers while the root's own dialog has the focus reaches its field: the
/// frame names the formats the field takes, the root reads nothing for Ctrl+V, and what the page
/// hands over is in the field, which Ctrl+A and Ctrl+C then copy to the host's clipboard.
async fn a_page_pastes_into_the_roots_own_dialog_with_the_keyboard(
    linked: &mut Linked,
) -> Result<String, JsValue> {
    use be_lib_ui_types::input::{Input, Keystroke, Timed, encode};
    use be_lib_ui_types::{ClipItem, Key, Modifiers, clipboard::formats};
    let root = Rc::clone(&linked.root);
    linked.frame(PATIENT).await??;
    let stroke = |key, pressed| {
        Timed::from(Input::Key(Keystroke {
            key: Some(key),
            pressed,
            ..Keystroke::default()
        }))
    };
    let chord = |key, modifiers: Modifiers| {
        vec![
            Input::Modifiers(modifiers).into(),
            stroke(key, true),
            stroke(key, false),
            Input::Modifiers(Modifiers::NONE).into(),
        ]
    };
    let ctrl = Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    };
    // be-sdk-root-testing's `OPENS_DIALOG`, which the page does not link: the module is its
    // guest's.
    root.input(None, 1.0, encode(&chord(Key::F2, Modifiers::NONE)))?;
    // The dialog has the focus: the frame names the formats its field takes a paste in.
    let mut pastes = Vec::new();
    for _ in 0..12 {
        let done = linked.frame(PATIENT).await??;
        if matches!(done.main().ime, be_wasm_root_api::ImeShown::At(_)) {
            pastes = done.main().pastes;
            break;
        }
    }
    check(pastes.iter().any(|format| format == formats::TEXT), || {
        format!("the frame names the dialog's field's paste formats, not {pastes:?}")
    })?;
    let mut typed = chord(Key::V, ctrl);
    typed.push(Input::Paste(ClipItem::text("pasted")).into());
    root.input(None, 1.0, encode(&typed))?;
    let mut copied = None;
    for step in 0..12 {
        if step == 2 {
            let mut copy = chord(Key::A, ctrl);
            copy.extend(chord(Key::C, ctrl));
            root.input(None, 1.0, encode(&copy))?;
        }
        linked.frame(PATIENT).await??;
        check(root.take_pastes().is_empty(), || {
            "the root read the clipboard for a key its page delivers the paste of".to_owned()
        })?;
        copied = root.take_copies().pop().and_then(|items| {
            items
                .iter()
                .filter_map(|item| be_wasm_ops::decode::<ClipItem>(item))
                .find_map(|item| item.as_text())
        });
        if copied.is_some() {
            break;
        }
    }
    check(copied.as_deref() == Some("pasted"), || {
        format!(
            "the paste the page handed over reaches the dialog's field, which copied {copied:?}"
        )
    })?;
    Ok("a page pasted into the root's own dialog with the keyboard".to_owned())
}

/// The colour at the middle of what the canvas element shows, whose drawing a worker took over.
fn middle_of(element: &web_sys::HtmlCanvasElement) -> Result<[u8; 4], JsValue> {
    let (width, height) = (element.width(), element.height());
    let reader = web_sys::OffscreenCanvas::new(width, height)?;
    let context: web_sys::OffscreenCanvasRenderingContext2d = reader
        .get_context("2d")?
        .ok_or("no 2d context")?
        .unchecked_into();
    context.draw_image_with_html_canvas_element(element, 0.0, 0.0)?;
    let pixel = context
        .get_image_data(f64::from(width / 2), f64::from(height / 2), 1.0, 1.0)?
        .data();
    Ok([pixel[0], pixel[1], pixel[2], pixel[3]])
}

async fn a_frame_waits_for_its_child_and_shows_it() -> Result<String, JsValue> {
    let root = Rc::new(root().await?);
    for time in [1, 2] {
        let done = frame(&root, time, PATIENT).await??;
        let shown = shown(&done)?;
        check(shown == vec![ROOT_LAYER, CHILD_LAYER], || {
            format!("frame {time} showed {shown:?}, not the child over the root")
        })?;
    }
    Ok("two frames waited for their child, in a web worker, and showed it".to_owned())
}

async fn a_frame_past_its_deadline_draws_without_the_child_it_waits_for() -> Result<String, JsValue>
{
    let root = Rc::new(root().await?.with_patience(PATIENT));
    let started = Instant::now();
    // The child hangs, so it never answers: the frame ends at its deadline, which has passed.
    let done = frame(&root, HANGS_CHILD, Duration::ZERO).await??;
    check(started.elapsed() < PATIENT / 6, || {
        format!(
            "the frame took {}ms, past its deadline",
            started.elapsed().as_millis()
        )
    })?;
    let shown = shown(&done)?;
    check(shown == vec![ROOT_LAYER], || {
        format!("the frame past its deadline showed {shown:?}, not the root alone")
    })?;
    Ok("a frame past its deadline drew the root alone".to_owned())
}

async fn a_root_with_something_to_step_between_frames_wakes_its_page() -> Result<String, JsValue> {
    let root = Rc::new(root().await?.with_patience(PATIENT));
    // The frame ends at its deadline, which has passed: the child it spawned answers after it,
    // between frames, which the page hears of.
    let woken = next_wake(&root, "for the child's answer after the frame");
    frame(&root, 1, Duration::ZERO).await??;
    woken.await?;
    // The frame the page draws for it steps the root with what arrived.
    let done = frame(&root, 2, PATIENT).await??;
    let shown = shown(&done)?;
    check(shown == vec![ROOT_LAYER, CHILD_LAYER], || {
        format!("the frame drawn for the wake showed {shown:?}, not the child over the root")
    })?;
    // A root that wakes itself in the step that answers its frame has something to step for
    // once the frame ends, though the wake came while it was stepped.
    let woken = next_wake(&root, "for the step the root owed once its frame ended");
    frame(&root, WAKES_ONCE, PATIENT).await??;
    woken.await?;
    Ok(
        "a root with something to step between frames, or once its frame ended, woke its page, \
        which drew it a frame"
            .to_owned(),
    )
}

/// Answers the first time the root's `on_wake` is called from now on, or says `what` it was for
/// once `PATIENT` passes without one, so a lost wake fails the test rather than hanging it.
fn next_wake(root: &Root, what: &'static str) -> impl Future<Output = Result<(), JsValue>> {
    let (woken, answer) = promised::<Result<(), String>>();
    let answer = Rc::new(RefCell::new(Some(answer)));
    let woke = Rc::clone(&answer);
    root.on_wake(move || {
        if let Some(answer) = woke.borrow_mut().take() {
            answer(Ok(()));
        }
    });
    let late = Closure::once_into_js(move || {
        if let Some(answer) = answer.borrow_mut().take() {
            answer(Err(format!(
                "the page heard no wake {what} within {PATIENT:?}"
            )));
        }
    });
    let global = js_sys::global();
    if let Ok(set) = js_sys::Reflect::get(&global, &"setTimeout".into())
        && let Ok(set) = set.dyn_into::<Function>()
    {
        let _ = set.call2(&global, &late, &(PATIENT.as_millis() as f64).into());
    }
    async move { woken.await.map_err(JsValue::from) }
}

async fn a_root_that_keeps_waking_itself_stops_at_its_patience() -> Result<String, JsValue> {
    let root = Rc::new(root().await?.with_patience(Duration::from_millis(100)));
    let drawn = frame(&root, SPINS, Duration::ZERO).await?;
    check(drawn.is_err(), || {
        "the frame of a root that never answers was drawn".to_owned()
    })?;
    let again = frame(&root, 1, PATIENT).await?;
    check(again.is_err(), || {
        "a root that stopped drew another frame".to_owned()
    })?;
    Ok("a root that kept waking itself stopped at its patience".to_owned())
}

async fn a_root_that_keeps_waking_itself_lets_the_page_run_its_tasks() -> Result<String, JsValue> {
    let patience = Duration::from_secs(2);
    let root = Rc::new(root().await?.with_patience(patience));
    let (drawn, answer) = promised::<(Instant, Result<FrameDone, String>)>();
    let ran: Rc<RefCell<Option<Instant>>> = Rc::default();
    let started: Rc<RefCell<Option<Instant>>> = Rc::default();
    let draw = {
        let (ran, started, root) = (Rc::clone(&ran), Rc::clone(&started), Rc::clone(&root));
        Closure::once_into_js(move || {
            // A task the page queued before the root starts its frame, which runs only if the
            // root lets go of the page's thread.
            let task = Closure::once_into_js(move || *ran.borrow_mut() = Some(Instant::now()));
            let global = js_sys::global();
            if let Ok(set) = js_sys::Reflect::get(&global, &"setTimeout".into())
                && let Ok(set) = set.dyn_into::<Function>()
            {
                let _ = set.call2(&global, &task, &0.into());
            }
            *started.borrow_mut() = Some(Instant::now());
            let begun = root.frame(
                FrameRequest {
                    time: SPINS,
                    wall_clock: 0,
                    utc_offset: 0,
                    preferences: Default::default(),
                    windows: vec![be_wasm_root_api::ShownWindow {
                        window: None,
                        size: window(),
                    }],
                    reports: Vec::new(),
                    describe: false,
                    held: None,
                    presents_late: false,
                    clock_stopped: false,
                    host_popups: Vec::new(),
                    displays: Vec::new(),
                },
                Instant::now(),
                move |done| answer((Instant::now(), done)),
            );
            assert!(begun, "no earlier frame is still being drawn");
        })
    };
    web_sys::window()
        .ok_or("no window")?
        .request_animation_frame(draw.unchecked_ref())?;
    let (ended, done) = drawn.await;
    check(done.is_err(), || {
        "the frame of a root that never answers was drawn".to_owned()
    })?;
    let started = started.borrow().ok_or("the frame never started")?;
    let ran = (*ran.borrow()).ok_or("the page's task never ran while the root spun")?;
    check(ran < ended && ran - started < patience / 4, || {
        format!(
            "the page's task ran {}ms into the root's frame, which ended at {}ms",
            (ran - started).as_millis(),
            (ended - started).as_millis()
        )
    })?;
    Ok("a root that kept waking itself let the page run its tasks".to_owned())
}

async fn an_instance_of_a_module_from_bytes_is_held_to_its_memory_limit() -> Result<String, JsValue>
{
    let bytes = fetch(ECHO).await?;
    let mut pump = Pump::new();
    let (small, grown) = pump
        .run(async move {
            let module = guest::sandbox::compile(bytes)
                .await
                .map_err(|error| error.to_string())??;
            let echo = |memory_limit| {
                guest::sandbox::Instance::new(
                    Source::Module(FromBytes {
                        module: module,
                        seed: [0; 32],
                    }),
                    Config {
                        name: "echo".to_owned(),
                        memory_limit,
                        grants: Vec::new(),
                        between_passes: false,
                    },
                )
            };
            // One page: less than the echo guest's memory starts at.
            let small = echo(1 << 16)
                .next()
                .await
                .map_err(|error| error.to_string())?;
            // Enough to start, but not for the gigabyte it is asked to grow by.
            let growing = echo(16 << 20);
            growing
                .send(vec![b"grow".to_vec()])
                .await
                .map_err(|error| error.to_string())?;
            let grown = loop {
                match growing.next().await.map_err(|error| error.to_string())? {
                    Ok(frames) if frames.iter().any(|frame| frame.len() == 1) => {
                        break Ok(frames);
                    }
                    Ok(_) => {}
                    Err(why) => break Err(why),
                }
            };
            Ok::<_, String>((small, grown))
        })
        .await?;
    match small {
        Err(why) if why.contains("past its limit") => {}
        other => return Err(format!("a one-page instance answered {other:?}").into()),
    }
    check(grown.is_err(), || {
        "an instance grew past its memory limit".to_owned()
    })?;
    Ok("an instance of a module from bytes was held to its memory limit".to_owned())
}

async fn a_guest_compiles_a_module_and_talks_to_an_instance_of_it() -> Result<String, JsValue> {
    let received = echoed(Pump::new()).await?;
    check(received.contains(&b"hello".to_vec()), || {
        format!("the echo guest answered {received:?}")
    })?;
    Ok("a module compiled from bytes echoed from a worker of its own".to_owned())
}

/// An app, granted the sandbox (`Server::granted`), compiles a
/// module from bytes too, and talks to it in a protocol of their own (the echo guest's frames).
async fn an_app_compiles_a_module_and_talks_to_an_instance_of_it() -> Result<String, JsValue> {
    let received = echoed(Pump::granted()).await?;
    check(received.contains(&b"hello".to_vec()), || {
        format!("the echo guest answered the app {received:?}")
    })?;
    Ok("a module an app compiled from bytes echoed from a worker of its own".to_owned())
}

/// What the pure echo guest, compiled from its bytes by the guest `pump` serves and spawned,
/// sent once it echoed `hello`.
async fn echoed(mut pump: Pump) -> Result<Vec<Vec<u8>>, JsValue> {
    let bytes = fetch(ECHO).await?;
    let received = pump
        .run(async move {
            let module = guest::sandbox::compile(bytes)
                .await
                .map_err(|error| error.to_string())??;
            let instance = guest::sandbox::Instance::new(
                Source::Module(FromBytes {
                    module: module,
                    seed: [0; 32],
                }),
                Config {
                    name: "echo".to_owned(),
                    memory_limit: 16 << 20,
                    grants: Vec::new(),
                    between_passes: false,
                },
            );
            instance
                .send(vec![b"hello".to_vec()])
                .await
                .map_err(|error| error.to_string())?;
            let mut received = Vec::new();
            while !received.contains(&b"hello".to_vec()) {
                received.extend(instance.next().await.map_err(|error| error.to_string())??);
            }
            Ok::<_, String>(received)
        })
        .await?;
    Ok(received)
}

async fn a_module_that_imports_more_than_a_pure_guest_may_does_not_compile()
-> Result<String, JsValue> {
    // The echo guest as a staged app imports the whole of WASI and its libraries.
    let bytes = fetch(CHILD_ENTRY).await?;
    let mut pump = Pump::new();
    let compiled = pump
        .run(async move {
            guest::sandbox::compile(bytes)
                .await
                .map_err(|error| error.to_string())
        })
        .await?;
    match compiled {
        Err(why) if why.contains("a pure guest may not") => {
            Ok("a module that imports more than a pure guest may was refused".to_owned())
        }
        Err(why) => Err(format!("the module was refused for another reason: {why}").into()),
        Ok(_) => Err("a module that imports more than a pure guest may compiled".into()),
    }
}

async fn a_module_from_bytes_is_answered_a_pure_guests_wasi_as_natively() -> Result<String, JsValue>
{
    use be_wasm_pure_wasi::vectors;
    let bytes = fetch(PURE_WASI).await?;
    // Across a block's end and the next's start, as be-wasm-host's native test draws them.
    let draws: [u8; 5] = [10, 54, 60, 8, 60];
    let wanted = 4 + draws.iter().map(|length| *length as usize).sum::<usize>();
    let mut pump = Pump::new();
    let received = pump
        .run(async move {
            let module = guest::sandbox::compile(bytes)
                .await
                .map_err(|error| error.to_string())??;
            let instance = guest::sandbox::Instance::new(
                Source::Module(FromBytes {
                    module: module,
                    seed: [0; 32],
                }),
                Config {
                    name: "pure wasi".to_owned(),
                    memory_limit: 16 << 20,
                    grants: Vec::new(),
                    between_passes: false,
                },
            );
            instance
                .send(draws.iter().map(|length| vec![0, *length]).collect())
                .await
                .map_err(|error| error.to_string())?;
            let mut received: Vec<Vec<u8>> = Vec::new();
            while received.iter().map(Vec::len).sum::<usize>() < wanted {
                received.extend(instance.next().await.map_err(|error| error.to_string())??);
            }
            Ok::<_, String>(received)
        })
        .await?;
    check(
        received.first().map(Vec::as_slice) == Some(&[0, 52, 0, 24]),
        || format!("the guest started with {:?}", received.first()),
    )?;
    let drawn = received[1..].concat();
    check(
        vectors::hex(&drawn[..64]) == vectors::ZERO_BLOCK_0
            && vectors::hex(&drawn[64..128]) == vectors::ZERO_BLOCK_1,
        || format!("the guest drew {}", vectors::hex(&drawn)),
    )?;
    Ok(
        "a module from bytes was answered a pure guest's WASI and drew ChaCha20's stream"
            .to_owned(),
    )
}

async fn a_module_from_bytes_that_reads_a_file_does_not_compile() -> Result<String, JsValue> {
    let bytes = fetch(READS_A_FILE).await?;
    let mut pump = Pump::new();
    let compiled = pump
        .run(async move {
            guest::sandbox::compile(bytes)
                .await
                .map_err(|error| error.to_string())
        })
        .await?;
    match compiled {
        Err(why) if why.contains("fd_read") => {
            Ok("a module from bytes that reads a file was refused".to_owned())
        }
        Err(why) => Err(format!("the module was refused for another reason: {why}").into()),
        Ok(_) => Err("a module from bytes that reads a file compiled".into()),
    }
}

/// A guest run in process against a `Server`, as a host serves one, which waits for the
/// sandbox's wakes on a promise.
struct Pump {
    executor: be_wasm_ops::guest::Executor,
    host: Connection,
    server: Server,
    to_guest: Vec<Vec<u8>>,
}

thread_local! {
    /// Whether the sandbox woke the pump, and what resolves its wait for it.
    static RUNG: RefCell<(bool, Option<Function>)> = const { RefCell::new((false, None)) };
}

fn ring() {
    let waiting = RUNG.with(|rung| {
        let mut rung = rung.borrow_mut();
        rung.0 = true;
        rung.1.take()
    });
    if let Some(resolve) = waiting {
        let _ = resolve.call0(&JsValue::UNDEFINED);
    }
}

/// Answers once `ring` was called since the last answer.
async fn rung() {
    let ready = RUNG.with(|rung| std::mem::take(&mut rung.borrow_mut().0));
    if ready {
        return;
    }
    let promise = Promise::new(&mut |resolve, _| {
        RUNG.with(|rung| rung.borrow_mut().1 = Some(resolve));
    });
    let _ = JsFuture::from(promise).await;
    RUNG.with(|rung| rung.borrow_mut().0 = false);
}

impl Pump {
    /// A guest served as the root guest is.
    fn new() -> Self {
        let wake: Wake = Arc::new(ring);
        Self::serving(Server::new(wake, Box::new(staged)))
    }

    /// A guest served as an app granted the sandbox is.
    fn granted() -> Self {
        let wake: Wake = Arc::new(ring);
        Self::serving(Server::granted(wake, Spawnable::default()))
    }

    fn serving(server: Server) -> Self {
        Self {
            executor: guest::executor(()),
            host: Connection::new(Side::Host),
            server,
            to_guest: Vec::new(),
        }
    }

    /// Runs `task` in the guest, passing frames both ways, until it finishes.
    async fn run<T: 'static>(
        &mut self,
        task: impl Future<Output = Result<T, String>> + 'static,
    ) -> Result<T, String> {
        let done = Rc::new(RefCell::new(None));
        let finished = Rc::clone(&done);
        self.executor.enter(|| {
            be_wasm_ops::guest::spawn(async move {
                *finished.borrow_mut() = Some(task.await);
            });
        });
        loop {
            let mut from_guest = Vec::new();
            self.executor
                .step(std::mem::take(&mut self.to_guest), &mut from_guest)?;
            for frame in &from_guest {
                self.host
                    .receive(frame)
                    .map_err(|error| error.to_string())?;
            }
            while let Some(event) = self.host.next_event() {
                match event {
                    Incoming::Started(started) => {
                        if let Some(call) = embed::sandbox::Call::accept(&mut self.host, started) {
                            self.server.call(call, &mut self.host);
                        }
                    }
                    Incoming::Canceled { op } => {
                        self.server.canceled(op, &mut self.host);
                    }
                    _ => {}
                }
            }
            self.server.poll(&mut self.host);
            self.to_guest = self.host.take_outbound();
            if let Some(value) = done.borrow_mut().take() {
                return value;
            }
            if self.to_guest.is_empty() && from_guest.is_empty() {
                rung().await;
            }
        }
    }
}

/// A promise of a `T` and what answers it, once.
fn promised<T: 'static>() -> (impl Future<Output = T>, impl FnOnce(T)) {
    let slot = Rc::new(RefCell::new(None));
    let mut resolved = None;
    let promise = Promise::new(&mut |resolve, _| resolved = Some(resolve));
    let answer = {
        let slot = Rc::clone(&slot);
        move |value| {
            *slot.borrow_mut() = Some(value);
            if let Some(resolve) = resolved {
                let _ = resolve.call0(&JsValue::UNDEFINED);
            }
        }
    };
    let answered = async move {
        let _ = JsFuture::from(promise).await;
        slot.borrow_mut()
            .take()
            .expect("a promise resolves only once answered")
    };
    (answered, answer)
}

async fn fetch(url: &str) -> Result<Vec<u8>, JsValue> {
    let window = web_sys::window().ok_or("no window")?;
    let response: web_sys::Response = JsFuture::from(window.fetch_with_str(url))
        .await?
        .unchecked_into();
    if !response.ok() {
        return Err(format!("{url} could not be fetched: {}", response.status()).into());
    }
    let bytes = JsFuture::from(response.array_buffer()?).await?;
    Ok(js_sys::Uint8Array::new(&bytes).to_vec())
}

/// An instance granted timers sleeps on a timer its own worker keeps
/// (projects/be3/decisions/a_web_instances_capabilities_are_served_in_its_worker.md), on the clock WASI reads
/// to it, and is refused the net it was not granted.
async fn an_instance_granted_timers_sleeps_on_its_workers_clock() -> Result<String, JsValue> {
    let mut pump = Pump::new();
    let reports = pump
        .run(async move {
            let instance = guest::sandbox::Instance::new(
                Source::App(StagedModule {
                    app: capabilities::APP_ID.to_owned(),
                    module: capabilities::ENTRY.to_owned(),
                }),
                Config {
                    name: "capabilities".to_owned(),
                    memory_limit: 1 << 30,
                    grants: vec![Grant::Timers],
                    between_passes: false,
                },
            );
            ran(&instance, ["sleep 20", "fetch http://127.0.0.1/"]).await
        })
        .await?;
    check(reports[0] == "slept", || {
        format!(
            "an instance granted timers answered `sleep 20` with {:?}",
            reports[0]
        )
    })?;
    check(reports[1] == "failed Denied", || {
        format!(
            "an instance not granted net answered a fetch with {:?}",
            reports[1]
        )
    })?;
    Ok("an instance granted timers slept on its worker's clock and was refused net".to_owned())
}

/// An instance granted the network, which this host lets its guest grant, reaches the page's
/// server from its worker: a request answered whole, one whose answer is longer than its limit,
/// one whose URL the browser refuses, and a WebSocket that echoes.
async fn an_instance_granted_the_network_reaches_it_from_its_worker() -> Result<String, JsValue> {
    let origin = web_sys::window().ok_or("no window")?.location().origin()?;
    let socket = format!("ws{}/echo", origin.trim_start_matches("http"));
    let commands = [
        format!("fetch {origin}/fetched.txt"),
        // The root guest's bytes: longer than the testing guest's limit, a kilobyte.
        format!("fetch {origin}/root.wasm"),
        "fetch http://[::1/".to_owned(),
        format!("fetch-bad {origin}/fetched.txt"),
        format!("socket {socket}"),
    ];
    let mut pump = Pump::new();
    pump.server.set_capabilities(Capabilities {
        net: true,
        ..Capabilities::default()
    });
    let reports = pump
        .run(async move {
            let instance = guest::sandbox::Instance::new(
                Source::App(StagedModule {
                    app: capabilities::APP_ID.to_owned(),
                    module: capabilities::ENTRY.to_owned(),
                }),
                Config {
                    name: "capabilities".to_owned(),
                    memory_limit: 1 << 30,
                    grants: vec![Grant::Net],
                    between_passes: false,
                },
            );
            ran(&instance, commands.iter().map(String::as_str)).await
        })
        .await?;
    let wanted = [
        (
            reports[0] == "fetched 200 hello",
            "a fetch of a file it serves",
        ),
        (
            reports[1] == "failed TooLarge",
            "a fetch of a file past its limit",
        ),
        (
            reports[2].starts_with("failed Invalid("),
            "a fetch of a URL the browser refuses",
        ),
        (
            reports[3].starts_with("failed Invalid("),
            "a fetch with a header the browser refuses",
        ),
        (reports[4] == "heard hello", "a WebSocket to its echo"),
    ];
    for (index, (met, what)) in wanted.iter().enumerate() {
        check(*met, || format!("{what} answered {:?}", reports[index]))?;
    }
    Ok("an instance granted the network fetched and opened a WebSocket from its worker".to_owned())
}

/// An instance granted sound plays a stream through the page's Web Audio: its worker feeds an
/// AudioWorklet node the page opened for it, which converts the stream's 8 kHz mono to the
/// context's rate and channels, answers its write once less than `audio::LEAD` waits ahead, and
/// says it drained once every frame played. The page test's Chromium needs no gesture to play.
async fn an_instance_granted_sound_plays_it_through_the_page() -> Result<String, JsValue> {
    let mut pump = Pump::new();
    let reports = pump
        .run(async move {
            let instance = guest::sandbox::Instance::new(
                Source::App(StagedModule {
                    app: capabilities::APP_ID.to_owned(),
                    module: capabilities::ENTRY.to_owned(),
                }),
                Config {
                    name: "capabilities".to_owned(),
                    memory_limit: 1 << 30,
                    grants: vec![Grant::Audio],
                    between_passes: false,
                },
            );
            ran(&instance, ["play 4000", "play 10"]).await
        })
        .await?;
    check(reports == ["played 4000", "played 10"], || {
        format!("an instance granted sound played streams as {reports:?}")
    })?;
    Ok("an instance granted sound played a stream through the page's Web Audio".to_owned())
}

/// The network and sound given to an instance that runs reach its worker after the frames sent
/// before them, and the network taken back ends the socket it waits on `denied` and refuses its
/// next request, as natively. Timers, which its WASI is given as it starts, are neither given
/// nor taken back.
async fn a_running_instance_is_granted_the_network_and_sound_and_has_them_taken_back()
-> Result<String, JsValue> {
    let origin = web_sys::window().ok_or("no window")?.location().origin()?;
    let socket = format!("ws{}/echo", origin.trim_start_matches("http"));
    let mut pump = Pump::new();
    pump.server.set_capabilities(Capabilities {
        net: true,
        ..Capabilities::default()
    });
    let (before, granted, listened, refused, played, stays) = pump
        .run(async move {
            let instance = guest::sandbox::Instance::new(
                Source::App(StagedModule {
                    app: capabilities::APP_ID.to_owned(),
                    module: capabilities::ENTRY.to_owned(),
                }),
                Config {
                    name: "capabilities".to_owned(),
                    memory_limit: 1 << 30,
                    grants: Vec::new(),
                    between_passes: false,
                },
            );
            let fetched = format!("fetch {origin}/fetched.txt");
            let before = ran(&instance, [fetched.as_str()]).await?;
            let called = |error: be_wasm_ops::OpError| format!("{error:?}");
            instance.grant(Grant::Net).await.map_err(called)??;
            let granted = ran(&instance, [fetched.as_str()]).await?;
            instance
                .send(vec![capabilities::command(&format!("listen {socket}"))])
                .await
                .map_err(called)?;
            instance.revoke(Grant::Net).await.map_err(called)??;
            let listened = loop {
                let frames = instance.next().await.map_err(called)??;
                if let Some(frame) = frames.into_iter().next() {
                    break String::from_utf8_lossy(&frame).into_owned();
                }
            };
            let refused = ran(&instance, [fetched.as_str()]).await?;
            instance.grant(Grant::Audio).await.map_err(called)??;
            let played = ran(&instance, ["play 10"]).await?;
            instance.revoke(Grant::Audio).await.map_err(called)??;
            let stays = (
                instance.grant(Grant::Timers).await.map_err(called)?,
                instance.revoke(Grant::Timers).await.map_err(called)?,
            );
            Ok::<_, String>((before, granted, listened, refused, played, stays))
        })
        .await?;
    let wanted = [
        (
            before[0] == "failed Denied",
            "a fetch before the network was given",
            before[0].clone(),
        ),
        (
            granted[0] == "fetched 200 hello",
            "a fetch once it was given",
            granted[0].clone(),
        ),
        (
            listened.starts_with("failed") && listened.contains("Denied"),
            "the socket it waited on as it was taken back",
            listened.clone(),
        ),
        (
            refused[0] == "failed Denied",
            "a fetch once it was taken back",
            refused[0].clone(),
        ),
        (
            played[0] == "played 10",
            "a stream once sound was given",
            played[0].clone(),
        ),
        (
            stays.0.is_err() && stays.1.is_err(),
            "timers given or taken back",
            format!("{stays:?}"),
        ),
    ];
    for (met, what, answered) in wanted {
        check(met, || format!("{what} answered {answered:?}"))?;
    }
    Ok(
        "a running instance was given the network and sound, and had the network taken back"
            .to_owned(),
    )
}

/// A request its instance lets go of while the server has not answered is aborted in its worker
/// (an `AbortController`): the server sees its connection close.
async fn a_request_its_instance_lets_go_of_is_aborted() -> Result<String, JsValue> {
    let origin = web_sys::window().ok_or("no window")?.location().origin()?;
    let (opened_before, closed_before) = silent_requests().await?;
    let mut pump = Pump::new();
    pump.server.set_capabilities(Capabilities {
        net: true,
        ..Capabilities::default()
    });
    let instance = pump
        .run(async move {
            let instance = guest::sandbox::Instance::new(
                Source::App(StagedModule {
                    app: capabilities::APP_ID.to_owned(),
                    module: capabilities::ENTRY.to_owned(),
                }),
                Config {
                    name: "capabilities".to_owned(),
                    memory_limit: 1 << 30,
                    grants: vec![Grant::Net],
                    between_passes: false,
                },
            );
            let fetching = ran(&instance, [format!("hold-fetch {origin}/silent").as_str()]).await?;
            Ok::<_, String>((instance, fetching))
        })
        .await?;
    let (instance, fetching) = instance;
    check(fetching == ["fetching"], || {
        format!("the instance answered `hold-fetch` with {fetching:?}")
    })?;
    // The server hears the request, and later its close, in its own time, which each fetch here
    // waits on a round trip for.
    let mut opened = opened_before;
    for _ in 0..500 {
        opened = silent_requests().await?.0;
        if opened > opened_before {
            break;
        }
    }
    check(opened > opened_before, || {
        "the server never heard the request".to_owned()
    })?;
    let instance = Rc::new(instance);
    let let_go = pump
        .run({
            let instance = Rc::clone(&instance);
            async move { ran(&instance, ["let-go"]).await }
        })
        .await?;
    check(let_go == ["let go"], || {
        format!("the instance answered `let-go` with {let_go:?}")
    })?;
    let mut closed = closed_before;
    for _ in 0..500 {
        closed = silent_requests().await?.1;
        if closed > closed_before {
            break;
        }
    }
    drop(instance);
    check(closed > closed_before, || {
        "the request its instance let go of stayed open".to_owned()
    })?;
    Ok("a request its instance let go of was aborted".to_owned())
}

/// What be-wasm-capabilities-testing's `instance` reported for each of `commands`, run one after
/// another.
async fn ran<'a>(
    instance: &guest::sandbox::Instance,
    commands: impl IntoIterator<Item = &'a str>,
) -> Result<Vec<String>, String> {
    let mut reports = Vec::new();
    for command in commands {
        reports.push(reported(instance, capabilities::command(command)).await?);
    }
    Ok(reports)
}

/// What be-wasm-capabilities-testing's `instance` reported for the command `frame`.
async fn reported(instance: &guest::sandbox::Instance, frame: Vec<u8>) -> Result<String, String> {
    instance
        .send(vec![frame])
        .await
        .map_err(|error| error.to_string())?;
    loop {
        let frames = instance.next().await.map_err(|error| error.to_string())??;
        if let Some(frame) = frames.into_iter().next() {
            return Ok(String::from_utf8_lossy(&frame).into_owned());
        }
    }
}

/// An instance granted files, which this host keeps under `grants`, writes and reads them as
/// `/data` in a directory of the origin private file system, which that directory's files.js
/// worker answers through a window, a read or write larger than the window split across calls; a second
/// instance granted the same name, once the first is gone, finds what it wrote.
async fn an_instance_granted_files_keeps_them_in_the_origin_private_file_system()
-> Result<String, JsValue> {
    let spawn = || {
        guest::sandbox::Instance::new(
            Source::App(StagedModule {
                app: capabilities::APP_ID.to_owned(),
                module: capabilities::ENTRY.to_owned(),
            }),
            Config {
                name: "capabilities".to_owned(),
                memory_limit: 1 << 30,
                grants: vec![Grant::Files("page-test".to_owned())],
                between_passes: false,
            },
        )
    };
    let mut pump = Pump::new();
    pump.server.set_capabilities(Capabilities {
        files: Some("grants".into()),
        ..Capabilities::default()
    });
    // Four times be-host's window, and a few bytes more.
    let large = format!("large big {}", 4 * 256 * 1024 + 7);
    let (first, second) = pump
        .run(async move {
            let first = {
                let instance = spawn();
                ran(&instance, ["file note hello", large.as_str()]).await?
            };
            let instance = spawn();
            let second = ran(&instance, ["read note"]).await?;
            Ok::<_, String>((first, second))
        })
        .await?;
    check(first[0] == "wrote hello", || {
        format!("a file written in /data answered {:?}", first[0])
    })?;
    check(
        first[1] == format!("wrote {} bytes", 4 * 256 * 1024 + 7),
        || format!("a file larger than the window answered {:?}", first[1]),
    )?;
    check(second[0] == "read hello", || {
        format!(
            "a second instance reading the first's file answered {:?}",
            second[0]
        )
    })?;
    // A grant whose directory cannot be opened, since a file the first wrote is where it would
    // be, fails the instance's start rather than leave its first file call waiting.
    let mut pump = Pump::new();
    pump.server.set_capabilities(Capabilities {
        files: Some("grants/page-test/note".into()),
        ..Capabilities::default()
    });
    let started = pump
        .run(async move { spawn().started().await.map_err(|error| error.to_string()) })
        .await?;
    check(
        matches!(&started, Err(why) if why.contains("could not be opened")),
        || format!("an instance whose files cannot be opened started with {started:?}"),
    )?;
    Ok(
        "an instance granted files kept them in the origin private file system, larger than \
        its window too, where a second found them, and one whose directory could not be opened \
        did not start"
            .to_owned(),
    )
}

/// Two live instances granted the same name reach the same files, as natively they reach the one
/// directory: one files worker answers both, so neither finds a file the other opened busy.
async fn two_live_instances_granted_the_same_files_write_and_read_each_others()
-> Result<String, JsValue> {
    let spawn = || {
        guest::sandbox::Instance::new(
            Source::App(StagedModule {
                app: capabilities::APP_ID.to_owned(),
                module: capabilities::ENTRY.to_owned(),
            }),
            Config {
                name: "capabilities".to_owned(),
                memory_limit: 1 << 30,
                grants: vec![Grant::Files("shared".to_owned())],
                between_passes: false,
            },
        )
    };
    let mut pump = Pump::new();
    pump.server.set_capabilities(Capabilities {
        files: Some("grants".into()),
        ..Capabilities::default()
    });
    let reports = pump
        .run(async move {
            let (first, second) = (spawn(), spawn());
            let mut reports = ran(&first, ["file shared hello"]).await?;
            reports.extend(ran(&second, ["read shared", "file shared bye"]).await?);
            reports.extend(ran(&first, ["read shared"]).await?);
            Ok::<_, String>(reports)
        })
        .await?;
    check(
        reports == ["wrote hello", "read hello", "wrote bye", "read bye"],
        || format!("two live instances granted the same files answered {reports:?}"),
    )?;
    Ok("two live instances granted the same files wrote and read each other's".to_owned())
}

/// A module from bytes granted anything does not start: natively it is refused too, but here
/// before its worker starts.
async fn a_module_from_bytes_granted_anything_does_not_start() -> Result<String, JsValue> {
    let bytes = fetch(ECHO).await?;
    let mut pump = Pump::new();
    let from_bytes = pump
        .run(async move {
            let module = guest::sandbox::compile(bytes)
                .await
                .map_err(|error| error.to_string())??;
            guest::sandbox::Instance::new(
                Source::Module(FromBytes {
                    module,
                    seed: [0; 32],
                }),
                Config {
                    name: "echo".to_owned(),
                    memory_limit: 16 << 20,
                    grants: vec![Grant::Timers],
                    between_passes: false,
                },
            )
            .started()
            .await
            .map_err(|error| error.to_string())
        })
        .await?;
    check(
        matches!(&from_bytes, Err(why) if why.contains("pure guest")),
        || format!("a module from bytes granted timers started with {from_bytes:?}"),
    )?;
    Ok("a module from bytes granted timers did not start".to_owned())
}

/// An instance granted the sandbox compiles, and spawns the staged modules its grant names, from its
/// own worker, as natively from its own thread, the sandbox served there with its other
/// capabilities: the block stack type modules, and an app its own workers.
async fn an_instance_granted_the_sandbox_compiles_and_spawns_from_its_worker()
-> Result<String, JsValue> {
    for which in [SandboxGrant::TypeModules, SandboxGrant::Workers] {
        let module = fetch(ECHO).await?;
        let mut pump = Pump::new();
        pump.server.set_capabilities(Capabilities {
            // The pure echo guest stands in for a type module: a pure guest staged in the bundle.
            type_modules: std::sync::Arc::new(
                [(CHILD.to_owned(), Staged::new(ECHO.to_owned()))].into(),
            ),
            // The echo app stands in for a worker, linked against the base library as one is.
            workers: std::sync::Arc::new(
                [(
                    capabilities::APP_ID.to_owned(),
                    std::sync::Arc::new(
                        [(CHILD_ENTRY.to_owned(), Staged::new(CHILD_ENTRY.to_owned()))].into(),
                    ),
                )]
                .into(),
            ),
            ..Capabilities::default()
        });
        let reports = pump
            .run(async move {
                let instance = guest::sandbox::Instance::new(
                    Source::App(StagedModule {
                        app: capabilities::APP_ID.to_owned(),
                        module: capabilities::ENTRY.to_owned(),
                    }),
                    Config {
                        name: "capabilities".to_owned(),
                        memory_limit: 1 << 30,
                        grants: vec![Grant::Sandbox(which)],
                        between_passes: false,
                    },
                );
                let mut reports = ran(
                    &instance,
                    [
                        format!("type {CHILD}").as_str(),
                        format!("app  {CHILD_ENTRY}").as_str(),
                    ],
                )
                .await?;
                reports.push(reported(&instance, capabilities::compile_command(&module)).await?);
                Ok(reports)
            })
            .await?;
        let may = match which {
            SandboxGrant::TypeModules => {
                reports[0] == "typed hello" && reports[1].contains("stages no worker")
            }
            SandboxGrant::Workers => {
                reports[0].contains("no type module") && reports[1] == "spawned"
            }
        };
        check(may && reports[2] == "echoed hello", || {
            format!("an instance granted the sandbox for {which:?} reported {reports:?}")
        })?;
    }
    Ok(
        "an instance granted the sandbox compiled a module and spawned what its grant names from \
        its worker"
            .to_owned(),
    )
}

/// The echo sockets the page's server opened and closed so far (projects/be3/buck/program/browser.mjs).
async fn echo_sockets() -> Result<(u64, u64), JsValue> {
    opened_and_closed("/echo-sockets").await
}

/// How many requests to the page's `/silent` came, and how many of their connections closed.
async fn silent_requests() -> Result<(u64, u64), JsValue> {
    opened_and_closed("/silent-requests").await
}

/// What the page's server says at `path` came and closed, as JSON { opened, closed }.
async fn opened_and_closed(path: &str) -> Result<(u64, u64), JsValue> {
    let bytes = fetch(path).await?;
    let counts = js_sys::JSON::parse(&String::from_utf8_lossy(&bytes))?;
    let count = |name: &str| {
        js_sys::Reflect::get(&counts, &name.into())
            .ok()
            .and_then(|count| count.as_f64())
            .map_or(0, |count| count as u64)
    };
    Ok((count("opened"), count("closed")))
}

/// A granted instance that crashes lets go of the socket it held open. Its worker lets go of what
/// the shim held as the guest fails (`stop`), and the sandbox's server, once it hears of the
/// failure, drops the instance, which ends its worker: this sees the socket close either way.
async fn a_crashed_instance_lets_go_of_its_sockets() -> Result<String, JsValue> {
    let origin = web_sys::window().ok_or("no window")?.location().origin()?;
    let socket = format!("ws{}/echo", origin.trim_start_matches("http"));
    let (_, closed_before) = echo_sockets().await?;
    let mut pump = Pump::new();
    pump.server.set_capabilities(Capabilities {
        net: true,
        ..Capabilities::default()
    });
    let (instance, held, stopped) = pump
        .run(async move {
            let instance = guest::sandbox::Instance::new(
                Source::App(StagedModule {
                    app: capabilities::APP_ID.to_owned(),
                    module: capabilities::ENTRY.to_owned(),
                }),
                Config {
                    name: "capabilities".to_owned(),
                    memory_limit: 1 << 30,
                    grants: vec![Grant::Net],
                    between_passes: false,
                },
            );
            let held = ran(&instance, [format!("hold {socket}").as_str()]).await?;
            instance
                .send(vec![capabilities::command("panic")])
                .await
                .map_err(|error| error.to_string())?;
            let stopped = loop {
                match instance.next().await.map_err(|error| error.to_string())? {
                    Ok(_) => {}
                    Err(why) => break why,
                }
            };
            Ok::<_, String>((instance, held, stopped))
        })
        .await?;
    check(held == ["holding"], || {
        format!("the instance answered `hold` with {held:?}")
    })?;
    // The server hears the close in its own time, which each fetch here waits on a round trip for.
    let mut closed = closed_before;
    for _ in 0..500 {
        closed = echo_sockets().await?.1;
        if closed > closed_before {
            break;
        }
    }
    drop(instance);
    check(closed > closed_before, || {
        format!("the socket a crashed instance held stayed open (it stopped: {stopped})")
    })?;
    Ok("a crashed instance let go of the socket it held".to_owned())
}
