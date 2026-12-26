#![cfg(target_arch = "wasm32")]

mod dylink;
mod exports;
mod screens;

use std::cell::RefCell;

use be_wasm_gpu_host::Gpu;
use wasm_bindgen::{JsCast, prelude::*};

use screens::Screens;

thread_local! {
    static SHIM: RefCell<Option<Shim>> = const { RefCell::new(None) };
    static WAKE: RefCell<Option<js_sys::Function>> = const { RefCell::new(None) };
}

struct Shim {
    gpu: Gpu,
    screens: Screens,
    guest: exports::Guest,
    gpu_time: f64,
    submit_time: f64,
    failure: Option<String>,
    /// How many pictures are being read back (`read_picture`), each settled as the device is
    /// polled.
    reading: std::rc::Rc<std::cell::Cell<u32>>,
}

impl Shim {
    /// Polls the device for what the app waits on and the pictures being read back: whether any is
    /// still pending.
    fn poll_pending(&self) -> bool {
        if self.reading.get() > 0 {
            let _ = self
                .gpu
                .device()
                .poll(be_wasm_gpu_host::wgpu::PollType::Poll);
        }
        self.gpu.poll_pending() || self.reading.get() > 0
    }

    /// Has the app import `texture` as `image`.
    fn offer(&self, image: u64, texture: be_wasm_gpu_host::wgpu::Texture) {
        self.gpu
            .imports()
            .lock()
            .unwrap_or_else(|held| held.into_inner())
            .insert(image, texture);
    }

    fn fail(&mut self, result: Result<(), String>) {
        if let Err(error) = result {
            self.failure.get_or_insert(error);
        }
    }
}

fn with<R>(act: impl FnOnce(&mut Shim) -> R, absent: R) -> R {
    SHIM.with(|shim| match shim.borrow_mut().as_mut() {
        Some(shim) => act(shim),
        None => absent,
    })
}

#[wasm_bindgen]
pub async fn start() -> Result<(), JsValue> {
    std::panic::set_hook(Box::new(|info| {
        web_sys::console::error_1(&format!("the app's gpu shim panicked: {info}").into());
    }));
    let (screens, device, queue) = Screens::open()
        .await
        .map_err(|error| JsValue::from_str(&error))?;
    let shim = Shim {
        gpu: Gpu::new(device, queue)
            .waking(std::sync::Arc::new(wake))
            .owning_device(),
        screens,
        guest: Default::default(),
        gpu_time: 0.0,
        submit_time: 0.0,
        failure: None,
        reading: Default::default(),
    };
    SHIM.with(|current| *current.borrow_mut() = Some(shim));
    Ok(())
}

fn wake() {
    WAKE.with(|wake| {
        if let Some(wake) = wake.borrow().as_ref() {
            let _ = wake.call0(&JsValue::NULL);
        }
    });
}

/// Lets go of what the shim holds for the guest it served: its device, its canvases, the memory
/// it reads and the wake it calls, which may outlive that guest (a root linked on the page that
/// stopped). A guest linked after starts it afresh.
#[wasm_bindgen]
pub fn stop() {
    SHIM.with(|shim| shim.borrow_mut().take());
    WAKE.with(|wake| wake.borrow_mut().take());
}

#[wasm_bindgen]
pub fn bind_wake(wake: js_sys::Function) {
    WAKE.with(|held| *held.borrow_mut() = Some(wake));
}

#[wasm_bindgen]
pub fn bind(memory: JsValue) {
    with(|shim| shim.guest.bind(memory), ());
}

/// Hands the shim the guest's `cabi_realloc`, by which a gpu call's result that holds lists finds
/// room in the guest.
#[wasm_bindgen]
pub fn bind_realloc(realloc: JsValue) {
    with(|shim| shim.guest.bind_realloc(realloc), ());
}

#[wasm_bindgen]
pub fn show(id: u32, canvas: JsValue, surface: u32) {
    with(
        |shim| {
            let canvas = canvas.dyn_into::<web_sys::OffscreenCanvas>().ok();
            let shown = shim.screens.show(id, canvas, surface);
            shim.fail(shown);
        },
        (),
    );
}

#[wasm_bindgen]
pub fn layers(canvas: JsValue, width: u32, height: u32, pieces: Vec<f32>) {
    with(
        |shim| {
            let canvas = canvas.dyn_into::<web_sys::OffscreenCanvas>().ok();
            let placed = shim.screens.layers(canvas, [width, height], &pieces);
            shim.fail(placed);
        },
        (),
    );
}

#[wasm_bindgen]
pub fn forget(id: u32) {
    with(|shim| shim.screens.forget(id), ());
}

#[wasm_bindgen]
pub fn paint() -> bool {
    let painted = with(
        |shim| {
            for error in shim.gpu.take_logged() {
                web_sys::console::warn_1(&format!("an app's uncaught gpu error: {error}").into());
            }
            let presented = shim.gpu.take_presented();
            shim.screens.presented(&presented);
            let gpu = &shim.gpu;
            let painted = shim.screens.paint(|surface| gpu.surface(surface));
            let exported = shim
                .screens
                .paint_exports(&presented, |surface| gpu.surface(surface));
            shim.fail(painted);
            shim.fail(exported);
            !presented.is_empty()
        },
        false,
    );
    keep_polling();
    painted
}

thread_local! {
    /// Whether a poll of the device is scheduled (`keep_polling`).
    static POLLING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Polls the device on a task of the worker's own while the app waits on a map or finished work,
/// or a picture is read back (`Shim::poll_pending`), which under WebGL settles only as it is
/// polled: else an app that awaits its last frame's work before it answers a draw would wait until
/// something else stepped it.
/// A timer, because WebGL2 says nothing when work finishes (its fences are only ever queried),
/// and only while something is pending: none runs once nothing is, and under WebGPU, whose
/// browser settles them itself, a poll finds nothing to do.
fn keep_polling() {
    if POLLING.get() || !with(|shim| shim.poll_pending(), false) {
        return;
    }
    POLLING.set(true);
    let tick = Closure::once_into_js(|| {
        POLLING.set(false);
        keep_polling();
    });
    let global = js_sys::global();
    if let Ok(set_timeout) = js_sys::Reflect::get(&global, &"setTimeout".into())
        .and_then(|set_timeout| set_timeout.dyn_into::<js_sys::Function>())
    {
        let _ = set_timeout.call2(&global, &tick, &JsValue::from(1));
    }
}

/// The surfaces the app let go of since the last call, for the page, which keeps a canvas of a
/// surface its app still holds while no layer shows it.
#[wasm_bindgen]
pub fn released() -> Vec<u32> {
    with(|shim| shim.gpu.take_released(), Vec::new())
}

#[wasm_bindgen]
pub fn export_surfaces(surfaces: Vec<u32>) {
    with(|shim| shim.screens.export(surfaces), ());
}

#[wasm_bindgen]
pub fn exported() -> js_sys::Array {
    let pictures = js_sys::Array::new();
    with(
        |shim| {
            for (surface, bitmap) in shim.screens.take_exported() {
                let picture = js_sys::Object::new();
                let _ = js_sys::Reflect::set(&picture, &"surface".into(), &surface.into());
                let _ = js_sys::Reflect::set(&picture, &"bitmap".into(), &bitmap);
                pictures.push(&picture);
            }
        },
        (),
    );
    pictures
}

#[wasm_bindgen]
pub fn import_image(image: u64, bitmap: web_sys::ImageBitmap) {
    with(
        |shim| {
            let texture = shim.screens.import(&bitmap);
            bitmap.close();
            shim.offer(image, texture);
        },
        (),
    );
}

/// Has the app import `rgba`, rows of RGBA `width` by `height` pixels, as `image`: a picture kept.
#[wasm_bindgen]
pub fn import_pixels(image: u64, rgba: &[u8], width: u32, height: u32) {
    with(
        |shim| {
            let (device, queue) = (shim.gpu.device(), shim.gpu.queue());
            let picture = be_wasm_gpu_host::picture_of(device, queue, rgba, (width, height));
            shim.offer(image, picture);
        },
        (),
    );
}

/// A picture of what the app's surface `surface` last presented, for another worker's app to
/// import: none if it presented nothing, or no picture could be taken of it.
#[wasm_bindgen]
pub fn take_picture(surface: u32) -> Option<web_sys::ImageBitmap> {
    with(
        |shim| {
            let shown = shim.gpu.presented_surface(surface)?;
            let picture = shim.screens.picture(&shown.texture);
            let warn = |error: &String| {
                web_sys::console::warn_1(&format!("no picture of an app: {error}").into());
            };
            picture.inspect_err(warn).ok()
        },
        None,
    )
}

/// Reads the `width` by `height` pixels at the top left of what the app's surface `surface` last
/// presented back from the GPU, to be kept, and posts them to `port`: `[rgba, width, height]`, or
/// null if it could not.
#[wasm_bindgen]
pub fn read_picture(surface: u32, width: u32, height: u32, port: web_sys::MessagePort) {
    let reading = with(
        |shim| {
            let shown = shim.gpu.presented_surface(surface)?;
            shim.reading.set(shim.reading.get() + 1);
            let reading = std::rc::Rc::clone(&shim.reading);
            let port = port.clone();
            be_wasm_gpu_host::read_picture(
                shim.gpu.device(),
                shim.gpu.queue(),
                &shown.texture,
                (width, height),
                move |read| {
                    reading.set(reading.get() - 1);
                    let _ = match read {
                        Some((rgba, width, height)) => {
                            let rgba = js_sys::Uint8Array::from(rgba.as_slice());
                            let buffer = rgba.buffer();
                            port.post_message_with_transferable(
                                &js_sys::Array::of3(&rgba, &width.into(), &height.into()),
                                &js_sys::Array::of1(&buffer),
                            )
                        }
                        None => port.post_message(&JsValue::NULL),
                    };
                },
            );
            Some(())
        },
        None,
    );
    if reading.is_none() {
        let _ = port.post_message(&JsValue::NULL);
    }
    keep_polling();
}

#[wasm_bindgen]
pub fn forget_image(image: u64) {
    with(
        |shim| {
            shim.gpu
                .imports()
                .lock()
                .unwrap_or_else(|held| held.into_inner())
                .remove(&image);
        },
        (),
    );
}

#[wasm_bindgen]
pub fn took() -> Vec<f64> {
    with(
        |shim| {
            vec![
                std::mem::take(&mut shim.gpu_time),
                std::mem::take(&mut shim.submit_time),
            ]
        },
        vec![0.0, 0.0],
    )
}

#[wasm_bindgen]
pub fn failure() -> Option<String> {
    with(
        |shim| shim.failure.take().or_else(|| shim.gpu.take_error()),
        None,
    )
}

/// The global's clock, in a worker as on the page (a root's shim runs on the page).
fn now() -> f64 {
    js_sys::Reflect::get(&js_sys::global(), &"performance".into())
        .ok()
        .and_then(|performance| performance.dyn_into::<web_sys::Performance>().ok())
        .map_or(0.0, |performance| performance.now())
}
