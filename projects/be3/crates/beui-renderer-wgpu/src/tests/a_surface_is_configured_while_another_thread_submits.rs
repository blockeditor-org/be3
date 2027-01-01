use std::ffi::{CStr, c_char};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, mpsc};

use ash::vk;
use wgpu::hal::vulkan::Api;
use wgpu::rwh;

const TIMES: u32 = 200;

/// Lavapipe's entry points, except that what makes a Wayland surface makes a headless one: wgpu
/// opens a surface only on a window system's handles.
static VULKAN: OnceLock<ash::Entry> = OnceLock::new();

// unsafe(ffi)
unsafe extern "system" fn headless_surface(
    instance: vk::Instance,
    _wayland: *const vk::WaylandSurfaceCreateInfoKHR<'_>,
    _allocator: *const vk::AllocationCallbacks<'_>,
    surface: *mut vk::SurfaceKHR,
) -> vk::Result {
    let vulkan = VULKAN.get().expect("the entry points are loaded");
    unsafe {
        let instance = ash::Instance::load(vulkan.static_fn(), instance);
        let headless = ash::ext::headless_surface::Instance::new(vulkan, &instance);
        match headless.create_headless_surface(&Default::default(), None) {
            Ok(made) => {
                surface.write(made);
                vk::Result::SUCCESS
            }
            Err(error) => error,
        }
    }
}

// unsafe(ffi)
unsafe extern "system" fn entry_point(
    instance: vk::Instance,
    name: *const c_char,
) -> vk::PFN_vkVoidFunction {
    let vulkan = VULKAN.get().expect("the entry points are loaded");
    unsafe {
        if CStr::from_ptr(name) == c"vkCreateWaylandSurfaceKHR" {
            let made: vk::PFN_vkCreateWaylandSurfaceKHR = headless_surface;
            return Some(std::mem::transmute::<
                vk::PFN_vkCreateWaylandSurfaceKHR,
                unsafe extern "system" fn(),
            >(made));
        }
        vulkan.get_instance_proc_addr(instance, name)
    }
}

// unsafe(ffi)
fn instance() -> wgpu::Instance {
    unsafe {
        let vulkan = VULKAN.get_or_init(|| ash::Entry::load().expect("Vulkan is installed"));
        let extensions = [
            ash::khr::surface::NAME.as_ptr(),
            ash::ext::headless_surface::NAME.as_ptr(),
        ];
        let application = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let raw = vulkan
            .create_instance(
                &vk::InstanceCreateInfo::default()
                    .application_info(&application)
                    .enabled_extension_names(&extensions),
                None,
            )
            .expect("an instance with headless surfaces");
        let hal = wgpu::hal::vulkan::Instance::from_raw(
            ash::Entry::from_static_fn(ash::StaticFn {
                get_instance_proc_addr: entry_point,
            }),
            raw,
            vk::API_VERSION_1_3,
            0,
            None,
            vec![ash::khr::surface::NAME, ash::khr::wayland_surface::NAME],
            wgpu::InstanceFlags::empty(),
            Default::default(),
            false,
            None,
        )
        .expect("wgpu takes the instance");
        wgpu::Instance::from_hal::<Api>(hal)
    }
}

// unsafe(ffi)
fn surface(instance: &wgpu::Instance) -> wgpu::Surface<'static> {
    let (display, window) = (NonNull::dangling(), NonNull::dangling());
    unsafe {
        instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
            raw_display_handle: Some(rwh::WaylandDisplayHandle::new(display).into()),
            raw_window_handle: rwh::WaylandWindowHandle::new(window).into(),
        })
    }
    .expect("a headless surface")
}

#[test]
fn a_surface_is_configured_while_another_thread_submits() {
    let instance = instance();
    let surface = surface(&instance);
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        compatible_surface: Some(&surface),
        ..Default::default()
    }))
    .expect("an adapter for the surface");
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
        .expect("the adapter's device");
    let refused = Arc::new(Mutex::new(Vec::new()));
    let refusals = Arc::clone(&refused);
    device.on_uncaptured_error(Arc::new(move |error| {
        refusals
            .lock()
            .expect("no thread panics with it")
            .push(error.to_string());
    }));
    let mut config = surface
        .get_default_config(&adapter, 64, 64)
        .expect("the surface's own configuration");

    // Another thread of the program, such as one drawing an app, submits without pause.
    let done = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let (submitted, first) = mpsc::channel();
        scope.spawn(|| {
            let submitted = submitted;
            while !done.load(Ordering::Relaxed) {
                queue.submit([]);
                let _ = submitted.send(());
            }
        });
        first.recv().expect("the thread submits");
        for time in 0..TIMES {
            config.width = 64 + time % 2;
            surface.configure(&device, &config);
        }
        done.store(true, Ordering::Relaxed);
    });
    let refused = refused.lock().expect("no thread panicked with it");
    assert!(
        refused.is_empty(),
        "refused {} of {TIMES} times: {}",
        refused.len(),
        refused[0]
    );
}
